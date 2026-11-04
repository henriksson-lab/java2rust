use super::*;

fn analyze(source: &str, check: impl FnOnce(&Program, &UsageFacts, &crate::signature::SignaturePlan)) {
    let parsed = crate::parser::parse_java_source(source);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program, &resolved.facts, &FactSet::default(),
    );
    let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
    let signatures = crate::signature::solve_signatures_with_facts(
        &resolved.program, &representations, &semantic.usage, &semantic.facts,
    );
    check(&resolved.program, &semantic.usage, &signatures);
}

#[test]
fn native_bulk_getter_return_widens_destination_child() {
    analyze(include_str!("../tests/fixtures/TypedBulkSourceReturnProbe.java"), |program, usage, signatures| {
        let owner = program.types.iter().find(|ty| ty.name == "TypedBulkSourceReturnProbe").unwrap();
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "collect" => Some(method), _ => None,
        }).unwrap();
        let solved = signatures.method_signature(owner, method).unwrap();
        let values = solved.locals().iter().find(|local| local.name() == "values").unwrap();
        assert_eq!(values.shape().sequence_element_type(), Some(crate::types::optional_java_type(JavaType::String)), "{:?}", values.shape());
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert!(facts.nullable_collection_storage_flows.iter().any(|(source, target)| {
            matches!(source.root, NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(_)))
                && source.path == [0] && target.path == [0]
                && matches!(target.root, NativeCollectionStorageRoot::Binding(_))
        }), "{:?}", facts.nullable_collection_storage_flows);
    });
}

#[test]
fn native_bulk_nested_children_retain_headers_without_aliasing_outer_roots() {
    analyze("import java.util.*; class NestedCopy { static void copy(List<List<String>> source, List<List<String>> target) { target.addAll(source); target.get(0).add(null); } }", |program, usage, signatures| {
        let owner = &program.types[0];
        let method = owner.members.iter().find_map(|member| match member { Member::Method(method) => Some(method), _ => None }).unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert!(facts.native_collection_storage_flows.iter().any(|(source, target)| source.path == [0] && target.path == [0] && source.root != target.root), "{:?}", facts.native_collection_storage_flows);
        assert!(!facts.native_collection_storage_flows.iter().any(|(source, target)| source.path.is_empty() && target.path.is_empty() && source.root != target.root));
        let solved = signatures.method_signature(owner, method).unwrap();
        for param in solved.params() {
            assert!(param.shape().nested_native_allocations.iter().any(|(path, placement)| path == &[0] && placement.shared()), "{:?}", param.shape());
        }
    });
}

#[test]
fn native_bulk_queries_do_not_copy_nullable_elements() {
    analyze("import java.util.*; class Queries { static void query(List<String> source, List<String> target) { source.add(null); target.containsAll(source); target.removeAll(source); target.retainAll(source); } }", |program, usage, signatures| {
        let owner = &program.types[0];
        let method = owner.members.iter().find_map(|member| match member { Member::Method(method) => Some(method), _ => None }).unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert!(!facts.nullable_collection_storage_flows.iter().any(|(source, target)| source.path == [0] && target.path == [0] && source.root != target.root));
        assert_eq!(signatures.method_signature(owner, method).unwrap().params()[1].shape().sequence_element_type(), Some(JavaType::String));
    });
}

#[test]
fn native_bulk_owner_and_scoped_binder_authority() {
    // The hostile raw binder and foreign declarations are IR authority
    // controls, not claims of compiling original Java API implementations.
    for source in [
        "class List<T> { void addAll(List<T> other) {} } class Owner { void copy(List<String> source, List<String> target) { target.addAll(source); } }",
        "class Owner { void copy(other.List<String> source, other.List<String> target) { target.addAll(source); } }",
        "class Owner<List> { void copy(List source, List target) { target.addAll(source); } }",
    ] {
        analyze(source, |program, usage, _| {
            let owner = program.types.iter().find(|ty| ty.name == "Owner").unwrap();
            let method = owner.members.iter().find_map(|member| match member { Member::Method(method) => Some(method), _ => None }).unwrap();
            let facts = usage.source_method_usage(owner, method).unwrap();
            assert!(!facts.nullable_collection_storage_flows.iter().any(|(source, target)| source.path == [0] && target.path == [0] && source.root != target.root), "{source}\n{:?}", facts.nullable_collection_storage_flows);
        });
    }
    analyze("class Owner<List> { void copy(java.util.List<String> source, java.util.List<String> target) { source.add(null); target.addAll(source); } }", |program, _, signatures| {
        let owner = &program.types[0];
        let method = owner.members.iter().find_map(|member| match member { Member::Method(method) => Some(method), _ => None }).unwrap();
        assert_eq!(signatures.method_signature(owner, method).unwrap().params()[1].shape().sequence_element_type(), Some(crate::types::optional_java_type(JavaType::String)));
    });
}
