use super::*;

#[test]
fn dimensioned_primitive_array_erasure_binds_all_eight_exact_payloads_once() {
    // One original-attributed packet: every creation escapes directly to
    // Object, so there is no typed receiving array slot to constrain its Vec.
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "P.java",
        r#"class P {
            static int events;
            static int sizeOnce(int size) { events++; return size; }
            static Object zeroBoolean() { return new boolean[sizeOnce(0)]; }
            static Object zeroByte() { return new byte[sizeOnce(0)]; }
            static Object zeroShort() { return new short[sizeOnce(0)]; }
            static Object zeroChar() { return new char[sizeOnce(0)]; }
            static Object zeroInt() { return new int[sizeOnce(0)]; }
            static Object zeroLong() { return new long[sizeOnce(0)]; }
            static Object zeroFloat() { return new float[sizeOnce(0)]; }
            static Object zeroDouble() { return new double[sizeOnce(0)]; }
            static Object negativeByte() { return new byte[sizeOnce(-1)]; }
        }"#,
    )]);
    for (method_name, payload, descriptor) in [
        ("zero_boolean", "bool", "[Z"),
        ("zero_byte", "i8", "[B"),
        ("zero_short", "i16", "[S"),
        ("zero_char", "JavaCodeUnit", "[C"),
        ("zero_int", "i32", "[I"),
        ("zero_long", "i64", "[J"),
        ("zero_float", "f32", "[F"),
        ("zero_double", "f64", "[D"),
        ("negative_byte", "i8", "[B"),
    ] {
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", method_name);
        let statement = &method.body.as_ref().unwrap().statements[0];
        let Stmt::Return(Some(creation)) = statement else {
            panic!("actual original dimensioned-array return");
        };
        for mode in [
            ResultPropagationMode::Propagate,
            ResultPropagationMode::UncaughtPanic,
        ] {
            let ctx = LowerCtx {
                current_stmt: Some(statement),
                result_propagation_mode: mode,
                ..ctx
            };
            let (value, shape) = lower_creation(creation, &env, ctx, &ExprRefinements::default())
                .expect("current original erasure selects a canonical primitive header");
            assert_eq!(
                shape.native_allocation,
                crate::storage_strategy::StoragePlacement::new(true, true, true)
            );
            let text = emit::emit_expr(&value);
            assert!(
                text.contains(&format!(": Vec<{payload}> =")),
                "{method_name}: {text}"
            );
            assert_eq!(text.matches("::size_once(").count(), 1, "{text}");
            assert_eq!(text.matches("Arc::new(").count(), 1, "{text}");
            assert_eq!(text.matches("Mutex::new(").count(), 1, "{text}");
            assert_eq!(
                text.matches("java_register_sync_array_class(").count(),
                1,
                "{text}"
            );
            assert!(text.contains(&format!("\"{descriptor}\"")), "{text}");
            assert!(text.contains("NegativeArraySizeException"), "{text}");
            assert!(
                !text.contains(".clone()") && !text.contains("to_vec"),
                "{text}"
            );
            assert_eq!(
                crate::coercion::expr_is_result_propagated(&value),
                mode == ResultPropagationMode::Propagate,
                "the typed payload block must preserve checked completion: {text}"
            );
            assert_eq!(
                crate::coercion::rust_expr_is_result_panic_recovered(&value),
                mode == ResultPropagationMode::UncaughtPanic,
                "the typed payload block must preserve checked completion: {text}"
            );
        }
    }
}

#[test]
fn escaping_dense_matrix_rows_require_a_retained_row_representation() {
    let ctx = source_throwable::contracts::prepared(
        r#"class P {
            static Object run() {
                byte[][] matrix = new byte[1][1];
                byte[] escaped = matrix[0];
                Object erased = matrix[0];
                return erased;
            }
            static byte[] primitiveCastWitness(Object value) { return (byte[]) value; }
        }"#,
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.expect("current original P.run");
    assert_eq!(method.name, "run");
    let mut env = shape_env_for_method(
        owner,
        method,
        ctx.signatures.required_method_signature(owner, method),
        ctx.signatures,
    );
    let byte_array = JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte)));
    let canonical = ctx
        .representations
        .canonical_native_primitive_array_allocation(&byte_array)
        .expect("actual prepared packet selects the native byte[] policy");
    let body = method.body.as_ref().unwrap();
    // Let the real declaration lowerer establish this fresh matrix's local
    // storage. Do not invent a dense carrier for an arbitrary Java matrix
    // parameter, whose nullable rows may instead require nested storage.
    let mut matrix_declaration = Vec::new();
    lower_stmt(
        &body.statements[0],
        &mut env,
        false,
        LowerCtx {
            current_stmt: Some(&body.statements[0]),
            result_propagation_mode: ResultPropagationMode::Propagate,
            ..ctx
        },
        &ExprRefinements::default(),
        &mut matrix_declaration,
    );
    for statement in &body.statements[1..3] {
        let Stmt::VarDecl {
            ty,
            initializer: Some(initializer),
            ..
        } = statement
        else {
            panic!("original typed row/Object row declaration");
        };
        let ctx = LowerCtx {
            current_stmt: Some(statement),
            result_propagation_mode: ResultPropagationMode::Propagate,
            ..ctx
        };
        assert!(
            dense_array_row_target(initializer, &env, ctx).is_some(),
            "test requires the actual prepared dense-matrix row producer, not a forged row header"
        );
        let target = crate::shape_projection::source_storage_shape_for_java_type(
            ctx.representations,
            ty.clone(),
            ctx.facts,
        );
        if ty == &byte_array {
            assert_eq!(target.native_allocation, canonical);
        } else {
            assert!(
                crate::effective_facts::EffectiveFacts::new(ctx.facts)
                    .native_erased_object_carrier(ty)
            );
        }
        let value = lower_expr_for_slot_with_refinements(
            initializer,
            &env,
            Slot::Assignment(target),
            ctx,
            &ExprRefinements::default(),
        );
        let text = emit::emit_expr(&value);
        assert!(
            text.contains("compile_error!")
                && text.contains("escaping ndarray row")
                && text.contains("native implementation repair required"),
            "an unsupported escaping row must remain an explicit native repair: {text}"
        );
        assert!(
            !text.contains("ClassCastException")
                && !text.contains("java_erased_array_cast_clone_result")
                && !text.contains("Arc::new")
                && !text.contains("to_vec"),
            "a matrix row cannot become a copied/fabricated primitive-array header: {text}"
        );
    }
}
