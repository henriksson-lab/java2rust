use super::*;

fn facts() -> FactSet {
    let mut facts = rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}

fn collect(
    facts: &FactSet,
    local_types: BTreeSet<String>,
    type_parameters: BTreeSet<String>,
) -> ExternalApiFacadeSupport<'static> {
    let mut support = ExternalApiFacadeSupport::default();
    support.add_used_external_api_facts(
        facts,
        &facts.external_lookup_index(),
        &RepresentationPlan::default(),
        &BTreeMap::from([("get_time".into(), BTreeSet::from([0]))]),
        &local_types,
        &BTreeSet::new(),
        &local_types,
        &BTreeMap::new(),
        &type_parameters,
    );
    support
}

#[test]
fn current_native_util_date_facts_cannot_fabricate_sql_facade() {
    let mut facts = facts();
    // semantic_analysis adds representation rows from the builtin pack catalog;
    // rust_stdlib_signature_facts alone does not include the SQL owner. Replay
    // the exact real row that caused the generated Converter's leaf ambiguity.
    let sql = crate::external_packs::builtin_external_pack_fact_sets_iter()
        .flat_map(|pack| pack.hierarchy_overrides.iter())
        .find(|row| {
            row.type_name == "java.sql.Date" && row.strategy == HierarchyStrategy::ErasedObject
        })
        .expect("actual builtin SQL Date representation");
    facts.hierarchy_overrides.push(sql.clone());
    assert_eq!(
        unique_external_erased_facade_rust_name_for_name("Date", &facts).as_deref(),
        Some("JavaSqlDate")
    );
    let support = collect(&facts, BTreeSet::new(), BTreeSet::new());
    for name in ["Date", "JavaSqlDate", "JavaUtilDate"] {
        assert!(!support.impls.contains_key(name), "spurious impl {name}");
        assert!(
            !support.opaque_types.contains(name),
            "spurious shell {name}"
        );
    }
    assert!(is_builtin_external_facade_type("JavaUtilDate"));
}

#[test]
fn exact_sql_and_foreign_date_api_rows_keep_their_own_surfaces() {
    for (owner, rust_owner) in [
        ("java.sql.Date", "JavaSqlDate"),
        ("foreign.Date", "ForeignDate"),
    ] {
        let mut facts = facts();
        facts.external_api_effect_facts.push(jdk_instance_api_fact(
            owner,
            "getTime",
            0,
            JavaType::Primitive(PrimitiveType::Long),
        ));
        let support = collect(&facts, BTreeSet::new(), BTreeSet::new());
        assert!(
            support.impls.contains_key(rust_owner),
            "missing {rust_owner}"
        );
        assert!(support.opaque_types.contains(rust_owner));
        assert!(!support.impls.contains_key("JavaUtilDate"));
    }
}

#[test]
fn replacement_date_provider_is_not_suppressed_as_native_runtime() {
    let mut facts = facts();
    let mut replacement = jdk_instance_api_fact(
        "java.util.Date",
        "getTime",
        0,
        JavaType::Primitive(PrimitiveType::Long),
    );
    replacement.provenance = FactProvenance::UserOverride;
    facts.external_api_effect_facts.push(replacement);
    let support = collect(&facts, BTreeSet::new(), BTreeSet::new());
    assert!(support.impls.contains_key("Date"));
}

#[test]
fn lexical_date_source_and_type_parameter_do_not_acquire_facade_impls() {
    // Isolate the short catalog row; qualified util Date is a separate owner.
    let mut facts = facts();
    facts
        .external_api_effect_facts
        .retain(|row| row.receiver_type.as_deref() == Some("Date") && row.method_name == "getTime");
    for (locals, parameters) in [
        (BTreeSet::from(["Date".into()]), BTreeSet::new()),
        (BTreeSet::new(), BTreeSet::from(["Date".into()])),
    ] {
        let support = collect(&facts, locals, parameters);
        assert!(!support.impls.contains_key("Date"));
        assert!(!support.impls.contains_key("JavaSqlDate"));
        assert!(!support.impls.contains_key("JavaUtilDate"));
    }
}

#[test]
fn selected_native_date_text_uses_original_registry_without_nominal_display() {
    let parsed = crate::parser::parse_java_source(
        "import java.util.Date; class Probe {Date shortValue; java.util.Date qualified;}",
    );
    let mut current = facts();
    current.external_api_effect_facts = ["Date", "java.util.Date"]
        .into_iter()
        .map(|owner| jdk_instance_api_fact(owner, "toString", 0, JavaType::String))
        .collect();
    let nominal = external_erased_object_to_string_downcasts(&[&parsed.program], &current, None, true);
    assert!(
        nominal.is_empty(),
        "native Date must not acquire a Display facade: {nominal}"
    );
    let original = crate::external_original_reference_runtime::registries(&current, true).text;
    assert!(
        original.contains("downcast_ref::<JavaUtilDate>"),
        "original Date text dispatch remains present: {original}"
    );

    // Equal leaf names outside the native family retain their own dispatch.
    for (owner, rust_owner) in [
        ("java.sql.Date", "JavaSqlDate"),
        ("foreign.Date", "ForeignDate"),
    ] {
        let source = crate::parser::parse_java_source(&format!("class Probe {{{owner} value;}}"));
        let mut foreign = facts();
        foreign.external_api_effect_facts = vec![jdk_instance_api_fact(
            owner,
            "toString",
            0,
            JavaType::String,
        )];
        let rendered =
            external_erased_object_to_string_downcasts(&[&source.program], &foreign, None, true);
        assert!(
            rendered.contains(&format!("downcast_ref::<{rust_owner}>")),
            "non-native {owner} is not suppressed: {rendered}"
        );
    }

    // A replacement Java Date backend owns its mapped text implementation;
    // nominal Java spelling alone cannot suppress that selected provider.
    let pack = crate::external_packs::parse_external_pack_manifest(
        "external-pack dep.date java.util.Date rust-crate-mapping mapped target=date_runtime\nexternal-pack-api dep.date java.util.Date toString mapped getter read-only definitely-non-null args=0 return=String\n",
    );
    assert!(!pack.diagnostics().has_errors(), "{:?}", pack.diagnostics());
    let mut replacement = current.clone();
    replacement.extend_from(pack.facts().clone());
    let rendered =
        external_erased_object_to_string_downcasts(&[&parsed.program], &replacement, None, true);
    assert!(
        rendered.contains("downcast_ref::<date_runtime::Date>"),
        "replacement Date text remains selected: {rendered}"
    );
}
