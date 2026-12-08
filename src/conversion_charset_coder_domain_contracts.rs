use super::*;
fn facts() -> FactSet {
    let mut f = crate::stdlib::rust_stdlib_signature_facts();
    f.java_string_identity_representation = true;
    f
}
#[test]
fn builtin_coder_domains_localize_same_owner_but_never_promote_local() {
    let facts = facts();
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        let local = RustSlotShape::for_storage(kind.java_type());
        let mut sync = local.clone();
        sync.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
        let plan = shape_coercion_plan_with_facts(&sync, &local, &facts);
        assert!(
            plan.actual().native_allocation.sync(),
            "canonicalization must retain actual synchronized owner: {plan:?}"
        );
        assert!(
            matches!(plan.dispatch(),DispatchCoercionPolicy::ExternalInto{target_carrier:Some(ty),..} if ty==kind.physical(false)),
            "same owner localization: {plan:?}"
        );
        let upgrade = shape_coercion_plan_with_facts(&local, &sync, &facts);
        assert!(
            !upgrade.unsupported_diagnostics().is_empty(),
            "no local/source Rc Send proof: {upgrade:?}"
        );
    }
}
#[test]
fn builtin_coder_erased_type_tests_cover_both_domains_null_and_checked_receiver_once() {
    let facts = facts();
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        let target = RustSlotShape::for_storage(kind.java_type());
        for optional in [false, true] {
            let mut actual = RustSlotShape::for_storage(if optional {
                crate::types::optional_java_type(crate::parser::parse_hierarchy_type(
                    "java.lang.Object",
                ))
            } else {
                crate::parser::parse_hierarchy_type("java.lang.Object")
            });
            actual.dispatch = DispatchShape::ErasedObject;
            let check = plan_instanceof_check_with_facts(&actual, &target, &facts);
            assert!(
                matches!(&check,InstanceOfCheck::ExternalCapabilityMethod{method,optional:found} if method.ends_with("_is_instance")&&*found==optional),
                "domain-independent Java membership: {check:?}"
            );
            let emitted = crate::emit::emit_expr(&crate::coercion::instanceof_check_projection(
                crate::rust_ir::RustExpr::Raw("checked_receiver()?".into()),
                &check,
            ));
            assert_eq!(
                emitted.matches("checked_receiver()").count(),
                1,
                "{emitted}"
            );
            assert!(emitted.contains("_is_instance"), "{emitted}");
            if optional {
                assert!(
                    emitted.contains("is_some_and"),
                    "null instanceof is false: {emitted}"
                );
            }
        }
        let mut forged = target.clone();
        forged.view = ViewShape::Str;
        assert!(
            native_charset_coder_header(&forged, &crate::types::TypeEnv::default(), &facts)
                .is_none()
        );
        let mut nominal = target.clone();
        nominal.nominal_java_ty = Some(crate::parser::parse_hierarchy_type(
            "foreign.CharsetEncoder",
        ));
        assert!(
            native_charset_coder_header(&nominal, &crate::types::TypeEnv::default(), &facts)
                .is_none()
        );
    }
}
#[test]
fn scoped_charset_access_converts_leaf_and_sync_views_without_object_or_leaf_export() {
    let facts = facts();
    let leaf = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type(
        "java.nio.charset.Charset",
    ));
    let mut local = leaf.clone();
    local.view = ViewShape::NativeCharsetReference(Box::new(
        crate::native_charset_coder_provider::CharsetReferenceWitness::selected(&facts).unwrap(),
    ));
    let mut sync = local.clone();
    sync.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
    for (actual, target, physical) in [
        (&leaf, &local, "JavaLocalCharset"),
        (&leaf, &sync, "JavaSyncCharset"),
        (&sync, &local, "JavaLocalCharset"),
    ] {
        let plan = shape_coercion_plan_with_facts(actual, target, &facts);
        assert!(plan.unsupported_diagnostics().is_empty(), "{plan:?}");
        assert!(
            matches!(plan.dispatch(),DispatchCoercionPolicy::ExternalInto{target_carrier:Some(ty),..}if ty==physical),
            "{plan:?}"
        );
        let emitted = crate::emit::emit_expr(&crate::coercion::apply_shape_coercion_plan(
            crate::rust_ir::RustExpr::Raw("checked_charset()?".into()),
            &plan,
        ));
        assert_eq!(emitted.matches("checked_charset()").count(), 1, "{emitted}");
        assert!(emitted.contains(physical), "{emitted}");
    }
    for (actual, target) in [(&local, &leaf), (&sync, &leaf), (&local, &sync)] {
        assert!(
            !shape_coercion_plan_with_facts(actual, target, &facts)
                .unsupported_diagnostics()
                .is_empty(),
            "no lossy root-to-leaf or Rc-to-Sync conversion"
        );
    }
    let mut object =
        RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.lang.Object"));
    object.dispatch = DispatchShape::ErasedObject;
    assert!(
        !shape_coercion_plan_with_facts(&local, &object, &facts)
            .unsupported_diagnostics()
            .is_empty(),
        "access witness is not complete Object export"
    );
    let mut borrowed = local.clone();
    borrowed.ownership = OwnershipShape::SharedBorrow;
    borrowed.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let plan = shape_coercion_plan_with_facts(&borrowed, &local, &facts);
    assert!(
        matches!(
            plan.ownership(),
            OwnershipCoercionPolicy::RecoverOwnedWithClone { .. }
        ),
        "root is Clone-only, never Copy: {plan:?}"
    );
    let mut nullable = local.clone();
    nullable.java_ty = crate::types::optional_java_type(nullable.java_ty);
    let mut nullable_leaf = leaf.clone();
    nullable_leaf.java_ty = crate::types::optional_java_type(nullable_leaf.java_ty);
    let plan = shape_coercion_plan_with_facts(&nullable_leaf, &nullable, &facts);
    assert!(
        plan.unsupported_diagnostics().is_empty(),
        "nullable root transport {plan:?}"
    );
    let emitted = crate::emit::emit_expr(&crate::coercion::apply_shape_coercion_plan(
        crate::rust_ir::RustExpr::Raw("checked_nullable_charset()?".into()),
        &plan,
    ));
    assert_eq!(
        emitted.matches("checked_nullable_charset()").count(),
        1,
        "{emitted}"
    );
    assert!(emitted.contains("map("), "null remains null: {emitted}");
}
