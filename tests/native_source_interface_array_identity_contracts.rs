#[path = "common/mod.rs"]
mod common;

#[test]
fn native_source_interface_arrays_preserve_original_identity_nulls_and_order() {
    const SOURCE: &str = include_str!(
        "fixtures/native_source_interface_array_identity/NativeSourceInterfaceArrayIdentityProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "NativeSourceInterfaceArrayIdentityProbe",
        &[(
            "tests/fixtures/native_source_interface_array_identity/NativeSourceInterfaceArrayIdentityProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_source_interface_array_identity",
        &[new_java2rust::BatchSource::new(
            "NativeSourceInterfaceArrayIdentityProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod interface_array_identity_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("native SOURCE interface array identity") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_interface_array_identity_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).expect("native bootstrap");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeSourceInterfaceArrayIdentityProbe::run().code(), 0);
    }
}
fn main() { interface_array_identity_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
