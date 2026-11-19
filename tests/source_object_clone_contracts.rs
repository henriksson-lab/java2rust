#[path = "common/mod.rs"]
mod common;

#[test]
fn source_object_clone_copies_fields_and_retains_original_reference_aliases() {
    let source = include_str!("fixtures/SourceObjectCloneProbe.java");
    common::verify_java_sources_zero_contract(
        "SourceObjectCloneProbe",
        &[("tests/fixtures/SourceObjectCloneProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "source_object_clone_fields",
        &[new_java2rust::BatchSource::new(
            "SourceObjectCloneProbe.java",
            source,
        )],
        r#"
mod clone_field_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() { assert_eq!(translated::SourceObjectCloneProbe::run().value(), 0); }
}
fn main() { clone_field_probe::run(); }
"#,
    );
}

#[test]
fn source_object_clone_preserves_dynamic_owner_and_selected_super_dispatch() {
    let source = include_str!("fixtures/SourceCloneDispatchProbe.java");
    common::verify_java_sources_zero_contract(
        "SourceCloneDispatchProbe",
        &[("tests/fixtures/SourceCloneDispatchProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "source_object_clone_dispatch",
        &[new_java2rust::BatchSource::new(
            "SourceCloneDispatchProbe.java",
            source,
        )],
        r#"
mod clone_dispatch_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() { assert_eq!(translated::SourceCloneDispatchProbe::run().value(), 0); }
}
fn main() { clone_dispatch_probe::run(); }
"#,
    );
}
