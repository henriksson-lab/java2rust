#[path = "common/mod.rs"]
mod common;

#[test]
fn native_source_charset_final_accessors_preserve_name_identity_and_receiver_evaluation() {
    let source = include_str!("../scripts/corpus-observers/CharsetAccessorProbe.java");
    common::verify_java_sources_zero_contract(
        "CharsetAccessorProbe",
        &[("scripts/corpus-observers/CharsetAccessorProbe.java", source)],
    );
    let harness = r#"use translated::*;
mod charset_accessor_probe {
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
            std::env::set_var("JAVA_HOME", "/__native_charset_accessor_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(CharsetAccessorProbe::run().code(), 0);
    }
}
fn main() { charset_accessor_probe::check(); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "CharsetAccessorProbe",
        &[new_java2rust::BatchSource::new("CharsetAccessorProbe.java", source)],
        harness,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}

#[test]
fn native_source_charset_accessors_retain_field_and_mutable_owner_domains() {
    let source = include_str!("fixtures/NativeCharsetAccessorDomainsProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeCharsetAccessorDomainsProbe",
        &[("tests/fixtures/NativeCharsetAccessorDomainsProbe.java", source)],
    );
    let harness = r#"use translated::*;
mod charset_accessor_domains_probe {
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
            std::env::set_var("JAVA_HOME", "/__native_charset_accessor_domains_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeCharsetAccessorDomainsProbe::run().code(), 0);
    }
}
fn main() { charset_accessor_domains_probe::check(); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "NativeCharsetAccessorDomainsProbe",
        &[new_java2rust::BatchSource::new("NativeCharsetAccessorDomainsProbe.java", source)],
        harness,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
