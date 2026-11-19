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

fn sources(
    program: &Program,
    semantic: &crate::semantic_analysis::SemanticFacts,
    owner: &str,
    name: &str,
) -> Vec<ReferenceReturnNullabilitySource> {
    let ty = program.types.iter().find(|ty| ty.name == owner).unwrap();
    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap();
    semantic
        .usage
        .source_method_usage(ty, method)
        .unwrap()
        .reference_return_nullability_sources()
        .to_vec()
}

#[test]
fn selected_reference_value_leaves_preserve_binding_identity_and_branch_guards() {
    let (program, semantic) = analyzed(
        r#"
class ValueLeaves {
 static Class<?> nested(Object value, boolean select) { return (Class<?>)(select ? value : String.class); }
 static Class<?> guarded(Object value) { return value != null ? (Class<?>) value : String.class; }
 static Class<?> switched(Object value, int select) { return (Class<?>)(switch(select) {case 0 -> value; default -> String.class;}); }
 static Object boxed(Object value) { return (Object)(int)(Integer)value; }
 static java.util.function.Supplier<Object> closure(Object value) { return () -> { return value; }; }
}
"#,
    );
    for name in ["nested", "switched"] {
        let found = sources(&program, &semantic, "ValueLeaves", name);
        assert!(
            matches!(found.as_slice(), [ReferenceReturnNullabilitySource::Binding(id)]
            if id.name() == "value" && id.kind() == crate::binding_id::BindingKind::Param),
            "{name}: {found:?}"
        );
    }
    for name in ["guarded", "boxed", "closure"] {
        assert!(
            sources(&program, &semantic, "ValueLeaves", name).is_empty(),
            "{name}"
        );
    }
}

#[test]
fn atomic_selected_calls_do_not_return_their_receivers_or_arguments() {
    let (program, semantic) = analyzed(
        r#"
class CallLeaves {
 static Object produce(Object value) { return value; }
 static Class<?> call(Object argument, boolean choose) { return (Class<?>)(choose ? produce(argument) : String.class); }
 static Object receiver(Object value) { return value.toString(); }
}
"#,
    );
    let found = sources(&program, &semantic, "CallLeaves", "call");
    assert!(
        matches!(found.as_slice(), [ReferenceReturnNullabilitySource::MethodReturn(call)]
        if call.declaring_type == "CallLeaves" && call.rust_name == "produce"),
        "{found:?}"
    );
    assert!(
        sources(&program, &semantic, "CallLeaves", "receiver")
            .iter()
            .all(|source| !matches!(source, ReferenceReturnNullabilitySource::Binding(_)))
    );
}

#[test]
fn field_origins_use_declaring_owner_while_a_shadowing_local_uses_its_declaration() {
    let (program, semantic) = analyzed(
        r#"
class FieldParent { Object value; }
class FieldChild extends FieldParent {
 Class<?> inherited(boolean choose) { return (Class<?>)(choose ? this.value : String.class); }
 Class<?> shadow(Object value, boolean choose) { return (Class<?>)(choose ? value : String.class); }
}
"#,
    );
    let field = sources(&program, &semantic, "FieldChild", "inherited");
    assert!(
        matches!(field.as_slice(), [ReferenceReturnNullabilitySource::Field { owner, name }]
        if owner == "FieldParent" && name == "value"),
        "{field:?}"
    );
    let local = sources(&program, &semantic, "FieldChild", "shadow");
    assert!(
        matches!(local.as_slice(), [ReferenceReturnNullabilitySource::Binding(id)]
        if id.kind() == crate::binding_id::BindingKind::Param),
        "{local:?}"
    );
}
