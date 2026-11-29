#[path = "common/mod.rs"]
mod common;

#[test]
fn declared_native_system_properties_preserve_headers_absence_and_argument_order() {
    const SOURCE: &str = include_str!("fixtures/native_system_property/NativeSystemPropertyReadProbe.java");
    const ORACLE: &str = include_str!("fixtures/native_system_property/NativeSystemPropertyReadOracle.java");
    common::verify_java_sources_zero_contract("NativeSystemPropertyReadOracle", &[
        ("tests/fixtures/native_system_property/NativeSystemPropertyReadProbe.java", SOURCE),
        ("tests/fixtures/native_system_property/NativeSystemPropertyReadOracle.java", ORACLE),
    ]);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis_and_facts(
        "native_system_property", &[new_java2rust::BatchSource::new("NativeSystemPropertyReadProbe.java", SOURCE)],
        r#"use translated::*;
mod property_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        let expected = JavaString::fresh("/__declared_java_property__");
        let alternate = JavaString::fresh("alternate");
        java_native_process_install_classpath_properties_with_absent(vec![
            ("native.read.present".encode_utf16().collect(), expected.clone()),
            ("java.io.tmpdir".encode_utf16().collect(), expected.clone()),
            (vec![0xd800], expected.clone()),
        ], vec!["native.read.absent".encode_utf16().collect()]).unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_system_property_no_jvm__"); }
        assert_eq!(NativeSystemPropertyReadProbe::run(&expected, alternate.clone()).code(), 0);
        assert!(std::panic::catch_unwind(|| java_native_system_get_property(Some(JavaString::fresh("undeclared.key")))).is_err());
    }
}
fn main() { property_probe::check(); println!("0"); }
"#, "native-process-launch linux-gnu64-utf8-classpath\n",
    );
    assert_eq!(observed.stdout, "0\n");
}
