#[path = "common/mod.rs"]
mod common;

#[test]
fn shared_generic_field_reads_clone_actual_reference_carriers_and_release_guards() {
    common::verify_java_fixture_zero_contract(
        "shared_generic_field_reads", "SharedGenericFieldReadProbe",
        "tests/corpus/commons-sweep/SharedGenericFieldReadProbe.java",
        include_str!("corpus/commons-sweep/SharedGenericFieldReadProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(SharedGenericFieldReadProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn shared_generic_field_reads_keep_the_same_contract_in_production_assembly() {
    common::cargo_run_translated_batch_sources(
        "shared_generic_field_reads_production",
        &[new_java2rust::BatchSource::new("SharedGenericFieldReadProbe.java", include_str!("corpus/commons-sweep/SharedGenericFieldReadProbe.java"))],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::SharedGenericFieldReadProbe::run().value(), 0); }
"#,
    );
}
