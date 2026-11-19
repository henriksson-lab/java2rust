use super::*;

fn facts() -> FactSet {
    let parsed=crate::external_packs::parse_external_pack_manifest(include_str!("../runtime/java-math/manifests/big-integer.facts"));
    assert!(!parsed.diagnostics().has_errors(),"{:?}",parsed.diagnostics());
    parsed.into_parts().0
}

#[test]
fn selected_complete_inventory_drives_all_provider_endpoints() {
    let facts=facts();
    let recipes=inventory(&facts);
    assert_eq!(recipes.len(),2);
    let registry=registries(&facts);
    for recipe in recipes {
        let ty=recipe.physical_owner();
        for arm in [&registry.local_header,&registry.sync_header,&registry.identity,&registry.optional_identity,&registry.clone,&registry.class,&registry.text,&registry.checked_text,&registry.equals,&registry.hash] {
            assert!(arm.contains(&format!("downcast_ref::<{ty}>")),"missing exact native endpoint: {arm}");
        }
        let code=support(recipe,&facts);
        assert!(code.contains("::from_unprojected_source_reference(original)"),"factory must not reenter known-header recovery");
        assert!(code.contains("JavaSyncNumberProjection::<JavaLocalNumber>"));
        assert!(code.contains("JavaSyncNumberProjection::<JavaSyncNumber>"));
        assert!(code.contains("with_source_interface_projection::<JavaLocalNumber"));
        assert!(code.contains("with_source_interface_projection::<JavaSyncNumber"));
        assert!(code.contains("number_original_reference_borrow(&self)"));
        assert!(!code.contains(".unwrap_or(false)"));
        assert!(factory_path(recipe,&facts,false).is_some());
        assert!(factory_path(recipe,&facts,true).is_some());
        assert!(checked_cast_path(recipe,&facts).is_some());
        assert!(code.contains("return Ok(original.java_original_reference())"),"checked casts must use the selected original-owner export");
    }
}

#[test]
fn conflicting_logical_owners_of_same_physical_type_emit_no_impls() {
    let mut facts=facts();
    let decimal=facts.external_original_reference_provider_facts.iter_mut().find(|fact|fact.type_name=="java.math.BigDecimal").unwrap();
    decimal.rust_type_name="BigInteger".into();
    for mapping in &mut facts.external_crate_type_mapping_facts {
        if mapping.type_name=="java.math.BigDecimal" {mapping.rust_type_name="BigInteger".into();}
    }
    // Both mappings are individually selected; only the shared physical
    // endpoint inventory can detect this cross-owner conflict.
    let env=TypeEnv::default();
    for owner in ["java.math.BigDecimal","java.math.BigInteger"] {
        let recipe=external_original_reference_provider::selected(&JavaType::Named{name:owner.into(),args:vec![]},&env,&facts).unwrap();
        assert!(factory_path(recipe,&facts,false).is_none());
        assert!(checked_cast_path(recipe,&facts).is_none());
    }
    assert!(inventory(&facts).is_empty());
    assert!(support_items(&facts).is_empty());
    assert!(registries(&facts).identity.is_empty());
}

#[test]
fn absent_sync_and_number_exports_do_not_acquire_extra_facets() {
    let mut facts=facts();
    for fact in &mut facts.external_original_reference_provider_facts {fact.sync_original=None;fact.number=None;}
    for recipe in inventory(&facts) {
        let code=support(recipe,&facts);
        assert!(factory_path(recipe,&facts,false).is_some());
        assert!(factory_path(recipe,&facts,true).is_none());
        assert!(!code.contains("impl JavaNumberAccess"));
        assert!(!code.contains("NumberProjection"));
        assert!(!code.contains("JavaSyncErasedReference"));
        assert!(!code.contains("certified_non_number"));
        assert!(code.contains("with_java_canonical_object_equals_projection"));
    }
    assert!(registries(&facts).sync_header.is_empty());
}

#[test]
fn replaced_mapping_cannot_publish_old_factory_or_legacy_registry() {
    let facts=facts();
    let recipe=inventory(&facts).into_iter().find(|recipe|recipe.owner()=="java.math.BigInteger").unwrap();
    let mut changed=facts.clone();
    for row in &mut changed.external_library_packs {
        if row.pack_name==recipe.pack().pack_name {row.rust_target=Some("replacement_provider".into());}
    }
    assert!(factory_path(recipe,&changed,false).is_none());
    assert!(checked_cast_path(recipe,&changed).is_none());
    assert!(!registries(&changed).identity.contains("java_math_runtime::BigInteger"));
}
