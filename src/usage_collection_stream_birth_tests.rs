//! Demand graph contracts; final original-source physical receipts are separate.
use super::*;

fn with_usage(source: &str, supplied: &FactSet, check: impl FnOnce(&Program, &UsageFacts)) {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let external = crate::effective_external_facts_with_stdlib(supplied, None);
    let symbols = crate::resolve::source_symbols_from_program(&parsed.program);
    let resolved = crate::resolve::resolve_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &external,
    );
    let semantic = crate::semantic_analysis::analyze_program_with_config(
        &resolved.program,
        &resolved.facts,
        &external,
        crate::semantic_analysis_config_from_facts(&external),
    );
    check(&resolved.program, &semantic.usage);
}

fn born<'a>(program: &'a Program, usage: &'a UsageFacts) -> &'a MethodUsageFacts {
    let owner = program
        .types
        .iter()
        .find(|owner| owner.name == "Owner")
        .unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "born" => Some(method),
            _ => None,
        })
        .unwrap();
    usage.source_method_usage(owner, method).unwrap()
}

#[test]
fn collection_stream_birth_retains_source_getter_separately_from_yielded_child() {
    let source = r#"import java.util.List; import java.util.stream.Stream;
class Owner {
 static List<String> values;
 static List<String> source() { return values; }
 static Stream<String> born() { return source().stream(); }
}"#;
    with_usage(source, &FactSet::default(), |program, usage| {
        let body = born(program, usage);
        let (source, target) = body.nullable_collection_storage_flows.iter().find(|(source, target)| {
            source.path == [0] && target.path == [0]
                && matches!(&source.root, NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call)) if call.rust_name == "source")
                && matches!(target.root, NativeCollectionStorageRoot::Return)
        }).expect("selected SOURCE getter item flows into stream return item");
        assert!(
            body.native_collection_retention_requirements
                .iter()
                .any(|retained| retained.root == source.root && retained.path.is_empty()),
            "retain the actual collection source: {body:#?}"
        );
        assert!(
            crate::types::optional_element_type(&source.ty).is_none()
                && crate::types::optional_element_type(&target.ty).is_none(),
            "birth does not invent a universal null child: {source:?} -> {target:?}"
        );
        assert!(
            !body
                .native_collection_storage_flows
                .iter()
                .chain(body.native_collection_reference_transfers.iter())
                .any(|(source, target)| source.path.is_empty() && target.path.is_empty()),
            "collection and stream are not outer aliases"
        );
    });
}

#[test]
fn collection_stream_birth_copies_native_child_domain_without_promoting_stream_root() {
    let source = r#"import java.util.List; import java.util.stream.Stream;
class Owner { static Stream<List<String>> born(List<List<String>> values) { return values.stream(); } }"#;
    with_usage(source, &FactSet::default(), |program, usage| {
        let body = born(program, usage);
        assert!(
            body.native_collection_storage_flows
                .iter()
                .any(|(source, target)| source.path == [0]
                    && target.path == [0]
                    && matches!(target.root, NativeCollectionStorageRoot::Return)),
            "existing native child placement transfer is retained: {body:#?}"
        );
        assert!(
            !body
                .native_collection_storage_flows
                .iter()
                .any(|(source, target)| source.path.is_empty() && target.path.is_empty()),
            "no Stream root allocation alias"
        );
    });
}

#[test]
fn collection_stream_birth_refuses_source_foreign_binder_and_replaced_operations() {
    // Hostile unresolved/foreign type cases are authority negatives, not an
    // original Java compilation claim. The SOURCE override is ordinary Java.
    for source in [
        "class List<T> { java.util.stream.Stream<T> stream(){return null;} } class Owner { static java.util.stream.Stream<String> born(List<String> values){return values.stream();} }",
        "class Owner { static java.util.stream.Stream<String> born(other.List<String> values){return values.stream();} }",
        "class Owner<List> { java.util.stream.Stream<String> born(List values){return values.stream();} }",
        "class Custom extends java.util.ArrayList<String> { public java.util.stream.Stream<String> stream(){return null;} } class Owner { static java.util.stream.Stream<String> born(Custom values){return values.stream();} }",
    ] {
        with_usage(source, &FactSet::default(), |program, usage| {
            let body = born(program, usage);
            assert!(
                !body
                    .nullable_collection_storage_flows
                    .iter()
                    .any(|(source, target)| source.path == [0] && target.path == [0]),
                "no native birth demand for {source}: {body:#?}"
            );
            assert!(
                body.native_collection_retention_requirements.is_empty(),
                "{body:#?}"
            );
        });
    }
    let source = "class Owner { static java.util.stream.Stream<String> born(java.util.List<String> values){return values.stream();} }";
    for owner in [
        "java.util.List",
        "java.util.Collection",
        "java.util.stream.Stream",
    ] {
        let mut facts = FactSet::default();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: owner.into(),
                rust_type_name: "JavaNativeCollection".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        with_usage(source, &facts, |program, usage| {
            let body = born(program, usage);
            assert!(
                !body
                    .nullable_collection_storage_flows
                    .iter()
                    .any(|(source, target)| source.path == [0] && target.path == [0]),
                "replacement owns its operation: {owner}: {body:#?}"
            );
            assert!(
                body.native_collection_retention_requirements.is_empty(),
                "{body:#?}"
            );
        });
    }
}
