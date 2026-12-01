#[path = "common/mod.rs"]
mod common;

mod probe {
    pub fn assert_reassignment_bodies(source: &str) {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).expect("emitted Rust tree");
        assert!(!tree.root_node().has_error(), "emitted fixture must parse");
        let expected = [
            ("replacement", 1),
            ("null_result", 1),
            ("throwing_split", 2),
            ("receiver_failure", 3),
        ];
        let mut found = std::collections::BTreeMap::new();
        let mut cursor = tree.root_node().walk();
        for owner in tree.root_node().named_children(&mut cursor) {
            if owner.kind() != "impl_item"
                || owner
                    .child_by_field_name("type")
                    .and_then(|ty| ty.utf8_text(source.as_bytes()).ok())
                    != Some("NativeSpliteratorReassignmentProbe")
            {
                continue;
            }
            let body = owner
                .child_by_field_name("body")
                .expect("source owner body");
            let mut cursor = body.walk();
            for method in body.named_children(&mut cursor) {
                if method.kind() != "function_item" {
                    continue;
                }
                let name = method
                    .child_by_field_name("name")
                    .unwrap()
                    .utf8_text(source.as_bytes())
                    .unwrap();
                if !expected.iter().any(|(wanted, _)| *wanted == name) {
                    continue;
                }
                let mut count = 0;
                let mut pending = vec![method.child_by_field_name("body").unwrap()];
                while let Some(node) = pending.pop() {
                    if node.kind() == "assignment_expression"
                        && node.child_by_field_name("left").is_some_and(|left| {
                            left.utf8_text(source.as_bytes()).ok() == Some("child")
                        })
                    {
                        let right = node.child_by_field_name("right").expect("assignment RHS");
                        let value = right.utf8_text(source.as_bytes()).unwrap();
                        if value.contains(".try_split_result()?") {
                            assert!(
                                !value.trim_start().starts_with("Some("),
                                "{name}: selected split already returns Option: {value}"
                            );
                            assert_eq!(
                                value.matches(".try_split_result()?").count(),
                                1,
                                "{name}: {value}"
                            );
                            assert!(
                                !value.contains(".expect(") && !value.contains(".unwrap("),
                                "{name}: {value}"
                            );
                            count += 1;
                        }
                    }
                    let mut cursor = node.walk();
                    pending.extend(node.named_children(&mut cursor));
                }
                assert!(
                    found.insert(name.to_owned(), count).is_none(),
                    "one actual source method {name}"
                );
            }
        }
        for (name, count) in expected {
            assert_eq!(
                found.get(name).copied(),
                Some(count),
                "actual source reassignment body {name}"
            );
        }
    }
}

#[test]
fn native_spliterator_reassignment_preserves_nullable_results_aliases_and_failures() {
    const SOURCE: &str = include_str!(
        "fixtures/native_spliterator_reassignment/NativeSpliteratorReassignmentProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "NativeSpliteratorReassignmentProbe",
        &[("tests/fixtures/native_spliterator_reassignment/NativeSpliteratorReassignmentProbe.java", SOURCE)],
    );
    let (observed, directory) =
        common::cargo_observe_translated_batch_sources_with_original_analysis(
            "native_spliterator_reassignment",
            &[new_java2rust::BatchSource::new(
                "NativeSpliteratorReassignmentProbe.java",
                SOURCE,
            )],
            r#"use translated::*;
mod native_spliterator_reassignment_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("native Spliterator reassignment") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_spliterator_reassignment_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).expect("native bootstrap");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeSpliteratorReassignmentProbe::run().code(), 0);
    }
}
fn main() { native_spliterator_reassignment_probe::check(); println!("0"); }
"#,
        );
    assert_eq!(observed.stdout, "0\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
    let emitted = std::fs::read_to_string(
        directory
            .join("out/generated-crate/src/generated/00001_NativeSpliteratorReassignmentProbe.rs"),
    )
    .expect("actual verified source fixture module");
    probe::assert_reassignment_bodies(&emitted);
}
