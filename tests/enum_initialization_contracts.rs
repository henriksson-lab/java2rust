#[path = "common/mod.rs"]
mod common;

#[test]
fn enum_class_getter_contract_is_shared_with_separately_emitted_callers() {
    common::cargo_run_translated_batch_sources(
        "enum_class_getter_assembly",
        &[
            new_java2rust::BatchSource::new(
                "ClassTokenProbe.java",
                r#"
class ClassTokenProbe {}
enum ClassTokenHolder {
    ENTRY(ClassTokenProbe.class);
    final Class<ClassTokenProbe> token;
    ClassTokenHolder(Class<ClassTokenProbe> token) { this.token = token; }
    Class<ClassTokenProbe> token() { return token; }
}
"#,
            ),
            new_java2rust::BatchSource::new(
                "ClassTokenConsumer.java",
                "class ClassTokenConsumer { static int run() { return ClassTokenHolder.ENTRY.token() == ClassTokenProbe.class ? 0 : 1; } }",
            ),
        ],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::ClassTokenConsumer::run().value(), 0); }
"#,
    );
}

#[test]
fn package_assembly_uses_producer_owned_class_token_storage_and_reflection() {
    common::cargo_run_translated_batch_sources(
        "class_token_assembly",
        &[new_java2rust::BatchSource::new(
            "ClassTokenProbe.java",
            "class ClassTokenProbe { static Class<ClassTokenProbe> token() { return ClassTokenProbe.class; } }",
        )],
        r#"
use translated::JavaClass;
struct NoTraits;
type LocalInstance = std::rc::Rc<std::cell::RefCell<NoTraits>>;
static TOKEN: std::sync::OnceLock<JavaClass<LocalInstance>> = std::sync::OnceLock::new();
fn main() {
    let token = TOKEN.get_or_init(|| JavaClass::literal("ClassTokenProbe"));
    let copy = token.clone();
    assert!(format!("{:?}", copy).contains("ClassTokenProbe"));
    assert_eq!(std::thread::spawn(move || copy.get_name()).join().unwrap(), "ClassTokenProbe");
    let array = JavaClass::<()>::literal("int[]");
    assert_eq!(array.get_name(), "[I");
    assert!(array.is_array());
}
"#,
    );
}

#[test]
fn class_tokens_can_be_published_without_owning_the_named_instance_type() {
    let translation = new_java2rust::translate_source(
        r#"
class ClassTokenProbe { static Class<ClassTokenProbe> token() { return ClassTokenProbe.class; } }
enum ClassTokenHolder {
    ENTRY(ClassTokenProbe.class);
    final Class<ClassTokenProbe> token;
    ClassTokenHolder(Class<ClassTokenProbe> token) { this.token = token; }
    Class<ClassTokenProbe> token() { return token; }
}
"#,
    );
    assert!(
        !translation.diagnostics.has_errors(),
        "{:?}",
        translation.diagnostics
    );
    common::cargo_test_generated_modules(
        "class_token_non_owning",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translation.rust,
            tests: r#"
struct NoTraits;
type LocalInstance = std::rc::Rc<std::cell::RefCell<NoTraits>>;
static TOKEN: std::sync::OnceLock<JavaClass<LocalInstance>> = std::sync::OnceLock::new();
#[test] fn token_is_independent_of_instance_traits() {
    let token = TOKEN.get_or_init(|| JavaClass::literal("ClassTokenProbe"));
    let copy = token.clone();
    assert!(format!("{:?}", copy).contains("ClassTokenProbe"));
    let name = std::thread::spawn(move || copy.get_name()).join().unwrap();
    assert_eq!(name, "ClassTokenProbe");
    assert_eq!(token, &JavaClass::<NoTraits>::literal("ClassTokenProbe"));
    assert_eq!(ClassTokenHolder::ENTRY.token().unwrap().get_name(), "ClassTokenProbe");
}
"#,
        }],
    );
}

#[test]
fn enum_varargs_share_the_canonical_array_builder_and_keep_explicit_aliases() {
    common::verify_java_fixture_zero_contract(
        "enum_varargs_array",
        "EnumVarargsArrayProbe",
        "tests/fixtures/EnumVarargsArrayProbe.java",
        include_str!("fixtures/EnumVarargsArrayProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn arrays() { assert_eq!(EnumVarargsArrayProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn enum_constants_are_not_confused_with_self_typed_fields_or_static_aliases() {
    common::verify_java_fixture_zero_contract(
        "enum_declaration_roles",
        "EnumDeclarationProbe",
        "tests/corpus/numbers/EnumDeclarationProbe.java",
        include_str!("corpus/numbers/EnumDeclarationProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn roles() { assert_eq!(EnumDeclarationProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn enum_payloads_preserve_construction_effects_alias_identity_and_mutable_state() {
    common::verify_java_fixture_zero_contract(
        "enum_state",
        "EnumStateProbe",
        "tests/corpus/numbers/EnumStateProbe.java",
        include_str!("corpus/numbers/EnumStateProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn state() { assert_eq!(EnumStateProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn enum_constructors_initialize_once_delegate_and_publish_in_order() {
    common::verify_java_fixture_zero_contract(
        "enum_construction",
        "EnumConstructionProbe",
        "tests/corpus/numbers/EnumConstructionProbe.java",
        include_str!("corpus/numbers/EnumConstructionProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn construction() { assert_eq!(EnumConstructionProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn source_sam_references_use_typed_overloads_and_retained_array_contracts() {
    common::verify_java_fixture_zero_contract(
        "source_sam_references",
        "SourceSamReferenceProbe",
        "tests/corpus/numbers/SourceSamReferenceProbe.java",
        include_str!("corpus/numbers/SourceSamReferenceProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn references() { assert_eq!(SourceSamReferenceProbe::run().value(), 0); }
"#,
    );
}


mod enum_location_probe {
    use super::common;
    use std::{fs, process::Command, time::{SystemTime, UNIX_EPOCH}};

    const ENTRY_OBSERVER: &str = r#"
mod __java_enum_location_probe_entry {
    pub trait Outcome { fn value(self) -> i32; }
    impl Outcome for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Outcome for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
}
"#;
    fn observer_main(owner: &str, library: &str) -> String {
        format!("{ENTRY_OBSERVER}\nfn main() {{ use __java_enum_location_probe_entry::Outcome; assert_eq!({library}::{owner}::run().value(), 0); }}\n")
    }

    pub fn standalone(owner: &str, source: &str, expected: &str) {
        let translated = new_java2rust::translate_source(source);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("enum_field_location_{owner}_{nonce}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        // Exact tool output is the library; the separate caller only invokes
        // the unchanged Java entrypoint and observes its streams.
        fs::write(dir.join("src/lib.rs"), &translated.rust).unwrap();
        fs::write(dir.join("src/main.rs"), observer_main(owner,"fixture")).unwrap();
        let mut manifest = format!("[package]\nname=\"enum-field-location-{nonce}\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[lib]\nname=\"fixture\"\npath=\"src/lib.rs\"\n[dependencies]\n");
        for bundle in new_java2rust::runtime_assets::RuntimeBundle::required_by_rust(&translated.rust) {
            let target=dir.join(format!("java-runtime-{}",bundle.name()));
            bundle.write_to(&target).unwrap();
            manifest.push_str(&format!("{}={{path={:?}}}\n",bundle.cargo_package_name(),bundle.cargo_path_at(&target)));
        }
        fs::write(dir.join("Cargo.toml"),manifest).unwrap();
        let mut command=Command::new(env!("CARGO"));
        command.args(["run","--quiet","--offline","-j","2"])
            .current_dir(&dir).env("CARGO_TARGET_DIR",dir.join("target"))
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env_remove("CARGO_MAKEFLAGS").env_remove("MAKEFLAGS");
        let output=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());
        if !output.status.is_some_and(|status|status.success()) || output.stdout!=expected {
            common::keep_sources_discard_build_artifacts(&dir);
            panic!("{owner} exact standalone observation failed\nstdout:{}\nstderr:{}\nfixture:{}",output.stdout,output.stderr,dir.display());
        }
        fs::remove_dir_all(dir).unwrap();
    }
    pub fn production(owner:&str,source:&str,expected:&str) {
        let (output,_)=common::cargo_observe_translated_batch_sources(owner,
            &[new_java2rust::BatchSource::new(format!("{owner}.java"),source)],
            &observer_main(owner,"translated"));
        assert_eq!(output.stdout,expected,"unchanged original Java observation");
    }
}


#[test]
fn enum_captured_field_locations_preserve_java_order_and_header_identity_standalone() {
    enum_location_probe::standalone(
        "EnumFieldLocationProbe",
        include_str!("fixtures/EnumFieldLocationProbe.java"),
        include_str!("fixtures/EnumFieldLocationProbe.java.reference"),
    );
}

#[test]
fn enum_captured_field_locations_preserve_java_order_and_header_identity_production() {
    enum_location_probe::production(
        "EnumFieldLocationProbe",
        include_str!("fixtures/EnumFieldLocationProbe.java"),
        include_str!("fixtures/EnumFieldLocationProbe.java.reference"),
    );
}
