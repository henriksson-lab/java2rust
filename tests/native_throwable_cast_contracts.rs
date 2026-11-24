#[path = "common/mod.rs"]
mod common;

#[test]
fn native_throwable_checked_cast_retains_payload_identity_and_java_failures() {
    let source = include_str!("fixtures/NativeThrowableCheckedCastProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeThrowableCheckedCastProbe",
        &[("tests/fixtures/NativeThrowableCheckedCastProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_throwable_checked_cast_converter",
        &[new_java2rust::BatchSource::new("NativeThrowableCheckedCastProbe.java", source)],
        r#"
mod native_throwable_checked_cast_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() {
        assert_eq!(translated::NativeThrowableCheckedCastProbe::run().value(), 0);
    }
}
fn main() { native_throwable_checked_cast_probe::run(); }
"#,
    );
}
