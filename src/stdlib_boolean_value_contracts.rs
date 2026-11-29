//! Logical Boolean result metadata is independent of physical value admission.
use super::*;

#[test]
fn boolean_value_logical_metadata_is_exact_primitive_getter() {
    let expected = Some(JavaType::Primitive(PrimitiveType::Boolean));
    for owner in ["Boolean", "java.lang.Boolean"] {
        for name in ["booleanValue", "boolean_value"] {
            assert_eq!(
                known_external_method_return_type(Some(owner), name, 0),
                expected
            );
            for receiver in [
                JavaType::Named {
                    name: owner.into(),
                    args: vec![],
                },
                crate::types::nullable_java_type(JavaType::Named {
                    name: owner.into(),
                    args: vec![],
                }),
            ] {
                assert_eq!(
                    known_external_method_return_type_for_call(Some(&receiver), name, &[]),
                    expected
                );
            }
            assert_eq!(
                external_api_method_role(Some(owner), name, 0),
                ExternalApiRole::Getter
            );
            assert_eq!(
                external_api_return_nullability(Some(owner), name, 0, ExternalApiRole::Getter),
                NullabilityState::DefinitelyNonNull
            );
            assert_eq!(
                known_external_method_return_type(Some(owner), name, 1),
                None
            );
        }
    }
    for owner in [
        None,
        Some("q.Boolean"),
        Some("Integer"),
        Some("Number"),
        Some("Object"),
    ] {
        assert_eq!(
            known_external_method_return_type(owner, "booleanValue", 0),
            None,
            "{owner:?}"
        );
    }
}

fn selected_argument(source: &str, owner_name: &str) -> JavaType {
    let parsed = crate::parser::parse_java_source(source);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let owner = resolved
        .program
        .types
        .iter()
        .find(|owner| owner.name == owner_name)
        .unwrap();
    let read = owner
        .members
        .iter()
        .find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "read" => Some(method),
            _ => None,
        })
        .unwrap();
    let selected = read
        .body
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .find_map(|statement| {
            let call = match statement {
                crate::java_ir::Stmt::Return(Some(call)) | crate::java_ir::Stmt::Expr(call) => call,
                _ => return None,
            };
            match call {
                crate::java_ir::Expr::Call {
                    resolved: Some(selected),
                    ..
                } => Some(selected),
                _ => None,
            }
        })
        .expect("actual outer Source call must resolve, never Unknown(booleanValue)");
    assert_eq!(selected.arg_target_types.len(), 1);
    selected.arg_target_types[0].clone()
}

#[test]
fn boolean_value_logical_result_selects_primitive_source_overload() {
    for boolean in ["Boolean", "java.lang.Boolean"] {
        let source = format!(
            r#"class Probe {{
            static int choose(boolean value){{return 1;}}
            static int choose({boolean} value){{return 2;}}
            static int read({boolean} value){{return choose(value.booleanValue());}}
        }}"#
        );
        assert_eq!(
            selected_argument(&source, "Probe"),
            JavaType::Primitive(PrimitiveType::Boolean)
        );
    }
    let exact = r#"class Probe {
        static void check(boolean value) {}
        static void read() { Boolean boxed = true; check(boxed.booleanValue()); }
    }"#;
    assert_eq!(
        selected_argument(exact, "Probe"),
        JavaType::Primitive(PrimitiveType::Boolean)
    );
    let translated = crate::translate_source(exact);
    assert!(
        !translated.diagnostics.has_errors(),
        "exact outer check applicability: {:?}",
        translated.diagnostics
    );
}

#[test]
fn boolean_value_logical_schema_keeps_source_owner_and_replacement_admission_separate() {
    let source = r#"class Boolean { String booleanValue(){return "source";} }
        class Probe {
            static int choose(boolean value){return 1;}
            static int choose(String value){return 2;}
            static int read(Boolean value){return choose(value.booleanValue());}
        }"#;
    assert_eq!(selected_argument(source, "Probe"), JavaType::String);
    // The builtin schema is a declaration fact, not executable default-backend
    // permission. A selected replacement must still revoke that permission.
    for provenance in [
        FactProvenance::UserOverride,
        FactProvenance::ExternalLibraryPack,
    ] {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts
            .external_crate_api_mapping_facts
            .push(crate::facts::ExternalCrateApiMappingFact {
                receiver_type: "java.lang.Boolean".into(),
                method_name: "booleanValue".into(),
                arg_count: Some(0),
                rust_name: "boolean_value".into(),
                provenance,
            });
        assert!(!crate::native_operation_backend::default_member(
            "java.lang.Boolean",
            "booleanValue",
            0,
            &[],
            &facts
        ));
    }
}
