#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/SourceStaticValueOwnerProbe.java");
const NATIVE_SOURCE: &str = include_str!("fixtures/NativeStaticValueOwnerProbe.java");
const BINDING_SOURCE: &str = include_str!("fixtures/BindingNamespaceProbe.java");
const PATTERN_SOURCE: &str = include_str!("fixtures/PatternTypeScopeProbe.java");
const PATTERN_ADAPTER: &str = r#"
mod pattern_type_scope_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(PatternTypeScopeProbe::run().value(), 0); }
}
"#;
const BINDING_ADAPTER: &str = r#"
mod binding_namespace_probe {
    use super::*;
    trait Checked { fn checked(self); }
    impl Checked for () { fn checked(self) {} }
    impl<E: std::fmt::Debug> Checked for Result<(), E> { fn checked(self) { self.unwrap(); } }
    pub fn check() { BindingNamespaceProbe::main(&[]).checked(); }
}
"#;
const NATIVE_ADAPTER: &str = r#"
mod native_static_value_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(NativeStaticValueOwnerProbe::run().value(), 7);
        assert_eq!(NativeStaticValueOwnerProbe::parse().value(), 12);
    }
}
"#;
const ADAPTER: &str = r#"
mod source_static_value_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(SourceStaticValueOwnerProbe::run().value(), 107);
        assert_eq!(SourceStaticValueOwnerProbe::null_value().value(), 107);
    }
}
"#;
#[test]
fn source_static_value_owner_standalone_contract() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!("{ADAPTER}\n#[test] fn source_static_value() {{ source_static_value_probe::check(); }}\n").into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "source_static_value_owner", "SourceStaticValueOwnerProbe",
            "tests/fixtures/SourceStaticValueOwnerProbe.java", SOURCE, tests,
        );
        common::verify_java_fixture_zero_contract(
            "native_static_value_owner", "NativeStaticValueOwnerProbe",
            "tests/fixtures/NativeStaticValueOwnerProbe.java", NATIVE_SOURCE,
            Box::leak(format!("{NATIVE_ADAPTER}\n#[test] fn native_static_value() {{ native_static_value_probe::check(); }}\n").into_boxed_str()),
        );
        common::verify_java_fixture_zero_contract(
            "binding_namespace", "BindingNamespaceProbe",
            "tests/fixtures/BindingNamespaceProbe.java", BINDING_SOURCE,
            Box::leak(format!("{BINDING_ADAPTER}\n#[test] fn binding_namespace() {{ binding_namespace_probe::check(); }}\n").into_boxed_str()),
        );
        common::verify_java_fixture_zero_contract(
            "pattern_type_scope", "PatternTypeScopeProbe",
            "tests/fixtures/PatternTypeScopeProbe.java", PATTERN_SOURCE,
            Box::leak(format!("{PATTERN_ADAPTER}\n#[test] fn pattern_type_scope() {{ pattern_type_scope_probe::check(); }}\n").into_boxed_str()),
        );
    }).unwrap().join().unwrap();
}
#[test]
fn source_static_value_owner_production_contract() {
    common::verify_java_sources_zero_contract(
        "SourceStaticValueOwnerProbe",
        &[("tests/fixtures/SourceStaticValueOwnerProbe.java", SOURCE)],
    );
    let harness = format!(
        "use translated::*;\n{ADAPTER}\n{NATIVE_ADAPTER}\n{BINDING_ADAPTER}\n{PATTERN_ADAPTER}\nfn main() {{ source_static_value_probe::check(); native_static_value_probe::check(); pattern_type_scope_probe::check(); binding_namespace_probe::check(); }}\n"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "source_static_value_owner_production",
        &[
            new_java2rust::BatchSource::new("SourceStaticValueOwnerProbe.java", SOURCE),
            new_java2rust::BatchSource::new("NativeStaticValueOwnerProbe.java", NATIVE_SOURCE),
            new_java2rust::BatchSource::new("BindingNamespaceProbe.java", BINDING_SOURCE),
            new_java2rust::BatchSource::new("PatternTypeScopeProbe.java", PATTERN_SOURCE),
        ],
        &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
