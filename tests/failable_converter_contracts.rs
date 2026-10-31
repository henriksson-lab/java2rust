#[path = "common/mod.rs"]
mod common;

#[test]
fn wildcard_producer_storage_preserves_array_aliases_nulls_and_heterogeneous_values() {
    common::verify_java_fixture_zero_contract(
        "sweep_failable_producer_storage",
        "FailableProducerStorageProbe",
        "tests/corpus/commons-sweep/FailableProducerStorageProbe.java",
        include_str!("corpus/commons-sweep/FailableProducerStorageProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(FailableProducerStorageProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn wildcard_converter_hierarchy_keeps_aliases_and_checks_results_at_invocation() {
    common::verify_java_fixture_zero_contract(
        "sweep_failable_hierarchy",
        "FailableHierarchyProbe",
        "tests/corpus/commons-sweep/FailableHierarchyProbe.java",
        include_str!("corpus/commons-sweep/FailableHierarchyProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(FailableHierarchyProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn wildcard_checked_converters_preserve_identity_state_results_and_errors() {
    common::verify_java_fixture_zero_contract(
        "sweep_failable_converter",
        "FailableConverterProbe",
        "tests/corpus/commons-sweep/FailableConverterProbe.java",
        include_str!("corpus/commons-sweep/FailableConverterProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(FailableConverterProbe::run().value(), 0); }
"#,
    );
}
