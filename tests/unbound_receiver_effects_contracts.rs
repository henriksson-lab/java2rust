#[path = "common/mod.rs"]
mod common;

#[test]
fn unbound_source_receivers_preserve_overloads_void_results_and_checked_exceptions() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "unbound_receiver_effects", "UnboundReceiverEffectsProbe",
        "tests/fixtures/UnboundReceiverEffectsProbe.java",
        include_str!("fixtures/UnboundReceiverEffectsProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_receiver_contract() { assert_eq!(UnboundReceiverEffectsProbe::run().value(),0); }
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn unbound_receiver_effects_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/UnboundReceiverEffectsProbe.java");
    common::verify_java_sources_zero_contract("UnboundReceiverEffectsProbe",
        &[("tests/fixtures/UnboundReceiverEffectsProbe.java", source)]);
    common::cargo_run_translated_batch_sources("unbound_receiver_effects_production",
        &[new_java2rust::BatchSource::new("UnboundReceiverEffectsProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::UnboundReceiverEffectsProbe::run().value(),0); }
"#,
    );
}
