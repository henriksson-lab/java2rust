use super::*;
use super::native_path_original_contracts::{prepared_original_batch, prepared_batch_method};

#[test]
fn plain_facade_receiver_check_has_exact_field_origin_and_callback_permission() {
    let source = r#"import java.nio.charset.Charset;
class Holder {
    Charset charset;
    Holder(Charset value) { this.charset = value; }
    String name() throws Exception { return this.charset.name(); }
    String shadow(Charset charset) { return charset.name(); }
    static String run() throws Exception { return new Holder(null).name(); }
}"#;
    let batch = prepared_original_batch(vec![("Holder.java", source)]);
    let (ctx, env, method) = prepared_batch_method(batch, "Holder", "name");
    let ctx = LowerCtx { parameter_null_diagnostics_enabled: true, ..ctx };
    let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else { panic!("source return"); };
    let failure = source_invocation_null_failure(call, &env, ctx, None).expect("exact this.field origin");
    let rendered = crate::emit::emit_expr(&failure);
    assert!(rendered.contains(r#"this.charset\" is null"#), "{rendered}");
    assert!(rendered.contains("java.nio.charset.Charset.name()"), "{rendered}");
    let lowered = crate::emit::emit_expr(&lower_expr(call, &env, ctx));
    assert!(lowered.contains("ok_or_else"), "{lowered}");
    assert!(!lowered.contains(".expect("), "{lowered}");
    assert!(!lowered.contains(".name()?"), "plain kernel ABI: {lowered}");
    assert!(current_method_exception_plan(ctx).unwrap().wrap_returns_in_result(), "creator has checked completion");
    assert!(context_allows_fallible_receiver_projection(LowerCtx { result_propagation_mode: ResultPropagationMode::UncaughtPanic, ..ctx }));
    let callback = LowerCtx { callback_return_boundary: true, result_propagation_mode: ResultPropagationMode::UncaughtPanic, ..ctx };
    assert!(!context_allows_fallible_receiver_projection(callback));
    assert!(context_allows_fallible_receiver_projection(LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate, ..callback }));
    let (ctx, env, method) = prepared_batch_method(batch, "Holder", "shadow");
    let ctx = LowerCtx { parameter_null_diagnostics_enabled: true, ..ctx };
    let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else { panic!("source return"); };
    assert!(source_invocation_null_failure(call, &env, ctx, None).is_none(), "parameter must not borrow this.field provenance");
}

#[test]
fn retained_plain_receiver_is_captured_before_rebinding_arguments() {
    let source = include_str!("../tests/fixtures/NativePlainFacadeReceiverProbe.java");
    let batch = prepared_original_batch(vec![("NativePlainFacadeReceiverProbe.java", source)]);
    for method_name in ["run", "static_date_rebinding", "cast_receiver_rebinding"] {
    let (ctx, env, method) = prepared_batch_method(batch, "NativePlainFacadeReceiverProbe", method_name);
    let (stmt, call) = method.body.as_ref().unwrap().statements.iter().find_map(|stmt| match stmt {
        Stmt::Expr(call @ Expr::Call { name, .. }) if name == "setTime" => Some((stmt, call)),
        _ => None,
    }).expect("original first Date mutation");
    let ctx = LowerCtx { current_stmt: Some(stmt), ..ctx };
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = call else { unreachable!() };
    let target = plan_call_expr_with_lower_context(Some(receiver), name, args, resolved.as_ref(), ctx, &env);
    let shape = infer_expr_shape_with_context(receiver, &env, ctx.expr_shape_context());
    let payload = shape.optional_element_type().unwrap_or_else(|| shape.java_ty.clone());
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    let native = effective.native_shared_reference_carrier(&payload);
    let scoped_header = external_original_reference::native_builtin_header(&shape, env.type_env(), ctx);
    let typed = crate::call_plan::facade_target_for_typed_instance_receiver(receiver, &payload, name, args, ctx.facts, env.type_env());
    let owner = crate::stdlib::external_api_method_receiver_owner_key(&payload, env.type_env(), name);
    let argument_types = args.iter().map(|arg| crate::types::infer_expr_type(arg, env.type_env())).collect::<Vec<_>>();
    let date_rows = ctx.facts.facade_abi_facts.iter().filter(|row| matches!(row.key.owner_type(), "Date" | "java.util.Date")).collect::<Vec<_>>();
    let physical = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations));
    let value = crate::emit::emit_expr(&lower_expr(call, &env, ctx));
    assert!((native || scoped_header) && typed.is_some(), "native={native} scoped_header={scoped_header} physical={physical} typed={typed:?} owner={owner:?} args={argument_types:?} string_identity={} string_owner={:?} provider={:?} rows={date_rows:?}", ctx.facts.java_string_identity_representation, effective.native_jdk_string_owner(&JavaType::String), crate::external_original_reference_provider::selected(&payload, env.type_env(), ctx.facts));
    assert!(value.contains("let (") && value.contains("__java_call_receiver,"), "receiver must be staged: {value}\ntarget={target:?}\nshape={shape:?}");
    assert!(value.contains("let __java_retained_receiver"), "owner guards must drop before arguments: {value}");
    assert!(value.contains(".set_time("), "{value}");
    assert!(!value.contains(".set_time(__java_call_argument_0)?"), "plain setter: {value}");
    if method_name == "cast_receiver_rebinding" {
        assert_eq!(value.matches("::cast_receiver()").count(), 1, "captured cast must not evaluate its producer twice: {value}");
    }
    if method_name == "static_date_rebinding" {
        assert_eq!(value.matches("__static_").count(), 1, "captured static field must not be re-read: {value}");
    }
    }
}

#[test]
fn full_native_receiver_owner_keeps_its_static_initialization_plan() {
    let emitted = publication_test_lower_owner(
        vec![("NativePlainFacadeReceiverProbe.java", include_str!("../tests/fixtures/NativePlainFacadeReceiverProbe.java"))],
        "NativePlainFacadeReceiverProbe", "run", "NativePlainFacadeReceiverProbe",
    );
    assert!(!emitted.contains("unproved SOURCE initialization plan"), "{emitted}");
    assert!(!emitted.contains("compile_error!"), "{emitted}");
}

#[test]
fn native_sam_converted_slot_survives_initialization_and_repeated_assignment() {
    let source = r#"import java.util.function.IntSupplier;
class Step implements IntSupplier { static int marker=1; public int getAsInt(){return marker;} }
class Use { IntSupplier field;
  void store(){field=new Step();}
  IntSupplier returned(){return new Step();}
  IntSupplier nullable(Step value){return value;}
  static boolean run(){Use u=new Use();u.store();return u.returned()!=null && u.nullable(null)==null;}
}"#;
    let batch = prepared_original_batch(vec![("Use.java", source)]);
    for method_name in ["store", "returned", "nullable"] {
        let (ctx, env, method) = prepared_batch_method(batch, "Use", method_name);
        let stmt = &method.body.as_ref().unwrap().statements[0];
        let value = match stmt {
            Stmt::Assign { value, .. } => value,
            Stmt::Return(Some(value)) => value,
            _ => panic!("actual source storage/return: {stmt:?}"),
        };
        let ctx = LowerCtx { current_stmt: Some(stmt), ..ctx };
        let mut target = ctx.signatures.field_shape("Use", "field").unwrap().clone();
        target.ownership = OwnershipShape::Owned;
        assert!(target.optional_element_type().is_some());
        let slot = Slot::Assignment(target.clone());
        let lowered = lower_expr_for_slot(value, &env, slot.clone(), ctx);
        assert_eq!(lowered.recorded_slot_shape(), Some(&target), "{method_name}: {}", emit::emit_expr(&lowered));
        let repeated = wrap_optional_assignment_value_if_needed(value, &env, slot, lowered, ctx);
        let rendered = emit::emit_expr(&repeated);
        assert_eq!(rendered.matches("Some(").count(), if method_name == "nullable" { 0 } else { 1 }, "{method_name}: {rendered}");
        if method_name != "nullable" {
            assert!(rendered.contains("__java_class_init()?"), "creation must retain active-use failure: {rendered}");
            target.java_ty = target.optional_element_type().unwrap();
            let required = lower_expr_for_slot(value, &env, Slot::Assignment(target.clone()), ctx);
            assert_eq!(required.recorded_slot_shape(), Some(&target));
            assert!(!emit::emit_expr(&required).contains("Some("), "required target must remain required: {}", emit::emit_expr(&required));
        } else {
            assert!(rendered.contains(".map("), "nullable source must map its existing header: {rendered}");
        }
    }
}

#[test]
fn actual_escaping_charset_lambdas_capture_owned_parameter_slots() {
    let source = include_str!("../tests/corpus/commons-sweep/NativeNullableSamProbe.java");
    let batch = prepared_original_batch(vec![("NativeNullableSamProbe.java", source)]);
    for name in ["nullable_charset_name", "caught_charset_name"] {
        let (ctx, mut env, method) = prepared_batch_method(batch, "NativeNullableSamProbe", name);
        let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap()).unwrap();
        let signature = ctx.signatures.required_method_signature(owner, method);
        assert_eq!(signature.params()[0].shape().ownership, OwnershipShape::Owned, "escaping {name}: {:?}", signature.params()[0].shape());
        let Stmt::Return(Some(Expr::Lambda { params, body, .. })) = method.body.as_ref().unwrap().statements.last().unwrap() else { panic!("actual returned callback"); };
        let parameter = &method.params[0];
        let binding = parameter.binding.clone().unwrap();
        let captures = crate::resolve::captures_for_lambda(params, body,
            std::iter::once((parameter.name.as_str(), &parameter.ty, binding.clone())));
        assert!(captures.iter().any(|capture| capture.binding.as_ref() == Some(&binding)), "actual capture binding missing in {name}: {captures:?}");
        let ctx = LowerCtx { current_return_shape: signature.return_shape(), ..ctx };
        let statements = lower_block(method.body.as_ref().unwrap(), &mut env, true, ctx);
        let rendered = emit::emit_expr(&RustExpr::Block { stmts: statements, tail: None });
        assert!(rendered.contains("from_shared_fallible_fn"), "callback owns its checked ABI: {rendered}");
        assert!(rendered.contains("ok_or_else"), "nullable plain kernel receiver is checked: {rendered}");
        assert!(!rendered.contains(".name()?"), "Charset.name body ABI stays plain: {rendered}");
        assert!(!rendered.contains(".expect(\"Java null receiver\")"), "{rendered}");
    }
}

#[test]
fn actual_sam_factory_return_keeps_plain_completion_after_constructor_check() {
    let source = include_str!("../tests/fixtures/NativeSamCompletionProbe.java");
    let batch = prepared_original_batch(vec![("NativeSamCompletionProbe.java", source)]);
    let (ctx, env, method) = prepared_batch_method(batch, "NativeSamCompletionProbe", "make");
    let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap()).unwrap();
    assert!(!ctx.call_graph.class_initialization_required("NativeSamCompletionProbe.Source"), "constructor failure must be independent of class initialization");
    let signature = ctx.signatures.required_method_signature(owner, method);
    let target = signature.return_shape().unwrap().clone();
    assert!(target.optional_element_type().is_none(), "factory always produces a reference or throws");
    let stmt = method.body.as_ref().unwrap().statements.first().unwrap();
    let Stmt::Return(Some(value)) = stmt else { panic!("actual factory return"); };
    let ctx = LowerCtx { current_stmt: Some(stmt), current_return_shape: signature.return_shape(), ..ctx };
    let lowered = lower_expr_for_slot(value, &env, Slot::Return(target.clone()), ctx);
    assert_eq!(lowered.recorded_slot_shape(), Some(&target));
    assert!(lowered.is_plain_value(), "completed facade must stay plain: {}", emit::emit_expr(&lowered));
    let rendered = emit::emit_expr(&lowered);
    let propagated = apply_result_propagation_policy_from_ctx(lowered, value, &env, ctx);
    assert_eq!(emit::emit_expr(&propagated), rendered, "caller must not append ? to the facade");
    assert!(rendered.contains("?"), "the constructor still propagates its own failure: {rendered}");
    assert!(!rendered.contains("compile_error!"), "{rendered}");
}
