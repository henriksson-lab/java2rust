use super::*;

const OWNERS: [&str; 2] = [
    "java.nio.charset.UnsupportedCharsetException",
    "java.nio.charset.IllegalCharsetNameException",
];

#[test]
fn qualified_charset_exceptions_keep_binary_names_and_transitive_parent_closure() {
    for binary in OWNERS {
        let short = binary.rsplit('.').next().unwrap();
        assert_eq!(jdk_exception_binary_name(binary), Some(binary));
        assert_eq!(jdk_exception_binary_name(short), None, "SOURCE simple names remain available");
        assert!(is_known_throwable_carrier_type(binary));
        for parent in ["java.lang.IllegalArgumentException", "java.lang.RuntimeException", "java.lang.Exception", "java.lang.Throwable", "java.lang.Object"] {
            assert!(is_known_java_subtype(binary, parent), "{binary} -> {parent}");
        }
        assert!(!is_known_java_subtype(binary, "java.io.IOException"));
        assert_eq!(jdk_exception_binary_name(&format!("foreign.{short}")), None);
        assert!(!is_known_java_subtype(&format!("foreign.{short}"), "java.lang.IllegalArgumentException"));
        assert!(!is_known_java_subtype(short, binary));
        assert!(!is_known_java_subtype(binary, short));
    }
    assert!(!is_known_java_subtype("ParseException", "java.text.ParseException"));
    assert!(!is_known_java_subtype("java.text.ParseException", "ParseException"));
    assert!(is_known_java_subtype("java.text.ParseException", "java.lang.Exception"));
    assert!(is_known_java_subtype("IllegalArgumentException", "java.lang.IllegalArgumentException"),
        "registered aliases retain their existing contract");
}

#[test]
fn native_charset_factories_and_effects_keep_qualified_exception_identity_and_raw_message_producer() {
    let runtime = include_str!("java_native_charset_registry.rs");
    for binary in OWNERS {
        assert!(runtime.contains(&format!("\"{binary}\"")));
        assert!(!runtime.contains(&format!("\"{}\"", binary.rsplit('.').next().unwrap())));
    }
    assert_eq!(runtime.matches("__JAVA_CHARSET_NAME_MESSAGE__").count(), 2,
        "both constructors retain the profile-selected raw UTF16 name producer");
    let facts = rust_stdlib_signature_facts();
    for owner in ["Charset", "java.nio.charset.Charset"] {
        for method in ["forName", "for_name"] {
            let effect = facts.external_api_effect_for_call(Some(owner), method, &[JavaType::String]).unwrap();
            for binary in OWNERS {
                assert!(effect.thrown.contains(&JavaType::Named { name: binary.into(), args: Vec::new() }), "{effect:?}");
            }
            assert!(!effect.thrown.iter().any(|ty| matches!(ty, JavaType::Named{name,..}
                if matches!(name.as_str(),"UnsupportedCharsetException"|"IllegalCharsetNameException"))));
        }
        for method in ["isSupported", "is_supported"] {
            let effect = facts.external_api_effect_for_call(Some(owner), method, &[JavaType::String]).unwrap();
            assert!(effect.thrown.contains(&JavaType::Named { name: OWNERS[1].into(), args: Vec::new() }));
            assert!(!effect.thrown.contains(&JavaType::Named { name: OWNERS[0].into(), args: Vec::new() }),
                "unknown valid names return false for isSupported");
        }
    }
}

#[test]
fn source_charset_exception_lookalikes_keep_source_binary_identity_and_checked_parent() {
    use crate::instantiated_native_ancestry::{OriginalTypeNameBinding as Binding, OriginalTypeNameRole as Role, OriginalTypeNameScopes};
    let parsed = crate::parser::parse_java_source("class UnsupportedCharsetException extends Exception {} class IllegalCharsetNameException extends Exception {} class P extends UnsupportedCharsetException {} class Binder<IllegalCharsetNameException> {}");
    assert!(!parsed.diagnostics.has_errors());
    let scopes = OriginalTypeNameScopes::from_original_units(&[&parsed.program]).unwrap();
    assert!(matches!(scopes.bind_name("P", None, None, "UnsupportedCharsetException", Role::Header).unwrap(), Binding::Source(owner) if owner=="UnsupportedCharsetException"));
    assert!(matches!(scopes.bind_name("Binder", None, None, "IllegalCharsetNameException", Role::Header).unwrap(), Binding::Binder(_)));
    let mut facts = crate::resolve::declaration_facts_from_program(&parsed.program);
    // Exception membership is a semantic product; declaration-only facts
    // establish names/extends edges but do not populate runtime exceptions.
    let semantic = crate::semantic_analysis::analyze_program(
        &parsed.program, &facts, &rust_stdlib_signature_facts(),
    );
    facts.extend_from(semantic.facts);
    for binary in OWNERS {
        let short = binary.rsplit('.').next().unwrap();
        assert!(facts.exception_facts.iter().any(|row|
            row.type_name == short && row.provenance == crate::facts::FactProvenance::ParsedSource),
            "actual semantic SOURCE exception membership: {short}");
    }
    for binary in OWNERS {
        let short = binary.rsplit('.').next().unwrap();
        assert_eq!(facts.exception_binary_name_for(short), short);
    }
    let crate::rust_ir::RustItem::Raw(runtime) = crate::exception_lowering::java_exception_support_item_with_facts(&facts)
        else { panic!("exception support") };
    for binary in OWNERS {
        let short = binary.rsplit('.').next().unwrap();
        let parent = facts.extends_type_name_for(short).unwrap();
        let parent = facts.exception_binary_name_for(&parent);
        assert!(matches!(parent, "Exception" | "java.lang.Exception"));
        assert!(runtime.contains(&format!("\"{binary}\" => Some(\"java.lang.IllegalArgumentException\")")));
        assert!(runtime.contains(&format!("\"{short}\" => Some(\"{parent}\")")), "SOURCE edge must coexist: {short}");
        assert!(!runtime.contains(&format!("\"{short}\" | \"{binary}\"")), "no JDK simple alias over SOURCE");
        assert!(!runtime.contains(&format!("\"{short}\" => \"{binary}\"")));
    }
    let imported = crate::parser::parse_java_source("import java.nio.charset.UnsupportedCharsetException; class P extends UnsupportedCharsetException {}");
    let scopes = OriginalTypeNameScopes::from_original_units(&[&imported.program]).unwrap();
    assert!(matches!(scopes.bind_name("P", None, None, "UnsupportedCharsetException", Role::Header).unwrap(), Binding::External(owner) if owner==OWNERS[0]));
}
