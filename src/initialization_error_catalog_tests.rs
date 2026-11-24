use super::*;

const NATIVE: &[&str] = &[
    "java.lang.LinkageError",
    "java.lang.ExceptionInInitializerError",
    "java.lang.NoClassDefFoundError",
];

#[test]
fn initialization_error_binary_metadata_has_exact_native_edges_and_no_short_aliases() {
    for name in NATIVE {
        assert_eq!(jdk_exception_binary_name(name), Some(*name));
        assert_eq!(
            jdk_exception_binary_name(name.rsplit('.').next().unwrap()),
            None
        );
        assert!(is_known_throwable_carrier_type(name));
        assert!(is_known_java_subtype(name, "java.lang.Error"));
        assert!(is_known_java_subtype(name, "java.lang.Throwable"));
        assert!(!is_known_java_subtype(name, "java.lang.Exception"));
        assert!(!is_known_java_subtype(name, "java.lang.RuntimeException"));
        assert!(!native_exception_message_constructor_is_transparent(name));
    }
    for child in &NATIVE[1..] {
        assert!(is_known_java_subtype(child, NATIVE[0]));
        assert!(!is_known_java_subtype(NATIVE[0], child));
        assert!(!is_known_java_platform_subtype(
            &format!("foreign.{}", child.rsplit('.').next().unwrap()),
            NATIVE[0],
        ));
    }
    assert!(JDK_EXCEPTION_PARENTS.contains(&(NATIVE[0], "java.lang.Error")));
    assert!(JDK_EXCEPTION_PARENTS.contains(&(NATIVE[1], NATIVE[0])));
    assert!(JDK_EXCEPTION_PARENTS.contains(&(NATIVE[2], NATIVE[0])));
}

#[test]
fn qualified_native_initialization_error_metadata_preserves_source_short_owners() {
    let mut facts = rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    for native in NATIVE {
        let short = native.rsplit('.').next().unwrap();
        let parsed =
            crate::parser::parse_java_source(&format!("class {short} extends Exception {{}}"));
        let mut current = facts.clone();
        current.extend_from(crate::resolve::declaration_facts_from_program(
            &parsed.program,
        ));
        let effective = EffectiveFacts::new(&current);
        let source_type = crate::parser::parse_hierarchy_type(short);
        let native_type = crate::parser::parse_hierarchy_type(native);
        assert!(
            !effective.native_throwable_reference_carrier(&source_type),
            "{short}"
        );
        assert!(
            effective.native_throwable_reference_carrier(&native_type),
            "{native}"
        );
        if *native != NATIVE[0] {
            assert!(!is_known_java_subtype(short, NATIVE[0]));
        }
    }
}

#[test]
fn initialization_error_unchecked_facts_do_not_replace_explicit_source_classification() {
    use crate::facts::{ExceptionFact, ExceptionKind};
    let platform = crate::external_packs::java_platform_exception_facts();
    for native in NATIVE {
        assert!(platform.iter().any(|fact| fact.type_name == *native
            && fact.kind == ExceptionKind::Unchecked
            && fact.provenance == FactProvenance::BuiltinExternalModel));
        let short = native.rsplit('.').next().unwrap();
        assert!(!platform.iter().any(|fact| fact.type_name == short));
        let mut facts = FactSet::default();
        facts.exception_facts = platform.clone();
        facts.exception_facts.push(ExceptionFact {
            type_name: short.into(),
            binary_name: Some(format!("source.{short}")),
            kind: ExceptionKind::Checked,
            provenance: FactProvenance::ParsedSource,
        });
        assert_eq!(
            facts.exception_kind_for(short),
            Some(ExceptionKind::Checked)
        );
        assert_eq!(
            facts.exception_kind_for(native),
            Some(ExceptionKind::Unchecked)
        );
    }
}
