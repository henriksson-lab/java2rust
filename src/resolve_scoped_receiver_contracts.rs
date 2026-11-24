use super::*;

fn resolved(source:&str)->ResolvedProgram{
    let parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let resolved=resolve_program(&parsed.program,parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    resolved
}
fn visit_block<'a>(block:&'a Block,name:&str,out:&mut Vec<Option<&'a ResolvedCall>>){
    fn expr<'a>(e:&'a Expr,name:&str,out:&mut Vec<Option<&'a ResolvedCall>>){
        match e{Expr::Call{receiver,name:called,args,resolved,..}=>{if let Some(r)=receiver{expr(r,name,out)}for a in args{expr(a,name,out)}if called==name{out.push(resolved.as_ref())}},Expr::FieldAccess(r,_, _)=>expr(r,name,out),Expr::Binary{left,right,..}=>{expr(left,name,out);expr(right,name,out)},_=>{}}
    }
    for stmt in &block.statements{match stmt{
        Stmt::Expr(e)|Stmt::Return(Some(e))=>expr(e,name,out),
        Stmt::If{condition,then_block,else_block}=>{expr(condition,name,out);visit_block(then_block,name,out);if let Some(b)=else_block{visit_block(b,name,out)}},
        Stmt::Block(b)=>visit_block(b,name,out),
        // A declaration is not execution of its member bodies.
        Stmt::LocalType(_)=>{},_=>{}
    }}
}
fn run_body(program:&Program)->&Block{
    program.types[0].members.iter().find_map(|m|match m{Member::Method(m)if m.name=="run"=>m.body.as_ref(),_=>None}).unwrap()
}
fn source_run(rust:&str,owner:&str)->String{
    let owner_start=rust.find(&format!("impl {owner} {{")).expect("actual emitted SOURCE owner impl");
    let owner=&rust[owner_start..];let start=owner.find("pub fn run(").expect("actual SOURCE run ABI");
    let tail=&owner[start..];let end=tail.find("pub fn main(").expect("original main follows run");tail[..end].to_string()
}
#[test]
fn real_local_utility_receipts_select_source_only_between_declaration_and_block_end(){
    let source=include_str!("../tests/fixtures/qualified_system/LocalUtilityProbe.java");let result=resolved(source);
    let mut calls=Vec::new();visit_block(run_body(&result.program),"identityHashCode",&mut calls);assert_eq!(calls.len(),3);
    let proofs=calls.iter().map(|call|call.and_then(|call|call.invocation.as_ref()).is_some()).collect::<Vec<_>>();
    assert_eq!(proofs,[false,true,false],"a global local-type alias must not forge SOURCE invocation before/outside scope");
    let selected=calls[1].unwrap();assert_eq!(selected.kind,CallKind::Static);assert!(selected.invocation_is_consistent());
    let receipt=selected.invocation.as_ref().unwrap();assert_eq!(receipt.declaration.java_name,"identityHashCode");assert_eq!(receipt.declaration.declared_params.len(),1);
    let symbols=source_symbols_from_program(&result.program);assert!(symbols.symbols.current_original_type_owner(&selected.declaring_type).is_some());
    let bare=resolved("class Probe {static int run(){System.identityHashCode(null);{class System {static int identityHashCode(Object x){return 42;}} System.identityHashCode(null);}System.identityHashCode(null);return 0;}}");
    let mut calls=Vec::new();visit_block(run_body(&bare.program),"identityHashCode",&mut calls);
    assert_eq!(calls.iter().map(|call|call.and_then(|call|call.invocation.as_ref()).is_some()).collect::<Vec<_>>(),[false,true,false],"bare TYPE fallback must obey the same point scope");
}
#[test]
fn real_local_static_field_receiver_selects_source_method_and_preserves_type_pseudo_role(){
    let source=include_str!("../tests/fixtures/qualified_system/LocalPrefixSystemProbe.java");let result=resolved(source);
    let mut calls=Vec::new();visit_block(run_body(&result.program),"println",&mut calls);assert_eq!(calls.len(),1);
    let call=calls[0].expect("SOURCE Sink println must resolve through actual LOCAL topology");assert_eq!(call.kind,CallKind::Instance);assert!(call.invocation.is_some()&&call.invocation_is_consistent());
    assert!(call.declaring_type.ends_with("Sink"));assert_eq!(call.arg_target_types,[JavaType::Primitive(PrimitiveType::Int)]);
    let receipt=call.invocation.as_ref().unwrap();assert_eq!(receipt.declaration.java_name,"println");
}
#[test]
fn actual_value_field_wins_over_same_named_member_type_in_receiver_prefix(){
    let source="class Probe {static class Sink {int seen;void act(int value){seen=value;}} static class Holder {Sink System=new Sink();} static class java {static class lang {static class System {static void act(int value){}}} static Holder lang=new Holder();} static void run(){java.lang.System.act(7);}}";
    let result=resolved(source);let mut calls=Vec::new();visit_block(run_body(&result.program),"act",&mut calls);assert_eq!(calls.len(),1);
    let call=calls[0].expect("real VALUE chain must retain source receiver inference");assert_eq!(call.kind,CallKind::Instance);assert!(call.declaring_type.ends_with("Sink"));assert!(call.invocation.is_some()&&call.invocation_is_consistent());
}
#[test]
fn production_translation_keeps_actual_source_static_and_field_call_abis(){
    let utility=crate::translate_source(include_str!("../tests/fixtures/qualified_system/LocalUtilityProbe.java"));assert!(!utility.diagnostics.has_errors(),"{:?}",utility.diagnostics);
    let body=source_run(&utility.rust,"LocalUtilityProbe");assert!(body.contains("identity_hash_code("),"actual local SOURCE static call must survive canonical facade refinement: {body}");assert!(!body.contains("if 0 != 42"),"native shortcut must not replace local source call");
    assert_eq!(body.matches("identity_hash_code(").count(),1,"only the inner call is SOURCE");assert_eq!(body.matches("if 0 != 0").count(),2,"native null sites before/outside remain native");
    let call=body.find("::identity_hash_code(").unwrap();
    let owner=body[..call].rsplit(|c:char|!c.is_alphanumeric()&&c!='_').next().unwrap();
    let implementation=utility.rust.find(&format!("impl {owner} {{")).expect("selected SOURCE call owner must actually be emitted, not a synthesized facade spelling");
    let definition=&utility.rust[implementation..];let method=definition.find("pub fn identity_hash_code").unwrap();
    assert!(definition[method..].split("\n    }").next().unwrap().contains("return 42"),"actual selected SOURCE callee body must be published");
    let field=crate::translate_source(include_str!("../tests/fixtures/qualified_system/LocalPrefixSystemProbe.java"));assert!(!field.diagnostics.has_errors(),"{:?}",field.diagnostics);
    let body=source_run(&field.rust,"LocalPrefixSystemProbe");assert!(!body.contains("JavaLangSystemOut::println"),"SOURCE field value cannot become an external TYPE facade: {body}");assert!(body.contains("println_with_outer"),"actual emitted source Sink companion must own call ABI: {body}");
}
