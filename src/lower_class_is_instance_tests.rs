use crate::lower::*;
fn body<'a>(rust:&'a str,name:&str)->&'a str{
    rust.split_once("impl ClassInstanceCall {").expect("actual source owner").1
        .split_once(&format!("pub fn {name}")).expect("actual source method").1
        .split("\n    pub fn ").next().unwrap()
}
#[test]
fn class_instance_selected_object_formal_boxes_strings_primitives_and_typed_null(){
    let output=crate::translate_source(r#"class ClassInstanceCall {
 static boolean text(){return String.class.isInstance("x");}
 static boolean boxed(){return Object.class.isInstance(7);}
 static boolean absent(){return String.class.isInstance(null);}
}"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    for name in ["text","boxed","absent"]{
        let method=body(&output.rust,name);
        assert!(if name=="absent" { method.contains("Option<") } else { method.contains("Option<JavaErasedValue>") },"{name}: {method}");
        assert!(method.contains(".is_instance("),"{method}");
        assert!(!method.contains("compile_error!"),"{method}");
    }
    assert!(body(&output.rust,"text").contains("from_java_string_with_object_equals"),"{}",body(&output.rust,"text"));
    assert_eq!(body(&output.rust,"boxed").matches("JavaBoxedInteger::value_of").count(),1,"{}",body(&output.rust,"boxed"));
    assert!(body(&output.rust,"absent").contains("None"));
    assert!(!body(&output.rust,"absent").contains("java_clone_erased_object_ref")
        && !body(&output.rust,"absent").contains("= Some("),"null has no reference header to clone: {}",body(&output.rust,"absent"));
}
#[test]
fn class_instance_argument_completes_once_before_nullable_receiver_dereference(){
    let output=crate::translate_source(r#"class ClassInstanceCall {
 static Object next(boolean fail) throws Exception {if(fail)throw new Exception();return "x";}
 static boolean test(Class<?> receiver) throws Exception {return receiver.isInstance(next(false));}
 static boolean throwing(Class<?> receiver) throws Exception {return receiver.isInstance(next(true));}
 static boolean seed(boolean choose) throws Exception {return choose?test(null):throwing(null);}
}"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    for name in ["test","throwing"]{
        let method=body(&output.rust,name);
        assert_eq!(method.matches("ClassInstanceCall::next(").count(),1,"{method}");
        let receiver=method.find("let __java_class_instance_receiver").unwrap();
        let argument=method.find("ClassInstanceCall::next(").unwrap();
        let null=method.find("NullPointerException").expect("receiver stays nullable");
        assert!(receiver<argument && argument<null,"{method}");
        assert!(method[argument..null].contains('?'),"checked argument completes before receiver NPE: {method}");
        assert!(!method.contains("compile_error!"),"{method}");
    }
}
#[test]
fn replaced_class_instance_member_never_uses_builtin_object_formal_plan(){
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{
        receiver_type:Some("java.lang.Class".into()),method_name:"isInstance".into(),arg_count:Some(1),
        returns_result:true,provenance:crate::facts::FactProvenance::UserOverride,
    });
    let ctx=tests::lower_test_ctx_with_facts(facts);let mut env=ShapeEnv::new();
    env.insert_local_shape("token",RustSlotShape::for_storage(crate::parser::parse_type("Class<?>")));
    let expr=crate::parser::parse_expr("token.isInstance(null)");
    assert!(class_reference::is_instance_shape(&expr,&env,ctx).is_none());
    assert!(class_reference::lower_is_instance(&expr,&env,ctx,&ExprRefinements::default()).is_none());
}

#[test]
fn conditional_class_receiver_keeps_the_object_formal_argument_plan(){
    let output=crate::translate_source(r#"class ClassInstanceCall {
 static boolean test(boolean choose){return (choose ? String.class : Object.class).isInstance("x");}
}"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let method=body(&output.rust,"test");
    assert!(method.contains("Option<JavaErasedValue>") && method.contains("from_java_string_with_object_equals"),"{method}");
    assert_eq!(method.matches(".is_instance(").count(),1,"{method}");
    assert!(!method.contains("compile_error!"),"{method}");
}

#[test]
fn repeated_legacy_object_instance_arguments_copy_the_existing_header_without_moving_local(){
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let ctx=tests::lower_test_ctx_with_facts(facts);let mut env=ShapeEnv::new();
    env.insert_local_shape("token",RustSlotShape::for_storage(crate::parser::parse_type("Class<?>")));
    let mut object=RustSlotShape::for_storage(crate::types::nullable_java_type(crate::parser::parse_type("java.lang.Object")));
    object.dispatch=DispatchShape::ErasedObject;object.erased_reference_storage=Default::default();
    env.insert_local_shape("value",object);
    for _ in 0..2 {
        let expr=crate::parser::parse_expr("token.isInstance(value)");
        let (value,_)=class_reference::lower_is_instance(&expr,&env,ctx,&ExprRefinements::default()).unwrap();
        let text=emit::emit_expr(&value);
        assert!(text.contains("Option<Box<dyn std::any::Any>>"),"preserve actual legacy transport: {text}");
        assert!(text.contains("value.as_ref().map("),"borrow live nullable local before metadata query: {text}");
        assert_eq!(text.matches("java_clone_erased_object_ref(").count(),1,"copy existing original header once: {text}");
        assert!(!text.contains("= value;"),"the metadata argument must not consume the Java local: {text}");
        assert!(!text.contains("compile_error!"),"{text}");
    }
    let output=crate::translate_source(r#"class ClassInstanceCall {
 static Object next() throws Exception {return "x";}
 static boolean test(Class<?> token) throws Exception {return token.isInstance(next());}
 static boolean seed() throws Exception {return test(null);}
}"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let method=body(&output.rust,"test");
    assert_eq!(method.matches("ClassInstanceCall::next(").count(),1,"{method}");
    let receiver=method.find("let __java_class_instance_receiver").unwrap();
    let argument=method.find("ClassInstanceCall::next(").unwrap();
    let null=method.find("NullPointerException").unwrap();
    assert!(receiver<argument&&argument<null,"actual argument completes once before receiver NPE: {method}");
}

#[test]
fn repeated_canonical_object_instance_arguments_retain_actual_properties_local(){
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let output=crate::translate_source_with_facts(r#"import java.util.Properties;
class ClassInstanceCall {
 static boolean test(Properties values) {
  Object previous = "original";
  values.put("old", previous);
  Object prior = values.put("old", "replacement");
  boolean first = Object.class.isInstance(prior);
  boolean second = Object.class.isInstance(prior);
  return first && second && prior == previous;
 }
}"#,&facts);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let method=body(&output.rust,"test");
    let declaration=method.lines().find(|line|line.contains("let prior:")||line.contains("let mut prior:"))
        .expect("actual SOURCE canonical Object local");
    assert!(declaration.split_once('=').unwrap().0.contains("JavaErasedValue"),"{declaration}");
    assert_eq!(method.matches(".is_instance(").count(),2,"{method}");
    let arguments=method.lines().filter(|line|line.contains("let __java_class_instance_argument"))
        .collect::<Vec<_>>();
    assert_eq!(arguments.len(),2,"{method}");
    for argument in arguments {
        assert!(argument.contains("prior.clone()") || argument.contains("std::clone::Clone::clone(&prior)"),"copy the existing original header before later reads: {argument}");
        assert!(!argument.contains("= prior;"),"the metadata query must retain the live Java local: {argument}");
    }
    assert!(!method.contains("compile_error!"),"{method}");
}
