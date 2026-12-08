use super::*;
fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}
#[test]
fn builtin_coder_original_endpoints_retain_both_domains_without_local_sync_exports() {
    let facts = facts();
    let registry = registries(&facts, true);
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        let recipe = external_original_reference_provider::selected(
            &kind.java_type(),
            &TypeEnv::default(),
            &facts,
        )
        .expect("current coder ABI");
        assert_eq!(recipe.charset_coder().unwrap().kind(), kind);
        assert!(
            inventory_for_emission(&facts, false)
                .iter()
                .all(|r| r.charset_coder().is_none())
        );
        let code = support(recipe, &facts);
        let local = kind.physical(false);
        let sync = kind.physical(true);
        for ty in [local, sync] {
            for endpoint in [
                &registry.local_header,
                &registry.identity,
                &registry.optional_identity,
                &registry.clone,
                &registry.class,
                &registry.text,
                &registry.equals,
                &registry.hash,
            ] {
                assert!(
                    endpoint.contains(&format!("downcast_ref::<{ty}>")),
                    "missing original endpoint {ty}: {endpoint}"
                );
            }
        }
        assert!(
            !registry
                .sync_header
                .contains(&format!("downcast_ref::<{local}>")),
            "local cannot publish synchronized original owner"
        );
        assert!(
            registry
                .sync_header
                .contains(&format!("downcast_ref::<{sync}>"))
        );
        let stem = stem(recipe);
        assert!(code.contains(&format!(
            "pub fn {stem}_sync(original:{sync})->JavaSyncErasedReference"
        )));
        // The entire bound/implementation closure must be movable to shared
        // support. A private child module cannot accompany only its public
        // LocalInput trait through the nominal-item merger.
        assert!(code.contains(&format!("\ntrait {stem}_InputSeal {{}}\n")));
        for forbidden in [
            format!("pub trait {stem}_InputSeal"),
            format!("pub(crate) trait {stem}_InputSeal"),
            format!("mod {stem}_input"),
            format!("{stem}_input::Sealed"),
        ] {
            assert!(!code.contains(&forbidden), "private flat seal: {forbidden}");
        }
        assert_eq!(code.matches(&format!("{stem}_InputSeal for ")).count(), 2);
        for ty in [local, sync] {
            assert!(code.contains(&format!("impl {stem}_InputSeal for {ty} {{}}")));
            assert!(code.contains(&format!("impl {stem}_LocalInput for {ty}")));
        }
        assert!(code.contains(&format!(
            "pub trait {stem}_LocalInput: {stem}_InputSeal"
        )));
        assert!(!code.contains(&format!("pub fn {stem}_sync<T")));
        assert!(!code.contains(&format!(
            "pub fn {stem}_sync(original:{local})"
        )));
        assert!(code.contains(&format!("impl {stem}_LocalInput for {sync}")));
        assert!(
            code.contains(&format!("{stem}_sync(self).local_view()")),
            "sync owner/facets survive local Object transport"
        );
        assert!(
            code.contains("original.java_original_reference().into()"),
            "local cast accepts same synchronized owner"
        );
        assert!(
            !code.contains(&format!("impl JavaReferenceIdentity for {local}")),
            "intrinsic identity must not be duplicated"
        );
        assert!(
            checked_cast_path_for_domain(recipe, &facts, true)
                .unwrap()
                .ends_with("_cast_sync")
        );
        assert!(
            checked_cast_path(recipe, &facts)
                .unwrap()
                .ends_with("_cast")
        );
        let external_original_reference_provider::RuntimeClassPolicy::Finite(classes) =
            recipe.runtime_class_policy()
        else {
            panic!("actual class inventory")
        };
        assert_eq!(classes.len(), 6);
        assert!(classes.iter().all(|class| class.ends_with(
            if kind == crate::native_charset_coder_provider::Kind::Encoder {
                "$Encoder"
            } else {
                "$Decoder"
            }
        )));
    }
}
#[test]
fn builtin_coder_original_membership_requires_current_provider_and_real_namespace() {
    let facts = facts();
    let env = TypeEnv::default();
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        let recipe =
            external_original_reference_provider::selected(&kind.java_type(), &env, &facts)
                .unwrap();
        let mut binder = env.clone();
        binder.insert_type_param_declaration("java", None);
        assert!(
            external_original_reference_provider::selected(&kind.java_type(), &binder, &facts)
                .is_none()
        );
        let mut foreign = env.clone();
        foreign.insert_static_type_alias(kind.short(), &format!("foreign.{}", kind.short()));
        let short = JavaType::Named {
            name: kind.short().into(),
            args: vec![],
        };
        assert!(external_original_reference_provider::selected(&short, &foreign, &facts).is_none());
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: kind.owner().into(),
                rust_type_name: "ReplacementCoder".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        assert!(factory_path(recipe, &replaced, false).is_none());
        assert!(checked_cast_path_for_domain(recipe, &replaced, true).is_none());
        assert!(
            !registries(&replaced, true)
                .local_header
                .contains(&format!("downcast_ref::<{}>", kind.physical(false)))
        );
    }
}
