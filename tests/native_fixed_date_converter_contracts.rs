#[path = "common/mod.rs"]
mod common;

#[test]
fn native_fixed_date_owner_survives_source_converter_and_checked_failures() {
    let source = include_str!("fixtures/NativeFixedDateConverterProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeFixedDateConverterProbe",
        &[("tests/fixtures/NativeFixedDateConverterProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_fixed_date_converter",
        &[new_java2rust::BatchSource::new("NativeFixedDateConverterProbe.java", source)],
        r#"
mod native_fixed_date_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() {
        assert_eq!(translated::NativeFixedDateConverterProbe::run().value(), 0);
    }
}
fn main() { native_fixed_date_probe::run(); }
"#,
    );
}
