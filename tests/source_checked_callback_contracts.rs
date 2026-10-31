#[path = "common/mod.rs"]
mod common;

#[test]
fn escaping_checked_source_callbacks_keep_result_abi_state_and_identity() {
    common::verify_java_fixture_zero_contract(
        "sweep_checked_source_callback",
        "CheckedSourceCallbackProbe",
        "tests/corpus/commons-sweep/CheckedSourceCallbackProbe.java",
        include_str!("corpus/commons-sweep/CheckedSourceCallbackProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(CheckedSourceCallbackProbe::run().value(), 0); }
"#,
    );
}
