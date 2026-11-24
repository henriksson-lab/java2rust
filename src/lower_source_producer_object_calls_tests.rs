use super::*;
fn selected_source(result:&str,call:&str)->LowerCtx<'static> {
    super::super::generic_return_carrier_contracts::prepared(&format!(
        "interface Producer<T,E extends Throwable>{{T apply(String text)throws E;}}class P{{static {result} run(Producer<?,?> value,Object other){{return {call};}}}}"))
}
fn expression(ctx:LowerCtx<'static>)->&'static Expr {
    let Stmt::Return(Some(expr))=&ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0]else{panic!("actual selected Java return")};expr
}
#[test]
fn implicit_source_interface_object_calls_require_actual_native_declaration_receipts() {
    // This exercises the common resolver's real implicit public Object lookup;
    // manually filled call names are not a positive native-operation witness.
    for (result,call,expected)in[
        ("boolean","value.equals(other)",Operation::Equals),
        ("int","value.hashCode()",Operation::Hash),
        ("String","value.toString()",Operation::Text),
        ("Class<?> ","value.getClass()",Operation::Class),
    ] {
        let ctx=selected_source(result,call);let expr=expression(ctx);
        assert_eq!(selected_operation(expr,ctx),Some(expected),"{call}: {expr:?}");
        let mut unresolved=expr.clone();let Expr::Call{resolved,..}=&mut unresolved else{unreachable!()};*resolved=None;
        assert!(selected_operation(&unresolved,ctx).is_none(),"leaf spelling is not native Object authority");
        let mut foreign=expr.clone();let Expr::Call{resolved:Some(call),..}=&mut foreign else{unreachable!()};
        call.declaring_type="foreign.Object".into();call.invocation.as_mut().unwrap().declaration.declaring_type="foreign.Object".into();
        assert!(selected_operation(&foreign,ctx).is_none(),"same leaf Object belongs to another owner");
    }
}
#[test]
fn same_rust_external_method_provider_does_not_grant_object_operation_authority() {
    let ctx=selected_source("int","value.hashCode()");
    assert!(native_provider("java.lang.Object","hashCode",&[],ctx));
    let mut facts=ctx.facts.clone();facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{
        receiver_type:Some("java.lang.Object".into()),method_name:"hashCode".into(),arg_count:Some(0),returns_result:true,
        provenance:crate::facts::FactProvenance::UserOverride,
    });
    let ctx=LowerCtx{facts:Box::leak(Box::new(facts)),..ctx};
    assert!(!native_provider("java.lang.Object","hashCode",&[],ctx));
}

#[test]
fn source_interface_get_class_retains_logical_bound_with_sized_shared_phantom() {
    let ctx=selected_source("Class<?> ","value.getClass()");
    let expr=expression(ctx);
    let Expr::Call{resolved:Some(call),..}=expr else{panic!("attributed getClass")};
    assert_eq!(selected_operation(expr,ctx),Some(Operation::Class));
    let logical=crate::types::without_nullable(&call.return_type).clone();
    let JavaType::Named{args,..}=&logical else{panic!("native Class result")};
    let [JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)))]=args.as_slice()
        else{panic!("getClass preserves its receiver erasure bound: {logical:?}")};
    assert!(matches!(bound.as_ref(),JavaType::Named{name,args} if name=="Producer" && args.is_empty()));
    let shape=projected_storage_shape_for_java_type(ctx.representations,logical.clone());
    assert_eq!(shape.java_ty,logical,"physical marker must not rewrite Java authority to Class<?>");
    assert_eq!(native_class_token_marker_type(&logical,ctx),Some(RustType::Unit));
    let reps=crate::slot_render::rust_type_for_slot_with_facts_and_representations(&shape,ctx.facts,ctx.representations);
    let facts=crate::slot_render::rust_type_for_slot_with_facts(&shape,ctx.facts);
    assert_eq!(crate::emit::emit_type(&reps),"JavaClass<()>");
    assert_eq!(crate::emit::emit_type(&facts),"JavaClass<()>");
    assert_eq!(crate::stdlib::class_literal_token_plan(bound,ctx.facts).rust_type(),&RustType::Unit);
    let retag=retag_native_class_token(RustExpr::Var("original_class".into()),false,RustType::Unit);
    assert!(ctx.render_runtime_expr(&retag).text().contains("JavaClass::<()>::from_token"));
}

#[test]
fn legacy_equals_argument_requires_fresh_emitted_owning_object_call() {
    for (body,nullable) in [(r#"return "arg";"#,false),(r#"return missing ? null : "arg";"#,true)] {
        let source=format!("interface Producer<T,E extends Throwable>{{T apply(String text)throws E;}}class P{{static Object argument(boolean missing){{{body}}}static boolean run(Producer<?,?> value){{return value.equals(argument(true));}}}}");
        let ctx=super::super::generic_return_carrier_contracts::prepared(&source);
        let owner=ctx.program.types.iter().find(|ty|ty.name=="P").unwrap();
        let method=ctx.current_method_decl.unwrap();
        let env=shape_env_for_method(owner,method,ctx.signatures.required_method_signature(owner,method),ctx.signatures);
        let Expr::Call{args,..}=expression(ctx)else{panic!("actual equals call")};
        let actual=legacy_owned_source_argument(&args[0],&env,ctx).expect("actual legacy owning SOURCE result transport");
        assert_eq!(actual.optional_element_type().is_some(),nullable);
        assert!(legacy_owned_source_argument(&Expr::Var("other".into(), Default::default()),&env,ctx).is_none(),"no move/clone or field-loan receipt for an old Any local");
        let mut unresolved=args[0].clone();let Expr::Call{resolved,..}=&mut unresolved else{unreachable!()};*resolved=None;
        assert!(legacy_owned_source_argument(&unresolved,&env,ctx).is_none());
        let mut provider=ctx.facts.clone();provider.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{
            receiver_type:Some("P".into()),method_name:"argument".into(),arg_count:Some(1),returns_result:true,provenance:crate::facts::FactProvenance::UserOverride,
        });
        assert!(legacy_owned_source_argument(&args[0],&env,LowerCtx{facts:Box::leak(Box::new(provider)),..ctx}).is_none());
        let mut facts=ctx.facts.clone();facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
            type_name:"java.lang.Object".into(),rust_type_name:"ForeignObject".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride,
        });
        assert!(legacy_owned_source_argument(&args[0],&env,LowerCtx{facts:Box::leak(Box::new(facts)),..ctx}).is_none());
    }
}
