use super::*;

#[test]
fn erased_source_interface_text_uses_the_selected_virtual_slot() {
    let parsed = crate::parser::parse_java_source(
        "interface Textual { String toString(); } class Use { Textual text; }",
    );
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let facts = &resolved.facts;
    let plan = crate::representation::plan_representations(&resolved.program, facts);
    let decl = &resolved.program.types[0];
    let java_ty = JavaType::Named {
        name: decl.name.clone(),
        args: Vec::new(),
    };
    assert_eq!(
        source_object_protocol_storage_rust_type(&java_ty, facts, Some(&plan)),
        "Box<dyn Textual>"
    );
    for checked in [false, true] {
        let arms = source_object_string_downcast_arms(
            &java_ty,
            decl,
            &resolved.program,
            facts,
            Some(&plan),
            checked,
        );
        assert!(
            arms.contains("downcast_ref::<Box<dyn Textual>>()"),
            "{arms}"
        );
        assert!(
            arms.contains("<dyn Textual>::to_string(&**value)"),
            "{arms}"
        );
        assert!(
            !arms.contains("<Box<dyn Textual>>::to_string")
                && !arms.contains("ToString::to_string")
                && !arms.contains("with_outer"),
            "{arms}"
        );
        if checked {
            assert!(
                arms.contains("into_java_erased_object_string_result()"),
                "{arms}"
            );
        } else {
            assert!(arms.contains("java_erased_display_unwrap("), "{arms}");
        }
    }
}

#[test]
fn ordinary_snake_method_is_not_an_interface_java_text_slot() {
    let parsed = crate::parser::parse_java_source("interface Textual { String to_string(); }");
    assert!(!source_type_has_java_object_stringification(
        &parsed.program.types[0],
        &parsed.program,
    ));
}
