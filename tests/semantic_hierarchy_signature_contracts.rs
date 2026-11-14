#[path = "common/mod.rs"]
mod common;

const PATH: &str = "tests/fixtures/semantic_hierarchy/SemanticOverrideProbe.java";
const SOURCE: &str = include_str!("fixtures/semantic_hierarchy/SemanticOverrideProbe.java");

#[test]
fn generic_source_override_preserves_declared_abi_and_chained_result_public_path() {
    common::verify_java_fixture_zero_contract(
        "semantic_hierarchy_signature_public", "signatures.SemanticOverrideProbe", PATH, SOURCE,
        r#"
mod contract_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn inherited_contract_is_not_a_competing_overload() {
        assert_eq!(SemanticOverrideProbe::run().value(), 0);
    }
}
"#,
    );
}

#[test]
fn generic_source_override_preserves_declared_abi_and_chained_result_owned_batch_path() {
    common::verify_java_sources_zero_contract("signatures.SemanticOverrideProbe", &[(PATH, SOURCE)]);
    common::cargo_run_translated_batch_sources(
        "semantic_hierarchy_signature_owned_batch", &[new_java2rust::BatchSource::new(PATH, SOURCE)],
        r#"
mod contract_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(translated::SemanticOverrideProbe::run().value(), 0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
