use super::*;

const ROOT: &str = "package owned; public abstract class Root { protected abstract int value(); public int run(){return value();} }";
const QUALIFIED: &str = "final class First extends owned.Root { int state; protected int value(){return ++state;} } final class Second extends owned.Root { protected int value(){return 2;} } interface Maker {owned.Root make();} class Builder implements Maker {public First make(){return new First();}} class Envelope {static class Token {}} class OtherEnvelope {}";
const SIMPLE: &str = "package owned; final class First extends Root { int state; protected int value(){return ++state;} } final class Second extends Root { protected int value(){return 2;} } interface Maker {Root make();} class Builder implements Maker {public First make(){return new First();}} class Envelope {static class Token {}} class OtherEnvelope {}";

fn planned(sources: &[&str]) -> crate::BatchTranslationContextBuild {
    let mut parsed = sources.iter().map(|source| crate::parser::parse_java_source(source)).collect::<Vec<_>>();
    for unit in &parsed { assert!(!unit.diagnostics.has_errors(), "{:?}", unit.diagnostics); }
    let receipt = {
        let mut units = parsed.iter_mut().zip(sources).map(|(unit, text)| (&mut unit.program, *text)).collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt(&mut units).unwrap()
    };
    for (unit, text) in parsed.iter_mut().zip(sources) { crate::prepare_program_after_parse(&mut unit.program, text); }
    {
        let mut units = parsed.iter_mut().map(|unit| &mut unit.program).collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units { binders.normalize(unit); }
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let mut namespace = Program::default();
    for unit in &parsed { crate::merge_program_context(&mut namespace, unit.program.clone()); }
    let inputs = parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>();
    let prepared = receipt.seal_prepared(&namespace, &inputs,
        crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&namespace);
    let external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    crate::build_batch_translation_context(namespace, Program::default(), true, &external, &emission, None,
        std::time::Instant::now(), Some(prepared))
}
fn declaration<'a>(context: &'a crate::BatchTranslationContext, canonical: &str) -> &'a TypeDecl {
    all_types(&context.support_program).into_iter().find(|ty|
        ty.source_names.as_ref().is_some_and(|identity| identity.canonical == canonical)).unwrap()
}

#[test]
fn qualified_source_hierarchy_joins_original_owner_before_carrier_and_signatures() {
    for (source, first, second) in [(QUALIFIED, "First", "Second"), (SIMPLE, "owned.First", "owned.Second")] {
        let build = planned(&[ROOT, source]); let c = &build.context;
        let root = declaration(c, "owned.Root");
        let entry = c.representations.type_representation(&root.name).unwrap();
        assert!(c.representations.same_current_source_owner_in_program(&root.name, "owned.Root", &c.semantic.facts, &c.support_program));
        assert_eq!(c.representations.type_representation("owned.Root"), Some(entry), "no exact canonical fallback may mask its source owner");
        let ObjectRepresentation::SourceHierarchyCarrier { variants, .. } = entry.representation() else { panic!("missing original-header carrier: {entry:?}"); };
        for name in [first, second] {
            let child = declaration(c, name);
            assert!(entry.direct_subtypes().contains(&child.name), "missing current original edge {name}");
            assert!(variants.contains(&crate::java_naming::rust_name_for_java_named_type(&child.name)), "missing owning variant {name}");
            assert!(c.representations.storage_placement_for(&child.name).shared(), "original allocation header required before signatures");
            assert!(!c.representations.same_current_source_owner_in_program(&root.name, &child.name, &c.semantic.facts, &c.support_program));
        }
        assert!(!c.representations.types.contains_key("owned.Root") || root.name == "owned.Root", "no duplicate canonical strategy");
    }
}

#[test]
fn source_hierarchy_alias_requires_exact_prepared_namespace_and_current_identity() {
    let build = planned(&[ROOT, QUALIFIED]); let c = &build.context;
    let root = declaration(c, "owned.Root");
    let receipt = c.source_symbols.current_prepared_source_aliases(&c.support_program).unwrap();
    let mut stale = c.support_program.clone();
    stale.types.iter_mut().find(|ty| ty.name == root.name).unwrap().source_names.as_mut().unwrap().binary.push_str("$stale");
    assert!(!c.representations.same_current_source_owner_in_program(&root.name, "owned.Root", &c.semantic.facts, &stale));
    let refused = plan_representations_with_prepared_source_aliases(&stale, &c.semantic.facts, Some(&receipt));
    assert!(refused.prepared_source_aliases.is_empty(), "a lease for a different current Program cannot normalize edges");
    let mut duplicate = c.support_program.clone(); duplicate.types.push(root.clone());
    assert!(!c.representations.same_current_source_owner_in_program(&root.name, "owned.Root", &c.semantic.facts, &duplicate));
    let mut namespace = c.support_program.clone(); namespace.package = Some("foreign".into());
    assert!(!c.representations.same_current_source_owner_in_program(&root.name, "owned.Root", &c.semantic.facts, &namespace));
    let mut reparented = c.support_program.clone();
    let envelope = reparented.types.iter_mut().find(|ty| ty.name == declaration(c, "Envelope").name).unwrap();
    let index = envelope.members.iter().position(|member| matches!(member, Member::Type(_))).unwrap();
    let nested = envelope.members.remove(index);
    reparented.types.iter_mut().find(|ty| ty.name == declaration(c, "OtherEnvelope").name).unwrap().members.push(nested);
    let old_names = all_types(&c.support_program).into_iter().map(|ty| (ty.name.clone(), ty.source_names.clone())).collect::<std::collections::BTreeMap<_, _>>();
    let new_names = all_types(&reparented).into_iter().map(|ty| (ty.name.clone(), ty.source_names.clone())).collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(old_names, new_names, "regression specifically retains wire names and original identities");
    assert!(!c.representations.same_current_source_owner_in_program(&root.name, "owned.Root", &c.semantic.facts, &reparented), "current declaration parents participate in the source namespace lease");
    for mutation in 0..4 {
        let mut changed = c.support_program.clone();
        let declaration = changed.types.iter_mut().find(|ty| ty.name == root.name).unwrap();
        match mutation {
            0 => declaration.kind = TypeKind::Interface,
            1 => declaration.span = crate::diagnostics::Span::new(declaration.span.start() + 1, declaration.span.end() + 1),
            2 => declaration.type_params.push("Root".into()),
            _ => declaration.type_param_bounds.push(Some(JavaType::Named { name: "foreign.Bound".into(), args: vec![] })),
        }
        assert!(!c.representations.same_current_source_owner_in_program(&root.name, "owned.Root", &c.semantic.facts, &changed), "current declaration binder/kind/span mutation {mutation} cannot reuse old alias authority");
    }
    assert!(plan_representations(&c.support_program, &c.semantic.facts).prepared_source_aliases.is_empty());
}

#[test]
fn foreign_same_leaf_and_ambiguous_source_aliases_cannot_join_hierarchy_owners() {
    let build = planned(&[ROOT, QUALIFIED, "package foreign; public class Root {}"]); let c = &build.context;
    let owned = declaration(c, "owned.Root"); let foreign = declaration(c, "foreign.Root");
    assert!(c.representations.same_current_source_owner_in_program(&owned.name, "owned.Root", &c.semantic.facts, &c.support_program));
    for other in [foreign.name.as_str(), "foreign.Root", "absent.Root"] {
        assert!(!c.representations.same_current_source_owner_in_program("owned.Root", other, &c.semantic.facts, &c.support_program));
    }
    let lease = c.source_symbols.current_prepared_source_aliases(&c.support_program).unwrap();
    assert_ne!(lease.aliases_for(&c.support_program).unwrap().get("Root").and_then(Option::as_deref), Some(owned.name.as_str()), "duplicate leaf is never an owned simple-name proof");
}

#[test]
fn selected_source_owner_override_vetoes_all_certified_spellings() {
    let build = planned(&[ROOT, QUALIFIED]); let c = &build.context;
    let root = declaration(c, "owned.Root");
    let lease = c.source_symbols.current_prepared_source_aliases(&c.support_program).unwrap();
    for spelling in [&root.name, &root.source_names.as_ref().unwrap().canonical, &root.source_names.as_ref().unwrap().binary] {
        for member_override in [false, true] {
            let mut facts = c.semantic.facts.clone();
            if member_override {
                facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
                    receiver_type: Some(spelling.clone()), method_name: "run".into(), arg_count: Some(0),
                    returns_result: true, provenance: FactProvenance::UserOverride,
                });
            } else {
                facts.hierarchy_overrides.push(HierarchyOverride { type_name: spelling.clone(), strategy: HierarchyStrategy::ConcreteStruct, provenance: FactProvenance::UserOverride });
            }
            assert!(!c.representations.same_current_source_owner_in_program(&root.name, "owned.Root", &facts, &c.support_program));
            let plan = plan_representations_with_prepared_source_aliases(&c.support_program, &facts, Some(&lease));
            assert!(plan.prepared_source_aliases.get("owned.Root").is_none_or(Option::is_none));
            assert!(plan.prepared_source_aliases.get(&root.name).is_none_or(Option::is_none));
            assert!(!plan.covariant_parent_view_roots.contains(&root.name));
        }
    }
}
