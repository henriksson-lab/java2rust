#[path = "common/mod.rs"]
mod common;

#[test]
fn nullable_superclass_chains_throw_java_npe_and_keep_plain_callback_abi() {
    let source = include_str!("fixtures/NativeClassSuperclassProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeClassSuperclassProbe",
        &[("tests/fixtures/NativeClassSuperclassProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_class_superclass",
        &[new_java2rust::BatchSource::new(
            "NativeClassSuperclassProbe.java",
            source,
        )],
        r#"
mod native_class_superclass_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() {
        assert_eq!(translated::NativeClassSuperclassProbe::run().value(), 0);
    }
}
fn main() { native_class_superclass_probe::run(); }
"#,
    );
}
