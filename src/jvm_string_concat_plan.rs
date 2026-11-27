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
// A positive dynamic witness avoids treating unknown constant variables as
// fresh dynamic strings. No descriptor or logical JavaType can mint this fact.
fn operand(input:&BodyInput<'_>, entries:&[ExpressionPlan<'_>], expr:&Expr)
    -> Result<Option<bool>,Frontier> {
    let Some(entry)=entries.iter().find(|entry|std::ptr::eq(entry.expression,expr)) else {return Ok(None)};
    match &entry.route {
        Route::Planned(Operation::StringLiteral(_))=>return Ok(Some(false)),
        Route::Planned(Operation::StringConcat(_))=>return Ok(Some(true)),
        Route::Planned(Operation::Call(call)) if call.completed_string=>return Ok(Some(true)),
        _=>{}
    }
    let Expr::Var(name,origin)=expr else {return Ok(None)};
    let Some(site)=origin.original_site().filter(|site|site.executable_context()==input.context) else {return Ok(None)};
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
    let OriginalExecutableContext::NamedCallable(declaration)=input.context else {return Ok(None)};
    let Some(queries)=input.queries else {return Ok(None)};
    let graph=queries.declared_callable_parameter(input.unit,declaration,matches[0].0)?;
    Ok(graph.filter(|selection|selection.selected().is_jdk_string() && selection.original().declaration().original_name()==site.original_name()).map(|_|true))
}
pub(super) fn classify(input:&BodyInput<'_>, entries:&mut [ExpressionPlan<'_>])->Result<(),Frontier> {
    // The caller has already validated whole canonical algorithm provenance.
    if input.provenance.is_none() {return Ok(())}
    for index in (0..entries.len()).rev() {
        let Expr::Binary {op:BinaryOp::Add,left,right}=entries[index].expression else {continue};
        if matches!(entries[index].route,Route::Planned(Operation::StringLiteral(_))) {continue}
        let (Some(left),Some(right))=(operand(input,entries,left)?,operand(input,entries,right)?) else {continue};
        if left||right {entries[index].route=Route::Planned(Operation::StringConcat(recipe()))}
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
        for name in ["parameter","nested","literal","get","call"] {
            let needle=format!("raw_name: {name:?}");
            let rows=report.rows.iter().filter(|row|row.original_declaration_identity.as_ref().is_some_and(|id|
                id.contains("method_declaration")&&id.contains(&needle))).collect::<Vec<_>>();
            assert_eq!(rows.len(),1,"{name}: {report:#?}");
            assert!(rows[0].stages.values().all(|stage|stage.status=="ok"),"{name}: {report:#?}");
        }
        for name in ["shadow","object","collision"] {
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
