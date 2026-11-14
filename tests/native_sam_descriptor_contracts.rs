#[path = "common/mod.rs"]
mod common;

const ARRAY_SOURCE: &str = include_str!("fixtures/native_sam_descriptors/ArrayDirectProbe.java");
const ARRAY_PATH: &str = "tests/fixtures/native_sam_descriptors/ArrayDirectProbe.java";

#[test]
fn source_array_comparator_selects_nominal_descriptor_and_retains_physical_arguments() {
    common::verify_java_fixture_zero_contract(
        "source_array_comparator_descriptors", "ArrayDirectProbe", ARRAY_PATH, ARRAY_SOURCE,
        r#"
mod contract_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    #[test]
    fn null_array_alias_mutation_counter_and_one_source_birth_match_java() {
        assert_eq!(ArrayDirectProbe::run().value(), 0);
    }
}
"#,
    );
}

#[test]
fn owned_batch_array_comparator_uses_the_same_source_callback_contract() {
    common::verify_java_sources_zero_contract("ArrayDirectProbe", &[(ARRAY_PATH, ARRAY_SOURCE)]);
    common::cargo_run_translated_batch_sources(
        "source_array_comparator_owned_batch",
        &[new_java2rust::BatchSource::new(ARRAY_PATH, ARRAY_SOURCE)],
        r#"
mod contract_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(translated::ArrayDirectProbe::run().value(), 0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}

#[test]
fn primitive_source_sam_keeps_its_existing_exact_input_contract() {
    common::verify_java_fixture_zero_contract(
        "primitive_source_sam_descriptors", "PrimitiveOperatorProbe",
        "tests/fixtures/native_sam_descriptors/PrimitiveOperatorProbe.java",
        include_str!("fixtures/native_sam_descriptors/PrimitiveOperatorProbe.java"),
        r#"
mod contract_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    #[test]
    fn primitive_callback_and_captured_source_state_match_java() {
        assert_eq!(PrimitiveOperatorProbe::run().value(), 0);
    }
}
"#,
    );
}
