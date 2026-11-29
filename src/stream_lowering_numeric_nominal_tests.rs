use super::*;

#[test]
fn rendered_comparator_publication_uses_current_wrapper_type_without_reboxing() {
    let (mut env, facts) =
        crate::stream::numeric_nominal_contracts::current_frame("class Frame {}");
    env.insert_local(
        "values",
        crate::parser::parse_hierarchy_type("java.util.stream.Stream<Integer>"),
    );
    let expr = crate::parser::parse_expr("values.max(compare)");
    let plan = crate::stream::build_stream_plan(&expr, env.type_env(), &facts).unwrap();
    let item = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("Integer"));
    let actual = stream_terminal_actual_after_rendered_ops(
        &plan,
        false,
        &item,
        None,
        StreamRenderContext::new_with_facts(&env, &facts),
    )
    .into_slot_shape();
    assert_eq!(
        actual.java_ty,
        crate::parser::parse_hierarchy_type("java.util.Optional<Integer>")
    );
    assert_eq!(
        actual.nominal_java_type(),
        &crate::parser::parse_hierarchy_type("java.util.Optional<java.lang.Integer>")
    );
    let fallback = stream_terminal_actual_after_rendered_ops(
        &plan,
        false,
        &item,
        None,
        StreamRenderContext::empty(),
    )
    .into_slot_shape();
    assert_eq!(
        fallback.nominal_java_type(),
        &crate::parser::parse_hierarchy_type("java.util.Optional<Integer>"),
        "missing TYPE authority cannot expand a named short descriptor"
    );
}
