use super::*;
#[test]
fn selected_native_cast_null_comparator_checks_before_consuming_empty_stream() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();let mut env=ShapeEnv::new();
    env.insert_local("values",crate::parser::parse_hierarchy_type("java.util.stream.Stream<Integer>"));
    let expr=crate::parser::parse_expr("values.max((java.util.Comparator<Integer>)null)");
    let plan=crate::stream::build_stream_plan(&expr,env.type_env(),&facts).unwrap();
    let lowered=render_stream_plan_with_context(&plan,RustExpr::Var("values".into()),StreamRenderContext{propagate_java_exceptions:true,..StreamRenderContext::new_with_facts(&env,&facts)}).unwrap();
    let text=crate::emit::emit_expr(&lowered.into_expr());
    assert!(text.find("null stream comparator").unwrap()<text.find("into_iter_once_result").unwrap(),"{text}");
    assert_eq!(text.matches("null stream comparator").count(),1);
}
#[test]
fn null_callback_admission_does_not_erase_foreign_or_source_cast_authority() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();let env=ShapeEnv::new();
    for source in ["(int)null","(q.Comparator<Integer>)null","(Object)null","(java.util.Comparator<Integer>) factory()"]{
        assert!(!selected_null_stream_comparator(&crate::parser::parse_expr(source),&env,&facts),"{source}");
    }
    let parsed=crate::parser::parse_java_source("class Comparator<T>{} class Host{}");
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
    assert!(!selected_null_stream_comparator(&crate::parser::parse_expr("(Comparator<Integer>)null"),&env,&resolved.facts),"SOURCE Comparator does not gain native null callback permission");
}
