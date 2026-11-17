use super::*;

fn facts() -> FactSet { let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;facts }
fn parent(sync: bool) -> RustSlotShape {
    let mut slot=RustSlotShape::for_storage(JavaType::Named{name:"java.util.Properties".into(),args:vec![]});
    slot.native_allocation=StoragePlacement::new(true,true,sync);
    slot
}
fn render(shape:&RustSlotShape,facts:&FactSet)->String {
    crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape,facts,&RepresentationPlan::default()))
}

#[test]
fn direct_owning_root_uses_solved_domain_without_container_parameters_or_outer_handles() {
    let facts=facts();let reps=RepresentationPlan::default();
    for sync in [false,true] {
        let slot=parent(sync);let native=if sync{"JavaSyncProperties"}else{"JavaProperties"};
        assert_eq!(render(&slot,&facts),native);
        assert_eq!(object_storage_domain(&slot,&facts,&reps),Some(StoragePlacement::new(true,false,sync)));
        let mut plain=slot.clone();plain.native_allocation=StoragePlacement::default();
        assert_eq!(render(&plain,&facts),"JavaProperties","root owns an intrinsic local header even without a retention demand");
        let mut invalid=slot.clone();invalid.java_ty=JavaType::Named{name:"java.util.Properties".into(),args:vec![JavaType::String]};
        assert!(slot_rust_type(&invalid,&facts,&reps).is_none());
        invalid=slot.clone();invalid.nested_native_allocations.push((vec![0],StoragePlacement::new(true,false,true)));
        assert!(object_storage_domain(&invalid,&facts,&reps).is_none(),"no invented Properties child path");
    }
}

#[test]
fn nullable_payload_and_whole_header_loans_preserve_the_actual_container() {
    let facts=facts();let reps=RepresentationPlan::default();
    for sync in [false,true] {
        let mut slot=parent(sync);let native=if sync{"JavaSyncProperties"}else{"JavaProperties"};
        let nominal=slot.java_ty.clone();slot.java_ty=crate::types::nullable_java_type(slot.java_ty);slot.retain_nominal_java_type(&nominal);
        assert_eq!(render(&slot,&facts),format!("Option<{native}>"));
        slot.ownership=OwnershipShape::SharedBorrow;
        assert_eq!(render(&slot,&facts),format!("Option<&{native}>"));
        slot.borrow_target=BorrowTarget::Carrier;
        assert_eq!(render(&slot,&facts),format!("&Option<{native}>"));
        slot.ownership=OwnershipShape::MutableBorrow;
        assert_eq!(render(&slot,&facts),format!("&mut Option<{native}>"));
        assert_eq!(slot.nominal_java_type(),&nominal);
        assert_eq!(object_storage_domain(&slot,&facts,&reps),Some(StoragePlacement::new(true,false,sync)));
    }
}

#[test]
fn fixed_object_boundaries_keep_canonical_root_and_query_domain_separate_from_storage() {
    let facts=facts();let reps=RepresentationPlan::default();
    for sync in [false,true] {
        let slot=parent(sync);
        let stored=argument_object_slot(&slot,&facts,&reps,true).unwrap();
        let query=argument_object_slot(&slot,&facts,&reps,false).unwrap();
        let result=result_object_slot(&slot,&facts,&reps).unwrap();
        assert_eq!(render(&stored,&facts),if sync{"Option<JavaSyncErasedReference>"}else{"Option<JavaErasedValue>"});
        assert_eq!(render(&query,&facts),"Option<JavaErasedValue>");
        assert_eq!(result,stored);
        for child in [&stored,&query,&result] {
            assert_eq!(child.nominal_java_type(),&JavaType::Named{name:"java.lang.Object".into(),args:vec![]});
            assert_eq!(child.erased_reference_storage.paths().collect::<Vec<_>>(),vec![&[] as &[usize]]);
        }
        let names=property_names_result_shape(&slot,&facts,&reps).unwrap();
        assert_eq!(names.nominal_java_type(),&JavaType::Named{name:"java.util.Enumeration".into(),args:vec![JavaType::Wildcard(None)]});
        assert_eq!(render(&names,&facts),"Enumeration<JavaErasedValue>");
        assert_eq!(render(&property_names_item_shape(&slot,&facts,&reps).unwrap(),&facts),"JavaErasedValue");
    }
}

#[test]
fn source_foreign_provider_and_native_string_replacements_never_select_properties_layout() {
    let facts=facts();let reps=RepresentationPlan::default();
    for ty in [JavaType::Named{name:"foreign.Properties".into(),args:vec![]},JavaType::Unknown("Properties".into()),JavaType::Nullable(Box::new(JavaType::Nullable(Box::new(parent(false).java_ty))))] {
        assert!(default_owner(&ty,&facts).is_none());
    }
    let parsed=crate::parser::parse_java_source("class Properties {}");
    let source=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).facts;
    assert!(default_owner(&JavaType::Named{name:"Properties".into(),args:vec![]},&source).is_none());
    assert!(default_owner(&parent(false).java_ty,&source).is_some(),"unrelated SOURCE short name does not steal selected native QName");
    for owner in ["java.util.Properties","java.lang.String","java.lang.Object"] {
        for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
            let mut changed=facts.clone();changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:owner.into(),rust_type_name:"ProviderHeader".into(),reference_identity_method:None,provenance});
            if owner=="java.lang.Object" { assert!(argument_object_slot(&parent(false),&changed,&reps,true).is_none()); }
            else { assert!(slot_rust_type(&parent(false),&changed,&reps).is_none()); }
        }
    }
    let mut mismatch=parent(false);mismatch.nominal_java_ty=Some(JavaType::Named{name:"foreign.Properties".into(),args:vec![]});
    assert!(slot_rust_type(&mismatch,&facts,&reps).is_none());
}

#[test]
fn physical_layout_waits_for_actual_semantic_string_header_publication() {
    let textual=crate::stdlib::rust_stdlib_signature_facts();let reps=RepresentationPlan::default();
    assert!(default_owner(&parent(false).java_ty,&textual).is_some(),"logical demand gathering precedes physical publication");
    assert!(slot_rust_type(&parent(false),&textual,&reps).is_none());
    assert!(object_storage_domain(&parent(false),&textual,&reps).is_none());
    let source="import java.util.Properties; class NativePropertiesHeaderProbe {static Properties make(){return new Properties();}}";
    let output=crate::translate_source(source);assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.split("impl NativePropertiesHeaderProbe {").nth(1).expect(&output.rust);
    let start=owner.find("fn make").expect(owner);let body=&owner[start..];
    assert!(body.contains("JavaProperties"),"actual semantic producer selects owning header mode: {body}");
    assert!(!body.lines().next().unwrap().contains("HashMap"),"a native Properties return is not a generic Map ABI: {body}");
}

#[test]
fn bare_identifier_cannot_publish_native_layout_even_with_shared_storage() {
    let facts=facts();let reps=RepresentationPlan::default();
    let mut raw=parent(true);raw.java_ty=JavaType::Named{name:"Properties".into(),args:vec![]};
    assert!(default_owner(&raw.java_ty,&facts).is_some(),"logical lookup still needs TypeEnv admission");
    assert!(slot_rust_type(&raw,&facts,&reps).is_none());
    assert!(object_storage_domain(&raw,&facts,&reps).is_none());
    raw=parent(false);raw.nominal_java_ty=Some(JavaType::Named{name:"Properties".into(),args:vec![]});
    assert!(slot_rust_type(&raw,&facts,&reps).is_none(),"physical QName cannot launder an unselected declared identifier");
}

#[test]
fn native_enumeration_renderer_projects_actual_canonical_item_not_nominal_wildcard() {
    let facts=facts();let effective=EffectiveFacts::new(&facts);let reps=RepresentationPlan::default();
    let actual=property_names_result_shape(&parent(true),&facts,&reps).expect("selected Properties actual Enumeration ABI");
    assert_eq!(actual.nominal_java_type(),&crate::parser::parse_hierarchy_type("java.util.Enumeration<?>"));
    assert_eq!(actual.java_ty,crate::parser::parse_hierarchy_type("java.util.Enumeration<java.lang.Object>"));
    let expected=RustType::Generic{base:"Enumeration".into(),args:vec![RustType::Named("JavaErasedValue".into())]};
    assert_eq!(crate::slot_render::rust_type_for_slot_with_facts_and_representations(&actual,&facts,&reps),expected);
    assert!(effective.native_cursor_element_type(&actual.java_ty).is_none(),"Enumeration is not granted the Iterator protocol");
    for owner in ["Enumeration","java.util.Enumeration"] {
        let child=object_shape(false,true,&facts,&reps).unwrap();
        let cursor=crate::shape_projection::native_cursor_shape_with_element(owner,child);
        assert_eq!(render(&cursor,&facts),"Enumeration<Option<JavaErasedValue>>","nullable child header stays inside cursor");
        let nominal=crate::slot_render::rust_type_for_java_type_with_facts(&cursor.java_ty,&facts);
        assert!(matches!(nominal,RustType::Generic{ref base,..}if base=="Enumeration"),"the facts-only nominal path selects the same real cursor, not a QName facade");
    }
}

#[test]
fn native_enumeration_layout_rejects_source_foreign_and_replacement_owners() {
    let facts=facts();let reps=RepresentationPlan::default();
    let native=crate::parser::parse_hierarchy_type("java.util.Enumeration<java.lang.Object>");
    assert!(EffectiveFacts::new(&facts).native_enumeration_element_type(&native).is_some());
    assert!(EffectiveFacts::new(&facts).native_enumeration_element_type(&crate::parser::parse_hierarchy_type("foreign.Enumeration<java.lang.Object>")).is_none());
    let parsed=crate::parser::parse_java_source("class Enumeration<T>{}");
    let source=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).facts;
    let bare=crate::parser::parse_hierarchy_type("Enumeration<java.lang.Object>");
    assert!(EffectiveFacts::new(&source).native_enumeration_element_type(&bare).is_none());
    assert!(EffectiveFacts::new(&source).native_enumeration_element_type(&native).is_some(),"unrelated SOURCE short owner does not steal selected native QName");
    for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
        let mut changed=facts.clone();changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
            type_name:"java.util.Enumeration".into(),rust_type_name:"Enumeration".into(),reference_identity_method:None,provenance,
        });
        assert!(EffectiveFacts::new(&changed).native_enumeration_element_type(&native).is_none(),"equal Rust spelling does not certify original native backend");
        assert!(property_names_result_shape(&parent(false),&changed,&reps).is_none());
    }
}

#[test]
fn nullable_enumeration_handle_and_nullable_item_keep_distinct_option_layers() {
    let facts = facts();
    let reps = RepresentationPlan::default();
    for owner in ["Enumeration", "java.util.Enumeration"] {
        for nullable_item in [false, true] {
            let child = object_shape(false, nullable_item, &facts, &reps).unwrap();
            let mut cursor = crate::shape_projection::native_cursor_shape_with_element(owner, child);
            let item = if nullable_item { "Option<JavaErasedValue>" } else { "JavaErasedValue" };
            assert_eq!(render(&cursor, &facts), format!("Enumeration<{item}>"));
            cursor.java_ty = crate::types::nullable_java_type(cursor.java_ty);
            assert_eq!(render(&cursor, &facts), format!("Option<Enumeration<{item}>>"),
                "a nullable cursor keeps its outer shell independently of its canonical item");

            // Exercise the nominal renderer directly: the slot renderer may
            // already split outer nullability before asking for its payload.
            let direct = crate::slot_render::rust_type_for_java_type_with_facts_and_representations(
                &cursor.java_ty, &facts, &reps,
            );
            let RustType::Option(payload) = direct else {
                panic!("nullable Enumeration lost its cursor shell: {direct:?}");
            };
            assert!(matches!(payload.as_ref(), RustType::Generic { base, args }
                if base == "Enumeration" && args.len() == 1));
            let facts_only = crate::slot_render::rust_type_for_java_type_with_facts(&cursor.java_ty, &facts);
            assert!(matches!(facts_only, RustType::Option(_)),
                "contextual and facts-only nominal renderers must agree on cursor nullability");
        }
    }
}
