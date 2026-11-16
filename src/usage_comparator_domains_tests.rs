use super::*;

fn locals(source: &str) -> HashMap<String, crate::slot_shape::RustSlotShape> {
    let parsed = crate::parser::parse_java_source(source);
    // Test labels come from the unchanged Java declaration text. The
    // Main-based frontend may already allocate source_name/BindingId names.
    let parsed_owner = &parsed.program.types[0];
    let parsed_method = parsed_owner.members.iter().find_map(|member| match member {
        crate::java_ir::Member::Method(method) if method.name == "run" => Some(method), _ => None,
    }).unwrap();
    let mut declarations = Vec::new();
    crate::semantic_analysis::walk_block_stmts(parsed_method.body.as_ref().unwrap(), &mut |stmt| {
        if let crate::java_ir::Stmt::VarDecl { original_span, .. } = stmt {
            let text = &source[original_span.start()..original_span.end()];
            let header = text.split('=').next().unwrap();
            let label = header.split_whitespace().last().unwrap().trim_end_matches(';');
            assert!(!label.contains(','), "this single-declarator fixture must have an exact source label: {text}");
            declarations.push((original_span.clone(), label.to_owned()));
        }
    });
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.extend_from(resolved.facts.clone());
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program, &facts, &crate::facts::FactSet::default(),
    );
    let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
    let signatures = crate::signature::solve_signatures_with_facts(
        &resolved.program, &representations, &semantic.usage, &semantic.facts,
    );
    let owner = &resolved.program.types[0];
    let method = owner.members.iter().find_map(|member| match member {
        crate::java_ir::Member::Method(method) if method.name == "run" => Some(method),
        _ => None,
    }).unwrap();
    let signature = signatures.method_signature(owner, method).unwrap();
    let mut result = HashMap::new();
    for (span, label) in declarations {
        let mut bindings = Vec::new();
        crate::semantic_analysis::walk_block_stmts(method.body.as_ref().unwrap(), &mut |stmt| {
            if let crate::java_ir::Stmt::VarDecl { original_span, binding: Some(binding), .. } = stmt
                && original_span == &span { bindings.push(binding.clone()); }
        });
        assert_eq!(bindings.len(), 1, "source declaration {label} must retain one exact resolved binding at {span:?}");
        let locals = signature.locals().iter().filter(|local| local.binding() == &bindings[0]).collect::<Vec<_>>();
        assert_eq!(locals.len(), 1, "source declaration {label} must select its exact solved local binding");
        assert!(result.insert(label, locals[0].shape().clone()).is_none());
    }
    result
}
fn input_nullable(shape: &crate::slot_shape::RustSlotShape) -> bool {
    let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(&shape.java_ty, &[0]).unwrap();
    crate::types::nullable_element_type(&child).is_some()
}
#[test]
fn retained_comparator_input_domain_joins_body_and_incoming_null_without_changing_nominal_descriptor() {
    let shapes = locals(r#"
        import java.util.*;
        class ComparatorDomainProbe {
            static void run() {
                Comparator<Integer> observed = (a,b) -> a == null ? -1 : a.compareTo(b);
                Comparator<Integer> observedAlias = observed;
                Arrays.asList(1,2).stream().max(observedAlias);
                Comparator<Integer> incoming = (a,b) -> a.compareTo(b);
                Comparator<Integer> incomingAlias = incoming;
                Arrays.asList((Integer)null,9).stream().max(incomingAlias);
                Comparator<Integer> ordinary = (a,b) -> a.compareTo(b);
                Arrays.asList(1,2).stream().max(ordinary);
            }
        }
    "#);
    for name in ["observed", "observedAlias", "incoming", "incomingAlias"] {
        let shape = &shapes[name];
        assert!(input_nullable(shape), "{name}: {shape:?}");
        assert!(shape.optional_element_type().is_none(), "input null does not make callback null: {shape:?}");
        let nominal = crate::slot_shape::RustSlotShape::nominal_child_type_at_path(shape.nominal_java_type(), &[0]).unwrap();
        assert!(crate::types::nullable_element_type(&nominal).is_none(), "nominal Java Integer must remain required: {shape:?}");
    }
    assert!(!input_nullable(&shapes["ordinary"]), "unrelated nonnullable callback keeps its own ABI: {:?}", shapes["ordinary"]);
}
#[test]
fn nonnull_filter_does_not_export_the_original_nullable_source_domain_to_comparator() {
    let shapes = locals(r#"
        import java.util.*;
        class FilteredComparatorDomainProbe {
            static void run() {
                Comparator<Integer> filtered = (a,b) -> a.compareTo(b);
                Arrays.asList((Integer)null,9).stream().filter(Objects::nonNull).max(filtered);
            }
        }
    "#);
    assert!(!input_nullable(&shapes["filtered"]), "nonnull filter establishes a fresh required input domain: {:?}", shapes["filtered"]);
}

#[test]
fn selected_post_map_nullable_result_reaches_retained_comparator_input() {
    let shapes = locals(r#"
        import java.util.*;
        class MappedComparatorDomainProbe {
            static void run() {
                Comparator<Integer> mapped = (a,b) -> a.compareTo(b);
                Comparator<Integer> alias = mapped;
                Arrays.asList(1,2).stream().map(value -> value == 1 ? (Integer)null : value).max(alias);
                Comparator<Integer> required = (a,b) -> a.compareTo(b);
                Arrays.asList(1,2).stream().map(value -> value + 1).max(required);
            }
        }
    "#);
    for name in ["mapped", "alias"] {
        assert!(input_nullable(&shapes[name]), "actual mapped result must reach {name}: {:?}", shapes[name]);
    }
    assert!(!input_nullable(&shapes["required"]), "the original map input is not a nullable result: {:?}", shapes["required"]);
}

#[test]
fn null_observation_inside_another_declaration_does_not_widen_native_lambda_input() {
    let shapes = locals(r#"
        import java.util.*;
        class ComparatorObservationScopeProbe {
            static void run() {
                Comparator<Integer> outer = (a,b) -> {
                    class Local { Integer a; boolean test() { return a == null; } }
                    return a.compareTo(b);
                };
                Arrays.asList(1,2).stream().max(outer);
            }
        }
    "#);
    assert!(!input_nullable(&shapes["outer"]), "a local class field is not the lambda parameter: {:?}", shapes["outer"]);
}

#[test]
fn declared_list_return_receives_selected_cast_null_element_seed() {
    let parsed = crate::parser::parse_java_source("import java.util.*; class ListReturnDomainProbe {static List<Integer> values(){return Arrays.asList((Integer)null,9);}}");
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let mut facts = crate::stdlib::rust_stdlib_signature_facts(); facts.extend_from(resolved.facts.clone());
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &crate::facts::FactSet::default());
    let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
    let signatures = crate::signature::solve_signatures_with_facts(&resolved.program, &representations, &semantic.usage, &semantic.facts);
    let owner=&resolved.program.types[0];
    let method=owner.members.iter().find_map(|member|match member {crate::java_ir::Member::Method(method) if method.name=="values"=>Some(method),_=>None}).unwrap();
    let shape=signatures.method_signature(owner,method).unwrap().return_shape().unwrap();
    assert!(input_nullable(shape), "declared return owns nullable elements: {shape:?}");
    assert!(shape.optional_element_type().is_none(), "factory root remains nonnull: {shape:?}");
}
