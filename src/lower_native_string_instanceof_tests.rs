use super::*;

#[test]
fn original_qualified_string_instanceof_keeps_its_header_after_null_refinement_and_source_shadowing()
 {
    let ctx = source_throwable::contracts::prepared(
        r#"class String {} class P {
            static int run(Object value) {
                if (value == null) { return 0; }
                if (value instanceof String) { return 1; }
                if (value instanceof java.lang.String) {
                    java.lang.String text = (java.lang.String) value;
                    return text.length();
                }
                return 2;
            }
        }"#,
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(
        owner,
        method,
        ctx.signatures.required_method_signature(owner, method),
        ctx.signatures,
    );
    let body = method.body.as_ref().unwrap();
    let mut count = 0;
    for statement in &body.statements {
        let Stmt::If {
            condition: Expr::InstanceOf { expr, ty, .. },
            ..
        } = statement
        else {
            continue;
        };
        let plan = plan_instanceof(expr, ty, &env, ctx.expr_shape_context());
        if crate::native_jdk_string::slot_owner(
            plan.target(),
            &crate::effective_facts::EffectiveFacts::new(ctx.facts),
        )
        .is_some()
        {
            let target = match plan.check() {
                InstanceOfCheck::OptionalErasedObjectType { target_type } => target_type,
                other => panic!(
                    "original nullable JDK String test must use its owning carrier: {other:?}"
                ),
            };
            assert_eq!(target, "JavaString");
            let Expr::Var(name, _) = expr.as_ref() else {
                panic!("original bound parameter");
            };
            let refinements = ExprRefinements::default().with_non_null_local(name);
            let refined = refined_non_null_instanceof_plan(plan, expr, &refinements, ctx.facts);
            assert!(
                matches!(refined.check(), InstanceOfCheck::ErasedObjectType { target_type } if target_type == "JavaString")
            );
        } else {
            assert!(
                crate::effective_facts::EffectiveFacts::new(ctx.facts)
                    .has_parsed_source_definition(&plan.target().java_ty)
            );
            assert!(
                !matches!(plan.check(), InstanceOfCheck::ErasedObjectType { target_type }
                | InstanceOfCheck::OptionalErasedObjectType { target_type } if target_type == "JavaString")
            );
        }
        count += 1;
    }
    assert_eq!(
        count, 2,
        "both actual original namespace selections were reviewed"
    );
}
