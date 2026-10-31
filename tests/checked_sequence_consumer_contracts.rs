#[path = "common/mod.rs"]
mod common;

#[test]
fn selected_sequence_operations_preserve_checked_results_and_native_aliases() {
    common::verify_java_fixture_zero_contract(
        "checked_sequence_consumer",
        "CheckedSequenceConsumerProbe",
        "tests/corpus/commons-sweep/CheckedSequenceConsumerProbe.java",
        include_str!("corpus/commons-sweep/CheckedSequenceConsumerProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(CheckedSequenceConsumerProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn selected_sequence_operations_survive_production_assembly() {
    common::cargo_run_translated_batch_sources(
        "checked_sequence_consumer_production",
        &[new_java2rust::BatchSource::new(
            "CheckedSequenceConsumerProbe.java",
            include_str!("corpus/commons-sweep/CheckedSequenceConsumerProbe.java"),
        )],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::CheckedSequenceConsumerProbe::run().value(), 0); }
"#,
    );
}
