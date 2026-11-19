use super::*;

fn analyzed(source: &str) -> (Program, crate::semantic_analysis::SemanticFacts) {
    let parsed = crate::parser::parse_java_source(source);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.extend_from(resolved.facts);
    let semantic =
        crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
    (resolved.program, semantic)
}

fn method<'a>(program: &'a Program, name: &str) -> (&'a TypeDecl, &'a MethodDecl) {
    program
        .types
        .iter()
        .find_map(|owner| {
            owner.members.iter().find_map(|member| match member {
                Member::Method(method) if method.name == name => Some((owner, method)),
                _ => None,
            })
        })
        .unwrap()
}

#[test]
fn late_reference_parameter_nullability_reaches_cast_return_and_source_callers() {
    let (program, semantic) = analyzed(
        r#"
class ReturnDomains {
 static Class<?> bridge(Object value, boolean select) { return (Class<?>)(select ? value : String.class); }
 static Class<?> relay() { return bridge(null, true); }
 static Object erased() { return relay(); }
 static Class<?> guarded(Object value) { return value != null ? (Class<?>)value : String.class; }
 static void use() { guarded(null); erased(); }
}
"#,
    );
    let reps = crate::representation::plan_representations(&program, &semantic.facts);
    let solved = solve_signatures_with_facts(&program, &reps, &semantic.usage, &semantic.facts);
    for name in ["bridge", "relay", "erased"] {
        let (owner, method) = method(&program, name);
        let shape = solved
            .method_signature(owner, method)
            .unwrap()
            .return_shape()
            .unwrap();
        assert!(shape.optional_element_type().is_some(), "{name}: {shape:?}");
    }
    let (owner, guarded) = method(&program, "guarded");
    let guarded = MethodKey::source_method(owner, guarded);
    let target = SignatureDependencyNode::MethodReturn {
        method: guarded.clone(),
    };
    let mut constraints = collect_signature_constraints(&program, &semantic.usage, &semantic.facts);
    assert!(
        !edges(&constraints, &semantic.usage)
            .iter()
            .any(|(_, destination)| *destination == target),
        "a branch-refined leaf creates no new nullable return dependency"
    );
    // The older collection value-domain pass conservatively lifts this ABI
    // through a separate reference-cast edge. This pass must not add such a
    // domain when its own selected value leaf is proven nonnull.
    let before = constraints.methods[&guarded].return_constraints.clone();
    add_method_param_constraint_scoped(
        &mut constraints,
        &guarded,
        "value",
        SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull),
        None,
    );
    propagate(&mut constraints, &semantic.usage, None);
    assert_eq!(constraints.methods[&guarded].return_constraints, before);
}

#[test]
fn graph_and_transfer_are_directional_and_only_carry_root_nullability() {
    let (program, semantic) = analyzed(
        r#"
class DirectionalDomain {
 static Class<?> bridge(Object value, boolean select) { return (Class<?>)(select ? value : String.class); }
}
"#,
    );
    let mut constraints = collect_signature_constraints(&program, &semantic.usage, &semantic.facts);
    let (owner, method) = method(&program, "bridge");
    let key = MethodKey::source_method(owner, method);
    let param = SignatureDependencyNode::MethodParam {
        method: key.clone(),
        name: "value".into(),
        index: 0,
    };
    let result = SignatureDependencyNode::MethodReturn {
        method: key.clone(),
    };
    let forward = edges(&constraints, &semantic.usage);
    assert!(
        forward.contains(&(param.clone(), result.clone())),
        "{forward:?}"
    );
    assert!(!forward.contains(&(result.clone(), param.clone())));
    let graph =
        build_signature_dependency_graph_with_facts(&constraints, &semantic.usage, &semantic.facts);
    assert!(graph.edges.iter().any(|edge| edge.from == param
        && edge.to == result
        && edge.kind == SignatureDependencyEdgeKind::ReferenceReturnNullability));
    let before = constraints.methods[&key].return_constraints.clone();
    let source = &mut constraints.methods.get_mut(&key).unwrap().params[0];
    source.extend([
        SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull),
        SignatureConstraint::RequiredDispatch(DispatchShape::ErasedObject),
        SignatureConstraint::RequiredNativeAllocation(
            crate::storage_strategy::StoragePlacement::new(true, true, true),
        ),
        SignatureConstraint::NullableValueAtPath(vec![0]),
    ]);
    assert!(propagate(&mut constraints, &semantic.usage, None));
    let added = constraints.methods[&key]
        .return_constraints
        .iter()
        .filter(|c| !before.contains(c))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        added,
        vec![SignatureConstraint::RequiredStorageNullability(
            NullabilityState::MaybeNull
        )]
    );
    assert!(!propagate(&mut constraints, &semantic.usage, None));
}

#[test]
fn selected_nullable_call_is_an_atomic_forward_source_under_reference_cast() {
    let (program, semantic) = analyzed(
        r#"
class CallReturnDomain {
 static Object produce(Object value) { return value; }
 static Class<?> wrapped(boolean select) { return (Class<?>)(select ? produce(null) : String.class); }
 static Class<?> guard(Object value) { return value != null ? (Class<?>)value : String.class; }
}


"#,
    );
    let reps = crate::representation::plan_representations(&program, &semantic.facts);
    let solved = solve_signatures_with_facts(&program, &reps, &semantic.usage, &semantic.facts);
    let (owner, wrapped) = method(&program, "wrapped");
    assert!(
        solved
            .method_signature(owner, wrapped)
            .unwrap()
            .return_shape()
            .unwrap()
            .optional_element_type()
            .is_some()
    );
    let mut constraints = collect_signature_constraints(&program, &semantic.usage, &semantic.facts);
    let (owner, producer) = method(&program, "produce");
    let producer = MethodKey::source_method(owner, producer);
    let (owner, wrapped) = method(&program, "wrapped");
    let wrapped = MethodKey::source_method(owner, wrapped);
    assert!(edges(&constraints, &semantic.usage).contains(&(
        SignatureDependencyNode::MethodReturn {
            method: producer.clone()
        },
        SignatureDependencyNode::MethodReturn {
            method: wrapped.clone()
        },
    )));
    constraints.methods.remove(&producer);
    assert!(
        !edges(&constraints, &semantic.usage)
            .iter()
            .any(|(source, target)| *source
                == SignatureDependencyNode::MethodReturn {
                    method: producer.clone()
                }
                && *target
                    == SignatureDependencyNode::MethodReturn {
                        method: wrapped.clone()
                    })
    );
}

#[test]
fn selected_field_nullability_flows_to_return_without_changing_field_representation() {
    let (program, semantic) = analyzed(
        r#"
class FieldReturnDomain {
 Object value;
 Class<?> bridge(boolean choose) { return (Class<?>)(choose ? this.value : String.class); }
 void seed() { value = null; }
}
"#,
    );
    let mut constraints = collect_signature_constraints(&program, &semantic.usage, &semantic.facts);
    let (owner, bridge) = method(&program, "bridge");
    let bridge = MethodKey::source_method(owner, bridge);
    let field = field_key_for_resolved_source(&constraints, "FieldReturnDomain", "value").unwrap();
    let target = SignatureDependencyNode::MethodReturn {
        method: bridge.clone(),
    };
    let origin = SignatureDependencyNode::Field {
        field: field.clone(),
    };
    assert!(edges(&constraints, &semantic.usage).contains(&(origin, target)));
    let before_field = constraints.fields[&field].clone();
    add_field_constraint_scoped(
        &mut constraints,
        "FieldReturnDomain",
        "value",
        SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull),
        None,
    );
    let before_return = constraints.methods[&bridge].return_constraints.clone();
    propagate(&mut constraints, &semantic.usage, None);
    assert!(
        constraints.methods[&bridge]
            .return_constraints
            .iter()
            .any(|c| matches!(
                c,
                SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull)
            ))
    );
    assert!(
        constraints.methods[&bridge]
            .return_constraints
            .iter()
            .all(|c| before_return.contains(c)
                || matches!(c, SignatureConstraint::RequiredStorageNullability(_)))
    );
    assert!(
        constraints.fields[&field]
            .iter()
            .all(|c| before_field.contains(c)
                || matches!(c, SignatureConstraint::RequiredStorageNullability(_)))
    );
}
