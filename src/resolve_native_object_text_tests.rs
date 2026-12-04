use super::*;

fn symbols(source: &str) -> SourceSymbols {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    source_symbols_from_program(&parsed.program)
}
fn selected(owner: &str, symbols: &SourceSymbols, facts: &FactSet) -> Option<ResolvedCall> {
    resolve(
        Some(&Expr::Super),
        "toString",
        &[],
        &[],
        &[],
        owner,
        &symbols.symbols,
        &TypeEnv::default(),
        facts,
    )
}
fn expression(call: ResolvedCall) -> Expr {
    Expr::Call {
        origin: Default::default(),
        receiver: Some(Box::new(Expr::Super)),
        name: "toString".into(),
        args: vec![],
        type_args: vec![],
        resolved: Some(call),
    }
}
fn replay(
    expr: &Expr,
    lexical: &str,
    dynamic: &str,
    symbols: &SourceSymbols,
    facts: &FactSet,
) -> Option<NativeObjectSuperTextSelection> {
    symbols.native_object_super_text_selection(expr, lexical, dynamic, &TypeEnv::default(), facts)
}

#[test]
fn implicit_and_qualified_object_roots_publish_real_invocations() {
    let facts = FactSet::default();
    for (source, owner) in [
        ("class C {}", "C"),
        ("class Object {}", "Object"),
        ("class C extends java.lang.Object {}", "C"),
        (
            "class Base {} class Mid extends Base {} class C extends Mid {}",
            "C",
        ),
        ("class String {} class C {}", "C"),
    ] {
        let symbols = symbols(source);
        let call = selected(owner, &symbols, &facts).expect(source);
        assert_eq!(call.declaring_type, "java.lang.Object");
        assert_eq!(call.rust_name, "to_string");
        assert_eq!(
            call.return_type,
            JavaType::Named {
                name: "java.lang.String".into(),
                args: vec![]
            }
        );
        assert!(call.invocation_is_consistent());
        assert_eq!(
            call.invocation.as_ref().unwrap().declaration.java_name,
            "toString"
        );
        assert!(replay(&expression(call), owner, owner, &symbols, &facts).is_some());
    }
}

#[test]
fn source_ancestor_override_wins_but_inherited_body_retains_lexical_owner() {
    let facts = FactSet::default();
    let symbols = symbols(
        "class Base {public String toString(){return super.toString();}} class Child extends Base {public int hashCode(){return 7;}} class Other {}",
    );
    assert!(selected("Child", &symbols, &facts).is_none());
    let expr = expression(selected("Base", &symbols, &facts).unwrap());
    let receipt = replay(&expr, "Base", "Child", &symbols, &facts).unwrap();
    assert_eq!(receipt.lexical_owner, "Base");
    assert_eq!(receipt.dynamic_owner, "Child");
    assert!(replay(&expr, "Base", "Other", &symbols, &facts).is_none());
}

#[test]
fn ordinary_snake_method_and_varargs_overload_do_not_mask_exact_java_member() {
    let facts = FactSet::default();
    for source in [
        "class Base {String to_string(){return null;}} class C extends Base {}",
        "class Base {String toString(Object... ignored){return null;}} class C extends Base {}",
    ] {
        let symbols = symbols(source);
        assert!(selected("C", &symbols, &facts).is_some(), "{source}");
        assert!(
            resolve(
                Some(&Expr::Super),
                "to_string",
                &[],
                &[],
                &[],
                "C",
                &symbols.symbols,
                &TypeEnv::default(),
                &facts
            )
            .is_none()
        );
    }
    let symbols = symbols("class C {}");
    let mut expr = expression(selected("C", &symbols, &facts).unwrap());
    if let Expr::Call { name, .. } = &mut expr {
        *name = "to_string".into();
    }
    assert!(
        replay(&expr, "C", "C", &symbols, &facts).is_some(),
        "internal snake spelling is accepted only with original Java toString receipt"
    );
}

#[test]
fn actual_source_root_and_unknown_external_parent_never_supply_native_authority() {
    let facts = FactSet::default();
    for (source, owner) in [
        (
            "package java.lang; class Object {} class C extends Object {}",
            "C",
        ),
        ("class C extends vendor.Object {}", "C"),
        ("class C extends java.util.ArrayList {}", "C"),
        ("class A extends B {} class B extends A {}", "A"),
        ("interface C {}", "C"),
    ] {
        let symbols = symbols(source);
        assert!(selected(owner, &symbols, &facts).is_none(), "{source}");
    }
    let symbols = symbols(
        "class Object {public String toString(){return null;}} class Local extends Object {} class Native extends java.lang.Object {}",
    );
    assert!(selected("Local", &symbols, &facts).is_none());
    assert!(selected("Native", &symbols, &facts).is_some());
}

#[test]
fn package_binder_and_replacement_backends_veto_lookup_and_replay() {
    let symbols = symbols("class C {}");
    let facts = FactSet::default();
    let expr = expression(selected("C", &symbols, &facts).unwrap());
    let mut env = TypeEnv::default();
    env.insert_type_param_declaration("java", None);
    assert!(
        resolve(
            Some(&Expr::Super),
            "toString",
            &[],
            &[],
            &[],
            "C",
            &symbols.symbols,
            &env,
            &facts
        )
        .is_none()
    );
    assert!(
        symbols
            .native_object_super_text_selection(&expr, "C", "C", &env, &facts)
            .is_none()
    );
    for owner in ["java.lang.Object", "java.lang.String", "C"] {
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: owner.into(),
                rust_type_name: "same::Owner".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            },
        );
        assert!(selected("C", &symbols, &replaced).is_none(), "{owner}");
        assert!(
            replay(&expr, "C", "C", &symbols, &replaced).is_none(),
            "{owner}"
        );
    }
    let mut replaced = facts.clone();
    replaced
        .external_rust_result_facts
        .push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.lang.Object".into()),
            method_name: "toString".into(),
            arg_count: Some(0),
            returns_result: false,
            provenance: FactProvenance::UserOverride,
        });
    assert!(
        selected("C", &symbols, &replaced).is_none(),
        "even same result ABI is replacement authority"
    );
    let mut replaced = facts;
    replaced
        .hierarchy_overrides
        .push(crate::facts::HierarchyOverride {
            type_name: "C".into(),
            strategy: crate::facts::HierarchyStrategy::ConcreteStruct,
            provenance: FactProvenance::UserOverride,
        });
    assert!(replay(&expr, "C", "C", &symbols, &replaced).is_none());
}

#[test]
fn replay_rejects_missing_inconsistent_or_wrong_declaration_receipts() {
    let facts = FactSet::default();
    let symbols = symbols("class C {}");
    let call = selected("C", &symbols, &facts).unwrap();
    let mut missing = call.clone();
    missing.invocation = None;
    let mut wrong_java = call.clone();
    wrong_java
        .invocation
        .as_mut()
        .unwrap()
        .declaration
        .java_name = "to_string".into();
    let mut wrong_return = call.clone();
    wrong_return.return_type = JavaType::Primitive(PrimitiveType::Int);
    let mut wrong_kind = call.clone();
    wrong_kind.kind = CallKind::Static;
    let mut wrong_owner = call.clone();
    wrong_owner.declaring_type = "vendor.Object".into();
    for changed in [missing, wrong_java, wrong_return, wrong_kind, wrong_owner] {
        assert!(replay(&expression(changed), "C", "C", &symbols, &facts).is_none());
    }
    let mut not_super = expression(call.clone());
    if let Expr::Call { receiver, .. } = &mut not_super {
        *receiver = Some(Box::new(Expr::This));
    }
    assert!(replay(&not_super, "C", "C", &symbols, &facts).is_none());
    let cast = Expr::Cast {
        origin: Default::default(),
        ty: JavaType::String,
        expr: Box::new(expression(call)),
    };
    assert!(replay(&cast, "C", "C", &symbols, &facts).is_none());
}

#[test]
fn replay_rechecks_current_parent_override_and_unique_source_identity() {
    let facts = FactSet::default();
    let old = symbols("class Base {} class C extends Base {}");
    let expr = expression(selected("C", &old, &facts).unwrap());
    let changed =
        symbols("class Base {public String toString(){return null;}} class C extends Base {}");
    assert!(replay(&expr, "C", "C", &changed, &facts).is_none());
    let mut duplicate = symbols("class C {}");
    std::sync::Arc::make_mut(&mut duplicate.symbols)
        .original_declaration_conflicts
        .insert("C".into());
    assert!(selected("C", &duplicate, &facts).is_none());
}

#[test]
fn normal_resolver_selects_only_actual_super_text_with_original_java_name() {
    let parsed = crate::parser::parse_java_source(
        "class C {public String toString(){return super.toString();} String to_string(){return \"ordinary\";}} ",
    );
    let result = resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
    let mut selected = 0;
    crate::semantic_analysis::walk_program_exprs(&result.program, &mut |expr| {
        if let Expr::Call {
            receiver: Some(receiver),
            resolved: Some(call),
            ..
        } = expr
            && matches!(receiver.as_ref(), Expr::Super)
        {
            selected += 1;
            assert_eq!(call.declaring_type, "java.lang.Object");
            assert_eq!(
                call.invocation.as_ref().unwrap().declaration.java_name,
                "toString"
            );
            assert!(call.invocation_is_consistent());
        }
    });
    assert_eq!(selected, 1);
}

#[test]
fn receipt_demand_is_separate_from_current_lexical_execution_permission() {
    let facts = FactSet::default();
    let old = symbols("class Base {} class C extends Base {}");
    let expr = expression(selected("C", &old, &facts).unwrap());
    assert!(resolved_native_object_super_text_call(&expr, &facts));
    let changed =
        symbols("class Base {public String toString(){return null;}} class C extends Base {}");
    assert!(
        resolved_native_object_super_text_call(&expr, &facts),
        "storage demand may be conservative; it never grants execution"
    );
    assert!(replay(&expr, "C", "C", &changed, &facts).is_none());
    let mut missing = expr.clone();
    if let Expr::Call {
        resolved: Some(call),
        ..
    } = &mut missing
    {
        call.invocation = None;
    }
    assert!(!resolved_native_object_super_text_call(&missing, &facts));
    let mut ordinary = expr;
    if let Expr::Call {
        resolved: Some(call),
        ..
    } = &mut ordinary
    {
        call.invocation.as_mut().unwrap().declaration.java_name = "to_string".into();
    }
    assert!(!resolved_native_object_super_text_call(&ordinary, &facts));
}
