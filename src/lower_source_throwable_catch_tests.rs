use super::*;

fn catch(types: &[&str], name: &str) -> CatchClause {
    CatchClause {
            origin: Default::default(),
        types: types
            .iter()
            .map(|ty| crate::parser::parse_hierarchy_type(ty))
            .collect(),
        source_name: name.into(),
        name: name.into(),
        body: Block::default(),
        binding: Some(crate::binding_id::BindingId::new(
            crate::binding_id::BindingKind::CatchParam,
            name,
            3,
        )),
    }
}

#[test]
fn native_catches_preserve_java_type_and_unproved_catches_keep_legacy_completion_binding() {
    let ctx = super::super::generic_return_carrier_contracts::prepared(
        "class SourceFault extends Exception {} class P { static int run(){return 0;} }",
    );
    for clause in [
        catch(&["Exception"], "caught"),
        catch(&["SourceFault"], "source"),
        catch(&["IOException", "IllegalArgumentException"], "multi"),
    ] {
        assert!(
            clause
                .types
                .iter()
                .all(|ty| !source_throwable::authenticated(ty, ctx)),
            "this harness intentionally has no original TYPE authority"
        );
        let entry = prepare(&clause, &ShapeEnv::new(), ctx);
        assert_eq!(entry.runtime_name, clause.name);
        assert!(entry.prefix.is_empty());
        assert_eq!(
            entry.body_env.binding_id(&clause.source_name),
            clause.binding.as_ref()
        );
        assert_eq!(
            entry.body_env.local_type(&clause.source_name),
            Some(&if clause.types == [crate::parser::parse_hierarchy_type("Exception")] {
                crate::parser::parse_hierarchy_type("Exception")
            } else { JavaType::Named {
                name: "JavaException".into(),
                args: vec![]
            } })
        );
        let body = vec![RustStmt::Return(None)];
        assert_eq!(
            entry.prefix_body(body.clone()),
            body,
            "native body IR/output unchanged"
        );
    }
}

#[test]
fn native_catch_identity_retains_header_against_nullable_field_and_null() {
    let ctx = super::super::generic_return_carrier_contracts::prepared(
        "class P { static Throwable original; static boolean run(){ try { throw new Exception(); } catch(Exception expected) { return expected != original; } } }",
    );
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let Stmt::Try { catches, .. } = &method.body.as_ref().unwrap().statements[0] else { panic!("actual try"); };
    let clause = &catches[0];
    let entry = prepare(clause, &env, ctx);
    let actual = entry.body_env.local_shape(&clause.source_name).unwrap();
    assert_eq!(actual.java_ty, clause.types[0]);
    assert!(actual.optional_element_type().is_none(), "matched exception is nonnull");
    assert_eq!(rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations), RustType::Named("JavaException".into()));
    let Stmt::Return(Some(Expr::Binary { left, right, .. })) = &clause.body.statements[0] else { panic!("actual comparison"); };
    assert!(physical_call_value_shape(right, &entry.body_env, ctx).optional_element_type().is_some(), "static field retains its nullable shell");
    for peer in [right.as_ref().clone(), Expr::Literal(Literal::Null)] {
        let comparison = super::super::reference_identity::lower(BinaryOp::Ne, left, &peer, &entry.body_env, ctx, &ExprRefinements::default()).expect("native catch reference identity");
        let output = emit::emit_expr(&comparison);
        assert!(output.contains("java_reference_equals") && output.contains("JavaException as std::clone::Clone"), "{output}");
    }
}

#[test]
fn native_catch_transport_rejects_source_shadow_and_replacement_backend() {
    let source = "class Exception extends java.lang.Exception {} class P {static boolean run(){try{throw new Exception();}catch(Exception caught){return caught != null;}}}";
    let ctx = super::super::generic_return_carrier_contracts::prepared(source);
    let Stmt::Try { catches, .. } = &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0] else { panic!("actual SOURCE catch"); };
    let entry = prepare(&catches[0], &ShapeEnv::new(), ctx);
    assert_eq!(entry.body_env.local_type(&catches[0].source_name), Some(&crate::parser::parse_hierarchy_type("JavaException")), "SOURCE declaration cannot acquire native identity from its base");

    let mut facts = FactSet::default();
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Exception".into(), rust_type_name: "foreign::Exception".into(), reference_identity_method: None,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
    let ctx = super::super::generic_return_carrier_contracts::prepared_with_facts(
        "class P {static boolean run(){try{throw new java.lang.Exception();}catch(java.lang.Exception caught){return caught != null;}}}", &facts,
    );
    let Stmt::Try { catches, .. } = &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0] else { panic!("actual mapped catch"); };
    let entry = prepare(&catches[0], &ShapeEnv::new(), ctx);
    assert_eq!(entry.body_env.local_type(&catches[0].source_name), Some(&crate::parser::parse_hierarchy_type("JavaException")), "replacement ABI owns its reference protocol");
}

#[test]
fn catch_shape_binding_preserves_source_type_physical_header_and_catch_binding_id() {
    let mut env = ShapeEnv::new();
    let java = crate::parser::parse_hierarchy_type("SourceFault");
    let mut physical = RustSlotShape::for_storage(java.clone());
    physical.dispatch = DispatchShape::ClosedEnum {
        enum_name: "SourceFaultValue".into(),
    };
    physical.ownership = OwnershipShape::Owned;
    let binding =
        crate::binding_id::BindingId::new(crate::binding_id::BindingKind::CatchParam, "type", 9);
    env.insert_catch_param_shape_with_access_name_java_type_and_binding(
        "type",
        "r#type",
        physical.clone(),
        java.clone(),
        Some(binding.clone()),
    );
    assert_eq!(env.local_type("type"), Some(&java));
    assert_eq!(env.local_shape("type"), Some(&physical));
    assert_eq!(env.binding_id("type"), Some(&binding));
    assert_eq!(env.binding_id("r#type"), Some(&binding));
    assert_eq!(env.binding_access_name("type"),Some("r#type"));
    let mut missing_id = ShapeEnv::new();
    missing_id.insert_catch_param_shape_with_access_name_java_type_and_binding(
        "caught", "caught", physical, java, None,
    );
    assert_eq!(
        missing_id.binding_id("caught").unwrap().kind(),
        crate::binding_id::BindingKind::CatchParam
    );
    let mut raw_missing_id=ShapeEnv::new();
    raw_missing_id.insert_catch_param_shape_with_access_name_java_type_and_binding(
        "type","r#type",RustSlotShape::for_storage(JavaType::String),JavaType::String,None);
    assert_eq!(raw_missing_id.binding_id("type"),raw_missing_id.binding_id("r#type"));
    assert_eq!(raw_missing_id.binding_id("r#type").unwrap().kind(),crate::binding_id::BindingKind::CatchParam);
    let mut conflict=ShapeEnv::new();
    let unrelated=crate::binding_id::BindingId::new(crate::binding_id::BindingKind::Local,"unrelated",0);
    conflict.insert_local_shape_with_java_type_and_binding("r#type",RustSlotShape::for_storage(JavaType::String),JavaType::String,Some(unrelated.clone()));
    conflict.insert_catch_param_shape_with_access_name_java_type_and_binding(
        "type","r#type",RustSlotShape::for_storage(JavaType::String),JavaType::String,Some(binding.clone()));
    assert_eq!(conflict.binding_id("type"),Some(&binding));
    assert_eq!(conflict.binding_id("r#type"),Some(&unrelated),"do not steal a distinct existing binding");
}

#[test]
fn source_throwable_catch_recovers_typed_owner_and_rejects_unproved_multicatch_join() {
    let ctx = source_throwable::contracts::prepared(
        "final class SourceFault extends Exception { SourceFault(){super(\"source\");} } class P { static int run(){try{throw new SourceFault();}catch(SourceFault __java_caught_original_throwable){return 1;}} }",
    );
    let Stmt::Try { catches, .. } = &ctx
        .current_method_decl
        .unwrap()
        .body
        .as_ref()
        .unwrap()
        .statements[0]
    else {
        panic!("actual prepared Java catch")
    };
    let clause = &catches[0];
    let target = crate::types::without_nullable(&clause.types[0]);
    assert!(source_throwable::authenticated(target, ctx));
    let expected =
        source_throwable::recovery_shape(target, ctx).expect("actual final Sync SOURCE header");
    let entry = prepare(clause, &ShapeEnv::new(), ctx);
    assert_ne!(
        entry.runtime_name, clause.name,
        "runtime temporary must also avoid the catch variable itself"
    );
    assert_eq!(
        entry.body_env.binding_id(&clause.source_name),
        clause.binding.as_ref()
    );
    assert_eq!(
        entry.body_env.local_shape(&clause.source_name),
        Some(&expected)
    );
    assert_eq!(entry.body_env.local_type(&clause.source_name), Some(target));
    let [
        RustStmt::Let {
            name,
            ty: Some(ty),
            value: Some(value),
            ..
        },
    ] = entry.prefix.as_slice()
    else {
        panic!("one owning entry recovery")
    };
    assert_eq!(name, &clause.name);
    assert_eq!(
        ty,
        &rust_type_for_slot_with_facts_and_representations(
            &expected,
            ctx.facts,
            ctx.representations
        )
    );
    assert!(
        ctx.render_runtime_expr(value)
            .text()
            .contains("authenticated SOURCE Throwable owner after catch guard")
    );
    let mut multi = clause.clone();
    multi
        .types
        .push(crate::parser::parse_hierarchy_type("IOException"));
    let rejected = prepare(&multi, &ShapeEnv::new(), ctx);
    assert_eq!(rejected.runtime_name, multi.name);
    let [RustStmt::Expr(diagnostic)] = rejected.prefix.as_slice() else {
        panic!("explicit missing-LUB diagnostic")
    };
    assert!(
        ctx.render_runtime_expr(diagnostic)
            .text()
            .contains("multicatch requires a current Java LUB")
    );
    assert_eq!(
        rejected.body_env.local_type(&multi.source_name),
        Some(&JavaType::Named {
            name: "JavaException".into(),
            args: vec![]
        })
    );
}
