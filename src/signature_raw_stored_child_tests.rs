use super::*;

const SOURCE: &str = r#"
import java.util.List;
import java.util.ArrayList;
class Group { final java.util.Map<String,String> options = new java.util.LinkedHashMap<>(); }
class Owner {
    static List ROOT;
    List missing;
    Owner(List items) { missing = items; }
    List read() { return missing; }
    static void put(List items, Object item) { items.add(item); }
    static void run() {
        List list = new ArrayList(); ROOT = list;
        Owner owner = new Owner(list);
        Group group = new Group(); list.add(group);
        put(list, "x"); owner.read().add("y");
    }
}
"#;

fn resolved(source: &str, authority: bool) -> (Program, FactSet, UsageFacts) {
    use crate::original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    let parsed = crate::parser::parse_java_source(source);
    let root = std::env::temp_dir().join(format!("java2rust-raw-child-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("Owner.java"); std::fs::write(&file, source).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    if authority {
        let original = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![file.clone()],
            encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
        }).unwrap());
        let units = [(file, &parsed)];
        facts.original_raw_collection_context = Some(original.raw_collection_context(&units).unwrap());
        facts.original_object_equals_context = Some(original.object_equals_context(&units).unwrap());
        facts.original_object_hash_context = Some(original.object_hash_context(&units).unwrap());
    }
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
    std::fs::remove_dir_all(root).unwrap();
    (resolved.program, semantic.facts, semantic.usage)
}
fn field<'a>(program: &'a Program, name: &str) -> (&'a TypeDecl, &'a FieldDecl) {
    let owner = program.types.iter().find(|ty| ty.name == "Owner").unwrap();
    let field = owner.members.iter().find_map(|member| match member {
        Member::Field(field) if field.name == name => Some(field), _ => None,
    }).unwrap(); (owner, field)
}
fn sync_child(requirements: &[SignatureConstraint]) -> bool {
    requirements.iter().any(|c| matches!(c,
        SignatureConstraint::RequiredNestedNativeAllocation { path, placement }
            if path == &[0] && placement.sync()))
}

#[test]
fn original_raw_field_constructor_getter_and_alias_domains_reach_solver_fixpoint() {
    let (program, mut facts, usage) = resolved(SOURCE, true);
    let mut reps = crate::representation::plan_representations(&program, &facts);
    let solved = solve_signatures_and_provider_storage(&program, &mut reps, &usage, &mut facts, &program, None).into_parts().0;
    for name in ["ROOT", "missing"] {
        let (owner, field) = field(&program, name);
        let actual = &solved.fields[&FieldKey::source_field(owner, field)];
        assert!(matches!(&field.ty, JavaType::Named { args, .. } if args.is_empty()), "IR remains raw");
        assert_eq!(actual.nominal_java_type(), &field.ty);
        assert!(actual.native_allocation.sync(), "{name}: {actual:?}");
        assert!(actual.nested_native_allocations.iter().any(|(path, p)| path == &[0] && p.sync()), "{name}: {actual:?}");
    }
    let constraints = collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
    let (constraints, _) = solve_signature_constraints_to_fixpoint(constraints, &usage);
    assert!(solved.native_contracts.source_protocol_providers.iter().any(|provider|
        provider.type_name == "Group" && provider.physical.sync()),
        "selected raw List child must retain the original settled SOURCE Group: {:?}", solved.native_contracts);
    let (owner, _) = field(&program, "missing");
    for member in &owner.members {
        match member {
            Member::Constructor(ctor) => assert!(sync_child(&constraints.constructors[&ConstructorKey::source_constructor(owner, ctor)].params[0])),
            Member::Method(method) if method.name == "read" => assert!(sync_child(&constraints.methods[&MethodKey::source_method(owner, method)].return_constraints)),
            Member::Method(method) if method.name == "put" => assert!(sync_child(&constraints.methods[&MethodKey::source_method(owner, method)].params[0])),
            _ => {},
        }
    }
}

#[test]
fn raw_schema_child_sync_is_monotone_after_late_parent_and_requires_current_origin() {
    let source = "import java.util.List; class Owner { List missing; List read(){return missing;} }";
    let (program, facts, usage) = resolved(source, true);
    let reps = crate::representation::plan_representations(&program, &facts);
    let mut state = collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
    let (owner, field) = field(&program, "missing");
    let node = SignatureDependencyNode::Field { field: FieldKey::source_field(owner, field) };
    assert!(!sync_child(collection_storage_node_constraints(&state, &node).unwrap()));
    let physical = effective_native_storage_type(&state, &node, &field.ty);
    assert!(RustSlotShape::native_child_type_at_path(&physical, &[0]).is_some());
    let mut replacement = facts.clone();
    replacement.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.util.List".into(), rust_type_name: "JavaNativeCollection".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let mut replaced = state.clone();
    install_raw_schema_stored_child_paths(&program, &replacement, &mut replaced);
    assert!(replaced.raw_schema_stored_children.is_empty(), "same Rust spelling is not retained native storage authority");
    let mut stale = state.clone();
    stale.original_storage_origins.remove(&node);
    install_raw_schema_stored_child_paths(&program, &facts, &mut stale);
    assert_eq!(effective_native_storage_type(&stale, &node, &field.ty), field.ty);
    for state in [&mut state, &mut stale] {
        add_collection_storage_constraint_scoped(state, &node, SignatureConstraint::RequiredNativeAllocation(
            crate::storage_strategy::StoragePlacement::new(true, true, true)), None);
    }
    assert!(propagate_raw_schema_stored_child_domains(&mut state, None));
    assert!(sync_child(collection_storage_node_constraints(&state, &node).unwrap()));
    assert!(!propagate_raw_schema_stored_child_domains(&mut state, None), "idempotent fixed point");
    assert!(!propagate_raw_schema_stored_child_domains(&mut stale, None));
    assert!(!sync_child(collection_storage_node_constraints(&stale, &node).unwrap()));
}

#[test]
fn raw_spelling_without_original_authority_never_fabricates_object_children() {
    for source in [SOURCE, "class List {} class Owner { static List missing; }"] {
        let (program, facts, usage) = resolved(source, false);
        let reps = crate::representation::plan_representations(&program, &facts);
        let state = collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        assert!(state.raw_schema_stored_children.is_empty());
    }
}

#[test]
fn attributed_throwable_demand_settles_typed_retained_graph_before_final_signatures() {
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let source = r#"
        import java.util.List; import java.util.ArrayList;
        class Owner extends Exception {
            List<Object> missing;
            Owner(List<Object> items) { missing = items; }
            List<Object> read() { return missing; }
        }
        class Use { static Owner make() { return new Owner(new ArrayList<Object>()); } }
    "#;
    let mut parsed = crate::parser::parse_java_source(source);
    let root = std::env::temp_dir().join(format!("java2rust-attributed-stored-child-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("Owner.java"); std::fs::write(&file, source).unwrap();
    let original = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![file.clone()],
        encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap());
    let context = original.type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let identities = [(Some(file.as_path()), OriginalTypeUnitRole::Primary)];
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut parsed.program, source)], Some(OriginalTypeContextBinding { context: &context, units: &identities }),
    ).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let saved = receipt.seal_prepared(&parsed.program, &[&parsed.program], PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(saved.namespace(), saved.clone()).unwrap();
    let external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        saved.namespace(), crate::diagnostics::DiagnosticBag::new(), &symbols, &external,
    );
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let program = resolved.program;
    let semantic = crate::semantic_analysis::analyze_program(&program, &resolved.facts, &external);
    let mut facts = semantic.facts;
    facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(&program, &semantic.usage, &facts);
    let aliases = symbols.current_prepared_source_aliases(&program).unwrap();
    let mut reps = crate::representation::plan_representations_with_prepared_source_aliases(&program, &facts, Some(&aliases));
    let mut emission = crate::source_emission::SourceEmissionPlan::default(); emission.add_program(&program);
    let solved = solve_signatures_and_provider_storage_with_original_types(&program, &mut reps, &semantic.usage,
        &mut facts, &program, &Program::default(), &emission, None, Some(&saved)).into_parts().0;
    assert!(facts.storage_placement_for("Owner").sync());
    assert!(solved.native_contracts.source_throwable_owners.iter().any(|proof| proof.owner() == "Owner"));
    let (owner, missing) = field(&program, "missing");
    let shape = &solved.fields[&FieldKey::source_field(owner, missing)];
    assert!(shape.native_allocation.sync(), "{shape:?}");
    assert!(shape.nested_native_allocations.iter().any(|(path, placement)| path == &[0] && placement.sync()), "{shape:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn raw_receipt_cannot_migrate_between_two_type_uses_in_one_method_declaration() {
    let (program, facts, usage) = resolved(
        "import java.util.List; class Owner { void assign(List first, List second) {} }", true,
    );
    let reps = crate::representation::plan_representations(&program, &facts);
    let mut state = collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
    let owner = &program.types[0];
    let method = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "assign" => Some(method), _ => None,
    }).unwrap();
    let key = MethodKey::source_method(owner, method);
    let receipt = |index: usize| state.methods[&key].params[index].iter().find_map(|c| match c {
        SignatureConstraint::RequiredRawCollectionSchema { receipt, nominal } => Some((receipt.clone(), nominal.clone())),
        _ => None,
    }).expect("actual original raw parameter receipt");
    let (first, nominal) = receipt(0);
    let (second, _) = receipt(1);
    assert_ne!(first.origin(), second.origin(), "distinct original formal_parameter declarations");
    assert_ne!(first.type_use_origin(), second.type_use_origin(), "parameter role/ordinal/range are distinct");
    let node = SignatureDependencyNode::MethodParam { method: key.clone(), name: method.params[1].name.clone(), index: 1 };
    let declared = &method.params[1].ty;
    assert!(RustSlotShape::native_child_type_at_path(&effective_native_storage_type(&state, &node, declared), &[0]).is_some());
    let requirements = &mut state.methods.get_mut(&key).unwrap().params[1];
    requirements.retain(|c| !matches!(c, SignatureConstraint::RequiredRawCollectionSchema { .. }));
    requirements.push(SignatureConstraint::RequiredRawCollectionSchema { receipt: first, nominal });
    assert_eq!(effective_native_storage_type(&state, &node, declared), *declared,
        "another parameter cannot lend its TYPE-use authority");
    install_raw_schema_stored_child_paths(&program, &facts, &mut state);
    assert!(!state.raw_schema_stored_children.contains_key(&node));
}

#[test]
fn unchanged_raw_getter_nominal_preserves_complete_solved_physical_schema() {
    let (program, mut facts, usage) = resolved(SOURCE, true);
    let mut reps = crate::representation::plan_representations(&program, &facts);
    let solved = solve_signatures_and_provider_storage(&program, &mut reps, &usage, &mut facts, &program, None).into_parts().0;
    let (owner, _) = field(&program, "missing");
    let method = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "read" => Some(method), _ => None,
    }).unwrap();
    let actual = solved.required_method_signature(owner, method).return_shape().unwrap();
    assert_eq!(actual.nominal_java_type(), &method.return_type);
    assert!(matches!(crate::types::without_nullable(&method.return_type), JavaType::Named { args, .. } if args.is_empty()));
    assert!(RustSlotShape::native_child_type_at_path(&actual.java_ty, &[0]).is_some(), "actual raw receipt materialized the stored child");
    let selected = crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
        &reps, &facts, actual, &method.return_type,
    );
    assert_eq!(&selected, actual, "an unchanged raw Java getter descriptor cannot erase its emitted root/child/header ABI");
}
