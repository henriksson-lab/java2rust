use super::*;

fn analyze(source: &str, extra: &FactSet) -> (Program, crate::semantic_analysis::SemanticFacts) {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &resolved.facts, extra);
    (resolved.program, semantic)
}

fn method<'a>(program: &'a Program, owner: &str, name: &str) -> (&'a TypeDecl, &'a crate::java_ir::MethodDecl) {
    let owner = program.types.iter().find(|ty| ty.name == owner).unwrap();
    let method = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == name => Some(method), _ => None,
    }).unwrap();
    (owner, method)
}

fn usage<'a>(semantic: &'a crate::semantic_analysis::SemanticFacts, owner: &str, name: &str) -> &'a MethodUsageFacts {
    semantic.usage.current_rust_method_usage(owner, name).unwrap()
}

#[test]
fn local_object_query_seeds_receiver_before_birth_without_query_storage_flow() {
    let (program, semantic) = analyze("import java.util.*; class LocalQuery { static boolean run(Object query) { List<String> values = new ArrayList<>(); return values.contains(query); } }", &FactSet::default());
    let (owner, method) = method(&program, "LocalQuery", "run");
    let Stmt::VarDecl { binding: Some(binding), .. } = &method.body.as_ref().unwrap().statements[0] else { panic!("actual local declaration"); };
    let facts = usage(&semantic, &owner.name, &method.name);
    assert!(facts.native_collection_retention_requirements.iter().any(|slot|
        slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()), "{:?}", facts.native_collection_retention_requirements);
    assert!(facts.native_erased_copy_requirements.is_empty(), "String child is not an erased Object domain");
    let query = method.params[0].binding.as_ref().unwrap();
    assert!(!facts.native_collection_storage_flows.iter().any(|(left, right)|
        (left.root == NativeCollectionStorageRoot::Binding(query.clone()) && right.root == NativeCollectionStorageRoot::Binding(binding.clone()))
        || (right.root == NativeCollectionStorageRoot::Binding(query.clone()) && left.root == NativeCollectionStorageRoot::Binding(binding.clone()))));
    let representations = crate::representation::plan_representations(&program, &semantic.facts);
    let solved = crate::signature::solve_signatures_with_facts(&program, &representations, &semantic.usage, &semantic.facts);
    let local = solved.method_local_shapes_or_empty(owner, method).iter().find(|local| local.binding() == binding).unwrap();
    assert!(local.shape().native_allocation.shared() && local.shape().native_allocation.interior_mutable(), "{:?}", local.shape());
    assert_eq!(crate::types::sequence_element_type(&local.shape().java_ty), Some(JavaType::String), "query Object must not replace stored String");
}

#[test]
fn source_field_query_keeps_field_identity_and_reentrant_shared_receiver() {
    let (program, semantic) = analyze(r#"
import java.util.*;
class FieldHolder {
    final List<Object> values = new ArrayList<>();
    boolean run(FieldQuery query) { return values.contains(query); }
}
class FieldQuery {
    final FieldHolder holder;
    FieldQuery(FieldHolder value) { holder = value; }
    public boolean equals(Object value) { holder.values.set(1, value); return false; }
}
"#, &FactSet::default());
    let facts = usage(&semantic, "FieldHolder", "run");
    assert!(facts.native_collection_retention_requirements.iter().any(|slot| matches!(&slot.root,
        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { owner, name }) if owner == "FieldHolder" && name == "values") && slot.path.is_empty()), "{:?}", facts.native_collection_retention_requirements);
    assert!(facts.native_erased_copy_requirements.iter().any(|slot| matches!(&slot.root,
        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { owner, name }) if owner == "FieldHolder" && name == "values") && slot.path == [0]), "Object child needs verified header-copy publication: {:?}", facts.native_erased_copy_requirements);
    let (_, run) = method(&program, "FieldHolder", "run");
    let query_id = run.params[0].binding.as_ref().unwrap();
    assert!(facts.native_object_query_source_headers().iter().any(|(owner, _, slot)| owner == "FieldQuery"
        && slot.as_ref().is_some_and(|slot| slot.root == NativeCollectionStorageRoot::Binding(query_id.clone()) && slot.path.is_empty())), "{:?}", facts.native_object_query_source_headers());
    assert!(!facts.binding_facts_for_param(&run.params[0]).unwrap().uses().contains(&BindingUse::RetainedByCall), "query header capability must not assert escaping storage");
    let representations = crate::representation::plan_representations(&program, &semantic.facts);
    let solved = crate::signature::solve_signatures_with_facts(&program, &representations, &semantic.usage, &semantic.facts);
    let field = solved.field_shape("FieldHolder", "values").unwrap();
    assert!(field.native_allocation.shared() && field.native_allocation.interior_mutable(), "{field:?}");
}

#[test]
fn index_removal_set_and_source_operations_do_not_seed_list_query_root() {
    for source in [
        "import java.util.*; class NoQuery { static Integer run(List<Integer> values) { return values.remove(0); } }",
        "import java.util.*; class NoQuery { static boolean run(Set<String> values,Object query) { return values.contains(query); } }",
        "class SourceList { boolean contains(Object query){return true;} } class NoQuery {static boolean run(SourceList values,Object query){return values.contains(query);}}",
        "class SourceList { static boolean contains(Object query){return true;} } class NoQuery {static boolean run(Object query){return SourceList.contains(query);}}",
    ] {
        let (program, semantic) = analyze(source, &FactSet::default());
        let (_, method) = method(&program, "NoQuery", "run");
        let facts = usage(&semantic, "NoQuery", "run");
        if let Some(param) = method.params.iter().find(|param| param.source_name == "values") {
            let binding = param.binding.as_ref().unwrap();
            assert!(!facts.native_collection_retention_requirements.iter().any(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()), "{source}: {:?}", facts.native_collection_retention_requirements);
        } else { assert!(facts.native_collection_retention_requirements.is_empty()); }
    }
}

#[test]
fn selected_provider_contains_does_not_publish_default_query_receiver_demand() {
    use crate::facts::{CallableKey, FacadeAbiFact, FacadeSlot, FactProvenance, ReceiverAbi, ResultAbi, Staticness};
    for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
        let mut facts = FactSet::default();
        facts.facade_abi_facts.push(FacadeAbiFact {
            key: CallableKey::method("java.util.List", "contains", Staticness::Instance, 1),
            rust_path: "selected_provider::contains".into(), receiver: ReceiverAbi::BorrowedSelf,
            args: vec![FacadeSlot::Owned], return_slot: FacadeSlot::Owned,
            result: ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
            provenance,
        });
        let (program, semantic) = analyze("import java.util.List; class ProviderSourceQuery {public boolean equals(Object value){throw new IllegalStateException();}} class ProviderQuery { static boolean run(List<Object> values,ProviderSourceQuery query) { return values.contains(query); } }", &facts);
        let (_, method) = method(&program, "ProviderQuery", "run");
        let binding = method.params[0].binding.as_ref().unwrap();
        let usage = usage(&semantic, "ProviderQuery", "run");
        assert!(!usage.native_collection_retention_requirements.iter().any(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()));
        assert!(usage.native_erased_copy_requirements.is_empty(), "selected provider owns Object child ABI");
        assert!(usage.native_object_query_source_headers().is_empty(), "provider has no default-query SOURCE header demand");
    }
}

#[test]
fn original_source_query_headers_are_unary_and_fresh_birth_has_no_fabricated_endpoint() {
    let (program, semantic) = analyze(r#"
import java.util.*;
class ThrowingQuery {
    public boolean equals(Object other) { throw new IllegalStateException(); }
    boolean fresh(List<Object> values) { return values.contains(new ThrowingQuery()); }
    boolean current(List<Object> values) { return values.contains(this); }
}
class HeaderQueries {
    static boolean direct(List<Object> values, ThrowingQuery query) { return values.contains(query); }
    static boolean erased(List<Object> values, ThrowingQuery query) { return values.contains((Object)query); }
    static boolean absent(List<Object> values) { return values.contains(null); }
    static boolean nativeValue(List<Object> values, String query) { return values.contains(query); }
    static <ThrowingQuery> boolean binder(List<Object> values, ThrowingQuery query) { return values.contains(query); }
}
"#, &FactSet::default());
    for name in ["direct", "erased"] {
        let (_, method) = method(&program, "HeaderQueries", name);
        let facts = usage(&semantic, "HeaderQueries", name);
        let binding = method.params[1].binding.as_ref().unwrap();
        assert!(facts.native_object_query_source_headers().iter().any(|(owner, _, slot)| owner == "ThrowingQuery"
            && slot.as_ref().is_some_and(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty())), "{name}: {:?}", facts.native_object_query_source_headers());
        assert!(!facts.binding_facts_for_param(&method.params[1]).unwrap().uses().contains(&BindingUse::RetainedByCall));
    }
    for name in ["fresh", "current"] {
        let facts = usage(&semantic, "ThrowingQuery", name);
        assert!(facts.native_object_query_source_headers().iter().any(|(owner, _, slot)| owner == "ThrowingQuery" && slot.is_none()), "{name}: {:?}", facts.native_object_query_source_headers());
    }
    for name in ["absent", "native_value", "binder"] {
        assert!(usage(&semantic, "HeaderQueries", name).native_object_query_source_headers().is_empty(), "{name}");
    }
}
