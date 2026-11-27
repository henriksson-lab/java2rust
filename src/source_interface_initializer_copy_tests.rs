use super::*;

const SOURCE: &str = include_str!("../tests/fixtures/CloneDefaultsEntry.java");

fn finalized(source: &str) -> (Program, FactSet, RepresentationPlan, crate::signature::SignaturePlan) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program, source)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let program = resolved.program;
    let semantic = crate::semantic_analysis::analyze_program(&program, &facts, &FactSet::default());
    facts = semantic.facts;
    facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
        &program, &semantic.usage, &facts);
    let aliases = symbols.current_prepared_source_aliases(&program).unwrap();
    let mut reps = crate::representation::plan_representations_with_prepared_source_aliases(
        &program, &facts, Some(&aliases));
    reps.project_source_hierarchy_carriers_into_facts(&mut facts);
    let signatures = crate::signature::solve_signatures_and_provider_storage(
        &program, &mut reps, &semantic.usage, &mut facts, &program, None).into_parts().0;
    reps.source_generic_allocations = signatures.source_generic_allocations.clone();
    reps.install_hierarchy_products(&program, &signatures);
    (program, facts, reps, signatures)
}

fn creation_blocked(program: &Program, recipe: &crate::source_callbacks::SourceCallbackHeaderRecipe) -> bool {
    let mut all = Vec::new();
    declarations(&program.types, &mut all);
    let symbols = crate::resolve::source_symbols_from_canonical_program(program);
    let JavaType::Named { name, .. } = &recipe.owner else { panic!("SOURCE owner") };
    has_known_uncanonical_creation(program, name, &all, &symbols, Some(recipe))
}

#[test]
fn exact_initializer_copies_do_not_confuse_unrelated_default_fields() {
    let (program, facts, reps, signatures) = finalized(SOURCE);
    let interface = program.types.iter().find(|ty| ty.kind == TypeKind::Interface).unwrap();
    let recipe = crate::source_callbacks::source_producer_header_recipe(
        interface, &program, &facts, &reps, &signatures).expect("current genuine producer");
    let copies = crate::class_initialization::FieldInitializerCopies::capture(interface)
        .expect("real materialized field initializer");
    assert!(copies.contains(0));
    assert!(!creation_blocked(&program, &recipe.header));
    assert!(current_header_copy_contract(&recipe.header.owned_shape, Some(&program),
        Some(&signatures), &facts, &reps).is_some());
}

#[test]
fn malformed_initializer_copies_keep_the_conservative_origin_check() {
    let (program, facts, reps, signatures) = finalized(SOURCE);
    let interface = program.types.iter().find(|ty| ty.kind == TypeKind::Interface).unwrap();
    let recipe = crate::source_callbacks::source_producer_header_recipe(
        interface, &program, &facts, &reps, &signatures).unwrap();
    for duplicate in [false, true] {
        let mut changed = program.clone();
        let interface = changed.types.iter_mut().find(|ty| ty.kind == TypeKind::Interface).unwrap();
        let method = interface.members.iter_mut().find_map(|member| match member {
            Member::Method(method) if crate::class_initialization::is_initializer(method) => Some(method),
            _ => None,
        }).unwrap();
        let body = method.body.as_mut().unwrap();
        if duplicate {
            body.statements.push(body.statements[0].clone());
        } else {
            let Stmt::Assign { value, .. } = &mut body.statements[0] else { panic!("field copy") };
            *value = Expr::Cast { origin: Default::default(), ty: recipe.header.owner.clone(), expr: Box::new(value.clone()) };
        }
        assert!(crate::class_initialization::FieldInitializerCopies::capture(interface).is_none());
        assert!(creation_blocked(&changed, &recipe.header), "malformed copy remains inspected");
    }
}

#[test]
fn real_static_blocks_and_ordinary_assignments_are_not_field_copy_exemptions() {
    for assignment in [
        "static { DEFAULT = input -> input; }",
        "static void replace() { DEFAULT = input -> input; }",
    ] {
        let source = format!("{SOURCE}\nclass CloneDefaultsAssignments {{\n\
            static CloneDefaultsConverter<String,RuntimeException> DEFAULT;\n{assignment}\n}}");
        let (program, facts, reps, signatures) = finalized(&source);
        let interface = program.types.iter().find(|ty| ty.kind == TypeKind::Interface).unwrap();
        let recipe = crate::source_callbacks::source_producer_header_recipe(
            interface, &program, &facts, &reps, &signatures).unwrap();
        assert!(creation_blocked(&program, &recipe.header));
        assert!(current_header_copy_contract(&recipe.header.owned_shape, Some(&program),
            Some(&signatures), &facts, &reps).is_none());
    }
}

#[test]
fn public_translation_keeps_certified_shallow_clone_with_default_name_collisions() {
    let translated = crate::translate_source(SOURCE);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.find("impl CloneDefaultsEntry {").expect("actual SOURCE owner impl");
    let method = translated.rust[owner..].find("pub fn copy(").expect("actual copy method") + owner;
    let tail = &translated.rust[method..];
    let end = tail.find("\n    pub fn ").unwrap_or(tail.len());
    let body = &tail[..end];
    assert!(body.contains("__java_shallow_clone_payload"), "{body}");
    assert!(!body.contains("compile_error"), "{body}");
}
