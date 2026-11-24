use super::*;
fn class(marker: JavaType) -> RustSlotShape {
    RustSlotShape::for_storage(JavaType::Named {
        name: "java.lang.Class".into(),
        args: vec![marker],
    })
}
fn choice() -> Expr {
    Expr::Ternary {
        origin: Default::default(),
        condition: Box::new(Expr::Var("condition".into(), Default::default())),
        then_expr: Box::new(Expr::Var("left".into(), Default::default())),
        else_expr: Box::new(Expr::Var("right".into(), Default::default())),
    }
}
fn run(
    left: RustSlotShape,
    right: RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<PlannedJoin> {
    plan(
        &choice(),
        env,
        facts,
        &RepresentationPlan::default(),
        |expr| match expr {
            Expr::Var(name, _) if name == "left" => Some(left.clone()),
            Expr::Var(name, _) if name == "right" => Some(right.clone()),
            _ => None,
        },
    )
}
#[test]
fn phantom_markers_join_at_owned_unit_and_union_nullable() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let env = TypeEnv::default();
    let left = class(JavaType::String);
    let mut right = class(JavaType::Wildcard(None));
    right.java_ty = crate::types::nullable_java_type(right.java_ty);
    let joined = run(left, right, &env, &facts).expect("positive independent headers");
    assert_eq!(joined.family, Family::NativeClass);
    assert!(joined.nullable);
    assert!(
        matches!(crate::types::without_nullable(&joined.owning_shape.java_ty),JavaType::Named{args,..}if args==&vec![JavaType::Wildcard(None)])
    );
}
#[test]
fn no_class_or_invalid_physical_leaf_cannot_mint_join() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let env = TypeEnv::default();
    let object = RustSlotShape::for_storage(JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    });
    assert!(run(object.clone(), object, &env, &facts).is_none());
    let good = class(JavaType::String);
    let mut bad = good.clone();
    bad.view = ViewShape::ErasedObjectView;
    assert!(run(good.clone(), bad, &env, &facts).is_none());
    let mut bad = good.clone();
    bad.java_ty = JavaType::Named {
        name: "foreign.Class".into(),
        args: vec![],
    };
    assert!(run(good.clone(), bad, &env, &facts).is_none());
    let mut bound = env.clone();
    bound.insert_type_param_declaration("java", None);
    assert!(run(good.clone(), good, &bound, &facts).is_none());
}
#[test]
fn object_join_requires_current_carrier_and_carrier_loan() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let env = TypeEnv::default();
    let class = class(JavaType::String);
    let mut object =
        RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        }));
    object.ownership = OwnershipShape::SharedBorrow;
    object.borrow_target = BorrowTarget::Carrier;
    assert_eq!(
        run(class.clone(), object.clone(), &env, &facts)
            .expect("outer optional carrier loan")
            .family,
        Family::DefaultObject
    );
    object.borrow_target = BorrowTarget::Payload;
    assert!(run(class, object, &env, &facts).is_none());
}
#[test]
fn replacement_mapping_and_lexical_object_are_not_native_permissions() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    let env = TypeEnv::default();
    let class = class(JavaType::String);
    let object = RustSlotShape::for_storage(JavaType::Named {
        name: "Object".into(),
        args: vec![],
    });
    let mut shadow = env.clone();
    shadow.insert_type_param_declaration("Object", None);
    assert!(run(class.clone(), object, &shadow, &facts).is_none());
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Class".into(),
            rust_type_name: "JavaClass".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(run(class.clone(), class, &env, &facts).is_none());
}
#[test]
fn canonical_nullable_object_domains_are_explicit_and_mixed_modes_decline() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let env = TypeEnv::default();
    let class = class(JavaType::String);
    let mut local = RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    }));
    local.erased_reference_storage.require_canonical_at(&[]);
    assert_eq!(
        run(class.clone(), local.clone(), &env, &facts)
            .unwrap()
            .family,
        Family::DefaultObject
    );
    let mut sync = local.clone();
    sync.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
    assert!(run(class.clone(), sync.clone(), &env, &facts).is_some());
    let expr = Expr::Ternary {
        origin: Default::default(),
        condition: Box::new(Expr::Var("c".into(), Default::default())),
        then_expr: Box::new(choice()),
        else_expr: Box::new(Expr::Var("sync".into(), Default::default())),
    };
    assert!(
        plan(
            &expr,
            &env,
            &facts,
            &RepresentationPlan::default(),
            |leaf| match leaf {
                Expr::Var(name, _) if name == "left" => Some(class.clone()),
                Expr::Var(name, _) if name == "right" => Some(local.clone()),
                _ => Some(sync.clone()),
            }
        )
        .is_none()
    );
}
#[test]
fn explicit_null_is_union_and_source_owners_do_not_borrow_native_class_or_object() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let env = TypeEnv::default();
    let expr = Expr::Ternary {
        origin: Default::default(),
        condition: Box::new(Expr::Var("c".into(), Default::default())),
        then_expr: Box::new(Expr::Var("token".into(), Default::default())),
        else_expr: Box::new(Expr::Literal(Literal::Null)),
    };
    assert!(
        plan(&expr, &env, &facts, &RepresentationPlan::default(), |_| {
            Some(class(JavaType::String))
        })
        .unwrap()
        .nullable
    );
    for name in ["Class", "Object"] {
        let mut source = facts.clone();
        let mut row = source.type_capability_overrides[0].clone();
        row.type_name = name.into();
        row.provenance = crate::facts::FactProvenance::ParsedSource;
        source.type_capability_overrides.push(row);
        let forged = RustSlotShape::for_storage(JavaType::Named {
            name: name.into(),
            args: vec![],
        });
        assert!(run(class(JavaType::String), forged, &env, &source).is_none());
    }
}
#[test]
fn expression_shape_publishes_same_join_instead_of_unknown_common_type() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let reps = RepresentationPlan::default();
    let mut env = crate::expr_shape::ShapeEnv::new();
    env.insert_local_shape("left", class(JavaType::String));
    let mut right = class(JavaType::Wildcard(None));
    right.java_ty = crate::types::nullable_java_type(right.java_ty);
    env.insert_local_shape("right", right);
    let shape = crate::expr_shape::infer_expr_shape_with_context(
        &choice(),
        &env,
        crate::expr_shape::ExprShapeContext::new(None, Some(&reps), Some(&facts)),
    );
    assert!(shape.optional_element_type().is_some());
    assert!(
        crate::native_class_header::physical_in_env(&shape, env.type_env(), &facts, &reps)
            .is_some()
    );
}
