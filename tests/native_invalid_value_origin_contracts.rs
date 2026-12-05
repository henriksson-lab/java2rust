#[path = "common/mod.rs"]
mod common;

#[test]
fn native_invalid_values_keep_actual_class_origins_and_original_charset_identity() {
    const SOURCE: &str = include_str!("fixtures/NativeInvalidValueOriginProbe.java");
    common::verify_java_sources_zero_contract(
        "nativevalue.NativeInvalidValueOriginProbe",
        &[("tests/fixtures/NativeInvalidValueOriginProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_invalid_value_origins",
        &[new_java2rust::BatchSource::new("nativevalue/NativeInvalidValueOriginProbe.java", SOURCE)],
        r#"use translated::*;
mod native_value_probe {
    use super::*;
    trait Exit { fn code(self)->i32; }
    impl Exit for i32 { fn code(self)->i32 { self } }
    impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn code(self)->i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(),Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_invalid_values_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeInvalidValueOriginProbe::run().code(),0);
    }
}
fn main() { native_value_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout,"0\n");
    assert_eq!(observed.stderr,"");
}
