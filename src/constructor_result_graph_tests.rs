use super::*;

fn context(
    source: &str,
    seeds: impl FnOnce(&Program, &mut crate::exception_plan::ProgramFallibilityPlan),
) -> LowerCtx<'static> {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let program = Box::leak(Box::new(parsed.program));
    let mut fallibility = crate::exception_plan::ProgramFallibilityPlan::default();
    seeds(program, &mut fallibility);
    let fallibility = Box::leak(Box::new(fallibility));
    let base = super::super::tests::lower_test_ctx_with_facts(FactSet::default());
    let usage = Box::leak(Box::new(crate::usage::UsageFacts::default()));
    let analysis = Box::leak(Box::new(CallableAnalysis::new(
        usage,
        base.exceptions,
        fallibility,
    )));
    LowerCtx {
        program,
        support_local_type_program: program,
        context_sources_are_emitted: true,
        callable_analysis: analysis,
        ..base
    }
}
fn owner<'a>(ctx: LowerCtx<'a>, name: &str) -> &'a TypeDecl {
    ctx.program
        .types
        .iter()
        .find(|ty| ty.name == name)
        .expect("actual parsed owner")
}
fn selected(owner: &TypeDecl, ctor: &ConstructorDecl) -> ResolvedConstructor {
    ResolvedConstructor {
        invocation: None,
        declaring_type: owner.name.clone(),
        rust_name: crate::java_signature::source_constructor_rust_name(owner, ctor),
        constructed_type: JavaType::Named {
            name: owner.name.clone(),
            args: vec![],
        },
        params: ctor.params.clone(),
        arg_coercions: vec![],
    }
}

#[test]
fn constructor_result_graph_closed_false_cycle_finishes_without_recursive_query() {
    // Raw/source-view uncertainty deliberately does not resolve these calls.
    // Java's real graph is Date -> Instant <- long and is acyclic. The arity
    // fallback graph has cycles; none are evidence of a throwing constructor.
    let ctx = context(
        r#"class C {
        C(java.util.Date value, boolean older){this(value.toInstant(),older);}
        C(java.time.Instant value, boolean older){}
        C(long value, boolean older){this(java.time.Instant.ofEpochMilli(value),older);}
    }"#,
        |_, _| {},
    );
    let ty = owner(ctx, "C");
    for ctor in constructors(ty) {
        assert!(!source_returns_result(ty, ctor, ctx));
    }
}

#[test]
fn constructor_result_graph_false_cycle_keeps_reachable_throwing_exit() {
    let ctx = context(
        "class C { C(String x){} C(int x){this(true);} C(boolean x){this(1);} }",
        |program, plan| {
            let ty = &program.types[0];
            let leaf = constructors(ty)[0];
            plan.mark_returns_result_for_test(
                crate::usage::CallableKey::source_constructor_for_type(ty, leaf),
            );
        },
    );
    // This raw graph is a diagnostic graph, not an original-valid Java claim.
    // Visiting a backedge must not hide the other outgoing true seed.
    let ty = owner(ctx, "C");
    for ctor in constructors(ty) {
        assert!(source_returns_result(ty, ctor, ctx));
    }
}

#[test]
fn constructor_result_graph_exact_selection_does_not_merge_sibling_but_unknown_ors_all() {
    let ctx = context("class C { C(int x){} C(boolean x){} }", |program, plan| {
        let ty = &program.types[0];
        plan.mark_returns_result_for_test(crate::usage::CallableKey::source_constructor_for_type(
            ty,
            constructors(ty)[1],
        ));
    });
    let ty = owner(ctx, "C");
    let mut call = selected(ty, constructors(ty)[0]);
    assert_eq!(
        resolved_returns_result(&call, ctx),
        Some(false),
        "exact infallible overload remains precise"
    );
    call.rust_name = "unproven_constructor".into();
    assert_eq!(
        resolved_returns_result(&call, ctx),
        Some(true),
        "uncertain fallback must include second viable overload"
    );
}

#[test]
fn constructor_result_graph_unresolved_varargs_uses_actual_viable_arity() {
    let ctx = context(
        "class C { C(){this(1,2);} C(int... values){} }",
        |program, plan| {
            let ty = &program.types[0];
            plan.mark_returns_result_for_test(
                crate::usage::CallableKey::source_constructor_for_type(ty, constructors(ty)[1]),
            );
        },
    );
    let ty = owner(ctx, "C");
    assert!(
        source_returns_result(ty, constructors(ty)[0], ctx),
        "two actual arguments reach one varargs formal"
    );
    let mut call = selected(ty, constructors(ty)[1]);
    call.rust_name = "unproven_constructor".into();
    call.params = vec![];
    assert_eq!(
        resolved_returns_result(&call, ctx),
        Some(true),
        "zero-tail variable arity remains viable"
    );
}

#[test]
fn constructor_result_graph_selected_varargs_uses_declaration_formals() {
    let parsed = crate::parser::parse_java_source(
        "class C { C(int... values){} static C make(){return new C(1,2);} }",
    );
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let ty = &resolved.program.types[0];
    let method = ty
        .members
        .iter()
        .find_map(|m| match m {
            Member::Method(m) if m.name == "make" => Some(m),
            _ => None,
        })
        .unwrap();
    let Stmt::Return(Some(Expr::New {
        resolved: Some(call),
        ..
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual resolved varargs new");
    };
    let receipt = call
        .invocation
        .as_ref()
        .expect("actual selected source invocation");
    assert_eq!(receipt.declaration.declared_params.len(), 1);
    assert_eq!(receipt.argument_targets.len(), 2);
    assert!(matches!(
        receipt.layout,
        crate::java_ir::InvocationLayout::ExpandedVarargs { .. }
    ));
    let targets = targets_in_owner(ty, Some(SelectedAbi::resolved(call)), 2);
    assert_eq!(targets.len(), 1);
    assert!(
        matches!(targets[0], Node::Explicit(_, ctor) if std::ptr::eq(ctor, constructors(ty)[0]))
    );
}

#[test]
fn constructor_result_graph_explicit_and_implicit_children_follow_default_super_seed() {
    let ctx = context(
        "class Parent {} class Written extends Parent { Written(){} } class Defaulted extends Parent {}",
        |program, plan| {
            plan.mark_returns_result_for_test(crate::usage::CallableKey::constructor_identity(
                program.types[0].name.clone(),
                "new",
            ));
        },
    );
    let written = owner(ctx, "Written");
    assert!(source_returns_result(
        written,
        constructors(written)[0],
        ctx
    ));
    let defaulted = owner(ctx, "Defaulted");
    let implicit = ResolvedConstructor {
        invocation: None,
        declaring_type: defaulted.name.clone(),
        rust_name: "new".into(),
        constructed_type: JavaType::Named {
            name: defaulted.name.clone(),
            args: vec![],
        },
        params: vec![],
        arg_coercions: vec![],
    };
    assert_eq!(resolved_returns_result(&implicit, ctx), Some(true));
    let mut wrong = implicit;
    wrong.rust_name = "new_int".into();
    assert_eq!(
        resolved_returns_result(&wrong, ctx),
        None,
        "no invented implicit ABI"
    );
}

#[test]
fn constructor_result_graph_implicit_super_can_select_zero_tail_varargs() {
    let ctx = context(
        "class Parent { Parent(int... xs){} } class Child extends Parent { Child(){} }",
        |program, plan| {
            let ty = &program.types[0];
            plan.mark_returns_result_for_test(
                crate::usage::CallableKey::source_constructor_for_type(ty, constructors(ty)[0]),
            );
        },
    );
    let child = owner(ctx, "Child");
    assert!(source_returns_result(child, constructors(child)[0], ctx));
}

#[test]
fn constructor_result_graph_implicit_admission_excludes_interface_and_enum() {
    let ctx = context("interface I {} enum E { ONE } class C {}", |_, _| {});
    for name in ["I", "E"] {
        assert!(targets_in_owner(owner(ctx, name), None, 0).is_empty());
    }
    assert!(matches!(
        targets_in_owner(owner(ctx, "C"), None, 0).as_slice(),
        [Node::Implicit(_)]
    ));
}

#[test]
fn constructor_result_graph_named_expanded_varargs_uses_same_selected_target() {
    let ctx = context(
        "class C { C(int... values){} C(boolean flag){} }",
        |program, plan| {
            let ty = &program.types[0];
            plan.mark_returns_result_for_test(
                crate::usage::CallableKey::source_constructor_for_type(ty, constructors(ty)[0]),
            );
        },
    );
    let ty = owner(ctx, "C");
    let abi = crate::java_signature::source_constructor_rust_name(ty, constructors(ty)[0]);
    assert_eq!(named_returns_result(ty, &abi, 2, ctx), Some(true));
    assert_eq!(named_returns_result(ty, &abi, 0, ctx), Some(true));
    let exact_false = crate::java_signature::source_constructor_rust_name(ty, constructors(ty)[1]);
    assert_eq!(named_returns_result(ty, &exact_false, 1, ctx), Some(false));
    assert_eq!(named_returns_result(ty, "unproven", 2, ctx), Some(true));
}

#[test]
fn constructor_result_graph_named_implicit_new_keeps_parent_seed_and_absence() {
    let ctx = context(
        "class Parent {} class Child extends Parent {}",
        |program, plan| {
            plan.mark_returns_result_for_test(crate::usage::CallableKey::constructor_identity(
                program.types[0].name.clone(),
                "new",
            ));
        },
    );
    let ty = owner(ctx, "Child");
    assert_eq!(named_returns_result(ty, "new", 0, ctx), Some(true));
    assert_eq!(named_returns_result(ty, "new", 1, ctx), None);
    assert_eq!(named_returns_result(ty, "new_int", 0, ctx), None);
}

#[test]
fn constructor_initializer_scope_preserves_only_compiler_parent_view_slot() {
    let mut env = ShapeEnv::new();
    let view = RustSlotShape::for_storage(JavaType::Named {
        name: "Parent".into(),
        args: vec![],
    });
    let parameter = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
    env.insert_local_shape("__java_parent_view", view.clone());
    env.insert_local_shape("source_constructor_parameter", parameter);
    let scoped = constructor_initializer_scope_env(&env, Some("__java_parent_view"));
    assert_eq!(scoped.local_shape("__java_parent_view"), Some(&view));
    assert!(scoped.local_shape("source_constructor_parameter").is_none());
    assert!(
        constructor_initializer_scope_env(&env, None)
            .local_shape("__java_parent_view")
            .is_none()
    );
}
