#[path = "common/mod.rs"]
mod common;

#[test]
fn stream_and_retained_inputs_preserve_null_capture_aliases_and_source_failure() {
    const SOURCE: &str =
        include_str!("fixtures/native_callback_inputs/NativeCallbackInputProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeCallbackInputProbe",
        &[(
            "tests/fixtures/native_callback_inputs/NativeCallbackInputProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_callback_inputs",
        &[new_java2rust::BatchSource::new(
            "NativeCallbackInputProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_callback_input_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_callback_input_no_jvm__");
        }
        assert_eq!(super::NativeCallbackInputProbe::run().code(), 0);
    }
}
fn main() { native_callback_input_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn object_backed_consumer_preserves_null_and_original_actor_reentry() {
    const SOURCE: &str =
        include_str!("fixtures/native_callback_inputs/NativeObjectConsumerInputProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeObjectConsumerInputProbe",
        &[(
            "tests/fixtures/native_callback_inputs/NativeObjectConsumerInputProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_object_callback_inputs",
        &[new_java2rust::BatchSource::new(
            "NativeObjectConsumerInputProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_object_callback_input_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_object_callback_input_no_jvm__");
        }
        assert_eq!(super::NativeObjectConsumerInputProbe::run().code(), 0);
    }
}
fn main() { native_object_callback_input_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn staged_int_unary_argument_preserves_null_getter_state_throw_and_owner_reentry() {
    const SOURCE: &str =
        include_str!("fixtures/native_callback_inputs/NativeStagedIntUnaryInputProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeStagedIntUnaryInputProbe",
        &[(
            "tests/fixtures/native_callback_inputs/NativeStagedIntUnaryInputProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_staged_int_unary_inputs",
        &[new_java2rust::BatchSource::new(
            "NativeStagedIntUnaryInputProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_staged_int_unary_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_staged_int_unary_no_jvm__");
        }
        assert_eq!(super::NativeStagedIntUnaryInputProbe::run().code(), 0);
    }
}
fn main() { native_staged_int_unary_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn source_sam_parent_views_preserve_array_alias_null_timing_and_composition() {
    const SOURCE: &str =
        include_str!("fixtures/native_callback_inputs/NativeSourceSamViewProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeSourceSamViewProbe",
        &[(
            "tests/fixtures/native_callback_inputs/NativeSourceSamViewProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_source_sam_views",
        &[new_java2rust::BatchSource::new(
            "NativeSourceSamViewProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod source_sam_view_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_source_sam_no_jvm__");
        }
        assert_eq!(super::NativeSourceSamViewProbe::run().code(), 0);
    }
}
fn main() { source_sam_view_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
