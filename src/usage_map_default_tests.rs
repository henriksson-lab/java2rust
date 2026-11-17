use super::*;

fn analyze(source: &str, extra: &FactSet) -> (Program, crate::semantic_analysis::SemanticFacts) {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &resolved.facts, extra);
    (resolved.program, semantic)
}
fn method<'a>(program: &'a Program, owner: &str) -> (&'a TypeDecl, &'a crate::java_ir::MethodDecl) {
    let owner = program.types.iter().find(|ty| ty.name == owner).unwrap();
    let method = owner.members.iter().find_map(|member| match member { Member::Method(method) if method.name == "run" => Some(method), _ => None }).unwrap();
    (owner, method)
}

#[test]
fn selected_map_default_promotes_local_receiver_before_birth_without_storing_default() {
    let (program, semantic) = analyze("import java.util.*; class LocalDefault {static String run(String fallback){Map<String,String> values=new HashMap<>(); return values.getOrDefault(\"key\",fallback);}}", &FactSet::default());
    let (owner, method) = method(&program, "LocalDefault");
    let Stmt::VarDecl { binding: Some(binding), .. } = &method.body.as_ref().unwrap().statements[0] else { panic!("actual receiver declaration"); };
    let facts = semantic.usage.source_method_usage(owner, method).unwrap();
    assert!(facts.native_collection_retention_requirements().iter().any(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()), "{:?}", facts.native_collection_retention_requirements());
    let fallback = method.params[0].binding.as_ref().unwrap();
    assert!(!facts.native_collection_storage_flows().iter().any(|(left, right)|
        (left.root == NativeCollectionStorageRoot::Binding(fallback.clone()) && right.root == NativeCollectionStorageRoot::Binding(binding.clone()))
        || (right.root == NativeCollectionStorageRoot::Binding(fallback.clone()) && left.root == NativeCollectionStorageRoot::Binding(binding.clone()))));
    let reps = crate::representation::plan_representations(&program, &semantic.facts);
    let plan = crate::signature::solve_signatures_with_facts(&program, &reps, &semantic.usage, &semantic.facts);
    let actual = plan.method_local_shapes_or_empty(owner, method).iter().find(|slot| slot.binding() == binding).unwrap();
    assert!(actual.shape().native_allocation.shared() && actual.shape().native_allocation.interior_mutable(), "{:?}", actual.shape());
}

#[test]
fn map_default_preserves_sync_field_and_demands_erased_value_child_without_granting_proof() {
    let (program, semantic) = analyze("import java.util.*; class FieldDefault {static Map<String,Object> values=new HashMap<>(); static Object run(Object fallback){return values.getOrDefault(\"key\",fallback);}}", &FactSet::default());
    let (owner, method) = method(&program, "FieldDefault");
    let usage = semantic.usage.source_method_usage(owner, method).unwrap();
    let field_root = |slot: &NativeCollectionStorageSlot| matches!(&slot.root, NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { owner, name }) if owner == "FieldDefault" && name == "values");
    assert!(usage.native_collection_retention_requirements().iter().any(|slot| field_root(slot) && slot.path.is_empty()));
    assert!(usage.native_erased_copy_requirements().iter().any(|slot| field_root(slot) && slot.path == [1]), "actual Object value child only");
    let reps = crate::representation::plan_representations(&program, &semantic.facts);
    let plan = crate::signature::solve_signatures_with_facts(&program, &reps, &semantic.usage, &semantic.facts);
    let field = plan.field_shape("FieldDefault", "values").unwrap();
    assert!(field.native_allocation.shared() && field.native_allocation.sync(), "{field:?}");
    assert_ne!(field.erased_reference_storage.at(&[1]), crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader, "a demand without original erased-position context is not proof");
}

#[test]
fn null_default_does_not_make_stored_map_values_nullable() {
    let (program, semantic) = analyze("import java.util.*; class NullDefault {static int run(){Map<String,String> values=new HashMap<>();values.put(\"x\",\"v\");String unused=values.getOrDefault(\"missing\",null);return values.size();}}", &FactSet::default());
    let (owner, method) = method(&program, "NullDefault");
    let Stmt::VarDecl { binding: Some(binding), .. } = &method.body.as_ref().unwrap().statements[0] else { panic!("actual map"); };
    let usage = semantic.usage.source_method_usage(owner, method).unwrap();
    assert!(!usage.nullable_collection_storage_flows().iter().any(|(left, right)|
        left.root == NativeCollectionStorageRoot::Binding(binding.clone()) && left.path == [1]
            && right.root == left.root && right.path == left.path && crate::types::optional_element_type(&left.ty).is_some()), "null fallback is not a nullable write");
    let reps = crate::representation::plan_representations(&program, &semantic.facts);
    let plan = crate::signature::solve_signatures_with_facts(&program, &reps, &semantic.usage, &semantic.facts);
    let actual = plan.method_local_shapes_or_empty(owner, method).iter().find(|slot| slot.binding() == binding).unwrap();
    let value = crate::slot_shape::RustSlotShape::native_child_type_at_path(&actual.shape().java_ty, &[1]).unwrap();
    assert!(crate::types::optional_element_type(&value).is_none(), "stored value must stay nonnull: {value:?}");
}

#[test]
fn selected_provider_source_and_foreign_receivers_have_no_default_backend_demand() {
    use crate::facts::{CallableKey, FacadeAbiFact, FacadeSlot, FactProvenance, ReceiverAbi, ResultAbi, Staticness};
    for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
        let mut extra = FactSet::default();
        extra.facade_abi_facts.push(FacadeAbiFact { key: CallableKey::method("java.util.Map", "getOrDefault", Staticness::Instance, 2), rust_path: "provider::get_default".into(), receiver: ReceiverAbi::BorrowedSelf, args: vec![FacadeSlot::Owned, FacadeSlot::Owned], return_slot: FacadeSlot::Owned, result: ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None, provenance });
        let (program, semantic) = analyze("import java.util.Map; class ProviderDefault {static Object run(Map<String,Object> values,Object fallback){return values.getOrDefault(\"key\",fallback);}}", &extra);
        let (owner, method) = method(&program, "ProviderDefault");
        let binding = method.params[0].binding.as_ref().unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        assert!(!usage.native_collection_retention_requirements().iter().any(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()));
        assert!(usage.native_erased_copy_requirements().is_empty());
    }
    for (owner, source) in [
        ("SourceDefault", "class OwnMap { Object getOrDefault(Object key,Object fallback){return fallback;} } class SourceDefault {static Object run(OwnMap values,Object fallback){return values.getOrDefault(null,fallback);}}"),
        ("ForeignDefault", "class ForeignDefault {static Object run(q.Map values,Object fallback){return values.getOrDefault(null,fallback);}}"),
        ("BoundDefault", "class BoundDefault {static <Map> Object run(Map values,Object fallback){return values.getOrDefault(null,fallback);}}"),
    ] {
        let (program, semantic) = analyze(source, &FactSet::default());
        let (owner, method) = method(&program, owner);
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        let binding = method.params[0].binding.as_ref().unwrap();
        assert!(!usage.native_collection_retention_requirements().iter().any(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()));
        assert!(usage.native_erased_copy_requirements().is_empty());
    }
}

#[test]
fn projected_map_receiver_endpoint_keeps_its_parent_path() {
    let (program, semantic) = analyze("import java.util.*; class ProjectedDefault {static String run(List<Map<String,String>> maps,String fallback){return maps.get(0).getOrDefault(\"key\",fallback);}}", &FactSet::default());
    let (owner, method) = method(&program, "ProjectedDefault");
    let binding = method.params[0].binding.as_ref().unwrap();
    let usage = semantic.usage.source_method_usage(owner, method).unwrap();
    assert!(usage.native_collection_retention_requirements().iter().any(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path == [0]), "the queried map is projected, not its enclosing list: {:?}", usage.native_collection_retention_requirements());
}

#[test]
fn mapped_native_map_backend_never_publishes_default_native_storage_demand() {
    for alias in ["Map", "java.util.Map"] {
        let mut extra = FactSet::default();
        extra.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: alias.into(), rust_type_name: "ProviderMap".into(), reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
        let (program, semantic) = analyze("import java.util.Map; class MappedDefault {static Object run(Map<String,Object> values,Object fallback){return values.getOrDefault(\"key\",fallback);}}", &extra);
        let (owner, method) = method(&program, "MappedDefault");
        let binding = method.params[0].binding.as_ref().unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        assert!(!usage.native_collection_retention_requirements().iter().any(|slot| slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()), "{alias}");
        assert!(usage.native_erased_copy_requirements().is_empty(), "{alias}");
    }
}

#[test]
fn unrelated_map_type_backend_does_not_suppress_selected_hashmap_receiver_demand() {
    let mut extra = FactSet::default();
    extra.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.util.Map".into(), rust_type_name: "ProviderMap".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let (program, semantic) = analyze("import java.util.HashMap; class ConcreteDefault {static String run(String fallback){HashMap<String,String> values=new HashMap<>();return values.getOrDefault(\"key\",fallback);}}", &extra);
    let (owner, method) = method(&program, "ConcreteDefault");
    let Stmt::VarDecl { binding: Some(binding), .. } = &method.body.as_ref().unwrap().statements[0] else { panic!("actual HashMap declaration"); };
    let usage = semantic.usage.source_method_usage(owner, method).unwrap();
    assert!(usage.native_collection_retention_requirements().iter().any(|slot|
        slot.root == NativeCollectionStorageRoot::Binding(binding.clone()) && slot.path.is_empty()),
        "the unrelated interface type mapping is not the selected concrete HashMap operation: {:?}", usage.native_collection_retention_requirements());
}
