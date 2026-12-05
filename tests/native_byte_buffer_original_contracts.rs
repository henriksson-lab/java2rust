#[path = "common/mod.rs"]
mod common;

#[test]
fn native_byte_buffer_originals_preserve_identity_content_class_and_live_state() {
    const SOURCE: &str = include_str!("fixtures/NativeByteBufferOriginalProbe.java");
    common::verify_java_sources_zero_contract(
        "bufferoriginal.NativeByteBufferOriginalProbe",
        &[("tests/fixtures/NativeByteBufferOriginalProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_byte_buffer_original",
        &[new_java2rust::BatchSource::new("bufferoriginal/NativeByteBufferOriginalProbe.java", SOURCE)],
        r#"use translated::*;
mod buffer_original_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_byte_buffer_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeByteBufferOriginalProbe::run().code(), 0);
    }
}
fn main() { buffer_original_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}

#[test]
fn native_byte_buffer_shared_runtime_obeys_original_operation_contracts() {
    let source = "import java.nio.ByteBuffer; public class NativeByteBufferRuntimeOwner { static ByteBuffer make() { return ByteBuffer.allocate(1); } }";
    let translated = new_java2rust::translate_source(source);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    common::cargo_verify_generated_modules_with_edition(
        "NativeByteBufferRuntimeOwner",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translated.rust,
            tests: include_str!("support/native_byte_buffer_original_runtime.rs"),
        }],
        "test",
        "2021",
    );
}
