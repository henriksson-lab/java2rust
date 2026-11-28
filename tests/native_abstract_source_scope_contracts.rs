#[path = "common/mod.rs"]
mod common;

#[test]
fn multiunit_abstract_body_preserves_concrete_interface_aliases_and_mutation() {
    const SOURCES: &[(&str, &str)] = &[
        (
            "tests/fixtures/native_abstract_source_scope/NativeAbstractSourceScopeProbe.java",
            include_str!(
                "fixtures/native_abstract_source_scope/NativeAbstractSourceScopeProbe.java"
            ),
        ),
        (
            "tests/fixtures/native_abstract_source_scope/AbstractScopeBase.java",
            include_str!("fixtures/native_abstract_source_scope/AbstractScopeBase.java"),
        ),
        (
            "tests/fixtures/native_abstract_source_scope/ScopeContract.java",
            include_str!("fixtures/native_abstract_source_scope/ScopeContract.java"),
        ),
        (
            "tests/fixtures/native_abstract_source_scope/ScopeChild.java",
            include_str!("fixtures/native_abstract_source_scope/ScopeChild.java"),
        ),
        (
            "tests/fixtures/native_abstract_source_scope/ScopeToken.java",
            include_str!("fixtures/native_abstract_source_scope/ScopeToken.java"),
        ),
    ];
    common::verify_java_sources_zero_contract("NativeAbstractSourceScopeProbe", SOURCES);
    let sources = SOURCES
        .iter()
        .map(|(path, source)| {
            let name = std::path::Path::new(path)
                .file_name()
                .unwrap()
                .to_str()
                .unwrap();
            new_java2rust::BatchSource::new(name, *source)
        })
        .collect::<Vec<_>>();
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_abstract_source_scope",
        &sources,
        r#"use translated::*;
mod native_abstract_source_scope_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_abstract_scope_no_jvm__");
        }
        assert_eq!(super::NativeAbstractSourceScopeProbe::run().code(), 0);
    }
}
fn main() { native_abstract_source_scope_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
