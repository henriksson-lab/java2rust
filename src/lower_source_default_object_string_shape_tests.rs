use super::*;

fn method_env(ctx: LowerCtx) -> ShapeEnv {
    let owner = find_context_type_decl_by_erased_name(ctx, "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    shape_env_for_method(
        owner,
        method,
        ctx.signatures.required_method_signature(owner, method),
        ctx.signatures,
    )
}

#[test]
fn source_inherited_throwable_string_publishes_one_required_header_before_equals() {
    let ctx = source_throwable::contracts::prepared(
        r#"class Root extends Exception {}
        class Child extends Root {}
        class P { static boolean run(Child child, Root parent) {
            return "child".equals(child.toString()) || "parent".equals(parent.toString());
        } }"#,
    );
    let ctx = LowerCtx {
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..ctx
    };
    let env = method_env(ctx);
    let Stmt::Return(Some(Expr::Binary { left, right, .. })) = &ctx
        .current_method_decl
        .unwrap()
        .body
        .as_ref()
        .unwrap()
        .statements[0]
    else {
        panic!("original SOURCE nested String.equals calls");
    };
    for equality in [left.as_ref(), right.as_ref()] {
        let Expr::Call { args, .. } = equality else {
            panic!("original equals call");
        };
        let producer = &args[0];
        let shape = source_default_object_string_call_shape(producer, &env, ctx)
            .expect("inherited Throwable protocol is an actual String producer");
        assert!(shape.optional_element_type().is_none());
        assert_eq!(
            rust_type_for_slot_with_facts_and_representations(
                &shape,
                ctx.facts,
                ctx.representations
            ),
            RustType::Named("JavaString".into())
        );
        assert_eq!(physical_call_value_shape(producer, &env, ctx), shape);
        assert_eq!(
            equality_operand_shape(producer, &env, ctx, ctx.expr_shape_context()),
            shape
        );
        let rendered = emit::emit_expr(&lower_expr_with_refinements(
            equality,
            &env,
            ctx,
            &ExprRefinements::default(),
        ));
        assert!(
            rendered.contains("java_object_display_result"),
            "{rendered}"
        );
        assert!(
            !rendered.contains("compile_error!")
                && !rendered.contains("native String.equals argument needs"),
            "{rendered}"
        );
    }
    let mut mapped = ctx.facts.clone();
    mapped
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(),
            rust_type_name: "JavaString".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let replaced = LowerCtx {
        facts: &mapped,
        ..ctx
    };
    let Expr::Call { args, .. } = left.as_ref() else {
        unreachable!()
    };
    assert!(
        source_default_object_string_call_shape(&args[0], &env, replaced).is_none(),
        "same Rust spelling cannot certify a replaced native String backend"
    );
    let world_source = "class WorldMarker {}";
    let raw = crate::parser::parse_java_source(world_source);
    let world = crate::execution_world::WorldPlan::for_raw_units(
        crate::execution_world::ExecutionWorld::Jvm,
        &[(&raw.program, world_source)],
    )
    .unwrap();
    let jvm = ctx.representations.clone().with_world_plan(world);
    let jvm_ctx = LowerCtx {
        representations: &jvm,
        ..ctx
    };
    assert!(source_default_object_string_call_shape(&args[0], &env, jvm_ctx).is_none());
}

#[test]
fn source_default_string_plan_preserves_nullable_override_and_java_snake_method() {
    let ctx = source_throwable::contracts::prepared(
        r#"class NullableText { public String toString() { return null; } }
        class SnakeText { public String to_string() { return "ordinary method"; } }
        class P { static String run(NullableText nullable, SnakeText snake) {
            nullable.toString();
            return snake.to_string();
        } }"#,
    );
    let env = method_env(ctx);
    let body = &ctx
        .current_method_decl
        .unwrap()
        .body
        .as_ref()
        .unwrap()
        .statements;
    let Stmt::Expr(nullable) = &body[0] else {
        panic!("original nullable override call");
    };
    let Stmt::Return(Some(snake)) = &body[1] else {
        panic!("original ordinary Java snake call");
    };
    assert!(source_default_object_string_call_shape(nullable, &env, ctx).is_none());
    assert!(source_default_object_string_call_shape(snake, &env, ctx).is_none());
    let nullable_shape = equality_operand_shape(nullable, &env, ctx, ctx.expr_shape_context());
    assert!(
        nullable_shape.optional_element_type().is_some(),
        "SOURCE nullable return ABI must survive: {nullable_shape:?}"
    );
    let snake_owner = find_context_type_decl_by_erased_name(ctx, "SnakeText").unwrap();
    assert!(
        source_object_to_string_contract(snake_owner, ctx.support_local_type_program).is_none()
    );
    let method = snake_owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "to_string" => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(!crate::stdlib::source_method_is_java_to_string(method));
    assert!(
        lower_java_object_to_string_call_expr_for_slot(
            snake,
            &env,
            &Slot::Value,
            ctx,
            &ExprRefinements::default()
        )
        .is_none(),
        "ordinary Java method must use normal SOURCE ABI lowering"
    );
}

#[test]
fn borrowed_throwable_formatter_does_not_invoke_ordinary_java_snake_method() {
    let ctx = source_throwable::contracts::prepared(
        r#"class Fault extends Exception {
            static int ordinaryCalls;
            Fault() { super("native message"); }
            public String to_string() { ordinaryCalls++; return "ordinary"; }
        }
        class P { static Fault run() { return new Fault(); } }"#,
    );
    let owner = find_context_type_decl_by_erased_name(ctx, "Fault").unwrap();
    assert!(source_object_to_string_contract(owner, ctx.support_local_type_program).is_none());
    let formatter = emit::emit_expr(&source_object_display_string_expr(owner, ctx));
    assert!(
        formatter.contains("java_native_format_text")
            && formatter.contains(".__java_super.to_string()"),
        "{formatter}"
    );
    assert!(
        !formatter.contains("self.to_string()")
            && !formatter.contains("to_string_with_outer")
            && !formatter.contains("compile_error!"),
        "{formatter}"
    );
}

#[test]
fn borrowed_object_snake_formatter_refuses_missing_header_without_poisoning_java_protocol() {
    let ctx = source_throwable::contracts::prepared(
        r#"class Snake {
            static int calls;
            public String to_string() { calls++; return "ordinary"; }
        }
        class P { static Object run() { return new Snake(); } }"#,
    );
    let owner = find_context_type_decl_by_erased_name(ctx, "Snake").unwrap();
    assert!(source_shared_storage_placement(&owner.name, ctx).shared());
    let formatter = emit::emit_expr(&source_object_display_string_expr(owner, ctx));
    assert!(
        formatter.contains("panic!")
            && formatter.contains("implementation repair")
            && formatter.contains("original owning header"),
        "{formatter}"
    );
    assert!(
        !formatter.contains("compile_error!")
            && !formatter.contains("@0")
            && !formatter.contains("self.to_string()"),
        "{formatter}"
    );
    let builder = crate::runtime_support::FragmentBuilder::new(ctx.runtime_frame);
    let protocol = source_java_display_impl_item_for_type(owner, ctx, &builder).unwrap();
    assert!(
        protocol.contains("JavaHashCode::java_hash_code_result"),
        "{protocol}"
    );
    assert!(
        !protocol.contains("native implementation repair required")
            && !protocol.contains("compile_error!")
            && !protocol.contains("to_string_with_outer"),
        "{protocol}"
    );
}
