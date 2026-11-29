#[path = "common/mod.rs"]
mod common;

#[test]
fn imported_source_inputs_preserve_retained_callback_identity_null_and_exception() {
    let sources = [
        (
            "org/apache/commons/cli/Option.java",
            include_str!(
                "fixtures/native_callback_inputs/imported/org/apache/commons/cli/Option.java"
            ),
        ),
        (
            "oracle/ImportedCallbackInputProbe.java",
            include_str!(
                "fixtures/native_callback_inputs/imported/oracle/ImportedCallbackInputProbe.java"
            ),
        ),
    ];
    let oracle_paths = sources
        .iter()
        .map(|(path, source)| {
            (
                format!("tests/fixtures/native_callback_inputs/imported/{path}"),
                *source,
            )
        })
        .collect::<Vec<_>>();
    let oracle = oracle_paths
        .iter()
        .map(|(path, source)| (path.as_str(), *source))
        .collect::<Vec<_>>();
    common::verify_java_sources_zero_contract("oracle.ImportedCallbackInputProbe", &oracle);
    let batch = sources
        .iter()
        .map(|(path, source)| new_java2rust::BatchSource::new(*path, *source))
        .collect::<Vec<_>>();
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_imported_callback_inputs",
        &batch,
        r#"use translated::*;
mod imported_callback_input_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_imported_callback_no_jvm__");
        }
        assert_eq!(super::ImportedCallbackInputProbe::run().code(), 0);
    }
}
fn main() { imported_callback_input_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
