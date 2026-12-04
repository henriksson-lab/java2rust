#[path = "common/mod.rs"]
mod common;

#[test]
fn guarded_native_string_casts_keep_the_original_header_and_erased_source() {
    const SOURCE: &str =
        include_str!("fixtures/native_string_guarded_cast/NativeStringGuardedCastProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeStringGuardedCastProbe",
        &[(
            "tests/fixtures/native_string_guarded_cast/NativeStringGuardedCastProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_string_guarded_cast",
        &[new_java2rust::BatchSource::new(
            "NativeStringGuardedCastProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod guarded_string_cast_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_string_guarded_cast_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeStringGuardedCastProbe::run().code(), 0);
    }
}
fn main() { guarded_string_cast_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
