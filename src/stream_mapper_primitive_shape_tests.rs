use super::*;

#[test]
fn source_item_numeric_ternary_produces_primitive_slot_not_item_slot() {
    let input = RustSlotShape::for_storage(JavaType::Named { name: "Entry".into(), args: vec![] });
    let mut env = TypeEnv::new(); env.insert_local("entry", input.java_ty.clone());
    env.insert_local("minimum", JavaType::Primitive(PrimitiveType::Int));
    let expr = crate::parser::parse_expr("entry.getSince() == null ? minimum : entry.getSince().length()");
    let result = infer_stream_lambda_body_shape_with_facts(&expr, &input, &env, &crate::stdlib::rust_stdlib_signature_facts());
    assert_eq!(result.java_ty, JavaType::Primitive(PrimitiveType::Int));
    assert_ne!(result.java_ty, input.java_ty);
}

#[test]
fn primitive_promotion_is_the_actual_expression_result() {
    let input = RustSlotShape::for_storage(JavaType::String);
    let mut env = TypeEnv::new(); env.insert_local("take", JavaType::Primitive(PrimitiveType::Boolean));
    for (text, expected) in [("take ? 1 : 2L", PrimitiveType::Long), ("take ? 1.0 : 2", PrimitiveType::Double), ("1 + 2", PrimitiveType::Int)] {
        let result = infer_stream_lambda_body_shape_with_facts(&crate::parser::parse_expr(text), &input, &env, &FactSet::default());
        assert_eq!(result.java_ty, JavaType::Primitive(expected), "{text}");
    }
}

#[test]
fn identity_and_unproved_reference_keep_existing_header_metadata() {
    let mut input = RustSlotShape::for_storage(JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte))));
    input.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    let mut env = TypeEnv::new(); env.insert_local("bytes", input.java_ty.clone());
    let facts = FactSet::default();
    assert_eq!(infer_stream_lambda_body_shape_with_facts(&crate::parser::parse_expr("bytes"), &input, &env, &facts), input);
    let unknown = infer_stream_lambda_body_shape_with_facts(&crate::parser::parse_expr("unknownValue"), &input, &env, &facts);
    assert_eq!(unknown, input, "no fresh reference/header from nominal fallback");
    let nullable = infer_stream_lambda_body_shape_with_facts(&crate::parser::parse_expr("(String)null"), &input, &env, &facts);
    assert!(!matches!(nullable.java_ty, JavaType::Primitive(_)), "nullable reference cannot invent a primitive mapper");
}
