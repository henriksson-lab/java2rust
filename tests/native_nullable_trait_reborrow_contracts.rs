#[path = "common/mod.rs"]
mod common;

#[test]
fn native_nullable_trait_reborrows_preserve_repeated_calls_aliases_and_null_order() {
    const SOURCE: &str = include_str!(
        "fixtures/native_nullable_trait_reborrow/NativeNullableTraitReborrowProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "NativeNullableTraitReborrowProbe",
        &[(
            "tests/fixtures/native_nullable_trait_reborrow/NativeNullableTraitReborrowProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_nullable_trait_reborrow",
        &[new_java2rust::BatchSource::new(
            "NativeNullableTraitReborrowProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod nullable_trait_reborrow_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("native nullable trait reborrow contract") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__nullable_trait_reborrow_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).expect("native bootstrap");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeNullableTraitReborrowProbe::run().code(), 0);
    }
}
fn main() { nullable_trait_reborrow_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
