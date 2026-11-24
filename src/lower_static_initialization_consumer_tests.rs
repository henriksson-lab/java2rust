use super::*;

fn prepared(source: &str) -> LowerCtx<'static> {
    let ctx = generic_return_carrier_contracts::prepared(source);
    let graph = crate::usage::build_call_graph_with_facts(ctx.program, ctx.facts);
    LowerCtx {
        call_graph: Box::leak(Box::new(graph)),
        ..ctx
    }
}

#[test]
fn inherited_static_reads_and_update_plans_use_actual_declaring_initialization_owner() {
    let ctx = prepared(
        r#"
class Base { static int count = 3; }
class Child extends Base { static int other = 7; }
class P { static int run() { return Child.count; } }
"#,
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(
        owner,
        method,
        ctx.signatures.required_method_signature(owner, method),
        ctx.signatures,
    );
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        unreachable!()
    };
    let Expr::FieldAccess(receiver, field, _) = expr else {
        panic!("genuine inherited static field access")
    };
    assert!(ctx.call_graph.class_initialization_required("Base"));
    let assignment = qualified_static_storage_assignment_plan(expr, &env, ctx).unwrap();
    assert_eq!(assignment.java_owner, "Base");
    assert!(assignment.setter_returns_result);
    let getter = lower_static_storage_field_access(receiver, field, &env, ctx).unwrap();
    let text = emit::emit_expr(&getter);
    assert!(text.contains("Base::__static_count()?"), "{text}");
    assert!(!text.contains("Child::__static_count"), "{text}");
    let place = static_storage_update_plan(expr, &env, ctx).unwrap();
    assert!(place.setter_returns_result);
    assert_eq!(emit::emit_expr(&place.getter), text);
}

#[test]
fn static_assignment_value_retains_converted_rhs_and_checks_store_without_readback() {
    let ctx = prepared(
        r#"
class Owner { static int count = 3; }
class P { static int rhs(){return 4;} static int run(){return Owner.count = rhs();} }
"#,
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(
        owner,
        method,
        ctx.signatures.required_method_signature(owner, method),
        ctx.signatures,
    );
    let Stmt::Return(Some(Expr::Binary { left, right, .. })) =
        &method.body.as_ref().unwrap().statements[0]
    else {
        unreachable!()
    };
    let value = lower_qualified_static_storage_assignment_value_expr(
        left,
        right,
        &env,
        ctx,
        &ExprRefinements::default(),
    )
    .unwrap();
    let text = emit::emit_expr(&value);
    assert_eq!(text.matches("P::rhs(").count(), 1, "{text}");
    assert!(
        text.contains("Owner::__set_static_count(") && text.contains(")?;"),
        "{text}"
    );
    assert!(
        !text.contains("::__static_count("),
        "assignment value cannot reread a concurrently mutable field: {text}"
    );
}

#[test]
fn batch_allocation_initializes_selected_emitted_owner_before_arguments() {
    let source = include_str!("../tests/fixtures/class_initialization/AllocationOrderEntry.java");
    let translations = crate::translate_batch_sources_with_context_sources_and_summary_sources(
        &[crate::BatchSource::new("AllocationOrderEntry.java", source)],
        &[], &[], false, &crate::stdlib::rust_stdlib_signature_facts(),
    );
    let output = translations.iter().find(|t| t.path() == "AllocationOrderEntry.java").unwrap();
    assert!(!output.diagnostics().has_errors(), "{:?}", output.diagnostics());
    let owner = output.rust().split("impl AllocationOrderEntry {").nth(1).unwrap();
    let run = owner.split("pub fn run(").nth(1).unwrap().split("pub fn main(").next().unwrap();
    let ensure = run.find("ATarget::__java_class_init()?").unwrap_or_else(|| panic!("{run}"));
    let argument = run.find("ACounter::mark()").unwrap_or_else(|| panic!("{run}"));
    assert!(ensure < argument, "{run}");
    assert_eq!(run.matches("ATarget::__java_class_init()?").count(), 1, "{run}");
}
