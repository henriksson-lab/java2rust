#[path = "common/mod.rs"]
mod common;

fn verify(name: &str, path: &str, source: &str) {
    common::verify_java_sources_zero_contract(name, &[(path, source)]);
    let harness = format!(r#"use translated::*;
mod getter_super_probe {{
    use super::*;
    trait Exit {{ fn code(self) -> i32; }}
    impl Exit for i32 {{ fn code(self) -> i32 {{ self }} }}
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {{ fn code(self) -> i32 {{ self.unwrap() }} }}
    pub fn check() {{
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {{
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_throwable_no_jvm__");
        }}
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!({name}::run().code(), 0);
    }}
}}
fn main() {{ getter_super_probe::check(); println!("0"); }}
"#);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        name,
        &[new_java2rust::BatchSource::new(format!("{name}.java"), source)],
        &harness,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}

#[test]
fn source_virtual_getters_preserve_nullable_text_effects_and_original_owner() {
    verify("NativeThrowableGetterProbe", "tests/fixtures/NativeThrowableGetterProbe.java",
        include_str!("fixtures/NativeThrowableGetterProbe.java"));
}

#[test]
fn native_super_text_bypasses_only_selected_slot_and_keeps_nested_virtual_getters() {
    verify("NativeThrowableSuperTextProbe", "tests/fixtures/NativeThrowableSuperTextProbe.java",
        include_str!("fixtures/NativeThrowableSuperTextProbe.java"));
}
