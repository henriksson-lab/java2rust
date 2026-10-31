#[path = "common/mod.rs"]
mod common;

#[test]
fn unbound_source_receivers_preserve_virtual_dispatch_state_and_null_checks() {
    common::verify_java_fixture_zero_contract(
        "unbound_interface_receiver", "UnboundInterfaceReceiverProbe",
        "tests/fixtures/UnboundInterfaceReceiverProbe.java",
        include_str!("fixtures/UnboundInterfaceReceiverProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_receiver_contract() { assert_eq!(UnboundInterfaceReceiverProbe::run().value(),0); }
"#,
    );
}

#[test]
fn unbound_source_receivers_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/UnboundInterfaceReceiverProbe.java");
    common::verify_java_sources_zero_contract("UnboundInterfaceReceiverProbe",
        &[("tests/fixtures/UnboundInterfaceReceiverProbe.java", source)]);
    common::cargo_run_translated_batch_sources("unbound_interface_receiver_production",
        &[new_java2rust::BatchSource::new("UnboundInterfaceReceiverProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::UnboundInterfaceReceiverProbe::run().value(),0); }
"#,
    );
}
