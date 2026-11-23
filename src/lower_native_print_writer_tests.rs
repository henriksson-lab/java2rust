//! Focused frontend assertions; no standalone generated crate is required.
use super::*;
fn context()->LowerCtx<'static>{
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation=true;
    LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..tests::lower_test_ctx_with_facts(facts)}
}
fn local(env:&mut ShapeEnv,name:&str,ty:&str){
    env.insert_local_shape(name,RustSlotShape::for_storage(crate::parser::parse_type(ty)));
}
#[test]
fn selected_writer_constructor_retains_input_before_conversion_and_auto_flush(){
    let ctx=context();let mut env=ShapeEnv::new();local(&mut env,"sink","StringWriter");local(&mut env,"auto","boolean");
    let expr=crate::parser::parse_expr("new java.io.PrintWriter(sink, auto)");
    let text=emit::emit_expr(&native_print_writer::lower_constructor(&expr,&env,ctx).expect("selected finite constructor"));
    assert!(text.contains("<StringWriter as std::clone::Clone>::clone")&&text.contains("Writer::from(__java_pw_constructor_input)"),"{text}");
    assert!(text.find("let __java_pw_constructor_input").unwrap()<text.find("let __java_pw_auto_flush").unwrap(),"{text}");
    assert!(text.find("let __java_pw_auto_flush").unwrap()<text.find("JavaIoPrintWriter::from_writer_result").unwrap(),"{text}");
    assert!(!text.contains("unwrap")&&!text.contains("Box::new"),"constructor owns null validation: {text}");
}
#[test]
fn nullable_native_transport_is_mapped_without_dereferencing_before_invocation(){
    let ctx=context();let mut env=ShapeEnv::new();
    env.insert_local_shape("sink",RustSlotShape::for_storage(crate::types::optional_java_type(crate::parser::parse_type("PrintStream"))));
    let text=emit::emit_expr(&native_print_writer::lower_constructor(&crate::parser::parse_expr("new PrintWriter(sink)"),&env,ctx).unwrap());
    assert!(text.contains(".map(OutputStream::from)")&&text.contains("from_output_stream_result"),"{text}");
    assert!(!text.contains("NullPointerException")&&!text.contains(".expect("),"{text}");
}
#[test]
fn nullable_receiver_and_builder_argument_are_retained_before_receiver_check_and_conversion(){
    let ctx=context();let mut env=ShapeEnv::new();
    env.insert_local_shape("writer",RustSlotShape::for_storage(crate::types::optional_java_type(crate::parser::parse_type("PrintWriter"))));
    local(&mut env,"builder","StringBuilder");
    let (value,_)=native_print_writer::lower_call(&crate::parser::parse_expr("writer.println(builder)"),&env,ctx).expect("native builder Object overload");
    let text=emit::emit_expr(&value);
    assert!(text.find("let __java_pw_receiver").unwrap()<text.find("let __java_pw_argument").unwrap(),"{text}");
    assert!(text.find("let __java_pw_argument").unwrap()<text.find("let __java_pw_checked_receiver").unwrap(),"{text}");
    assert!(text.find("let __java_pw_checked_receiver").unwrap()<text.find("StringBuilder::to_string").unwrap(),"{text}");
    assert!(text.contains("println_object_with_result")&&!text.contains("java_erased_object_to_string")&&!text.contains("format!"),"{text}");
}
#[test]
fn selected_noarg_calls_use_checked_runtime_and_source_names_do_not_gain_entry(){
    let ctx=context();let mut env=ShapeEnv::new();local(&mut env,"writer","PrintWriter");
    for (call,method) in [("writer.flush()","flush_result"),("writer.close()","close_result"),("writer.checkError()","check_error_result"),("writer.println()","new_line_result")]{
        let (value,_)=native_print_writer::lower_call(&crate::parser::parse_expr(call),&env,ctx).unwrap();
        assert!(emit::emit_expr(&value).contains(method));
    }
    local(&mut env,"foreign","q.PrintWriter");
    assert!(native_print_writer::lower_call(&crate::parser::parse_expr("foreign.flush()"),&env,ctx).is_none());
}
#[test]
fn nominal_native_argument_does_not_certify_erased_physical_storage(){
    let ctx=context();let mut env=ShapeEnv::new();
    let mut actual=RustSlotShape::for_storage(crate::parser::parse_type("StringWriter"));
    actual.dispatch=DispatchShape::ErasedObject;
    env.insert_local_shape("sink",actual);
    let value=native_print_writer::lower_constructor(&crate::parser::parse_expr("new PrintWriter(sink)"),&env,ctx).expect("selected descriptor remains explicit unsupported");
    let text=emit::emit_expr(&value);
    assert!(text.contains("argument lacks physical native operation owner"),"{text}");
    assert!(!text.contains("Writer::from")&&!text.contains("Box::new"),"{text}");
}
#[test]
fn staged_private_names_do_not_shadow_later_java_argument_expressions(){
    let ctx=context();let mut env=ShapeEnv::new();
    local(&mut env,"sink","StringWriter");local(&mut env,"__java_pw_constructor_input","boolean");
    let text=emit::emit_expr(&native_print_writer::lower_constructor(&crate::parser::parse_expr("new PrintWriter(sink, __java_pw_constructor_input)"),&env,ctx).unwrap());
    assert!(!text.contains("let __java_pw_constructor_input ="),"{text}");
    assert!(text.contains("= __java_pw_constructor_input;"),"autoflush still reads the Java local: {text}");
    local(&mut env,"writer","PrintWriter");local(&mut env,"__java_pw_receiver","StringBuilder");
    local(&mut env,"__java_pw_argument","int");local(&mut env,"__java_pw_checked_receiver","int");
    let (value,_)=native_print_writer::lower_call(&crate::parser::parse_expr("writer.println(__java_pw_receiver)"),&env,ctx).unwrap();
    let text=emit::emit_expr(&value);
    for occupied in ["__java_pw_receiver","__java_pw_argument","__java_pw_checked_receiver"] {
        assert!(!text.contains(&format!("let {occupied} =")),"{text}");
    }
    assert!(text.contains("StringBuilder::to_string")&&text.contains("&__java_pw_receiver"),"{text}");
}
#[test]
fn qualified_native_print_stream_constructor_copies_the_actual_current_carrier(){
    let ctx=context();let mut env=ShapeEnv::new();local(&mut env,"out","java.io.PrintStream");
    let text=emit::emit_expr(&native_print_writer::lower_constructor(&crate::parser::parse_expr("new PrintWriter(out)"),&env,ctx).unwrap());
    assert!(text.contains("crate::PrintStream as std::clone::Clone")&&text.contains("from_output_stream_result"),"{text}");
    assert!(!text.contains("compile_error!"),"{text}");
}
#[test]
fn unsupported_selected_print_writer_constructor_never_falls_back_to_facade(){
    let ctx=context();let env=ShapeEnv::new();
    let text=emit::emit_expr(&native_print_writer::lower_constructor(&crate::parser::parse_expr("new PrintWriter(\"filename\")"),&env,ctx).unwrap());
    assert!(text.contains("unsupported native PrintWriter constructor descriptor"),"{text}");
}
#[test]
fn builder_to_string_api_replacement_never_uses_inherent_native_text(){
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    facts.external_crate_api_mapping_facts.push(crate::facts::ExternalCrateApiMappingFact {
        receiver_type:"java.lang.StringBuilder".into(),method_name:"toString".into(),arg_count:Some(0),
        rust_name:"replacement_text".into(),provenance:crate::facts::FactProvenance::UserOverride,
    });
    let ctx=LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..tests::lower_test_ctx_with_facts(facts)};
    let mut env=ShapeEnv::new();local(&mut env,"writer","PrintWriter");local(&mut env,"builder","StringBuilder");
    let (value,_)=native_print_writer::lower_call(&crate::parser::parse_expr("writer.println(builder)"),&env,ctx).unwrap();
    let text=emit::emit_expr(&value);
    assert!(text.contains("no checked native text owner")&&!text.contains("StringBuilder::to_string"),"{text}");
}

#[test]
fn qualified_output_stream_keeps_its_real_wrapper_until_constructor_mapping(){
    let ctx=context();let mut env=ShapeEnv::new();
    env.insert_local_shape("sink",RustSlotShape::for_storage(crate::types::optional_java_type(crate::parser::parse_type("java.io.OutputStream"))));
    let value=native_print_writer::lower_constructor(&crate::parser::parse_expr("new PrintWriter(sink)"),&env,ctx).expect("selected qualified stream");
    let text=emit::emit_expr(&value);
    assert!(text.contains("Option<JavaIoOutputStream> as std::clone::Clone")&&text.contains(".map(OutputStream::from)"),"{text}");
    assert!(!text.contains("compile_error")&&!text.contains("NullPointerException"),"{text}");
}
