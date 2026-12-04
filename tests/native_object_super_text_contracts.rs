#[path = "common/mod.rs"]
mod common;

#[test]
fn lexical_object_text_keeps_owning_identity_virtual_hash_and_exception_dispatch() {
    const SOURCE: &str =
        include_str!("fixtures/native_object_super_text/NativeObjectSuperTextProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeObjectSuperTextProbe",
        &[(
            "tests/fixtures/native_object_super_text/NativeObjectSuperTextProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_object_super_text",
        &[new_java2rust::BatchSource::new(
            "NativeObjectSuperTextProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod super_text_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_source_super_text_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeObjectSuperTextProbe::run().code(), 0);
    }
}
fn main() { super_text_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
