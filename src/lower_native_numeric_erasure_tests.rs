use super::*;

#[test]
fn original_generic_producer_parent_retains_the_forwarded_result_binder() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![
        ("p/Parent.java", "package p; public interface Parent<T> { T apply(CharSequence text); }"),
        ("q/Child.java", "package q; import p.Parent; public interface Child<R> extends Parent<R> { R apply(CharSequence text); }"),
        ("q/Other.java", "package q; import p.Parent; public interface Other<R> extends Parent<String> { String apply(CharSequence text); }"),
        ("q/Caller.java", "package q; class Caller { static Integer run(Child<Integer> child) { return child.apply(\"x\"); } }"),
    ]);
    let (ctx, _, _) = native_path_original_contracts::prepared_batch_method(batch, "q.Caller", "run");
    let program = ctx.support_local_type_program;
    let find = |name| program.types.iter().find(|ty| {
        ty.source_names.as_ref().is_some_and(|names| names.canonical == name)
    }).unwrap();
    let child = find("q.Child");
    let parent = find("p.Parent");
    let proof = ctx.representations.source_producer_declaration(child, program, ctx.facts)
        .expect("exact original parent and forwarded result binder");
    assert_eq!(proof.parent(), Some(parent));
    assert!(ctx.representations.source_producer_declaration(find("q.Other"), program, ctx.facts).is_none());
    let mut stale = program.clone();
    let parent = stale.types.iter_mut().find(|ty| ty.name == parent.name).unwrap();
    let Member::Method(method) = &mut parent.members[0] else { panic!("original SAM"); };
    method.return_type = JavaType::String;
    assert!(ctx.representations.source_producer_declaration(child, &stale, ctx.facts).is_none());
}

#[test]
fn source_producer_result_reuses_the_boxed_integer_header_factory() {
    let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let mut target = RustSlotShape::for_storage(crate::types::nullable_java_type(
        crate::parser::parse_type("java.lang.Object"),
    ));
    target.erased_reference_storage.require_canonical_at(&[]);
    target.nominal_java_ty = Some(crate::parser::parse_type("R"));
    let boxed = crate::parser::parse_type("java.lang.Integer");
    for payload in [boxed.clone(), crate::types::nullable_java_type(boxed)] {
        let actual = RustSlotShape::for_storage(payload);
        assert_eq!(
            source_producer_bridge_canonical_factory(&actual, &target, None, ctx).as_deref(),
            Some("JavaErasedValue::from_java_boxed_integer_with_object_equals"),
        );
    }
}

#[test]
fn source_producer_uses_its_original_boxed_return_without_a_direct_caller() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "BoxedProducer.java",
        r#"
interface Producer<R> { R apply(CharSequence input); }
class BoxedProducer implements Producer<Integer> {
    public Integer apply(CharSequence input) { return input.length(); }
}
"#,
    )]);
    let (ctx, _, method) =
        native_path_original_contracts::prepared_batch_method(batch, "BoxedProducer", "apply");
    let owner = ctx.program.types.iter().find(|ty| ty.name == "BoxedProducer").unwrap();
    let actual = ctx.signatures.required_method_signature(owner, method).return_shape().unwrap();
    assert_eq!(
        emit::emit_type(&rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations)),
        "JavaBoxedInteger",
    );
    let mut target = RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
    target.erased_reference_storage.require_canonical_at(&[]);
    assert_eq!(
        source_producer_bridge_canonical_factory(actual, &target, Some((owner, method)), ctx).as_deref(),
        Some("JavaErasedValue::from_java_boxed_integer_with_object_equals"),
    );
    let mut detached = method.clone();
    detached.return_type = JavaType::String;
    assert!(
        original_source_producer_bootstrap_return(owner, &detached, ctx).is_none(),
        "a changed method must not reuse original result type authority",
    );
}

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
