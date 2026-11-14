use super::*;
#[test]
fn deeper_generic_hidden_field_plans_keep_actual_declaring_initializer_origins() {
    let parsed = crate::parser::parse_java_source(
        "class Grand<T>{int value=7;} class Parent<U> extends Grand<U>{int value=8;} class Child extends Parent<Integer>{int own=9;}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program,
        &resolved.facts,
        &FactSet::default(),
    );
    let representations =
        crate::representation::plan_representations(&resolved.program, &semantic.facts);
    let signatures = crate::signature::solve_signatures_with_facts(
        &resolved.program,
        &representations,
        &semantic.usage,
        &semantic.facts,
    );
    let child = resolved
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Child")
        .unwrap();
    let refs = crate::inherited_members::inherited_instance_field_refs_for_type_in_programs(
        child,
        &[&resolved.program],
    );
    let plans = plan_constructor_field_values_with_inherited_field_refs(
        child,
        None,
        &signatures,
        refs.clone(),
        &semantic.facts,
    );
    let mut admitted = 0;
    for plan in &plans {
        let ConstructorFieldValuePlan::FieldInitializer { value, .. } = plan else {
            continue;
        };
        let (storage, _) = constructor_field_name_and_shape(plan);
        for inherited in &refs {
            let name =
                crate::inherited_members::inherited_instance_field_rust_name_for_type_in_programs(
                    child,
                    inherited,
                    &[&resolved.program],
                );
            if &name != storage {
                continue;
            }
            let owner = resolved
                .program
                .types
                .iter()
                .find(|ty| ty.name == inherited.declaring_type())
                .unwrap();
            let field = exact_declared_instance_initializer(owner, &inherited.field().name, value)
                .expect(
                    "planner retains exact owning field expression despite storage-name remapping",
                );
            assert!(std::ptr::eq(field, inherited.field()));
            for foreign in resolved
                .program
                .types
                .iter()
                .filter(|other| other.name != owner.name)
            {
                assert!(exact_declared_instance_initializer(foreign, &field.name, value).is_none());
            }
            admitted += 1;
        }
    }
    assert_eq!(
        admitted, 2,
        "both hidden ancestor declarations survive in the actual inherited field plan"
    );
}
