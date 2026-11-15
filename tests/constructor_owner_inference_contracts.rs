#[path = "common/mod.rs"]
mod common;

#[test]
fn constructor_owner_inference_retains_lazy_callbacks_fresh_headers_and_captured_state() {
    common::verify_java_fixture_zero_contract(
        "constructor_owner_inference",
        "ownerinference.ConstructorOwnerInferenceAudit",
        "tests/corpus/callback/ConstructorOwnerInferenceAudit.java",
        include_str!("corpus/callback/ConstructorOwnerInferenceAudit.java"),
        r#"
mod owner_inference_probe {
    trait ProbeExit { fn value(self) -> i32; }
    impl ProbeExit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> ProbeExit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn contract() { assert_eq!(super::ConstructorOwnerInferenceAudit::run().value(),0); }
}
"#,
    );
}
