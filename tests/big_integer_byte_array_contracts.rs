#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/BigIntegerByteArrayProbe.java");
fn verify_original() {
    common::verify_java_sources_zero_contract(
        "BigIntegerByteArrayProbe",
        &[("tests/fixtures/BigIntegerByteArrayProbe.java", SOURCE)],
    );
}
#[test]
fn big_integer_byte_array_standalone_preserves_signed_bytes_freshness_and_order() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            verify_original();
            let pack = new_java2rust::external_packs::parse_external_pack_manifest(include_str!(
                "../runtime/java-math/manifests/big-integer.facts"
            ));
            assert!(!pack.diagnostics().has_errors(), "{:?}", pack.diagnostics());
            let translated = new_java2rust::translate_source_with_facts(SOURCE, pack.facts());
            assert!(
                !translated.diagnostics.has_errors(),
                "{:?}",
                translated.diagnostics
            );
            let runtime =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/java-math");
            common::cargo_verify_generated_modules_with_dependencies(
                "big_integer_byte_array",
                vec![common::GeneratedCrateModule {
                    name: "fixture",
                    rust: translated.rust,
                    tests: r#"mod probe_check { use super::*;
trait Value { fn value(self)->i32; }
impl Value for i32 { fn value(self)->i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
#[test] fn original_contracts() { assert_eq!(BigIntegerByteArrayProbe::run().value(),0); }
}"#,
                }],
                "test",
                "2021",
                &[("java-math-runtime", runtime.as_path())],
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn big_integer_byte_array_production_binding_preserves_original_contracts() {
    verify_original();
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("runtime/java-math/manifests/big-integer.facts");
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_external_pack(
        "big_integer_byte_array_production",
        &[new_java2rust::BatchSource::new(
            "BigIntegerByteArrayProbe.java",
            SOURCE,
        )],
        r#"mod probe_check { trait Value { fn value(self)->i32; }
impl Value for i32 { fn value(self)->i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
pub fn run() { println!("{}",translated::BigIntegerByteArrayProbe::run().value()); } }
fn main() { probe_check::run(); }"#,
        &manifest,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn big_integer_byte_array_allocates_sync_at_birth_for_static_retention() {
    const SYNC_SOURCE: &str = include_str!("fixtures/BigIntegerSyncByteArrayProbe.java");
    common::verify_java_sources_zero_contract(
        "BigIntegerSyncByteArrayProbe",
        &[(
            "tests/fixtures/BigIntegerSyncByteArrayProbe.java",
            SYNC_SOURCE,
        )],
    );
    let pack = new_java2rust::external_packs::parse_external_pack_manifest(include_str!(
        "../runtime/java-math/manifests/big-integer.facts"
    ));
    let translated = new_java2rust::translate_source_with_facts(SYNC_SOURCE, pack.facts());
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let owner = translated
        .rust
        .split("impl BigIntegerSyncByteArrayProbe {")
        .nth(1)
        .expect("source owner");
    let store = owner
        .split("pub fn store")
        .nth(1)
        .expect("store source method");
    let store = store.split("pub fn run").next().unwrap();
    assert!(store.contains("java_register_sync_array_class(std::sync::Arc::new(std::sync::Mutex::new(java_math_runtime::to_byte_array("),"{store}");
    assert!(!store.contains("unsupported_native_allocation"), "{store}");
    let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/java-math");
    common::cargo_verify_generated_modules_with_dependencies(
        "big_integer_byte_array_sync",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translated.rust,
            tests: r#"mod probe_check { use super::*; #[test] fn original_sync_contracts() { assert_eq!(BigIntegerSyncByteArrayProbe::run().unwrap(),0); } }"#,
        }],
        "test",
        "2021",
        &[("java-math-runtime", runtime.as_path())],
    );
}

#[test]
fn big_integer_byte_array_native_freshness_requires_selected_mapped_owner() {
    let pack = new_java2rust::external_packs::parse_external_pack_manifest(include_str!(
        "../runtime/java-math/manifests/big-integer.facts"
    ));
    let translated = new_java2rust::translate_source_with_facts(
        r#"
class SourceShadow {
    static class BigInteger { byte[] toByteArray() { return new byte[] {5}; } }
    static byte[] run(BigInteger value) { return value.toByteArray(); }
}
"#,
        pack.facts(),
    );
    assert!(
        !translated
            .rust
            .contains("java_math_runtime::to_byte_array("),
        "source owner must remain authoritative"
    );
    let facts = new_java2rust::external_packs::parse_external_pack_manifest(
        r#"
external-pack external.bytes Cursor rust-crate-mapping mapped target=bytes_backend
external-pack-api external.bytes Cursor bytes mapped getter read-only definitely-non-null args=0 return=byte[] rust=bytes
"#,
    );
    let translated = new_java2rust::translate_source_with_facts(
        r#"
class OtherByteArrayApi {
    static byte[] saved;
    static void store(Cursor value) { saved = value.bytes(); }
}
"#,
        facts.facts(),
    );
    let body = translated
        .rust
        .split("impl OtherByteArrayApi {")
        .nth(1)
        .expect("source owner");
    assert!(
        body.contains("native allocation conversion requires an identity-preserving adapter"),
        "unknown freshness must retain the allocation diagnostic: {body}"
    );
    assert!(
        !body.contains("java_register_sync_array_class"),
        "unlisted API must not acquire native fresh-array authority: {body}"
    );
}
