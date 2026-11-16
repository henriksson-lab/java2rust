#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/StreamSourceNullOrder.java");

#[test]
fn collection_creation_and_stored_stream_null_receivers_keep_java_comparator_order() {
    common::verify_java_sources_zero_contract("StreamSourceNullOrder",
        &[("tests/fixtures/StreamSourceNullOrder.java", SOURCE)]);
    let harness = r#"
mod staging_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32, E> {
        fn value(self) -> i32 { self.expect("translated null-order caller") }
    }
    pub fn run() {
        assert_eq!(translated::StreamSourceNullOrder::run().value(), 0);
        println!("0");
    }
}
fn main() { staging_entry::run(); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "cli_stream_source_null_order", &[new_java2rust::BatchSource::new("StreamSourceNullOrder.java", SOURCE)], harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
