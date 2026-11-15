#[path = "common/mod.rs"]
mod common;

#[test]
fn source_class_existential_view_preserves_header_aliases_nulls_and_mutation() {
    common::verify_java_fixture_zero_contract(
        "source_class_existential_view",
        "classview.SourceClassExistentialViewProbe",
        "tests/corpus/callback/SourceClassExistentialViewProbe.java",
        include_str!("corpus/callback/SourceClassExistentialViewProbe.java"),
        r#"
mod class_view_probe {
    trait ProbeExit { fn value(self) -> i32; }
    impl ProbeExit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> ProbeExit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn contract() { assert_eq!(super::SourceClassExistentialViewProbe::run().value(),0); }
}
"#,
    );
}
