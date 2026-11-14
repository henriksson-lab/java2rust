use super::*;
use crate::original_string_type_binding::PreparedNamespaceMerge;

const MINIMAL: &str = include_str!("../tests/fixtures/covariant_parent_minimal/CovariantDiamondProbe.java");
const STATEFUL: &str = include_str!("../tests/fixtures/covariant_parent_stateful/CovariantDiamondProbe.java");
fn planned(source: &str) -> crate::BatchTranslationContextBuild {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let mut program = parsed.program;
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut program, source)]).unwrap();
    crate::prepare_program_after_parse(&mut program, source);
    {
        let mut units = [&mut program];
        crate::qualify_duplicate_program_type_names(&mut units);
        let catalog = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        catalog.normalize(units[0]);
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let prepared = receipt.seal_prepared(&program, &[&program], PreparedNamespaceMerge::Empty).unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&program);
    let external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    crate::build_batch_translation_context(program, Program::default(), true, &external, &emission, None,
        std::time::Instant::now(), Some(prepared))
}
fn owner<'a>(context: &'a crate::BatchTranslationContext, name: &str) -> &'a TypeDecl {
    context.support_program.types.iter().find(|ty| ty.source_names.as_ref()
        .is_some_and(|names| names.canonical == format!("p.{name}"))).unwrap()
}
fn value_shape(context: &crate::BatchTranslationContext, name: &str) -> crate::slot_shape::RustSlotShape {
    let ty = owner(context, name);
    let method = ty.members.iter().find_map(|m| match m { Member::Method(m) if m.name == "value" => Some(m), _ => None }).unwrap();
    context.signatures.method_signature(ty, method).unwrap().return_shape_cloned().unwrap()
}
#[test]
fn minimal_parent_return_demand_plans_every_original_owning_variant_before_signatures() {
    let build = planned(MINIMAL); let c = &build.context;
    for name in ["Value", "Sub"] {
        assert!(c.representations.storage_placement_for(&owner(c,name).name).shared(), "{name} must own its original Java allocation");
    }
    let root = owner(c,"Value");
    let ObjectRepresentation::SourceHierarchyCarrier { variants, .. } = c.representations.type_representation(&root.name).unwrap().representation() else {panic!("missing parent view");};
    for name in ["Value", "Sub"] {assert!(variants.contains(&crate::java_naming::rust_name_for_java_named_type(&owner(c,name).name)));}
    let actual = value_shape(c,"Implementation"); let target = value_shape(c,"A");
    assert!(c.representations.source_covariant_parent_payload_constructor(&actual,&target,&c.semantic.facts,&c.support_program).is_some());
    let no_receipt = plan_representations(&c.support_program,&c.semantic.facts);
    assert!(no_receipt.source_covariant_parent_payload_constructor(&actual,&target,&c.semantic.facts,&c.support_program).is_none(),"no-owned path cannot acquire proper-view proof");
}
#[test]
fn source_parent_result_adapter_uses_real_plans_and_preserves_nulls_errors_and_call_once() {
    use crate::exception_plan::MethodExceptionPlan as Effect;
    for source in [MINIMAL, STATEFUL] {
        let build = planned(source); let c = &build.context;
        let mut actual=value_shape(c,"Implementation"); let mut target=value_shape(c,"A");
        let constructor=c.representations.source_covariant_parent_payload_constructor(&actual,&target,&c.semantic.facts,&c.support_program).unwrap();
        // Exercise null/effect combinators on the same admitted physical
        // schemas; the executable fixtures separately prove actual producers.
        if actual.optional_element_type().is_none() {actual.java_ty=JavaType::Nullable(Box::new(actual.java_ty.clone()));}
        if target.optional_element_type().is_none() {target.java_ty=JavaType::Nullable(Box::new(target.java_ty.clone()));}
        let result=crate::representation_lowering::adapt_covariant_source_parent_result("call_once()",&actual,&target,Effect::new(true),Effect::new(true),&c.semantic.facts,&c.representations,&c.support_program).unwrap();
        assert_eq!(result.matches("call_once()").count(),1,"{result}");
        assert!(result.contains(".map(|__java_covariant_result|") && result.contains(".map(|__java_covariant|"),"{result}");
        assert!(result.contains(&constructor),"{result}");
        assert!(!result.contains("expect(")&&!result.contains("Rc::new")&&!result.contains("RefCell::new"),"{result}");
        assert!(crate::representation_lowering::adapt_covariant_source_parent_result("call_once()",&actual,&target,Effect::new(true),Effect::new(false),&c.semantic.facts,&c.representations,&c.support_program).is_none());
    }
}
#[test]
fn source_parent_return_view_rejects_foreign_identity_borrowed_payload_and_overridden_owner() {
    let build=planned(MINIMAL);let c=&build.context;
    let actual=value_shape(c,"Implementation");let target=value_shape(c,"A");
    let mut borrowed=actual.clone();borrowed.ownership=crate::slot_shape::OwnershipShape::SharedBorrow;
    assert!(c.representations.source_covariant_parent_payload_constructor(&borrowed,&target,&c.semantic.facts,&c.support_program).is_none());
    let mut foreign=target.clone();foreign.java_ty=JavaType::Named{name:"foreign.Value".into(),args:vec![]};foreign.nominal_java_ty=None;
    assert!(c.representations.source_covariant_parent_payload_constructor(&actual,&foreign,&c.semantic.facts,&c.support_program).is_none());
    let mut facts=c.semantic.facts.clone();facts.hierarchy_overrides.push(HierarchyOverride{type_name:owner(c,"Value").name.clone(),strategy:HierarchyStrategy::ConcreteStruct,provenance:FactProvenance::UserOverride});
    assert!(c.representations.source_covariant_parent_payload_constructor(&actual,&target,&facts,&c.support_program).is_none());
}
#[test]
fn covariant_parent_family_inventory_does_not_drop_generic_descendant_edges() {
    let source=MINIMAL.replace("interface A", "class Mid<T> extends Value {} class Gen<T> extends Mid<T> {} interface A");
    let build=planned(&source);let c=&build.context;
    assert!(c.representations.covariant_parent_view_roots.is_empty(),"known generic family cannot be silently truncated");
}
#[test]
fn covariant_parent_demand_rejects_stale_namespace_lease_and_both_owner_overrides() {
    let build=planned(MINIMAL);let c=&build.context;
    let receipt=c.source_symbols.current_prepared_source_aliases(&c.support_program).unwrap();
    let mut foreign=c.support_program.clone();foreign.package=Some("foreign".into());
    let stale=plan_representations_with_prepared_source_aliases(&foreign,&c.semantic.facts,Some(&receipt));
    assert!(stale.covariant_parent_view_roots.is_empty());
    assert!(c.source_symbols.current_prepared_source_aliases(&foreign).is_none());
    let mut changed_identity=c.support_program.clone();
    let root=changed_identity.types.iter_mut().find(|ty|ty.name==owner(c,"Value").name).unwrap();
    root.source_names.as_mut().unwrap().binary.push_str("$Foreign");
    assert!(c.representations.source_covariant_parent_payload_constructor(
        &value_shape(c,"Implementation"),&value_shape(c,"A"),&c.semantic.facts,&changed_identity).is_none(),
        "a saved alias cannot lease a foreign current declaration identity");
    for name in ["Value","Sub"] {
        for spelling in [owner(c,name).name.clone(),owner(c,name).source_names.as_ref().unwrap().canonical.clone()] {
            let mut facts=c.semantic.facts.clone();
            facts.hierarchy_overrides.push(HierarchyOverride{type_name:spelling,strategy:HierarchyStrategy::ConcreteStruct,provenance:FactProvenance::UserOverride});
            let refused=plan_representations_with_prepared_source_aliases(&c.support_program,&facts,Some(&receipt));
            assert!(refused.covariant_parent_view_roots.is_empty(),"selected {name} identity cannot seed view demand");
        }
    }
}
#[test]
fn single_interface_concrete_covariance_also_demands_original_parent_header() {
    let build=planned("package p; class Value {} class Sub extends Value {} interface A {Value value();} class Implementation implements A {public Sub value(){return new Sub();}}");
    let c=&build.context;
    assert!(c.representations.covariant_parent_view_roots.contains(&owner(c,"Value").name));
    assert!(c.representations.storage_placement_for(&owner(c,"Value").name).shared());
    assert!(c.representations.storage_placement_for(&owner(c,"Sub").name).shared());
}

#[test]
fn covariant_parent_constructor_rejects_changed_current_direct_superclass() {
    let build = planned(MINIMAL);
    let c = &build.context;
    let actual = value_shape(c, "Implementation");
    let target = value_shape(c, "A");
    let constructor = |program: &Program| c.representations.source_covariant_parent_payload_constructor(
        &actual, &target, &c.semantic.facts, program);
    assert!(constructor(&c.support_program).is_some());
    for parent in [None, Some("java.lang.Object"), Some("foreign.Value"), Some("Value<Object>")] {
        let mut current = c.support_program.clone();
        let child = current.types.iter_mut().find(|ty| ty.name == owner(c, "Sub").name).unwrap();
        let original_identity = child.source_names.clone();
        child.extends = parent.map(str::to_owned);
        assert_eq!(child.source_names, original_identity);
        assert!(constructor(&current).is_none(), "a cached parent edge cannot lease current {parent:?}");
    }
    let mut equivalent = c.support_program.clone();
    equivalent.types.iter_mut().find(|ty| ty.name == owner(c, "Sub").name).unwrap().extends =
        Some(owner(c, "Value").source_names.as_ref().unwrap().canonical.clone());
    assert!(constructor(&equivalent).is_some(), "same original edge through canonical source alias remains valid");
}

#[test]
fn covariant_parent_constructor_revalidates_each_intermediate_identity_topology_and_override() {
    let source = MINIMAL.replace("class Sub extends Value", "class Middle extends Value {} class Sub extends Middle");
    let build = planned(&source);
    let c = &build.context;
    let actual = value_shape(c, "Implementation");
    let target = value_shape(c, "A");
    let constructor = |program: &Program, facts: &FactSet| c.representations.source_covariant_parent_payload_constructor(
        &actual, &target, facts, program);
    assert!(constructor(&c.support_program, &c.semantic.facts).is_some());
    for change in ["remove-edge", "reparent", "identity", "generic-owner", "generic-edge", "missing-identity"] {
        let mut current = c.support_program.clone();
        let middle = current.types.iter_mut().find(|ty| ty.name == owner(c, "Middle").name).unwrap();
        match change {
            "remove-edge" => middle.extends = None,
            "reparent" => middle.extends = Some("java.lang.Object".into()),
            "identity" => middle.source_names.as_mut().unwrap().binary.push_str("$Stale"),
            "generic-owner" => middle.type_params.push("T".into()),
            "generic-edge" => middle.extends = Some("Value<Object>".into()),
            "missing-identity" => middle.source_names = None,
            _ => unreachable!(),
        }
        for endpoint in ["Sub", "Value"] {
            let name = &owner(c, endpoint).name;
            let original = c.support_program.types.iter().find(|ty| &ty.name == name).unwrap();
            let unchanged = current.types.iter().find(|ty| &ty.name == name).unwrap();
            assert_eq!(original.source_names, unchanged.source_names);
            assert_eq!(original.extends, unchanged.extends);
        }
        assert!(constructor(&current, &c.semantic.facts).is_none(), "intermediate {change} must invalidate the ancestry receipt");
    }
    let middle = owner(c, "Middle");
    for spelling in [middle.name.clone(), middle.source_names.as_ref().unwrap().canonical.clone(), middle.source_names.as_ref().unwrap().binary.clone()] {
        let mut facts = c.semantic.facts.clone();
        facts.hierarchy_overrides.push(HierarchyOverride { type_name: spelling, strategy: HierarchyStrategy::ConcreteStruct, provenance: FactProvenance::UserOverride });
        assert!(constructor(&c.support_program, &facts).is_none(), "every intermediate original spelling must honor selected overrides");
    }
    assert!(constructor(&c.support_program, &c.semantic.facts).is_some());
}


#[test]
fn inherited_source_covariant_bridge_uses_actual_declaring_effect_and_maps_once() {
    const SOURCE: &str = include_str!("../tests/fixtures/covariant_parent_inherited_throw/InheritedThrowingCovariantProbe.java");
    let build = planned(SOURCE);
    let c = &build.context;
    let base = owner(c, "BaseImplementation");
    let child = owner(c, "Implementation");
    let interface = owner(c, "A");
    fn method(ty: &TypeDecl) -> Option<&crate::java_ir::MethodDecl> {
        ty.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "value" && method.body.is_some() => Some(method),
            _ => None,
        })
    }
    let implementation = method(base).expect("actual inherited body belongs to BaseImplementation");
    assert!(method(child).is_none(), "the child must forward its inherited source method");
    let target = interface.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "value" => Some(method), _ => None,
    }).unwrap();
    let graph = crate::usage::build_call_graph_with_facts(&c.support_program, &c.semantic.facts);
    let fallibility = crate::exception_plan::plan_program_fallibility_with_cast_context(
        &c.support_program, &graph, &c.semantic.facts, Some(&c.signatures), Some(&c.representations),
    );
    let exceptions = crate::exception_plan::plan_program_exceptions_with_fallibility(
        &c.support_program, &c.semantic.facts, &fallibility,
    );
    let actual_effect = exceptions.method_plan(base, implementation);
    let target_effect = exceptions.method_plan(interface, target);
    assert!(actual_effect.wrap_returns_in_result(), "the source declaring body's real throw must survive");
    assert!(target_effect.wrap_returns_in_result(), "the actual interface ABI propagates checked failure");
    assert!(!exceptions.method_plan(child, implementation).wrap_returns_in_result(),
        "a forwarding-owner lookup is not the original source method effect");
    let actual = c.signatures.required_method_signature(base, implementation).return_shape_cloned().unwrap();
    let target = value_shape(c, "A");
    assert!(actual.optional_element_type().is_some() && target.optional_element_type().is_some(),
        "actual null-producing implementation and parent ABI must both retain null");
    let adapted = crate::representation_lowering::adapt_covariant_source_parent_result(
        "declaring_body_once()", &actual, &target, actual_effect, target_effect,
        &c.semantic.facts, &c.representations, &c.support_program,
    ).expect("proper source-parent conversion retains Result and nullable header");
    assert_eq!(adapted.matches("declaring_body_once()").count(), 1);
    assert_eq!(adapted.matches(".map(|__java_covariant_result|").count(), 1, "{adapted}");
    assert_eq!(adapted.matches(".map(|__java_covariant|").count(), 1, "{adapted}");
    let fragments = crate::runtime_support::FragmentBuilder::new(None);
    let emitted = crate::representation_lowering::trait_impl_emissions_for_type_with_facts_and_exceptions(
        &c.representations, &c.support_program, child, &c.signatures, &c.semantic.facts,
        &exceptions, &fragments,
    );
    // Select the source A implementation before inspecting its value method;
    // other interfaces/runtime support can legitimately reuse the method name.
    let mut source_parent_bridges = 0;
    for item in emitted.iter().filter(|item| item.contains("impl A for ")) {
        let mut rest = item.as_str();
        while let Some(start) = rest.find("impl A for ") {
            rest = &rest[start..];
            let open = rest.find('{').unwrap();
            let mut depth = 0;
            let close = rest.char_indices().skip_while(|(index, _)| *index < open).find_map(|(index, ch)| {
                if ch == '{' { depth += 1; }
                if ch == '}' { depth -= 1; if depth == 0 { return Some(index); } }
                None
            }).unwrap();
            let body = &rest[open + 1..close];
            if body.contains("Implementation::value") {
                source_parent_bridges += 1;
                assert_eq!(body.matches("Implementation::value").count(), 1, "{body}");
                assert_eq!(body.matches(".map(|__java_covariant_result|").count(), 1, "{body}");
                assert!(!body.contains("Ok(Implementation::value"), "inherited Result must be mapped, not nested: {body}");
            }
            rest = &rest[close + 1..];
        }
    }
    assert!(source_parent_bridges > 0, "missing actual Implementation -> A bridge: {emitted:?}");
}
