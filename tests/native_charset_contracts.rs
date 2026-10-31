#[path = "common/mod.rs"]
mod common;

#[test]
fn native_charset_factories_names_identity_errors_and_escaping_handles_match_java() {
    common::verify_java_fixture_zero_contract(
        "native_charset_contracts",
        "NativeCharsetProbe",
        "tests/corpus/commons-sweep/NativeCharsetProbe.java",
        include_str!("corpus/commons-sweep/NativeCharsetProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(NativeCharsetProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn source_charset_short_name_keeps_precedence_over_the_native_qualified_owner() {
    common::verify_java_fixture_zero_contract(
        "native_charset_shadow_contracts",
        "NativeCharsetShadowProbe",
        "tests/corpus/commons-sweep/NativeCharsetShadowProbe.java",
        include_str!("corpus/commons-sweep/NativeCharsetShadowProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(NativeCharsetShadowProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn native_factory_handles_and_encoding_helpers_share_the_production_package_runtime() {
    common::cargo_run_translated_batch_sources(
        "native_charset_factory_batch",
        &[
            new_java2rust::BatchSource::new(
                "NativeCharsetProbe.java",
                include_str!("corpus/commons-sweep/NativeCharsetProbe.java"),
            ),
            new_java2rust::BatchSource::new(
                "StringCharsetEncodeProbe.java",
                include_str!("corpus/commons-sweep/StringCharsetEncodeProbe.java"),
            ),
        ],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() {
    assert_eq!(translated::NativeCharsetProbe::run().value(), 0);
    assert_eq!(translated::StringCharsetEncodeProbe::run().value(), 0);
}

"#,
    );
}

#[test]
fn every_pinned_provider_and_alias_keeps_observed_native_and_name_identities() {
    use std::process::Command;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let scratch = std::env::temp_dir().join(format!(
        "java2rust-native-charset-inventory-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&scratch).unwrap();
    let java_source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/commons-sweep/NativeCharsetInventoryOracle.java");
    let compiled = common::run_with_watchdog(
        Command::new("javac")
            .arg("-d")
            .arg(&scratch)
            .arg(java_source),
        Duration::from_secs(30),
    );
    assert!(
        compiled.status.is_some_and(|status| status.success()),
        "{}",
        compiled.stderr
    );
    let java = common::run_with_watchdog(
        Command::new("java")
            .arg("-cp")
            .arg(&scratch)
            .arg("NativeCharsetInventoryOracle"),
        Duration::from_secs(30),
    );
    assert!(
        java.status.is_some_and(|status| status.success()),
        "{}",
        java.stderr
    );
    assert_eq!(
        java.stdout
            .lines()
            .filter(|line| line.starts_with("P\t"))
            .count(),
        173
    );
    assert_eq!(
        java.stdout
            .lines()
            .filter(|line| line.starts_with("A\t"))
            .count(),
        790
    );
    std::fs::remove_dir_all(scratch).unwrap();
    let translated = new_java2rust::translate_source(include_str!(
        "corpus/commons-sweep/NativeCharsetProbe.java"
    ));
    assert!(!translated.diagnostics.has_errors());
    let tests = format!(
        r#"
#[test] fn native_registry_observations() {{
    let expected = {expected:?};
    let mut profiles = 0; let mut aliases = 0;
    for line in expected.lines() {{
        let row: Vec<_> = line.split('\t').collect();
        let value = JavaNioCharsetCharset::for_name(JavaString::from_scalar(row[1])).unwrap();
        if row[0] == "P" {{
            profiles += 1;
            assert_eq!(value.can_encode(), row[2] == "true", "{{}}", row[1]);
            let repeated = JavaNioCharsetCharset::for_name(JavaString::from_scalar(row[1])).unwrap();
            assert_eq!(value.java_identity_eq(&repeated), row[3] == "true", "{{}}", row[1]);
            assert_eq!(value.name().java_identity_eq(&value.name()), row[4] == "true", "{{}}", row[1]);
            assert_eq!(value.name().java_identity_eq(&JavaString::intern_literal(row[1])), row[5] == "true", "{{}}", row[1]);
            assert_eq!(value.to_string().java_identity_eq(&value.name()), row[6] == "true", "{{}}", row[1]);
        }} else {{
            aliases += 1;
            let canonical = JavaNioCharsetCharset::for_name(JavaString::from_scalar(row[2])).unwrap();
            assert_eq!(value.name().units(), row[2].encode_utf16().collect::<Vec<_>>(), "{{}}", row[1]);
            assert_eq!(value.java_identity_eq(&canonical), row[3] == "true", "{{}}", row[1]);
            assert_eq!(JavaNioCharsetCharset::is_supported(JavaString::from_scalar(row[1])).unwrap(), row[4] == "true", "{{}}", row[1]);
        }}
    }}
    assert_eq!((profiles, aliases), (173, 790));
}}
"#,
        expected = java.stdout
    );
    common::cargo_test_generated_modules(
        "native_charset_inventory_contracts",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: format!("{}\n{tests}", translated.rust),
            tests: "",
        }],
    );
}
