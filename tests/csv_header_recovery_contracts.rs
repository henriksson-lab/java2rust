#[path = "common/mod.rs"]
mod common;

#[test]
fn nullable_csv_header_can_be_stored_and_reused_after_one_owned_projection() {
    common::verify_java_fixture_zero_contract(
        "csv_header_recovery", "HeaderProjectionProbe",
        "tests/corpus/callback/HeaderProjectionProbe.java",
        include_str!("corpus/callback/HeaderProjectionProbe.java"),
        r#"
mod csv_header_probe {
    trait Done { fn check(self); }
    impl Done for () { fn check(self) {} }
    impl<E: std::fmt::Debug> Done for Result<(), E> { fn check(self) { self.unwrap(); } }
    #[test] fn contract() { super::HeaderProjectionProbe::main(&[]).check(); }
}
"#,
    );
}

#[test]
fn header_recovery_preserves_alias_null_and_producer_exception_completion_once() {
    common::verify_java_fixture_zero_contract(
        "csv_header_recovery_effects", "HeaderRecoveryEffectsAudit",
        "tests/corpus/callback/HeaderRecoveryEffectsAudit.java",
        include_str!("corpus/callback/HeaderRecoveryEffectsAudit.java"),
        r#"
mod csv_header_effects_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn code(self) -> i32 { self.unwrap() } }
    #[test] fn contract() { assert_eq!(super::HeaderRecoveryEffectsAudit::run().code(), 0); }
}
"#,
    );
}
