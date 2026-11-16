use super::*;

#[test]
fn native_array_factory_cut_is_the_exact_argument_for_whole_and_ranged_streams() {
    for source in ["Arrays.stream(values)", "Arrays.stream(values, 1, 3)",
                   "java.util.Arrays.stream(values)"] {
        let expr = crate::parser::parse_expr(source);
        let Expr::Call { args, .. } = &expr else { panic!("factory call"); };
        let env = TypeEnv::new();
        let facts = FactSet::default();
        let selected = native_arrays_stream_factory_source(&expr, &env, &facts)
            .expect("selected native factory argument");
        assert!(std::ptr::eq(selected, &args[0]), "the source cut is the original argument");
    }
}

#[test]
fn array_factory_cut_cannot_borrow_native_authority_from_a_shadowed_owner() {
    let expr = crate::parser::parse_expr("Arrays.stream(values)");
    let facts = FactSet::default();
    let mut local = TypeEnv::new();
    local.insert_local("Arrays", JavaType::Unknown("Foreign".into()));
    assert!(native_arrays_stream_factory_source(&expr, &local, &facts).is_none());
    let mut field = TypeEnv::new();
    field.insert_field("Arrays", JavaType::Unknown("Foreign".into()));
    assert!(native_arrays_stream_factory_source(&expr, &field, &facts).is_none());
    let mut binder = TypeEnv::new();
    binder.insert_type_param_declaration("Arrays", None);
    assert!(native_arrays_stream_factory_source(&expr, &binder, &facts).is_none());
    let mut foreign = TypeEnv::new();
    foreign.insert_static_type_alias("Arrays", "foreign.Arrays");
    assert!(native_arrays_stream_factory_source(&expr, &foreign, &facts).is_none());
    let parsed = crate::parser::parse_java_source("class Arrays { static Object stream(Object x) { return x; } }");
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(native_arrays_stream_factory_source(&expr, &TypeEnv::new(), &resolved.facts).is_none());
}
