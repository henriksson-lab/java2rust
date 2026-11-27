//! Closed dynamic String/String language operation, certified on the exact body.
//! These platform recipe members are not synthetic Java source call sites.
use super::*;

#[derive(Debug, Clone)]
pub(crate) struct StringConcatPlan {
    members: [MemberKey; 4],
}
impl StringConcatPlan {
    pub(crate) fn members(&self) -> &[MemberKey; 4] { &self.members }
}
fn member(owner: &str, name: &str, descriptor: &str, mode: InvocationMode) -> MemberKey {
    MemberKey { owner: ClassKey::platform(owner,"java.base"), name:name.into(),
        descriptor:descriptor.into(), mode, source_declaration:None, public_interface:None, source_reference:None }
}
fn recipe() -> StringConcatPlan {
    StringConcatPlan { members: [
        member("java.lang.StringBuilder","<init>","()V",InvocationMode::Constructor),
        member("java.lang.StringBuilder","append","(Ljava/lang/String;)Ljava/lang/StringBuilder;",InvocationMode::Virtual),
        member("java.lang.StringBuilder","toString","()Ljava/lang/String;",InvocationMode::Virtual),
        member("java.lang.String","<init>","(Ljava/lang/String;)V",InvocationMode::Constructor),
    ] }
}
enum Operand {
    Constant(Vec<u16>),
    Dynamic,
}
// A positive dynamic witness avoids treating unknown constant variables as
// fresh dynamic strings. No descriptor or logical JavaType can mint this fact.
fn operand(input:&BodyInput<'_>, entries:&[ExpressionPlan<'_>], locals:&[(&Expr,&Stmt)], expr:&Expr)
    -> Result<Option<Operand>,Frontier> {
    let Some(entry)=entries.iter().find(|entry|std::ptr::eq(entry.expression,expr)) else {return Ok(None)};
    match &entry.route {
        Route::Planned(Operation::StringLiteral(units))=>return Ok(Some(Operand::Constant(units.clone()))),
        Route::Planned(Operation::StringConcat(_))=>return Ok(Some(Operand::Dynamic)),
        Route::Planned(Operation::Call(call)) if call.completed_string=>return Ok(Some(Operand::Dynamic)),
        _=>{}
    }
    let Expr::Var(name,origin)=expr else {return Ok(None)};
    let Some(site)=origin.original_site().filter(|site|site.executable_context()==input.context) else {return Ok(None)};
    let OriginalExecutableContext::NamedCallable(declaration)=input.context else {return Ok(None)};
    let Some(queries)=input.queries else {return Ok(None)};
    if let Some((_,local))=locals.iter().find(|(use_,_)|std::ptr::eq(*use_,expr)) {
        let Stmt::VarDecl {original_span,source_name,is_final,initializer,..}=local else {return Ok(None)};
        if source_name!=site.original_name() {return Ok(None);}
        let Some(graph)=queries.declared_callable_local_type(input.unit,declaration,*original_span,source_name)? else {return Ok(None)};
        if !graph.is_jdk_string() {return Ok(None);}
        if !*is_final {return Ok(Some(Operand::Dynamic));}
        // Final String constants retain their exact UTF16 units and interned
        // result. Only an already-proved constant initializer can donate them.
        if let Some(initializer)=initializer {
            if let Some(entry)=entries.iter().find(|entry|std::ptr::eq(entry.expression,initializer)) {
                match &entry.route {
                    Route::Planned(Operation::StringLiteral(units))=>return Ok(Some(Operand::Constant(units.clone()))),
                    Route::Planned(Operation::StringConcat(_))=>return Ok(Some(Operand::Dynamic)),
                    _=>{}
                }
            }
        }
        // Calls, construction and null cannot be Java constant expressions.
        // Other final initializers require their own constant/dynamic witness.
        return Ok(matches!(initializer,Some(Expr::Call {..}|Expr::New {..}|Expr::Literal(Literal::Null)))
            .then_some(Operand::Dynamic));

    }
    let parameters:&[Param]=match input.fragment {
        BodyFragment::Method(method)=>&method.params,
        BodyFragment::ConstructorArgument {constructor,..}
        |BodyFragment::ConstructorStatements {constructor,..}
        |BodyFragment::ConstructorFinalRhs {constructor,..}=>&constructor.params,
        _=>return Ok(None),
    };
    // Original javac forbids a local/catch/loop declaration from shadowing
    // its enclosing named callable parameter. Canonical exact-body membership
    // joins this use to that declaration's stable BindingId; nested callable
    // bodies are not visited by this expression inventory.
    let matches=parameters.iter().enumerate().filter(|(_,p)|p.binding.is_some() && p.name==*name).collect::<Vec<_>>();
    if matches.len()!=1 {return Ok(None)}
    let graph=queries.declared_callable_parameter(input.unit,declaration,matches[0].0)?;
    Ok(graph.filter(|selection|selection.selected().is_jdk_string() && selection.original().declaration().original_name()==site.original_name()).map(|_|Operand::Dynamic))
}
pub(super) fn classify(input:&BodyInput<'_>, entries:&mut [ExpressionPlan<'_>])->Result<(),Frontier> {
    // The caller has already validated whole canonical algorithm provenance.
    if input.provenance.is_none() {return Ok(())}
    let locals=crate::jvm_assignment_boundary::local_reads(input.fragment);
    for index in (0..entries.len()).rev() {
        let Expr::Binary {op:BinaryOp::Add,left,right}=entries[index].expression else {continue};
        if matches!(entries[index].route,Route::Planned(Operation::StringLiteral(_))) {continue}
        let (Some(left),Some(right))=(operand(input,entries,&locals,left)?,operand(input,entries,&locals,right)?) else {continue};
        entries[index].route=Route::Planned(match (left,right) {
            (Operand::Constant(mut left),Operand::Constant(right))=>{
                left.extend(right);Operation::StringLiteral(left)
            }
            _=>Operation::StringConcat(recipe()),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::jvm_component::{audit,JvmAuditRequest};
    use crate::source_input::{LoadedSourcePlan,SourceEncoding};
    use std::{path::PathBuf,sync::Arc};
    #[test]
    fn dynamic_string_concat_requires_real_parameter_or_completed_source_return_graph() {
        let work=std::env::temp_dir().join(format!("jvm-string-concat-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&work).unwrap();
        let source=work.join("ConcatProof.java");
        std::fs::write(&source,r#"public class ConcatProof {
            static class String {}
            public java.lang.String parameter(java.lang.String s) { return "p:" + s; }
            public java.lang.String nested(java.lang.String s) { return ("p:" + s) + ":z"; }
            public java.lang.String literal() { return "a" + "b"; }
            public java.lang.String get() { return "value"; }
            public java.lang.String call() { return "p:" + get(); }
            public java.lang.String jdk(java.lang.String s) { return "p:" + s.trim(); }
            public java.lang.String message() { return "p:" + new IllegalArgumentException("bad").getMessage(); }
            public java.lang.String dynamicLocal(java.lang.String s) { java.lang.String text=s; return "p:"+text; }
            public java.lang.String finalCall(java.lang.String s) { final java.lang.String text=s.trim(); return "p:"+text; }
            public java.lang.String nullLocal() { final java.lang.String text=null; return "p:"+text; }
            public java.lang.String fieldVsLocal() { { java.lang.String text="inside"; } return "p:"+text; }
            private Object text;
            public java.lang.String localObject() { Object s="text"; return "p:"+s; }
            public java.lang.String finalSourceString() { final String s=new String(); return "p:"+s; }
            public java.lang.String sameName(java.lang.String s) { { java.lang.String x=s; if(s==null) return "p:"+x; } Object x=new Object(); return "p:"+x; }
            public java.lang.String shadow(String s) { return "p:" + s; }
            public java.lang.String object(Object s) { return "p:" + s; }
            public java.lang.String collision(java.lang.String fooBar) { Object foo_bar = new Object(); return "p:" + foo_bar; }
            public java.lang.String local() { final java.lang.String s="a"; return "p:" + s; }
        }"#).unwrap();
        let paths=vec![source.canonicalize().unwrap()];
        let request=JvmAuditRequest {source_inputs:Arc::new(LoadedSourcePlan::load_uniform(&paths,SourceEncoding::Utf8).unwrap()),
            source_files:paths,jdk_home:std::env::var_os("JAVA2RUST_JVM_JDK").or_else(||std::env::var_os("JAVA_HOME"))
                .map(PathBuf::from).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into()),workspace:work.join("audit")};
        let report=audit(&request);
        assert!(report.global_diagnostics.is_empty(),"{report:#?}");
        assert!(report.final_inputs_unchanged);
        for name in ["parameter","nested","literal","get","call","jdk","message","dynamicLocal","finalCall","nullLocal","local"] {
            let needle=format!("raw_name: {name:?}");
            let rows=report.rows.iter().filter(|row|row.original_declaration_identity.as_ref().is_some_and(|id|
                id.contains("method_declaration")&&id.contains(&needle))).collect::<Vec<_>>();
            assert_eq!(rows.len(),1,"{name}: {report:#?}");
            assert!(rows[0].stages.values().all(|stage|stage.status=="ok"),"{name}: {report:#?}");
        }
        for name in ["shadow","object","collision","fieldVsLocal","localObject","finalSourceString","sameName"] {
            let needle=format!("raw_name: {name:?}");
            let rows=report.rows.iter().filter(|row|row.original_declaration_identity.as_ref().is_some_and(|id|
                id.contains("method_declaration")&&id.contains(&needle))).collect::<Vec<_>>();
            assert_eq!(rows.len(),1,"{name}: {report:#?}");
            assert!(rows[0].stages.values().any(|stage|stage.status=="frontier"),"{name}: {report:#?}");
        }
        assert!(!report.whole_cli_accepted);
        assert_eq!(report.rust_compilation,"not_attempted");
    }
}
