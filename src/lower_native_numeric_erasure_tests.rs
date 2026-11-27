use super::*;
fn method<'a>(rust:&'a str,name:&str)->&'a str {
    let owner=rust.split("impl P {").nth(1).expect("actual source owner");
    let start=owner.find(&format!("pub fn {name}")).expect("source consumer");
    let tail=&owner[start..];
    let open=tail.find('{').unwrap();
    let(mut depth,mut quoted,mut escaped)=(0usize,false,false);
    for(i,ch)in tail[open..].char_indices(){
        if quoted {if escaped{escaped=false}else if ch=='\\'{escaped=true}else if ch=='"'{quoted=false}}
        else if ch=='"'{quoted=true}else if ch=='{'{depth+=1}else if ch=='}'{depth-=1;if depth==0{return &tail[..open+i+1]}}
    }
    panic!("balanced actual source method")
}
#[test]
fn source_primitive_parse_reference_completes_real_boxed_header_before_erasure() {
    let output=crate::translate_source(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P { static Producer<Integer,RuntimeException> parse() { return Integer::parseInt; } }
"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let body=method(&output.rust,"parse");
    assert!(!body.contains("compile_error!"),"{body}");
    assert_eq!(body.matches("JavaBoxedInteger::value_of").count(),1,"{body}");
    assert_eq!(body.matches("from_java_boxed_integer_with_object_equals").count(),1,"{body}");
    let callback = body.rsplit_once("__call: std::rc::Rc::new(").expect("actual callback literal").1;
    assert!(!callback.contains("try_downcast") && !callback.contains("Box<dyn std::any::Any>"),"{callback}");
}
#[test]
fn explicit_number_reference_branches_erase_original_wrapper_not_number_view() {
    let output=crate::translate_source(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
 static Producer<Number,RuntimeException> number(boolean floating) {
  return text -> floating ? (Number) Double.valueOf(text) : (Number) Long.valueOf(text);
 }
}
"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let body=method(&output.rust,"number");
    assert!(!body.contains("compile_error!"),"{body}");
    for wrapper in ["double","long"] {
        assert_eq!(body.matches(&format!("from_java_boxed_{wrapper}_with_object_equals")).count(),1,"{body}");
    }
    assert!(!body.contains("JavaLocalNumber::from") && !body.contains("JavaSyncNumber::from")
        && !body.contains("try_downcast"),"validated widening preserves the original wrapper: {body}");
}
#[test]
fn selected_source_numeric_names_and_provider_value_of_keep_their_own_calls() {
    let output=crate::translate_source(r#"
class Long { static Long valueOf(java.lang.String text) { return new Long(); } }
class P { static Long run() { return Long.valueOf("source"); } }
"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let body=method(&output.rust,"run");
    assert!(body.contains("Long::value_of"),"{body}");
    assert!(!body.contains("JavaBoxedLong") && !body.contains("parse_long"),"{body}");
}

#[test]
fn bare_number_foreign_type_alias_cannot_strip_its_cast_at_canonical_boundary() {
    let ctx=tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let mut env=ShapeEnv::new();
    env.insert_local("original",crate::parser::parse_type("java.lang.Long"));
    env.insert_static_type_alias("Number","foreign.Number");
    let expr=Expr::Cast{ origin: Default::default(),ty:crate::parser::parse_type("Number"),expr:Box::new(Expr::Var("original".into(), Default::default()))};
    let mut target=RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
    target.erased_reference_storage.require_canonical_at(&[]);
    assert!(lower_native_numeric_canonical_boundary(&expr,&env,&Slot::Return(target),ctx,&ExprRefinements::default()).is_none(),
        "a matching leaf/NumberView planner cannot authorize a foreign logical cast");
}

#[test]
fn qualified_number_cast_cannot_borrow_shadowed_type_parameter_prefix() {
    let ctx=tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let mut env=ShapeEnv::new();
    env.insert_local("original",crate::parser::parse_type("java.lang.Long"));
    env.insert_type_param_bound("java",crate::parser::parse_type("java.lang.Object"));
    let expr=Expr::Cast{ origin: Default::default(),ty:crate::parser::parse_type("java.lang.Number"),expr:Box::new(Expr::Var("original".into(), Default::default()))};
    let mut target=RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
    target.erased_reference_storage.require_canonical_at(&[]);
    assert!(lower_native_numeric_canonical_boundary(&expr,&env,&Slot::Return(target),ctx,&ExprRefinements::default()).is_none());
}

#[test]
fn block_lambda_native_text_returns_complete_headers_before_external_shortcut() {
    let output=crate::translate_source(r#"
interface Producer<T,E extends Throwable>{T apply(java.lang.String text)throws E;}
class P {
 static Producer<Number,RuntimeException> number(){
  return text -> {
   if(text.indexOf('.')<0)return java.lang.Long.valueOf(text);
   return java.lang.Double.valueOf(text);
  };
 }
}
"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let body=method(&output.rust,"number");
    assert!(!body.contains("compile_error!") && !body.contains("try_downcast"),"{body}");
    for wrapper in ["long","double"] {
        assert_eq!(body.matches(&format!("from_java_boxed_{wrapper}_with_object_equals")).count(),1,"{body}");
    }
    assert!(!body.contains("JavaLocalNumber::from") && !body.contains("JavaSyncNumber::from"),"return boundary must keep the selected original wrapper: {body}");
}
