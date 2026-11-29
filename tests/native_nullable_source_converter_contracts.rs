#[path = "common/mod.rs"]
mod common;

#[test]
fn nullable_source_result_storage_preserves_lazy_supplier_and_converter_boundaries() {
    const SOURCE: &str = include_str!(
        "fixtures/native_nullable_source_converter/NativeNullableSourceConverterProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "NativeNullableSourceConverterProbe",
        &[(
            "tests/fixtures/native_nullable_source_converter/NativeNullableSourceConverterProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_nullable_source_converter",
        &[new_java2rust::BatchSource::new(
            "NativeNullableSourceConverterProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod nullable_source_converter_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_nullable_source_converter_no_jvm__");
        }
        assert_eq!(super::NativeNullableSourceConverterProbe::run().code(), 0);
    }
}
fn main() { nullable_source_converter_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
