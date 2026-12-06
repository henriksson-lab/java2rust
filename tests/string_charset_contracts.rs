#[path = "common/mod.rs"]
mod common;

#[test]
fn string_byte_encoders_declare_nullable_arguments_and_canonical_signed_array_results() {
    use new_java2rust::facts::{FacadeSlot, ResultAbi};
    let facts = new_java2rust::stdlib::rust_stdlib_signature_facts();
    for arity in [0, 1] {
        let abi = facts
            .facade_abi_for_external_method("String", "getBytes", arity)
            .unwrap();
        assert_eq!(abi.return_slot, FacadeSlot::Owned);
        assert_eq!(
            abi.result,
            if arity == 0 {
                ResultAbi::Plain
            } else {
                ResultAbi::ResultWrapped
            }
        );
        assert_eq!(
            abi.args,
            if arity == 0 {
                vec![]
            } else {
                vec![FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))]
            }
        );
        let physical = &facts.native_return_allocations[&abi.key];
        assert_eq!(physical.rust_path, abi.rust_path);
        assert_eq!(
            physical.allocations,
            vec![(
                vec![],
                new_java2rust::storage_strategy::StoragePlacement::new(true, true, true)
            )]
        );
    }
}

#[test]
fn source_get_bytes_does_not_select_the_java_string_runtime_bundle() {
    let translated = new_java2rust::translate_source(
        r#"
class SourceBytes {
    byte[] getBytes(String name) { return new byte[] { 1 }; }
    static byte[] run(SourceBytes source) { return source.getBytes("column"); }
}
"#,
    );
    assert!(!translated.diagnostics.has_errors());
    assert_eq!(translated.runtime_bundles().count(), 0);
}

#[test]
fn charset_encoding_preserves_raw_units_replacements_aliases_errors_and_escaping_results() {
    common::verify_java_fixture_zero_contract(
        "string_charset_encode_contracts",
        "StringCharsetEncodeProbe",
        "tests/corpus/commons-sweep/StringCharsetEncodeProbe.java",
        include_str!("corpus/commons-sweep/StringCharsetEncodeProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(StringCharsetEncodeProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn charset_dependency_and_runtime_survive_production_package_assembly() {
    common::cargo_run_translated_batch_sources(
        "string_charset_encode_batch",
        &[
            new_java2rust::BatchSource::new(
                "StringCharsetEncodeProbe.java",
                include_str!("corpus/commons-sweep/StringCharsetEncodeProbe.java"),
            ),
            new_java2rust::BatchSource::new(
                "DefaultStringBytesProbe.java",
                include_str!("corpus/commons-sweep/DefaultStringBytesProbe.java"),
            ),
        ],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() {
    assert_eq!(translated::StringCharsetEncodeProbe::run().value(), 0);
    assert_eq!(translated::DefaultStringBytesProbe::run().value(), 0);
}
"#,
    );
}

#[test]
fn named_string_encoder_bridge_matches_every_pinned_jdk_provider_case() {
    let translation = new_java2rust::translate_source(include_str!(
        "corpus/commons-sweep/StringCharsetEncodeProbe.java"
    ));
    assert!(!translation.diagnostics.has_errors());
    // The current lossless platform-facade closure embeds Date support, which
    // directly imports both native Date and text-case data. Keep its exact
    // dependency census; the 173-provider/2076-case behavioral gate below is
    // independent of this preexisting shared-runtime footprint.
    assert_eq!(
        translation.runtime_bundles().collect::<Vec<_>>(),
        [
            new_java2rust::runtime_assets::RuntimeBundle::JavaCharset,
            new_java2rust::runtime_assets::RuntimeBundle::JavaTextCase,
            new_java2rust::runtime_assets::RuntimeBundle::JavaDate,
        ]
    );
    let tests = format!(
        r#"
#[test] fn every_provider_encode_case() {{
    let inputs = {inputs:?};
    let expected = {expected:?};
    let inputs: std::collections::HashMap<_,_> = inputs.lines().map(|line| {{ let f:Vec<_>=line.split('\t').collect(); ((f[0],f[1]),f[2]) }}).collect();
    let mut providers = std::collections::BTreeSet::new();
    let mut observations = 0;
    for line in expected.lines() {{
        let f:Vec<_> = line.split('\t').collect();
        if f[1] != "E" {{ continue; }}
        providers.insert(f[0]); observations += 1;
        let raw = inputs[&("E",f[2])];
        let units = (0..raw.len()).step_by(4).map(|i| u16::from_str_radix(&raw[i..i+4],16).unwrap()).collect();
        let result = java_string_get_bytes_result(JavaString::from_units(units), JavaString::from_scalar(f[0]));
        if f[3].starts_with('!') {{
            let error = result.unwrap_err();
            assert!(error.is_instance(&["UnsupportedOperationException"]), "{{}}", f[0]);
            assert!(error.get_message().is_none());
        }} else {{
            let want: Vec<i8> = (0..f[3].len()).step_by(2).map(|i| u8::from_str_radix(&f[3][i..i+2],16).unwrap() as i8).collect();
            assert_eq!(*result.unwrap().lock().unwrap(), want, "{{}} case {{}}", f[0],f[2]);
        }}
    }}
    assert_eq!(providers.len(),173);
    assert_eq!(observations,2076);
}}
"#,
        inputs = include_str!("../runtime/java-charset/tests/fixtures/inputs.tsv"),
        expected = include_str!("../runtime/java-charset/tests/fixtures/java.tsv"),
    );
    common::cargo_test_generated_modules(
        "named_charset_provider_cases",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translation.rust,
            tests: Box::leak(tests.into_boxed_str()),
        }],
    );
}

#[test]
fn default_utf8_handles_raw_units_fresh_identity_and_escaping_results_without_registry_assets() {
    let source = include_str!("corpus/commons-sweep/DefaultStringBytesProbe.java");
    let translation = new_java2rust::translate_source(source);
    assert!(!translation.diagnostics.has_errors());
    assert_eq!(translation.runtime_bundles().count(), 0);
    common::verify_java_fixture_zero_contract(
        "default_string_bytes_contracts",
        "DefaultStringBytesProbe",
        "tests/corpus/commons-sweep/DefaultStringBytesProbe.java",
        source,
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(DefaultStringBytesProbe::run().value(), 0); }
"#,
    );
}
