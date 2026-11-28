#[path = "common/mod.rs"]
mod common;
fn facts() -> new_java2rust::facts::FactSet {
    let mut facts = new_java2rust::facts::FactSet::default();
    facts.native_process_launch_profile =
        Some(new_java2rust::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
    facts
}
#[test]
fn native_url_constructor_callback_erasure_and_getter_contracts_match_original() {
    let source = include_str!("fixtures/native_url/NativeUrlProductionProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeUrlProductionOracle",
        &[
            (
                "tests/fixtures/native_url/NativeUrlProductionProbe.java",
                source,
            ),
            (
                "tests/fixtures/native_url/NativeUrlProductionOracle.java",
                include_str!("fixtures/native_url/NativeUrlProductionOracle.java"),
            ),
        ],
    );
    let translated = new_java2rust::translate_source_with_facts(source, &facts());
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    assert_eq!(
        translated.rust.matches("pub struct JavaNetURL {").count(),
        1
    );
    assert!(!translated.rust.contains("JavaNetURL::new("));
    assert!(!translated.rust.contains("java2rust_jvm::"));
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_url_production",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod url_probe {
 use super::*;
 trait Exit{fn value(self)->i32;}
 impl Exit for i32{fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
 fn text(value:&str)->JavaString{JavaString::from_units(value.encode_utf16().collect())}
 #[test] fn production_methods_use_real_nullable_string_owner_and_canonical_url_header(){
  assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(),Ok("8388608"));
  unsafe {std::env::set_var("PATH","");std::env::set_var("JAVA_HOME","/__native_url_no_jvm__");}
  let path=std::env::temp_dir().join(format!("java2rust-native-url-{}-hosts",std::process::id()));
  std::fs::write(&path,"127.0.0.7 Example example\n").unwrap();
  java_native_process_install_classpath_builtin_url_properties(vec![
   ("jdk.net.hosts.file".encode_utf16().collect(),text(path.to_str().unwrap())),
   ("user.language".encode_utf16().collect(),text("en"))],vec![
   ("networkaddress.cache.ttl".encode_utf16().collect(),text("0")),
   ("networkaddress.cache.negative.ttl".encode_utf16().collect(),text("0"))]).unwrap();
  let boot=java_native_process_bootstrap_result().unwrap();
  java_native_process_properties_if_configured().unwrap().set(
      "jdk.net.allowAmbiguousIPAddressLiterals".encode_utf16().collect(),text("true"));
  assert_eq!(NativeUrlProductionProbe::run().value(),0);
  use java_net_url_runtime::UrlServices;
  assert_eq!(java_native_url_world().services().ip_policy(),java_net_url_runtime::IpLiteralPolicy::Ascii);
  assert!(std::sync::Arc::ptr_eq(&boot.locales,&java_native_url_world().locale_defaults()));
  let failure=JavaNetURL::new_result(None).unwrap_err();
  assert_eq!(failure.class_name(),"MalformedURLException");
  let first=failure.get_cause().unwrap();let second=failure.get_cause().unwrap();
  assert_eq!(first.reference_identity(),second.reference_identity());
  assert_eq!(first.class_name(),"NullPointerException");
  std::fs::remove_file(path).unwrap();
 }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}
#[test]
fn native_url_package_assembly_uses_one_owner_and_one_exported_dependency_tree() {
    let source = include_str!("fixtures/native_url/NativeUrlProductionProbe.java");
    common::cargo_run_translated_batch_sources_with_facts(
        "native_url_production_packet",
        &[
            new_java2rust::BatchSource::new(
                "tests/fixtures/native_url/NativeUrlProductionProbe.java",
                source,
            ),
            new_java2rust::BatchSource::new(
                "Peer.java",
                "import java.net.URL; public class Peer { public static URL create(String value) throws Exception {return new URL(value);} }",
            ),
        ],
        r#"
mod packet_probe {
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn value(self)->i32{self.unwrap()}}
 pub fn run(){
  assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(),Ok("8388608"));
  unsafe {std::env::set_var("PATH","");std::env::set_var("JAVA_HOME","/__native_url_no_jvm__");}
  let path=std::env::temp_dir().join(format!("java2rust-native-url-packet-{}",std::process::id()));
  std::fs::write(&path,"127.0.0.7 Example example\n").unwrap();
  translated::java_native_process_install_classpath_builtin_url_properties(vec![
   ("jdk.net.hosts.file".encode_utf16().collect(),translated::JavaString::from_units(path.to_str().unwrap().encode_utf16().collect()))],vec![
   ("networkaddress.cache.ttl".encode_utf16().collect(),translated::JavaString::from_units("0".encode_utf16().collect())),
   ("networkaddress.cache.negative.ttl".encode_utf16().collect(),translated::JavaString::from_units("0".encode_utf16().collect()))]).unwrap();
  assert_eq!(translated::NativeUrlProductionProbe::run().value(),0);
  std::fs::remove_file(path).unwrap();
 }
}
fn main(){packet_probe::run();}
"#,
        "native-process-launch linux-gnu64-utf8-classpath",
    );
}

#[test]
fn source_resource_names_keep_method_reference_authority() {
    for (owner, method) in [
        ("CodeSource", "getLocation"),
        ("ProtectionDomain", "getCodeSource"),
        ("ClassLoader", "getResource"),
        ("Class", "getClassLoader"),
    ] {
        let source = format!(
            "class {owner} {{ public int {method}() {{ return 7; }} }} interface Read {{ int get({owner} value); }} class Probe {{ static int ordinary({owner} value) {{ return value.{method}(); }} static Read reference() {{ return {owner}::{method}; }} }}"
        );
        let translated = new_java2rust::translate_source_with_facts(&source, &facts());
        assert!(
            !translated
                .diagnostics
                .iter()
                .any(|d| d.message().contains("native-resource-catalogue")),
            "SOURCE {owner}::{method}: {:?}",
            translated.diagnostics
        );
    }
}
