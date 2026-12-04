#[path = "common/mod.rs"]
mod common;

#[test]
fn native_plain_facade_receivers_preserve_nullable_snapshot_and_argument_order() {
    const SOURCE: &str = include_str!("fixtures/NativePlainFacadeReceiverProbe.java");
    common::verify_java_sources_zero_contract(
        "NativePlainFacadeReceiverProbe",
        &[("tests/fixtures/NativePlainFacadeReceiverProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_plain_facade_receiver",
        &[new_java2rust::BatchSource::new(
            "NativePlainFacadeReceiverProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod plain_facade_receiver_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_plain_facade_receiver_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativePlainFacadeReceiverProbe::run().code(), 0);
    }
}
fn main() { plain_facade_receiver_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
