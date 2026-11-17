use super::*;

fn solve(source: &str, configure: impl FnOnce(&mut FactSet)) -> (Program, SignaturePlan, FactSet, RepresentationPlan) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,source)])
        .expect("authentic original TYPE census");
    assert!(crate::prepare_program_after_parse(&mut parsed.program,source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let receipt = census.seal_prepared(&parsed.program,&[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,receipt).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation = true;
    configure(&mut facts);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,parsed.diagnostics,&symbols,&facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program,&facts,&FactSet::default());
    let mut facts = semantic.facts;
    let mut reps = crate::representation::plan_representations(&resolved.program,&facts);
    let plan = solve_signatures_and_provider_storage(&resolved.program,&mut reps,&semantic.usage,&mut facts,
        &resolved.program,None).into_parts().0;
    (resolved.program,plan,facts,reps)
}
fn method<'a>(plan: &'a SignaturePlan, owner: &str, name: &str) -> &'a MethodSignaturePlan {
    plan.methods.iter().find(|(key,_)| key.type_name()==owner && key.rust_name==name)
        .map(|(_,shape)|shape).expect(owner)
}
fn canonical_child(shape: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> bool {
    crate::shape_projection::native_collection_stored_child_shape(shape,0,facts,reps)
        .is_some_and(|child|crate::erased_reference_storage::canonical_header_slot(&child,facts))
}

#[test]
fn final_declaring_cursor_schema_reaches_both_generic_inherited_body_instances() {
    let (program,plan,facts,reps) = solve(include_str!("../tests/fixtures/InheritedPropertiesNamesProbe.java"), |_|{});
    for owner in ["NamesParent","NamesLeft","NamesRight"] {
        let count = method(&plan,owner,"count");
        for name in ["names","alias"] {
            let mut locals = count.locals().iter().filter(|local|local.binding().name()==name);
            let local = locals.next().expect(owner); assert!(locals.next().is_none());
            assert!(canonical_child(local.shape(),&facts,&reps), "{owner}.{name}: {:?}", local.shape());
            let original = method(&plan,"NamesParent","count").locals().iter()
                .find(|original|original.binding()==local.binding()).expect("same original binding");
            assert_eq!(local.shape().ownership,original.shape().ownership);
            assert_eq!(local.shape().borrow_target,original.shape().borrow_target);
            assert_eq!(local.shape().optional_element_type(),None);
        }
    }
    let mut stale = plan.clone();
    let key = stale.methods.keys().find(|key|key.type_name()=="NamesLeft" && key.rust_name=="count").unwrap().clone();
    let expected = stale.methods[&key].locals().iter().find(|local|local.binding().name()=="names").unwrap().shape().clone();
    let local = stale.methods.get_mut(&key).unwrap().locals.iter_mut().find(|local|local.binding().name()=="names").unwrap();
    let mut wrong = local.clone(); wrong.binding = BindingId::new(crate::binding_id::BindingKind::Local,"foreign",0);
    wrong.shape.erased_reference_storage = Default::default(); *local = wrong;
    replay_inherited_native_cursor_local_schemas(&program,&facts,&reps,&mut stale);
    assert!(!canonical_child(stale.methods[&key].locals().iter().find(|local|local.binding().name()=="foreign").unwrap().shape(),&facts,&reps),
        "foreign body/binding cannot acquire a stale declaring recipe: {expected:?}");
    let mut duplicate = plan.clone();
    let target = duplicate.methods.get_mut(&key).unwrap();
    let mut repeated = target.locals().iter().find(|local|local.binding().name()=="names").unwrap().clone();
    repeated.shape.erased_reference_storage = Default::default();
    *target.locals.iter_mut().find(|local|local.binding().name()=="names").unwrap() = repeated.clone();
    target.locals.push(repeated);
    replay_inherited_native_cursor_local_schemas(&program,&facts,&reps,&mut duplicate);
    assert!(duplicate.methods[&key].locals().iter().filter(|local|local.binding().name()=="names")
        .all(|local|!canonical_child(local.shape(),&facts,&reps)),"ambiguous target bindings are terminal");
    let mut missing_origin = program.clone();
    let parent = missing_origin.types.iter_mut().find(|owner|owner.name=="NamesParent").unwrap();
    for member in &mut parent.members {
        if let Member::Method(method) = member && method.name=="count" { method.original_type_context=None; }
    }
    let mut unproved = plan.clone();
    unproved.methods.get_mut(&key).unwrap().locals.iter_mut().find(|local|local.binding().name()=="names").unwrap()
        .shape.erased_reference_storage=Default::default();
    replay_inherited_native_cursor_local_schemas(&missing_origin,&facts,&reps,&mut unproved);
    assert!(!canonical_child(unproved.methods[&key].locals().iter().find(|local|local.binding().name()=="names").unwrap().shape(),&facts,&reps),
        "missing original declaring method cannot replay a saved slot recipe");
}

#[test]
fn own_override_and_source_cursor_do_not_borrow_inherited_native_schema() {
    let source = "import java.util.Properties; import java.util.Enumeration; class Parent {int count(Properties p){Enumeration<?> names=p.propertyNames();return names.hasMoreElements()?1:0;}} class Own extends Parent {int count(Properties p){return 9;}}";
    let (_,plan,_,_) = solve(source, |_|{});
    assert!(method(&plan,"Own","count").locals().is_empty(),"own override keeps its own body contract");
    let source = "class Enumeration<T>{} class Parent {Enumeration<?> names(){Enumeration<?> local=null;return local;}} class Child extends Parent {}";
    let (_,plan,facts,reps) = solve(source, |_|{});
    assert!(method(&plan,"Child","names").locals().iter().all(|local|!canonical_child(local.shape(),&facts,&reps)));
}

#[test]
fn selected_provider_property_names_cannot_publish_native_inherited_cursor_schema() {
    let source = "import java.util.Properties; import java.util.Enumeration; class Parent {int count(Properties p){Enumeration<?> names=p.propertyNames();return names.hasMoreElements()?1:0;}} class Child extends Parent {}";
    for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack] {
        let (_,plan,facts,reps) = solve(source, |facts| {
            facts.facade_abi_facts.push(crate::facts::FacadeAbiFact {
                key:crate::facts::CallableKey::method("java.util.Properties","propertyNames",crate::facts::Staticness::Instance,0),
                rust_path:"provider::names".into(),receiver:crate::facts::ReceiverAbi::BorrowedSelf,args:vec![],
                return_slot:crate::facts::FacadeSlot::Owned,result:crate::facts::ResultAbi::Plain,
                borrow_source:None,borrowed_return_recovery:None,provenance,
            });
            assert_eq!(facts.facade_abi_for_external_call("java.util.Properties","propertyNames",0,&[]).unwrap().provenance,provenance);
        });
        assert!(method(&plan,"Child","count").locals().iter().all(|local|!canonical_child(local.shape(),&facts,&reps)),"{provenance:?}");
    }
}
