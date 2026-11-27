use super::*;
fn symbols(source: &str) -> SourceSymbols {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    source_symbols_from_program(&parsed.program)
}
fn selected(owner: &str, symbols: &SourceSymbols, facts: &FactSet) -> Option<ResolvedCall> {
    resolve(
        Some(&Expr::Super),
        "clone",
        &[],
        &[],
        &[],
        owner,
        &symbols.symbols,
        &TypeEnv::default(),
        facts,
    )
}
fn call_expr(call: ResolvedCall) -> Expr {
    Expr::Call { origin: Default::default(),
        receiver: Some(Box::new(Expr::Super)),
        name: "clone".into(),
        args: vec![],
        type_args: vec![],
        resolved: Some(call),
    }
}
#[test]
fn implicit_root_and_source_object_name_select_protected_native_declaration() {
    let facts = FactSet::default();
    for source in [
        "class C implements Cloneable {}",
        "class Object implements Cloneable {}",
    ] {
        let symbols = symbols(source);
        let owner = if source.starts_with("class Object") {
            "Object"
        } else {
            "C"
        };
        let call = selected(owner, &symbols, &facts).expect("implicit JLS native Object root");
        assert_eq!(call.declaring_type, "java.lang.Object");
        assert!(call.invocation.as_ref().unwrap().structurally_valid());
        let receipt = symbols
            .native_object_super_clone_selection(
                &call_expr(call),
                owner,
                owner,
                &TypeEnv::default(),
                &facts,
            )
            .unwrap();
        assert!(receipt.native_cloneable);
    }
}
#[test]
fn source_parent_override_wins_but_inherited_body_keeps_original_lexical_owner() {
    let facts = FactSet::default();
    let symbols = symbols(
        "class Base implements Cloneable {public Base clone(){return null;}} class Child extends Base {}",
    );
    assert!(
        selected("Child", &symbols, &facts).is_none(),
        "Child's super slot is SOURCE Base.clone"
    );
    let call = selected("Base", &symbols, &facts).unwrap();
    let receipt = symbols
        .native_object_super_clone_selection(
            &call_expr(call),
            "Base",
            "Child",
            &TypeEnv::default(),
            &facts,
        )
        .unwrap();
    assert_eq!(receipt.lexical_owner, "Base");
    assert_eq!(receipt.dynamic_owner, "Child");
    assert!(receipt.native_cloneable);
}
#[test]
fn qualified_native_root_is_distinct_from_source_object_parent() {
    let facts = FactSet::default();
    let symbols = symbols(
        "class Object {public Object clone(){return null;}} class Native extends java.lang.Object implements java.lang.Cloneable {} class Local extends Object {}",
    );
    assert!(selected("Native", &symbols, &facts).is_some());
    assert!(selected("Local", &symbols, &facts).is_none());
}
#[test]
fn noncloneable_and_source_cloneable_are_checked_negative_outcomes() {
    let facts = FactSet::default();
    for source in [
        "class C {}",
        "interface Cloneable {} class C implements Cloneable {}",
    ] {
        let symbols = symbols(source);
        let call = selected("C", &symbols, &facts).unwrap();
        let receipt = symbols
            .native_object_super_clone_selection(
                &call_expr(call),
                "C",
                "C",
                &TypeEnv::default(),
                &facts,
            )
            .unwrap();
        assert!(
            !receipt.native_cloneable,
            "SOURCE Cloneable is not native Cloneable"
        );
    }
}
#[test]
fn foreign_native_parent_binder_and_provider_replacement_cannot_grant_intrinsic() {
    let symbols =
        symbols("class C extends java.util.ArrayList {} class Plain implements Cloneable {}");
    let facts = FactSet::default();
    assert!(selected("C", &symbols, &facts).is_none());
    let mut env = TypeEnv::default();
    env.insert_type_param_declaration("java", None);
    assert!(
        resolve(
            Some(&Expr::Super),
            "clone",
            &[],
            &[],
            &[],
            "Plain",
            &symbols.symbols,
            &env,
            &facts
        )
        .is_none()
    );
    let mut facts = facts;
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Object".into(),
            rust_type_name: "replacement::Object".into(),
            reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
    assert!(selected("Plain", &symbols, &facts).is_none());
}
#[test]
fn no_public_clone_catalog_or_cast_wrapped_selector_permission() {
    let symbols = symbols("class C implements Cloneable {}");
    let facts = FactSet::default();
    assert!(
        resolve(
            Some(&Expr::This),
            "clone",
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
    let call = selected("C", &symbols, &facts).unwrap();
    let cast = Expr::Cast { origin: Default::default(),
        ty: JavaType::Named {
            name: "C".into(),
            args: vec![],
        },
        expr: Box::new(call_expr(call)),
    };
    assert!(
        symbols
            .native_object_super_clone_selection(&cast, "C", "C", &TypeEnv::default(), &facts)
            .is_none()
    );
}
#[test]
fn resolver_publishes_native_invocation_only_at_protected_super_site() {
    let parsed = crate::parser::parse_java_source(
        "class C implements Cloneable { Object copy() throws CloneNotSupportedException {return super.clone();} }",
    );
    let resolved = resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let method = resolved.program.types[0]
        .members
        .iter()
        .find_map(|m| match m {
            Member::Method(m) if m.name == "copy" => Some(m),
            _ => None,
        })
        .unwrap();
    let Stmt::Return(Some(Expr::Call {
        resolved: Some(call),
        ..
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("{:?}", method.body)
    };
    assert_eq!(call.declaring_type, "java.lang.Object");
    assert_eq!(
        call.invocation.as_ref().unwrap().declaration.java_name,
        "clone"
    );
    assert!(call.invocation_is_consistent());
}
#[test]
fn source_hierarchy_override_vetoes_replayed_native_selection() {
    let symbols = symbols("class C implements Cloneable {}");
    let mut facts = FactSet::default();
    let call = selected("C", &symbols, &facts).unwrap();
    facts
        .hierarchy_overrides
        .push(crate::facts::HierarchyOverride {
            type_name: "C".into(),
            strategy: crate::facts::HierarchyStrategy::ConcreteStruct,
            provenance: FactProvenance::UserOverride,
        });
    assert!(
        symbols
            .native_object_super_clone_selection(
                &call_expr(call),
                "C",
                "C",
                &TypeEnv::default(),
                &facts
            )
            .is_none()
    );
}
#[test]
fn dynamic_layout_inventory_keeps_empty_ancestors_and_private_field_owners() {
    let symbols = symbols(
        "class Empty implements Cloneable {} class Private extends Empty {private int hidden;} class Leaf extends Private {}",
    );
    let facts = FactSet::default();
    let call = selected("Empty", &symbols, &facts).unwrap();
    let receipt = symbols
        .native_object_super_clone_selection(
            &call_expr(call),
            "Empty",
            "Leaf",
            &TypeEnv::default(),
            &facts,
        )
        .unwrap();
    assert_eq!(
        receipt.dynamic_source_owners,
        vec!["Leaf", "Private", "Empty"]
    );
    assert!(receipt.native_cloneable);
}
#[test]
fn dynamic_layout_inventory_vetoes_ancestor_replacement_and_unknown_native_parent() {
    let symbols = symbols(
        "class Empty implements Cloneable {} class Leaf extends Empty {} class Foreign extends java.util.ArrayList {}",
    );
    let mut facts = FactSet::default();
    assert!(dynamic_source_owners("Foreign", &symbols.symbols, &facts).is_none());
    let call = selected("Empty", &symbols, &facts).unwrap();
    facts
        .hierarchy_overrides
        .push(crate::facts::HierarchyOverride {
            type_name: "Empty".into(),
            strategy: crate::facts::HierarchyStrategy::ConcreteStruct,
            provenance: FactProvenance::UserOverride,
        });
    assert!(
        symbols
            .native_object_super_clone_selection(
                &call_expr(call),
                "Empty",
                "Leaf",
                &TypeEnv::default(),
                &facts
            )
            .is_none()
    );
}
#[test]
fn source_type_position_keeps_value_names_separate_and_traverses_source_prefix() {
    let symbols = symbols("class Host {static class Inner {}} class Other {}");
    let mut env = TypeEnv::default();
    env.insert_local("Other", JavaType::Primitive(PrimitiveType::Int));
    assert_eq!(
        symbols
            .selected_source_type_in_body("Other", "Host", &env)
            .as_deref(),
        Some("Other")
    );
    let prefixes = symbols
        .symbols
        .scoped_type_prefix_bindings("Host", &[])
        .unwrap();
    env.set_scoped_type_prefix_bindings(prefixes);
    assert_eq!(
        symbols
            .selected_source_type_in_body("Host.Inner", "Host", &env)
            .as_deref(),
        Some("Host.Inner")
    );
}
#[test]
fn source_type_position_rejects_binders_and_ambiguous_source_prefix() {
    let symbols = symbols(
        "class Host {static class Inner {}} class Left {static class Pick {}} class Right {static class Pick {}}",
    );
    let mut env = TypeEnv::default();
    env.insert_type_param_declaration("Host", None);
    assert!(
        symbols
            .selected_source_type_in_body("Host.Inner", "Host", &env)
            .is_none()
    );
    let mut env = TypeEnv::default();
    let mut bindings = (*symbols
        .symbols
        .scoped_type_prefix_bindings("Host", &[])
        .unwrap())
    .clone();
    bindings.selected.insert("Host".into(), None);
    env.set_scoped_type_prefix_bindings(std::sync::Arc::new(bindings));
    assert!(
        symbols
            .selected_source_type_in_body("Host.Inner", "Host", &env)
            .is_none()
    );
}
#[test]
fn source_type_position_replays_current_declaration_identity_without_leaf_guessing() {
    let mut symbols = symbols("class Host {} class Other {}");
    let env = TypeEnv::default();
    assert!(
        symbols
            .selected_source_type_in_body("foreign.Other", "Host", &env)
            .is_none()
    );
    let owner = symbols.symbols.source_type_name("Other").to_owned();
    std::sync::Arc::make_mut(&mut symbols.symbols)
        .original_declaration_conflicts
        .insert(owner);
    assert!(
        symbols
            .selected_source_type_in_body("Other", "Host", &env)
            .is_none()
    );
}
