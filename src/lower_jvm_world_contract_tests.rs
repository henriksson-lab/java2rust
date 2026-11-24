//! Shared primitive computation consumes completed JVM values, not cloned Java ASTs.
use super::*;
use crate::java_ir::CompoundAssignmentOp as Compound;

fn operand(name: &str) -> RustExpr {
    function_call_projection(RustExpr::path([name]), vec![])
}
#[test]
fn jvm_compound_integer_values_wrap_and_evaluate_each_lowered_operand_once() {
    let value = lower_jvm_compound_primitive_values(
        Compound::Add,
        operand("old_value"),
        operand("original_rhs"),
        PrimitiveType::Int,
        PrimitiveType::Int,
        PrimitiveType::Int,
    )
    .unwrap();
    let rust = emit::emit_expr(&value);
    assert_eq!(rust.matches("old_value()").count(), 1, "{rust}");
    assert_eq!(rust.matches("original_rhs()").count(), 1, "{rust}");
    assert!(rust.contains("wrapping_add"), "{rust}");
    assert!(!rust.contains("compile_error"), "{rust}");
}
#[test]
fn jvm_compound_char_promotes_then_narrows_and_shift_evaluates_distance_once() {
    let value = lower_jvm_compound_primitive_values(
        Compound::Add,
        RustExpr::Var("old_char".into()),
        RustExpr::Literal("1i32".into()),
        PrimitiveType::Char,
        PrimitiveType::Int,
        PrimitiveType::Char,
    )
    .unwrap();
    let rust = emit::emit_expr(&value);
    assert!(rust.contains("JavaCodeUnit"), "{rust}");
    assert!(rust.contains("wrapping_add"), "{rust}");
    let shifted = lower_jvm_compound_primitive_values(
        Compound::UShr,
        operand("old_value"),
        operand("distance"),
        PrimitiveType::Int,
        PrimitiveType::Int,
        PrimitiveType::Int,
    )
    .unwrap();
    let rust = emit::emit_expr(&shifted);
    assert_eq!(rust.matches("distance()").count(), 1, "{rust}");
    assert_eq!(rust.matches("old_value()").count(), 1, "{rust}");
    // Java shift-distance behavior is checked by the executable callback oracle.
}
#[test]
fn jvm_compound_boolean_bitwise_is_eager_and_unsupported_error_carriers_decline() {
    let value = lower_jvm_compound_primitive_values(
        Compound::BitAnd,
        operand("old_value"),
        operand("rhs"),
        PrimitiveType::Boolean,
        PrimitiveType::Boolean,
        PrimitiveType::Boolean,
    )
    .unwrap();
    let rust = emit::emit_expr(&value);
    assert!(rust.contains('&') && !rust.contains("&&"), "{rust}");
    for op in [Compound::Div, Compound::Rem] {
        assert!(
            jvm_compound_primitive_plan(
                op,
                PrimitiveType::Int,
                PrimitiveType::Int,
                PrimitiveType::Int
            )
            .is_err()
        );
    }
    assert!(
        jvm_compound_primitive_plan(
            Compound::Add,
            PrimitiveType::Long,
            PrimitiveType::Int,
            PrimitiveType::Long
        )
        .is_err()
    );
    assert!(
        jvm_compound_primitive_plan(
            Compound::Add,
            PrimitiveType::Boolean,
            PrimitiveType::Boolean,
            PrimitiveType::Boolean
        )
        .is_err()
    );
}
#[test]
fn completed_jvm_slot_adaptation_preserves_error_completion() {
    let parsed = crate::parser::parse_java_source("class P{}");
    let world = crate::execution_world::WorldPlan::for_raw_units(
        crate::execution_world::ExecutionWorld::Jvm,
        &[(&parsed.program, "class P{}")],
    )
    .unwrap();
    let shape = world.project_slot(&RustSlotShape::conservative(JavaType::String));
    let completed = RustExpr::shaped_as(
        RustExprShape::ResultPropagated,
        Some(shape.clone()),
        RustExpr::Var("completed".into()),
    );
    let result = apply_expr_to_slot_via_plan(
        completed,
        shape.clone(),
        &Slot::Assignment(shape),
        &crate::facts::FactSet::default(),
    );
    assert!(crate::coercion::expr_is_result_propagated(&result));
    assert!(!emit::emit_expr(&result).contains('?'));
}

#[test]
fn jvm_char_enhanced_for_checks_header_once_and_reads_live_elements_in_loop() {
    let stmt = jvm_array_enhanced_for_statement(
        RustExpr::Var("vm".into()),
        operand("original_array"),
        "array",
        "position",
        "length",
        true,
        false,
        "ch".into(),
        false,
        vec![
            RustStmt::Expr(operand("body_effect")),
            RustStmt::Continue(Some("selected".into())),
        ],
        Some("selected"),
    );
    let RustStmt::Expr(RustExpr::Block { stmts, .. }) = &stmt else {
        panic!("array capture block")
    };
    assert_eq!(stmts.len(), 3);
    let RustStmt::For { label, body, .. } = &stmts[2] else {
        panic!("shared for loop")
    };
    assert_eq!(label.as_deref(), Some("selected"));
    assert!(matches!(body.first(),Some(RustStmt::Let{name,..})if name=="ch"));
    assert!(matches!(body.last(),Some(RustStmt::Continue(Some(label)))if label=="selected"));
    let rust = emit::emit_statements(&[stmt], 0);
    assert_eq!(rust.matches("original_array()").count(), 1, "{rust}");
    assert_eq!(rust.matches("array_length(").count(), 1, "{rust}");
    assert_eq!(rust.matches("char_array_get(").count(), 1, "{rust}");
    assert!(
        rust.find("array_length(").unwrap() < rust.find("for position").unwrap(),
        "{rust}"
    );
    assert!(
        rust.find("char_array_get(").unwrap() < rust.find("body_effect()").unwrap(),
        "{rust}"
    );
    assert!(
        !rust.contains(".iter(") && !rust.contains(".as_slice(") && !rust.contains("snapshot"),
        "{rust}"
    );
}
#[test]
fn jvm_reference_enhanced_for_transfers_nullable_header_and_retains_break() {
    let stmt = jvm_array_enhanced_for_statement(
        RustExpr::Var("vm".into()),
        operand("reference_array"),
        "array",
        "position",
        "length",
        false,
        false,
        "element".into(),
        true,
        vec![RustStmt::Break(None)],
        None,
    );
    let rust = emit::emit_statements(&[stmt], 0);
    assert!(rust.contains("let mut element"), "{rust}");
    assert!(rust.contains("object_array_get("), "{rust}");
    assert!(
        !rust.contains("unwrap(") && !rust.contains("clone(") && !rust.contains("char_array_get"),
        "{rust}"
    );
    assert!(rust.contains("break;"), "{rust}");
}
#[test]
fn jvm_unary_update_gate_keeps_only_lexical_locations() {
    let mut env = ShapeEnv::new();
    env.insert_local_shape(
        "index",
        RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Int)),
    );
    let update = |expr| Expr::Unary {
        op: UnaryOp::PostInc,
        expr: Box::new(expr),
    };
    assert!(!jvm_unsupported_unary_update(
        &update(Expr::Var("index".into(), Default::default())),
        &env
    ));
    assert!(jvm_unsupported_unary_update(
        &update(Expr::Var("field".into(), Default::default())),
        &env
    ));
    assert!(jvm_unsupported_unary_update(
        &update(Expr::FieldAccess(Box::new(Expr::This), "index".into(), Default::default())),
        &env
    ));
    assert!(jvm_unsupported_unary_update(
        &update(Expr::ArrayAccess(
            Box::new(Expr::Var("values".into(), Default::default())),
            Box::new(Expr::Literal(Literal::Int(0)))
        )),
        &env
    ));
}

fn completed_operation(name: &str, primitive: PrimitiveType) -> RustExpr {
    jvm_completed_primitive_value(RustExpr::Try(Box::new(operand(name))), primitive)
}

#[test]
fn jvm_logical_composition_keeps_lazy_completed_children_and_single_error_discharge() {
    let boolean = JavaType::Primitive(PrimitiveType::Boolean);
    for (op, token) in [(BinaryOp::Or, "||"), (BinaryOp::And, "&&")] {
        let value = lower_jvm_completed_logical_values(
            op,
            completed_operation("left_call", PrimitiveType::Boolean),
            completed_operation("right_call", PrimitiveType::Boolean),
            &boolean,
            &boolean,
        )
        .unwrap();
        assert_eq!(
            value.recorded_shape(),
            Some(RustExprShape::ResultPropagated)
        );
        assert_eq!(value.recorded_slot_shape().unwrap().java_ty, boolean);
        let rust = emit::emit_expr(&propagate_result_projection(value));
        assert!(rust.contains(token), "{rust}");
        assert_eq!(rust.matches("left_call()").count(), 1, "{rust}");
        assert_eq!(rust.matches("right_call()").count(), 1, "{rust}");
        assert!(
            rust.find("left_call()").unwrap() < rust.find(token).unwrap(),
            "{rust}"
        );
        assert!(
            rust.find(token).unwrap() < rust.find("right_call()").unwrap(),
            "{rust}"
        );
        assert_eq!(rust.matches('?').count(), 2, "{rust}");
        assert!(
            !rust.contains("Ok") && !rust.contains("JavaException"),
            "{rust}"
        );
    }
}

#[test]
fn jvm_numeric_composition_uses_completed_primitive_values_and_java_wrapping() {
    let int = JavaType::Primitive(PrimitiveType::Int);
    let value = lower_jvm_completed_numeric_values(
        BinaryOp::Add,
        completed_operation("parse_input", PrimitiveType::Int),
        completed_operation("read_right", PrimitiveType::Int),
        &int,
        &int,
    )
    .unwrap();
    assert_eq!(value.recorded_slot_shape().unwrap().java_ty, int);
    let rust = emit::emit_expr(&propagate_result_projection(value));
    assert!(rust.contains("wrapping_add"), "{rust}");
    assert_eq!(rust.matches("parse_input()").count(), 1, "{rust}");
    assert_eq!(rust.matches("read_right()").count(), 1, "{rust}");
    assert!(
        rust.find("parse_input()").unwrap() < rust.find("read_right()").unwrap(),
        "{rust}"
    );
    assert_eq!(rust.matches('?').count(), 2, "{rust}");
    assert!(
        !rust.contains("Ok") && !rust.contains("JavaException"),
        "{rust}"
    );
}

#[test]
fn jvm_numeric_composition_preserves_char_promotion_and_comparison_result_shape() {
    let value = lower_jvm_completed_numeric_values(
        BinaryOp::Lt,
        completed_operation("read_char", PrimitiveType::Char),
        completed_operation("read_int", PrimitiveType::Int),
        &JavaType::Primitive(PrimitiveType::Char),
        &JavaType::Primitive(PrimitiveType::Int),
    )
    .unwrap();
    assert_eq!(
        value.recorded_slot_shape().unwrap().java_ty,
        JavaType::Primitive(PrimitiveType::Boolean)
    );
    assert_eq!(
        value.recorded_shape(),
        Some(RustExprShape::ResultPropagated)
    );
    let rust = emit::emit_expr(&value);
    assert!(
        rust.contains("as_u16()") && rust.contains("as i32"),
        "{rust}"
    );
    assert_eq!(rust.matches('?').count(), 2, "{rust}");
}

#[test]
fn jvm_primitive_composition_rejects_reference_unboxing_and_native_exception_carriers() {
    let int = JavaType::Primitive(PrimitiveType::Int);
    let boolean = JavaType::Primitive(PrimitiveType::Boolean);
    let reference = JavaType::String;
    assert!(
        lower_jvm_completed_logical_values(
            BinaryOp::Or,
            operand("left"),
            operand("right"),
            &boolean,
            &reference,
        )
        .is_err()
    );
    assert!(
        lower_jvm_completed_numeric_values(
            BinaryOp::Add,
            operand("left"),
            operand("right"),
            &reference,
            &int,
        )
        .is_err()
    );
    for primitive in [PrimitiveType::Int, PrimitiveType::Long] {
        for op in [BinaryOp::Div, BinaryOp::Rem] {
            let ty = JavaType::Primitive(primitive);
            assert!(lower_jvm_completed_numeric_values(
                op, operand("left"), operand("right"), &ty, &ty,
            ).unwrap_err().contains("ArithmeticException"));
        }
    }
}

#[test]
fn jvm_lexical_store_uses_exact_source_binding_and_collision_safe_access() {
    let mut env = ShapeEnv::new();
    let ty = JavaType::String;
    let shape = RustSlotShape::for_storage(ty.clone());
    for (source, access, ordinal) in [("ReadPos", "__java_value_ReadPos", 0), ("read_pos", "read_pos", 1)] {
        env.insert_source_local_shape_with_access_name_java_type_and_binding(
            source.into(), "read_pos".into(), access.into(), shape.clone(), ty.clone(),
            Some(BindingId::new(BindingKind::Local, source, ordinal)),
        );
    }
    assert_eq!(jvm_lexical_assignment_storage("ReadPos", &env).unwrap().1, "__java_value_ReadPos");
    assert_eq!(jvm_lexical_assignment_storage("read_pos", &env).unwrap().1, "read_pos");
    assert_ne!(env.binding_id("ReadPos"), env.binding_id("read_pos"));
}

#[test]
fn jvm_lexical_store_rejects_missing_binding_storage_access_and_field_identity() {
    let ty = JavaType::Primitive(PrimitiveType::Int);
    let shape = RustSlotShape::for_storage(ty.clone());
    let mut env = ShapeEnv::new();
    assert!(jvm_lexical_assignment_storage("value", &env).unwrap_err().contains("binding"));
    env.insert_local_shape("value", shape.clone());
    assert!(jvm_lexical_assignment_storage("value", &env).unwrap_err().contains("access name"));
    env.insert_local_shape_with_java_type_and_binding("value", shape.clone(), ty.clone(), Some(BindingId::new(BindingKind::Field, "value", 0)));
    assert!(jvm_lexical_assignment_storage("value", &env).unwrap_err().contains("field binding"));
    env.insert_local_shape_with_java_type_and_binding("value", shape, ty, Some(BindingId::new(BindingKind::Local, "value", 0)));
    assert!(jvm_lexical_assignment_storage("value", &env).unwrap_err().contains("access name"));
    assert!(jvm_lexical_assignment_storage("missing", &env).is_err());
}
