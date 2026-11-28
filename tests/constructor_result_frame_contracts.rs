#[path = "common/mod.rs"]
mod common;

#[test]
fn constructor_field_throws_preserve_identity_order_and_caller_finally() {
    const SOURCE: &str = include_str!("fixtures/ConstructorResultFrameProbe.java");
    common::verify_java_sources_zero_contract("ConstructorResultFrameProbe", &[
        ("tests/fixtures/ConstructorResultFrameProbe.java", SOURCE),
    ]);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "constructor_result_frame",
        &[new_java2rust::BatchSource::new("ConstructorResultFrameProbe.java", SOURCE)],
        r#"use translated::*;
        mod constructor_frame_probe {
            trait Exit { fn code(self) -> i32; }
            impl Exit for i32 { fn code(self) -> i32 { self } }
            impl<E: std::fmt::Debug> Exit for Result<i32,E> {
                fn code(self) -> i32 { self.unwrap() }
            }
            pub fn check() {
                assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
                unsafe {
                    std::env::set_var("PATH", "");
                    std::env::set_var("JAVA_HOME", "/__native_constructor_no_jvm__");
                }
                assert_eq!(super::ConstructorResultFrameProbe::run().code(), 0);
            }
        }
        fn main() { constructor_frame_probe::check(); println!("0"); }"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
