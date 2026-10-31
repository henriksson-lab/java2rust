#[path = "common/mod.rs"]
mod common;

#[test]
fn callback_capture_replay_preserves_repeated_source_and_native_reference_results() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "callback_capture_replay", "CallbackCaptureReplayProbe",
            "tests/fixtures/CallbackCaptureReplayProbe.java",
            include_str!("fixtures/CallbackCaptureReplayProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_capture_replay_contract() { assert_eq!(CallbackCaptureReplayProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn callback_capture_replay_preserves_its_contract_in_production_assembly() {
    let source = include_str!("fixtures/CallbackCaptureReplayProbe.java");
    common::verify_java_sources_zero_contract("CallbackCaptureReplayProbe",
        &[("tests/fixtures/CallbackCaptureReplayProbe.java", source)]);
    common::cargo_run_translated_batch_sources("callback_capture_replay_production",
        &[new_java2rust::BatchSource::new("CallbackCaptureReplayProbe.java", source)],
        r#"
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::CallbackCaptureReplayProbe::run().value(),0); }
"#,
    );
}
