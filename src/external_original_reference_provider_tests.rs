use super::*;
const PACK: &str = "external-pack jdk.big_integer java.math.BigInteger rust-crate-mapping mapped target=java_math_runtime rust-type=BigInteger string-abi=utf16 reference-identity=java_identity_eq\n";
const ABI: &str = "external-pack-original-reference jdk.big_integer java.math.BigInteger target=java_math_runtime rust-type=BigInteger string-abi=utf16 original=java_original_reference identity=java_reference_identity equals=java_object_equals hash=java_object_hash_code text=java_object_to_string_utf16 class=java_original_class_name parents=java_original_class_parents sync-original=java_sync_original_reference\n";
fn facts() -> FactSet {
    let parsed = crate::external_packs::parse_external_pack_manifest(&format!("{PACK}{ABI}"));
    assert!(
        !parsed.diagnostics().has_errors(),
        "{:?}",
        parsed.diagnostics()
    );
    parsed.into_parts().0
}
fn ty(name: &str) -> JavaType {
    crate::parser::parse_hierarchy_type(name)
}
#[test]
fn complete_manifest_exports_bind_current_provider_and_survive_equal_merges() {
    let mut facts = facts();
    let env = TypeEnv::default();
    for owner in ["java.math.BigInteger", "BigInteger"] {
        let receipt = selected(&ty(owner), &env, &facts).expect("explicit complete selected ABI");
        assert_eq!(receipt.physical_owner(), "java_math_runtime::BigInteger");
        assert_eq!(receipt.owner(), "java.math.BigInteger");
        assert_eq!(
            receipt.operations().sync_original.as_deref(),
            Some("java_sync_original_reference")
        );
        assert!(receipt.current(&ty(owner), &env, &facts));
    }
    facts.extend_from(facts.clone());
    assert!(
        selected(&ty("BigInteger"), &env, &facts).is_some(),
        "equal merged evidence is one contract"
    );
    let nullable = crate::types::nullable_java_type(ty("java.math.BigInteger"));
    assert!(
        selected(&nullable, &env, &facts).is_some(),
        "nullable shell is not a new owning operation"
    );
}
#[test]
fn clone_comparator_or_incomplete_exports_never_supply_a_factory() {
    let parsed = crate::external_packs::parse_external_pack_manifest(PACK);
    assert!(selected(&ty("BigInteger"), &TypeEnv::default(), parsed.facts()).is_none());
    for broken in [
        ABI.replace(" hash=java_object_hash_code", ""),
        ABI.replace("sync-original=java_sync_original_reference", "sync=true"),
        ABI.replace("identity=java_reference_identity", "identity=bad::method"),
        ABI.replace("string-abi=utf16", "string-abi=utf8"),
        format!("{} identity=another", ABI.trim()),
        ABI.replace("target=java_math_runtime", "target=bad::<path>"),
    ] {
        let parsed =
            crate::external_packs::parse_external_pack_manifest(&format!("{PACK}{broken}"));
        assert!(parsed.diagnostics().has_errors(), "{broken}");
        assert!(
            parsed
                .facts()
                .external_original_reference_provider_facts
                .is_empty()
        );
    }
    let parsed = crate::external_packs::parse_external_pack_manifest(&format!(
        "{PACK}{}",
        ABI.replace(
            "sync-original=java_sync_original_reference",
            "sync-original=none"
        )
    ));
    assert!(
        selected(&ty("BigInteger"), &TypeEnv::default(), parsed.facts())
            .unwrap()
            .operations()
            .sync_original
            .is_none()
    );
}
#[test]
fn replacement_mapping_pack_abi_and_conflicting_exports_invalidate_old_receipt() {
    let original = facts();
    let env = TypeEnv::default();
    let receipt = selected(&ty("BigInteger"), &env, &original).unwrap();
    for variant in 0..6 {
        let mut changed = original.clone();
        match variant {
            0 => {
                let mut row = changed.external_crate_type_mapping_facts[0].clone();
                row.provenance = FactProvenance::UserOverride;
                changed.external_crate_type_mapping_facts.push(row);
            }
            1 => changed.external_library_packs[0].rust_target = Some("replacement".into()),
            2 => changed.external_library_packs[0].string_abi = ExternalStringAbi::Utf8,
            3 => {
                let mut row = changed.external_original_reference_provider_facts[0].clone();
                row.identity = "other_identity".into();
                changed.external_original_reference_provider_facts.push(row);
            }
            4 => changed.external_original_reference_provider_facts[0]
                .hash
                .clear(),
            _ => {
                changed.external_original_reference_provider_facts[0].pack_name =
                    "other.pack".into()
            }
        }
        assert!(
            selected(&ty("BigInteger"), &env, &changed).is_none(),
            "variant {variant}"
        );
        assert!(!receipt.current(&ty("BigInteger"), &env, &changed));
    }
}
#[test]
fn source_foreign_binder_and_type_alias_selection_do_not_inherit_native_exports() {
    let facts = facts();
    let env = TypeEnv::default();
    for owner in [
        "foreign.BigInteger",
        "java.math.BigDecimal",
        "BigInteger<String>",
    ] {
        assert!(selected(&ty(owner), &env, &facts).is_none(), "{owner}");
    }
    let mut binder = TypeEnv::default();
    binder.insert_type_param_declaration("BigInteger", None);
    assert!(selected(&ty("BigInteger"), &binder, &facts).is_none());
    let mut alias = TypeEnv::default();
    alias.insert_static_type_alias("BI", "java.math.BigInteger");
    assert!(selected(&ty("BI"), &alias, &facts).is_some());
    alias.insert_static_type_alias("BigInteger", "foreign.BigInteger");
    assert!(selected(&ty("BigInteger"), &alias, &facts).is_none());
    let mut changed = facts.clone();
    changed
        .hierarchy_overrides
        .push(crate::facts::HierarchyOverride {
            type_name: "BigInteger".into(),
            strategy: crate::facts::HierarchyStrategy::ConcreteStruct,
            provenance: FactProvenance::ParsedSource,
        });
    assert!(selected(&ty("BigInteger"), &env, &changed).is_none());
}
#[test]
fn bundled_bigmath_declares_exactly_two_complete_original_header_contracts() {
    let parsed = crate::external_packs::parse_external_pack_manifest(include_str!(
        "../runtime/java-math/manifests/big-integer.facts"
    ));
    assert!(
        !parsed.diagnostics().has_errors(),
        "{:?}",
        parsed.diagnostics()
    );
    assert_eq!(
        parsed
            .facts()
            .external_original_reference_provider_facts
            .len(),
        2
    );
    for owner in ["java.math.BigInteger", "java.math.BigDecimal"] {
        assert!(
            selected(&ty(owner), &TypeEnv::default(), parsed.facts()).is_some(),
            "{owner}"
        );
    }
}

#[test]
fn number_invocation_is_an_independent_all_four_operations_facet() {
    let env = TypeEnv::default();
    let base = facts();
    assert!(
        selected(&ty("BigInteger"), &env, &base)
            .unwrap()
            .operations()
            .number
            .is_none(),
        "class/parents operations do not infer Number invocation or negative membership"
    );
    let all = "number-int=java_number_int_value number-long=java_number_long_value number-float=java_number_float_value number-double=java_number_double_value";
    let parsed = crate::external_packs::parse_external_pack_manifest(&format!(
        "{PACK}{} {all}\n",
        ABI.trim()
    ));
    assert!(
        !parsed.diagnostics().has_errors(),
        "{:?}",
        parsed.diagnostics()
    );
    let number = selected(&ty("BigInteger"), &env, parsed.facts())
        .unwrap()
        .operations()
        .number
        .unwrap();
    assert_eq!(
        (&number.int, &number.long, &number.float, &number.double),
        (
            &"java_number_int_value".to_string(),
            &"java_number_long_value".to_string(),
            &"java_number_float_value".to_string(),
            &"java_number_double_value".to_string()
        )
    );
    for partial in [
        "number-int=java_number_int_value",
        "number-int=int_value number-long=long_value",
        "number-int=int_value number-long=long_value number-float=float_value",
        "number-int=int_value number-long=long_value number-float=float_value number-double=bad::method",
    ] {
        let parsed = crate::external_packs::parse_external_pack_manifest(&format!(
            "{PACK}{} {partial}\n",
            ABI.trim()
        ));
        assert!(parsed.diagnostics().has_errors(), "{partial}");
        assert!(
            parsed
                .facts()
                .external_original_reference_provider_facts
                .is_empty()
        );
    }
    let before = selected(&ty("BigInteger"), &env, parsed.facts()).unwrap();
    let mut changed = parsed.facts().clone();
    changed.external_original_reference_provider_facts[0]
        .number
        .as_mut()
        .unwrap()
        .float = "different_float".into();
    assert!(
        !before.current(&ty("BigInteger"), &env, &changed),
        "Number operation mutation invalidates prior recipe"
    );
}

#[test]
fn exact_big_integer_header_contract_does_not_require_or_claim_java_finality() {
    let parsed = crate::external_packs::parse_external_pack_manifest(include_str!(
        "../runtime/java-math/manifests/big-integer.facts"
    ));
    let capability = parsed
        .facts()
        .type_capability_overrides
        .iter()
        .find(|row| row.type_name == "java.math.BigInteger")
        .unwrap();
    assert_eq!(
        capability.final_type,
        Some(false),
        "JDK BigInteger is extensible"
    );
    let receipt = selected(
        &ty("java.math.BigInteger"),
        &TypeEnv::default(),
        parsed.facts(),
    )
    .unwrap();
    assert_eq!(receipt.operations().class, "java_original_class_name");
    assert_eq!(receipt.operations().parents, "java_original_class_parents");
    assert!(
        selected(
            &ty("SomeBigIntegerSubclass"),
            &TypeEnv::default(),
            parsed.facts()
        )
        .is_none(),
        "exact provider header exports cannot be inherited by nominal SOURCE subclasses"
    );
}

fn native_file_facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}
#[test]
fn default_native_file_uses_finite_current_abi_without_external_pack_metadata() {
    let facts = native_file_facts();
    let env = TypeEnv::default();
    let recipe =
        selected(&ty("java.io.File"), &env, &facts).expect("current builtin File descriptor");
    assert!(recipe.is_default_native_file());
    assert_eq!(recipe.physical_owner(), "File");
    assert!(recipe.pack().is_none() && recipe.mapping().is_none());
    assert_eq!(recipe.operations().text_kind, TextKind::LogicalStringHeader);
    assert_eq!(recipe.operations().text, "java_object_to_string");
    assert!(recipe.operations().number.is_none());
    assert!(recipe.operations().sync_original.is_some());
    assert!(recipe.current(&ty("java.io.File"), &env, &facts));
    assert!(selected(&ty("foreign.File"), &env, &facts).is_none());
    assert!(selected(&ty("java.io.File<String>"), &env, &facts).is_none());
    assert!(selected(&ty("java.io.File"), &env, &FactSet::default()).is_none());
    let mut legacy = facts.clone();
    legacy.java_string_identity_representation = false;
    assert!(selected(&ty("java.io.File"), &env, &legacy).is_none());
}
#[test]
fn native_file_provider_and_constructor_replacements_invalidate_current_receipt() {
    let facts = native_file_facts();
    let env = TypeEnv::default();
    let file = ty("java.io.File");
    let recipe = selected(&file, &env, &facts).unwrap();
    let mut replacement = facts.clone();
    replacement
        .external_crate_type_mapping_facts
        .push(ExternalCrateTypeMappingFact {
            type_name: "java.io.File".into(),
            rust_type_name: "File".into(),
            reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
    assert!(!recipe.current(&file, &env, &replacement));
    let mut replacement = facts.clone();
    replacement.external_constructor_rust_result_facts.push(
        crate::facts::ExternalConstructorRustResultFact {
            type_name: "java.io.File".into(),
            arg_count: 1,
            returns_result: true,
            provenance: FactProvenance::UserOverride,
        },
    );
    assert!(!recipe.current(&file, &env, &replacement));
    let mut replacement = facts.clone();
    let mut getter = facts
        .facade_abi_for_external_call("java.io.File", "getPath", 0, &[])
        .unwrap()
        .clone();
    getter.provenance = FactProvenance::UserOverride;
    replacement.facade_abi_facts.push(getter);
    assert!(
        !recipe.current(&file, &env, &replacement),
        "identical Rust spelling does not certify a replacement provider"
    );
}
#[test]
fn native_file_scope_source_binder_and_aliases_do_not_borrow_default_header() {
    let facts = native_file_facts();
    let file = ty("File");
    let mut env = TypeEnv::default();
    env.insert_static_type_alias("File", "java.io.File");
    assert!(
        selected(&file, &env, &facts)
            .unwrap()
            .is_default_native_file()
    );
    env.insert_type_param_declaration("File", None);
    assert!(selected(&file, &env, &facts).is_none());
    let mut env = TypeEnv::default();
    env.insert_static_type_alias("File", "foreign.File");
    assert!(selected(&file, &env, &facts).is_none());
    let mut source = facts.clone();
    let mut capability = source.type_capability_overrides[0].clone();
    capability.type_name = "java.io.File".into();
    capability.provenance = FactProvenance::ParsedSource;
    source.type_capability_overrides.push(capability);
    assert!(selected(&ty("java.io.File"), &TypeEnv::default(), &source).is_none());
}
