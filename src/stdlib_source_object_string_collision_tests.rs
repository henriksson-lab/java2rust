use super::*;

#[test]
fn ordinary_java_snake_display_uses_exact_shared_header_or_requires_repair() {
    use crate::storage_strategy::{Escape, TypeStorageFacts};
    let program = crate::parser::parse_java_source(
        "class Snake { public String to_string() { return \"ordinary\"; } }",
    )
    .program;
    for mutable in [false, true] {
        for sync in [false, true] {
            let storage = TypeStorageFacts::default()
                .with_escape(Escape::Stored)
                .with_mutated(mutable)
                .with_static_reachable(sync);
            let mut facts = FactSet::default();
            facts
                .storage_strategies
                .insert("Snake".into(), storage.clone());
            let header = storage.placement().wrap("Snake".into());
            for result_mode in [false, true] {
                let arms = source_erased_object_to_string_downcasts_with_result(
                    &[&program],
                    &facts,
                    None,
                    result_mode,
                );
                assert!(
                    arms.contains(&format!("downcast_ref::<{header}>()")),
                    "{arms}"
                );
                assert!(
                    arms.contains(
                        "JavaArraysDeepToStringElement::java_object_display_result(value)"
                    ),
                    "{arms}"
                );
                assert!(
                    !arms.contains("@0")
                        && !arms.contains("compile_error!")
                        && !arms.contains("::to_string("),
                    "{arms}"
                );
                assert!(
                    !arms.contains("downcast_ref::<Snake>()"),
                    "must not invent a raw payload copy: {arms}"
                );
            }
        }
    }
    for result_mode in [false, true] {
        let arms = source_erased_object_to_string_downcasts_with_result(
            &[&program],
            &FactSet::default(),
            None,
            result_mode,
        );
        assert!(
            arms.contains("compile_error!")
                && arms.contains("implementation repair")
                && arms.contains("original owning header"),
            "{arms}"
        );
        assert!(
            !arms.contains("@0") && !arms.contains("ToString::to_string"),
            "{arms}"
        );
    }
}
