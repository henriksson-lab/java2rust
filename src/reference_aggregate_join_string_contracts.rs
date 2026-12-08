use super::*;
fn fq() -> JavaType {
    JavaType::Named {
        name: "java.lang.String".into(),
        args: vec![],
    }
}
fn choice(left: Expr, right: Expr) -> Expr {
    Expr::Ternary {
        origin: Default::default(),
        condition: Box::new(Expr::Var("condition".into(), Default::default())),
        then_expr: Box::new(left),
        else_expr: Box::new(right),
    }
}
fn var(name: &str) -> Expr {
    Expr::Var(name.into(), Default::default())
}
fn join(
    left: RustSlotShape,
    right: RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<PlannedJoin> {
    plan(
        &choice(var("left"), var("right")),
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
fn native_string_aggregate_joins_only_scoped_static_immutable_headers() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let mut env = TypeEnv::default();
    env.insert_local("left", JavaType::String);
    env.insert_local("right", fq());
    let left = RustSlotShape::for_storage(JavaType::String);
    for ownership in [
        OwnershipShape::Owned,
        OwnershipShape::SharedBorrow,
        OwnershipShape::MutableBorrow,
    ] {
        let mut right = RustSlotShape::for_storage(crate::types::nullable_java_type(fq()));
        right.ownership = ownership;
        let joined = join(left.clone(), right, &env, &facts)
            .expect("separate static and physical native String proofs");
        assert_eq!(joined.family, Family::NativeString);
        assert!(joined.native_string_owner().is_some());
        assert!(joined.nullable);
        assert_eq!(
            joined.owning_shape.java_ty,
            crate::types::nullable_java_type(JavaType::String)
        );
        assert_eq!(
            crate::slot_render::rust_type_for_slot_with_facts(&joined.owning_shape, &facts),
            RustType::Option(Box::new(RustType::Named("JavaString".into())))
        );
    }
    let mut right = RustSlotShape::for_storage(fq());
    right.dispatch = crate::slot_shape::DispatchShape::ErasedObject;
    assert!(join(left.clone(), right, &env, &facts).is_none());
    let mut erased = RustSlotShape::for_storage(fq());
    erased.view = ViewShape::ErasedObjectView;
    assert!(join(left.clone(), erased, &env, &facts).is_none());
    let mut changed = facts.clone();
    changed
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(),
            rust_type_name: "OtherString".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(join(
        left.clone(),
        RustSlotShape::for_storage(fq()),
        &env,
        &changed
    )
    .is_none());
    for binder in ["java", "java.lang.String"] {
        let mut changed = env.clone();
        changed.insert_type_param_declaration(binder, None);
        assert!(join(
            left.clone(),
            RustSlotShape::for_storage(fq()),
            &changed,
            &facts
        )
        .is_none());
    }
    let mut changed = env.clone();
    changed.insert_static_type_alias("java", "foreign.java");
    assert!(join(
        left.clone(),
        RustSlotShape::for_storage(fq()),
        &changed,
        &facts
    )
    .is_none());
    let mut source = facts.clone();
    let mut row = source.type_capability_overrides[0].clone();
    row.type_name = "java.lang.String".into();
    row.provenance = crate::facts::FactProvenance::ParsedSource;
    source.type_capability_overrides.push(row);
    assert!(join(
        left.clone(),
        RustSlotShape::for_storage(fq()),
        &env,
        &source
    )
    .is_none());
}
#[test]
fn native_string_aggregate_keeps_typed_null_and_object_cast_boundaries() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let env = TypeEnv::default();
    let reps = RepresentationPlan::default();
    let string = Expr::Literal(Literal::String("value".into()));
    let raw = choice(string.clone(), Expr::Literal(Literal::Null));
    let joined = plan(&raw, &env, &facts, &reps, |_| {
        Some(RustSlotShape::for_storage(JavaType::String))
    })
    .unwrap();
    assert_eq!(joined.family, Family::NativeString);
    assert!(joined.nullable);
    for ty in [fq(), crate::parser::parse_type("java.lang.Object")] {
        let null = Expr::Cast {
            origin: Default::default(),
            ty: ty.clone(),
            expr: Box::new(Expr::Literal(Literal::Null)),
        };
        let expr = choice(string.clone(), null);
        let joined = plan(&expr, &env, &facts, &reps, |leaf| {
            Some(if matches!(leaf, Expr::Cast { .. }) {
                RustSlotShape::for_storage(crate::types::nullable_java_type(ty.clone()))
            } else {
                RustSlotShape::for_storage(JavaType::String)
            })
        });
        assert_eq!(
            joined.is_some(),
            ty == fq(),
            "typed null must independently prove its declared target"
        );
    }
    let outer = Expr::Cast {
        origin: Default::default(),
        ty: crate::parser::parse_type("java.lang.Object"),
        expr: Box::new(raw),
    };
    assert!(plan(&outer, &env, &facts, &reps, |_| Some(
        RustSlotShape::for_storage(JavaType::String)
    ))
    .is_none());
    assert!(plan(
        &choice(Expr::Literal(Literal::Null), Expr::Literal(Literal::Null)),
        &env,
        &facts,
        &reps,
        |_| None
    )
    .is_none());
}
