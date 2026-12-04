use super::*;

#[test]
fn original_checked_array_cast_keeps_its_header_through_local_assignment() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "PrimitiveArrayCastAssignmentProbe.java",
        include_str!("../tests/fixtures/PrimitiveArrayCastAssignmentProbe.java"),
    )]);
    for method_name in ["recover", "recover_call"] {
        let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(
            batch,
            "PrimitiveArrayCastAssignmentProbe",
            method_name,
        );
        // This helper supplies an expression context. Whole-body lowering
        // must install the same solved return ABI as production methods.
        let owner = find_context_type_by_key(ctx.program, ctx.current_type.unwrap()).unwrap();
        let signature = ctx.signatures.required_method_signature(owner, method);
        let return_shape = signature.return_shape().map(|shape|
            representation_aware_return_shape_for_body_lowering(&shape, ctx));
        assert!(return_shape.is_some(), "actual Object return ABI");
        let ctx = LowerCtx { current_return_shape: return_shape.as_ref(), ..ctx };
        let body = method.body.as_ref().unwrap();
        let Stmt::Try {
            body: try_block, ..
        } = &body.statements[1]
        else {
            panic!("original checked assignment try block");
        };
        let Stmt::Assign { value: cast, .. } = &try_block.statements[0] else {
            panic!("original local reassignment");
        };
        let produced = native_primitive_array_cast::produced_shape(cast, &env, ctx)
            .expect("actual original Object cast has a canonical primitive-header producer");
        assert!(produced.optional_element_type().is_some());
        assert_eq!(
            produced.native_allocation,
            crate::storage_strategy::StoragePlacement::new(true, true, true)
        );
        let statements =
            lower_block_with_refinements(body, &mut env, true, ctx, &ExprRefinements::default());
        let text = emit::emit_expr(&RustExpr::Block {
            stmts: statements,
            tail: None,
        });
        assert_eq!(
            text.matches("java_erased_array_cast_clone_result::<")
                .count(),
            1,
            "{text}"
        );
        assert!(
            text.contains("\"[B\"") && text.contains("ClassCastException"),
            "{text}"
        );
        assert!(
            !text.contains("compile_error!")
                && !text.contains("Arc::new(")
                && !text.contains("Mutex::new(")
                && !text.contains("to_vec"),
            "{text}"
        );
        if method_name == "recover_call" {
            assert_eq!(text.matches("::source_once(").count(), 1, "{text}");
        }
    }
}

#[test]
fn clearing_optional_result_projection_retains_the_completed_physical_slot() {
    let mut produced = RustSlotShape::for_storage(crate::types::optional_java_type(
        JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte))),
    ));
    produced.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
    for value in [
        RustExpr::Var("completed_checked_cast".into()),
        option_some_projection(RustExpr::Var("original_header".into())),
    ] {
        let value = RustExpr::shaped_as(
            RustExprShape::ResultPropagated,
            Some(produced.clone()),
            value,
        );
        let cleared = clear_result_projection_from_constructed_optional(value);
        assert_eq!(cleared.recorded_slot_shape(), Some(&produced));
    }
}
