#[path = "common/mod.rs"]
mod common;

#[test]
fn typed_native_string_byte_factories_preserve_headers_across_source_slots() {
    const SOURCE: &str =
        include_str!("fixtures/native_string_byte_factory/NativeStringByteFactoryProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeStringByteFactoryProbe",
        &[(
            "tests/fixtures/native_string_byte_factory/NativeStringByteFactoryProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_string_byte_factory",
        &[new_java2rust::BatchSource::new(
            "NativeStringByteFactoryProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod string_byte_factory_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_string_byte_factory_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeStringByteFactoryProbe::run().code(), 0);
    }
}
fn main() { string_byte_factory_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
