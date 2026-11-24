use super::*;

const SOURCE: &str = r#"
import java.util.Map;
import java.util.HashMap;
class PreparedReferences {
    static final String CONSTANT = "constant";
    static final int NUMBER = 7;
    static final String text = new String("text");
    static final Object object = new Object();
    static final int[] array = new int[] { 1 };
    static Map<String,String> map = new HashMap<String,String>();
    static String read() { return text; }
    static String readQualified() { return PreparedReferences.text; }
}
"#;

#[test]
fn prepared_static_reference_facts_and_solved_slots_preserve_null_and_nominal_types() {
    let parsed = crate::parser::parse_java_source(SOURCE);
    let external = crate::stdlib::rust_stdlib_signature_facts();
    let symbols = crate::resolve::source_symbols_from_program(&parsed.program);
    let resolved = crate::resolve::resolve_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &external,
    );
    let semantic =
        crate::semantic_analysis::analyze_program(&resolved.program, &resolved.facts, &external);
    let reps = crate::representation::plan_representations(&resolved.program, &semantic.facts);
    let signatures =
        solve_signatures_with_facts(&resolved.program, &reps, &semantic.usage, &semantic.facts);
    let owner = &resolved.program.types[0];
    let mut references = 0;
    for member in &owner.members {
        let Member::Field(field) = member else {
            continue;
        };
        let required =
            crate::class_initialization::reference_field_requires_prepared_null(owner, field);
        let constraints = field_shape_constraints_with_facts(owner, field, &semantic.facts);
        let shape = signatures.required_declared_field_shape(owner, field);
        assert_eq!(shape.nominal_java_type(), &field.ty, "{}", field.name);
        if required {
            references += 1;
            assert_eq!(
                semantic
                    .facts
                    .field_nullability_for(&owner.name, &field.name),
                Some(NullabilityState::MaybeNull),
                "{}",
                field.name
            );
            assert!(
                constraints.contains(&SignatureConstraint::RequiredStorageNullability(
                    NullabilityState::MaybeNull
                )),
                "{}",
                field.name
            );
            assert!(
                shape.optional_element_type().is_some(),
                "{}: {shape:?}",
                field.name
            );
        } else {
            assert!(matches!(field.name.as_str(), "CONSTANT" | "NUMBER"));
            assert!(
                !constraints.contains(&SignatureConstraint::RequiredStorageNullability(
                    NullabilityState::MaybeNull
                )),
                "{}",
                field.name
            );
            assert!(shape.optional_element_type().is_none(), "{}", field.name);
        }
    }
    assert_eq!(
        references, 4,
        "String, Object, array and map are reference slots"
    );
}

#[test]
fn recursive_static_read_cannot_reuse_a_stale_completed_nonnull_fact() {
    let parsed = crate::parser::parse_java_source(SOURCE);
    let owner = &parsed.program.types[0];
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "read" => Some(method),
            _ => None,
        })
        .unwrap();
    let field = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "text" => Some(field),
            _ => None,
        })
        .unwrap();
    let mut facts = FactSet::default();
    facts
        .field_nullability_facts
        .push(crate::facts::FieldNullabilityFact {
            field: crate::facts::FieldKey::source_field(owner, field),
            state: NullabilityState::DefinitelyNonNull,
            provenance: crate::facts::FieldNullabilityProvenance::FieldInitializer,
        });
    let body = method.body.as_ref().unwrap();
    let Stmt::Return(Some(read)) = &body.statements[0] else {
        unreachable!()
    };
    let query = SourceReturnNullabilityContext::for_method(owner, method, body, &facts, Vec::new());
    assert_eq!(
        query.field_nullability_for_expr(read, &[]),
        Some(NullabilityState::MaybeNull)
    );
    let qualified = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "readQualified" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = qualified.body.as_ref().unwrap();
    let Stmt::Return(Some(read)) = &body.statements[0] else {
        unreachable!()
    };
    let query =
        SourceReturnNullabilityContext::for_method(owner, qualified, body, &facts, Vec::new());
    assert_eq!(
        query.field_nullability_for_expr(read, &[]),
        Some(NullabilityState::MaybeNull)
    );
}
