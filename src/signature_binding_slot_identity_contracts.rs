use super::*;

fn bound(name: &str, kind: BindingKind, occurrence: usize) -> BindingUseFacts {
    BindingUseFacts::new(name, Some(BindingId::new(kind, name, occurrence)), JavaType::String, vec![])
}

#[test]
fn escaped_method_and_constructor_locals_publish_registered_name_by_exact_id() {
    let method = MethodKey::rust_identity("Owner", "run");
    let ctor = ConstructorKey::rust_identity("Owner", "new_0");
    let binding = bound("self", BindingKind::Local, 0);
    let id = binding.binding().unwrap();
    let locals = vec![LocalConstraintSet { binding: id.clone(), name: "self__".into(), java_ty: JavaType::String, constraints: vec![] }];
    let mut state = SignatureConstraintState::default();
    state.methods.insert(method.clone(), MethodConstraintSet { local_index_by_binding: index_local_constraints_by_binding(&locals), local_index_by_name: index_local_constraints(&locals), locals: locals.clone(), ..Default::default() });
    state.constructors.insert(ctor.clone(), ConstructorConstraintSet { local_index_by_binding: index_local_constraints_by_binding(&locals), local_index_by_name: index_local_constraints(&locals), locals, ..Default::default() });
    assert_eq!(method_binding_fact_dependency_node(&state, &method, &binding), Some(SignatureDependencyNode::MethodLocal { method: method.clone(), name: "self__".into(), binding: Some(id.clone()) }));
    assert_eq!(constructor_binding_fact_dependency_node(&state, &ctor, &binding), Some(SignatureDependencyNode::ConstructorLocal { constructor: ctor.clone(), name: "self__".into(), binding: Some(id.clone()) }));
    let foreign = bound("self", BindingKind::Local, 1);
    assert!(method_binding_fact_dependency_node(&state, &method, &foreign).is_none());
    assert!(constructor_binding_fact_dependency_node(&state, &ctor, &foreign).is_none());
    // Production frames index the completed declaration census. A test that
    // changes that private census must republish its corresponding indexes.
    let frame = state.methods.get_mut(&method).unwrap();
    frame.locals.push(frame.locals[0].clone());
    frame.local_index_by_binding = index_local_constraints_by_binding(&frame.locals);
    frame.local_index_by_name = index_local_constraints(&frame.locals);
    assert!(method_binding_fact_dependency_node(&state, &method, &binding).is_none(), "duplicate actual ID is not a name alias");
    let frame = state.constructors.get_mut(&ctor).unwrap();
    frame.locals.push(frame.locals[0].clone());
    frame.local_index_by_binding = index_local_constraints_by_binding(&frame.locals);
    frame.local_index_by_name = index_local_constraints(&frame.locals);
    assert!(constructor_binding_fact_dependency_node(&state, &ctor, &binding).is_none());
}

#[test]
fn escaped_method_and_constructor_parameters_join_ids_before_registered_names() {
    let method = MethodKey::rust_identity("Owner", "run");
    let ctor = ConstructorKey::rust_identity("Owner", "new_0");
    let self_param = bound("self", BindingKind::Param, 0);
    let type_param = bound("type", BindingKind::Param, 0);
    let names = vec!["self__".to_owned(), "r#type".to_owned()];
    let ids = vec![self_param.binding().cloned(), type_param.binding().cloned()];
    let mut state = SignatureConstraintState::default();
    state.methods.insert(method.clone(), MethodConstraintSet { param_index_by_name: index_names(&names), param_names: names.clone(), param_bindings: ids.clone(), ..Default::default() });
    state.constructors.insert(ctor.clone(), ConstructorConstraintSet { param_index_by_name: index_names(&names), param_names: names.clone(), param_bindings: ids, ..Default::default() });
    for (index, binding) in [&self_param, &type_param].into_iter().enumerate() {
        assert_eq!(method_binding_fact_dependency_node(&state, &method, binding), Some(SignatureDependencyNode::MethodParam { method: method.clone(), name: names[index].clone(), index }));
        assert_eq!(constructor_binding_fact_dependency_node(&state, &ctor, binding), Some(SignatureDependencyNode::ConstructorParam { constructor: ctor.clone(), name: names[index].clone(), index }));
    }
    let foreign = bound("self", BindingKind::Param, 1);
    assert!(method_binding_fact_dependency_node(&state, &method, &foreign).is_none());
    assert!(constructor_binding_fact_dependency_node(&state, &ctor, &foreign).is_none());
    state.methods.get_mut(&method).unwrap().param_bindings = vec![self_param.binding().cloned(), self_param.binding().cloned()];
    assert!(method_binding_fact_dependency_node(&state, &method, &self_param).is_none());
}

#[test]
fn legacy_idless_parameter_frame_keeps_exact_name_authority() {
    let method = MethodKey::rust_identity("Owner", "run");
    let names = vec!["value".to_owned()];
    let mut state = SignatureConstraintState::default();
    state.methods.insert(method.clone(), MethodConstraintSet { param_index_by_name: index_names(&names), param_names: names, ..Default::default() });
    assert!(matches!(method_binding_fact_dependency_node(&state, &method, &bound("value", BindingKind::Param, 0)), Some(SignatureDependencyNode::MethodParam { index: 0, .. })));
    assert!(method_binding_fact_dependency_node(&state, &method, &bound("Value", BindingKind::Param, 0)).is_none());
}

#[test]
fn owned_original_escaped_query_local_proves_canonical_birth_without_query_value_flow() {
    let (program, semantic, root) = super::anchored_local_canonical_header_contracts::owned("import java.util.*; class EscapedQuery { static boolean run(Object query) { List<Object> self=new ArrayList<>(); return self.contains(query); } }");
    let owner = &program.types[0];
    let method = owner.members.iter().find_map(|member| match member { Member::Method(method) if method.name == "run" => Some(method), _ => None }).unwrap();
    let key = MethodKey::source_method(owner, method);
    let state = collect_signature_constraints(&program, &semantic.usage, &semantic.facts);
    let local = state.methods.get(&key).unwrap().locals.iter().find(|local| local.binding.name() == "self").unwrap();
    let node = SignatureDependencyNode::MethodLocal { method: key, name: local.name.clone(), binding: Some(local.binding.clone()) };
    assert!(state.verified_erased_positions.contains(&(node, vec![0])), "authentic original Object child, not guessed escaped spelling");
    assert!(local.constraints.contains(&SignatureConstraint::RequiredCanonicalErasedHeaderAt(vec![0])), "{local:?}");
    let usage = semantic.usage.source_method_usage(owner, method).unwrap();
    assert!(usage.native_collection_storage_flows().is_empty(), "query-only call is not a write: {:?}", usage.native_collection_storage_flows());
    let reps = crate::representation::plan_representations(&program, &semantic.facts);
    let solved = solve_signatures_with_facts(&program, &reps, &semantic.usage, &semantic.facts);
    let actual = solved.method_local_shapes_or_empty(owner, method).iter().find(|slot| slot.binding() == &local.binding).unwrap();
    assert!(actual.shape().native_allocation.shared() && actual.shape().native_allocation.interior_mutable());
    assert_eq!(actual.shape().erased_reference_storage.at(&[0]), crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn foreign_field_and_idless_facts_cannot_borrow_bound_callable_slot_authority() {
    let method = MethodKey::rust_identity("Owner", "run");
    let ctor = ConstructorKey::rust_identity("Owner", "new_0");
    let id = BindingId::new(BindingKind::Param, "value", 0);
    let names = vec!["value".to_owned()];
    let mut state = SignatureConstraintState::default();
    state.methods.insert(method.clone(), MethodConstraintSet { param_index_by_name: index_names(&names), param_names: names.clone(), param_bindings: vec![Some(id.clone())], ..Default::default() });
    state.constructors.insert(ctor.clone(), ConstructorConstraintSet { param_index_by_name: index_names(&names), param_names: names.clone(), param_bindings: vec![Some(id)], ..Default::default() });
    for kind in [BindingKind::Field, BindingKind::StaticField] {
        let foreign = bound("value", kind, 0);
        assert!(method_binding_fact_dependency_node(&state, &method, &foreign).is_none());
        assert!(constructor_binding_fact_dependency_node(&state, &ctor, &foreign).is_none());
    }
    let idless = BindingUseFacts::new("value", None, JavaType::String, vec![]);
    assert!(method_binding_fact_dependency_node(&state, &method, &idless).is_none());
    assert!(constructor_binding_fact_dependency_node(&state, &ctor, &idless).is_none());
    // Correct field declarations route through their independent field origin,
    // not either callable's same-spelled parameter.
    let field = FieldKey::rust_identity("Owner", "value");
    state.fields.insert(field.clone(), vec![]);
    let origin = crate::usage::NativeCollectionStorageSlot {
        root: crate::usage::NativeCollectionStorageRoot::Origin(crate::usage::CollectionArgumentOrigin::Field { owner: "Owner".into(), name: "value".into() }),
        path: vec![], ty: JavaType::String, root_ty: JavaType::String,
    };
    assert_eq!(collection_storage_slot_dependency_node(&state, &MethodUsageFacts::default(), &SignatureCallableKey::Method(method), &origin), Some(SignatureDependencyNode::Field { field }));
}

#[test]
fn idless_fallback_requires_entirely_idless_frame_and_preserves_legacy_parameters() {
    let method = MethodKey::rust_identity("Owner", "run");
    let ctor = ConstructorKey::rust_identity("Owner", "new_0");
    let names = vec!["value".to_owned()];
    let mut state = SignatureConstraintState::default();
    state.methods.insert(method.clone(), MethodConstraintSet { param_index_by_name: index_names(&names), param_names: names.clone(), param_bindings: vec![None], ..Default::default() });
    state.constructors.insert(ctor.clone(), ConstructorConstraintSet { param_index_by_name: index_names(&names), param_names: names.clone(), param_bindings: vec![None], ..Default::default() });
    let idless = BindingUseFacts::new("value", None, JavaType::String, vec![]);
    assert!(matches!(method_binding_fact_dependency_node(&state, &method, &idless), Some(SignatureDependencyNode::MethodParam { index: 0, .. })));
    assert!(matches!(constructor_binding_fact_dependency_node(&state, &ctor, &idless), Some(SignatureDependencyNode::ConstructorParam { index: 0, .. })));
    // Even with legacy parameters, any bound local closes name-only entry.
    let local = LocalConstraintSet { binding: BindingId::new(BindingKind::Local, "other", 0), name: "other".into(), java_ty: JavaType::String, constraints: vec![] };
    state.methods.get_mut(&method).unwrap().locals.push(local.clone());
    state.constructors.get_mut(&ctor).unwrap().locals.push(local);
    assert!(method_binding_fact_dependency_node(&state, &method, &idless).is_none());
    assert!(constructor_binding_fact_dependency_node(&state, &ctor, &idless).is_none());
}

#[test]
fn duplicate_binding_census_and_uncached_lookup_have_no_slot_authority() {
    let id = BindingId::new(BindingKind::Local, "self", 0);
    let locals = vec![
        LocalConstraintSet { binding: id.clone(), name: "self__".into(), java_ty: JavaType::String, constraints: vec![] },
        LocalConstraintSet { binding: id.clone(), name: "distinct_slot".into(), java_ty: JavaType::String, constraints: vec![] },
    ];
    let index = index_local_constraints_by_binding(&locals);
    assert!(!index.contains_key(&id));
    assert!(local_index_for_binding_constraints(&locals, &index, &id).is_none());
    assert!(local_index_for_binding_constraints(&locals, &HashMap::new(), &id).is_none(), "uncached recovery must not select first duplicate");
    let unique = &locals[..1];
    assert_eq!(local_index_for_binding_constraints(unique, &HashMap::new(), &id), Some(0), "genuine unique uncached declaration remains recoverable");
}
