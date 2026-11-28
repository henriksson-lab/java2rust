#[path = "common/mod.rs"]
mod common;
use new_java2rust::facts::{FactSet, NativeProcessLaunchProfile};
fn facts() -> FactSet {
    let mut facts = FactSet::default();
    facts.native_process_launch_profile = Some(NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
    facts
}
fn bodies(rust: &str, owner: &str) -> Vec<(String, String)> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(rust, None).unwrap();
    assert!(!tree.root_node().has_error());
    let mut result = vec![];
    let mut cursor = tree.root_node().walk();
    for item in tree.root_node().named_children(&mut cursor) {
        if item.kind() != "impl_item" || item.child_by_field_name("trait").is_some() {
            continue;
        }
        let Some(ty) = item.child_by_field_name("type") else {
            continue;
        };
        if ty.utf8_text(rust.as_bytes()).unwrap() != owner {
            continue;
        }
        let block = item.child_by_field_name("body").unwrap();
        let mut child = block.walk();
        for method in block.named_children(&mut child) {
            if method.kind() != "function_item" {
                continue;
            }
            result.push((
                method
                    .child_by_field_name("name")
                    .unwrap()
                    .utf8_text(rust.as_bytes())
                    .unwrap()
                    .into(),
                method
                    .child_by_field_name("body")
                    .unwrap()
                    .utf8_text(rust.as_bytes())
                    .unwrap()
                    .into(),
            ));
        }
    }
    result
}
#[test]
fn profile_is_explicit_and_does_not_force_date_assets_into_primitive_programs() {
    let source = "public class Plain { public static int run(){return 7;} }";
    let plain = new_java2rust::translate_source(source);
    assert!(
        !plain
            .rust
            .contains("java2rust-runtime-component: native-process")
    );
    let selected = new_java2rust::translate_source_with_facts(source, &facts());
    assert!(
        !selected.diagnostics.has_errors(),
        "{:?}",
        selected.diagnostics
    );
    let run = bodies(&selected.rust, "Plain")
        .into_iter()
        .find(|(name, _)| name == "run")
        .unwrap()
        .1;
    assert!(
        run.trim_start_matches('{')
            .trim_start()
            .starts_with("java_native_process_bootstrap();")
    );
    let bundles = new_java2rust::runtime_assets::RuntimeBundle::required_by_rust(&selected.rust)
        .collect::<Vec<_>>();
    assert!(bundles.contains(&new_java2rust::runtime_assets::RuntimeBundle::JavaTextCase));
    assert!(!bundles.contains(&new_java2rust::runtime_assets::RuntimeBundle::JavaDate));
    let parsed = new_java2rust::external_facts::parse_external_facts(
        "native-process-launch linux-gnu64-utf8-classpath",
    );
    assert!(!parsed.diagnostics().has_errors());
    assert_eq!(
        parsed.facts().native_process_launch_profile,
        facts().native_process_launch_profile
    );
    assert!(
        new_java2rust::external_facts::parse_external_facts("native-process-launch guessed")
            .diagnostics()
            .has_errors()
    );
}
#[test]
fn source_entries_bootstrap_before_class_state_monitor_or_constructor_work() {
    let source = r#"public class Entry {
        public static int value=41;
        public Entry(){}
        public static int run(){return value+1;}
        public int read(){return value;}
        public synchronized int locked(){return value;}
    }
    enum Mode { A }
    "#;
    let translated = new_java2rust::translate_source_with_facts(source, &facts());
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let methods = bodies(&translated.rust, "Entry");
    for name in [
        "run",
        "new",
        "read",
        "locked",
        "__java_class_init",
        "__static_value",
        "__set_static_value",
    ] {
        let body = &methods
            .iter()
            .find(|(candidate, _)| candidate == name)
            .unwrap_or_else(|| {
                panic!(
                    "missing {name}; names {:?}",
                    methods.iter().map(|(name, _)| name).collect::<Vec<_>>()
                )
            })
            .1;
        assert!(
            body.trim_start_matches('{')
                .trim_start()
                .starts_with("java_native_process_bootstrap();"),
            "{name}: {body}"
        );
    }
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_bootstrap_entries",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod entry_probe {
 use super::*;
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32 {self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn value(self)->i32 {self.unwrap()}}
 #[test] fn missing_configuration_precedes_java_class_initialization_and_is_retryable(){
  assert!(std::panic::catch_unwind(||Entry::__java_class_init()).is_err());
  assert!(std::panic::catch_unwind(||Entry::run()).is_err());
  assert!(std::panic::catch_unwind(||Entry::new()).is_err());
  assert!(std::panic::catch_unwind(||Entry::__static_value()).is_err());
  assert!(std::panic::catch_unwind(||Mode::values()).is_err());
  java_native_process_install_classpath_properties(vec![("user.language".encode_utf16().collect(),JavaString::from_units("en".encode_utf16().collect()))]).unwrap();
  assert_eq!(Entry::run().value(),42);
  assert_eq!(Entry::__static_value().value(),41);
  let first=java_native_process_bootstrap_result().unwrap();
  let properties=java_native_process_properties_if_configured().unwrap();
  properties.set("user.language".encode_utf16().collect(),JavaString::from_units("tr".encode_utf16().collect()));
  assert!(std::ptr::eq(first,java_native_process_bootstrap_result().unwrap()));
  assert_eq!(first.locales.generic().language(),"en".encode_utf16().collect::<Vec<_>>());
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
fn selected_date_consumer_retains_the_pre_entry_process_locale_and_properties() {
    let source = r#"import java.util.Date; import java.text.SimpleDateFormat;
        public class DatePeer {
          public static long parsed() throws java.text.ParseException {
            return new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy").parse("Thu Jan 01 00:00:00 GMT 1970").getTime();
          }
        }"#;
    let translated = new_java2rust::translate_source_with_facts(source, &facts());
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_bootstrap_date",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod date_probe {
 use super::*;
 trait Exit {fn value(self)->i64;}
 impl Exit for i64 {fn value(self)->i64 {self}}
 impl<E:std::fmt::Debug> Exit for Result<i64,E> {fn value(self)->i64 {self.unwrap()}}
 #[test] fn date_joins_configured_owner_without_a_second_native_locale_capture(){
  java_native_process_install_classpath_properties(vec![
   ("user.language".encode_utf16().collect(),JavaString::from_units("en".encode_utf16().collect())),
   ("user.country".encode_utf16().collect(),JavaString::from_units("US".encode_utf16().collect())),
   ("user.timezone".encode_utf16().collect(),JavaString::from_units("GMT".encode_utf16().collect()))
  ]).unwrap();
  let boot=java_native_process_bootstrap_result().unwrap();
  let properties=java_native_process_properties_if_configured().unwrap();
  properties.set("user.language".encode_utf16().collect(),JavaString::from_units("tr".encode_utf16().collect()));
  assert_eq!(DatePeer::parsed().value(),0);
  let environment=java_date_environment();
  assert!(std::sync::Arc::ptr_eq(&boot.locales,&environment.locale_defaults()));
  assert_eq!(environment.generic_locale_snapshot().language(),"en".encode_utf16().collect::<Vec<_>>());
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
fn packet_profile_shares_one_process_across_units_before_source_initializers() {
    let sources = [
        new_java2rust::BatchSource::new(
            "First.java",
            "public class First { public static int init(){return 41;} }",
        ),
        new_java2rust::BatchSource::new(
            "Later.java",
            "public class Later { static int n=First.init(); public static int run(){return n+1;} }",
        ),
    ];
    let translations =
        new_java2rust::translate_batch_sources_with_context_sources_and_summary_sources(
            &sources,
            &[],
            &[],
            false,
            &facts(),
        );
    assert_eq!(translations.len(), 2);
    for translated in &translations {
        assert!(
            !translated.diagnostics().has_errors(),
            "{:?}",
            translated.diagnostics()
        );
        assert!(
            translated
                .rust()
                .contains("java2rust-runtime-component: native-process")
        );
    }
    common::cargo_run_translated_batch_sources_with_facts(
        "native_bootstrap_packet",
        &sources,
        r#"
mod packet_probe {
 trait Exit {fn value(self)->i32;}
 impl Exit for i32 {fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn value(self)->i32{self.unwrap()}}
 pub fn run(){
  translated::java_native_process_install_classpath_properties(vec![]).unwrap();
  assert_eq!(translated::Later::run().value(),42);
  let first=translated::java_native_process_bootstrap_result().unwrap();
  assert_eq!(translated::First::init().value(),41);
  assert!(std::ptr::eq(first,translated::java_native_process_bootstrap_result().unwrap()));
 }
}
fn main(){packet_probe::run();}
"#,
        "native-process-launch linux-gnu64-utf8-classpath",
    );
}

#[test]
fn raw_interface_defaults_retain_bootstrap_demand_without_a_source_class() {
    let translated = new_java2rust::translate_source_with_facts(
        "public interface Counter { default int answer(){return 11;} }",
        &facts(),
    );
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    assert!(
        translated
            .rust
            .contains("java2rust-runtime-component: native-process")
    );
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(&translated.rust, None).unwrap();
    assert!(!tree.root_node().has_error());
    let mut count = 0;
    let mut cursor = tree.root_node().walk();
    for item in tree.root_node().named_children(&mut cursor) {
        if item.kind() != "trait_item" {
            continue;
        }
        let name = item
            .child_by_field_name("name")
            .unwrap()
            .utf8_text(translated.rust.as_bytes())
            .unwrap();
        if !name.contains("Counter") {
            continue;
        }
        let block = item.child_by_field_name("body").unwrap();
        let mut child = block.walk();
        for method in block.named_children(&mut child) {
            if method.kind() != "function_item" {
                continue;
            }
            let Some(body) = method.child_by_field_name("body") else {
                continue;
            };
            let text = body.utf8_text(translated.rust.as_bytes()).unwrap();
            if !text.contains("11") {
                continue;
            }
            count += 1;
            assert!(
                text.trim_start_matches('{')
                    .trim_start()
                    .starts_with("java_native_process_bootstrap();"),
                "{text}"
            );
        }
    }
    assert!(count > 0, "missing owning Counter default body");
    common::cargo_check_generated_modules(
        "native_bootstrap_interface",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: "",
        }],
    );
}

#[test]
fn installed_configuration_failures_remain_native_and_do_not_allow_reinstallation() {
    let translated = new_java2rust::translate_source_with_facts(
        "public class Failed { static int value=41; public static int run(){return value;} }",
        &facts(),
    );
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    common::cargo_verify_generated_modules_with_expected_tests(
        "native_bootstrap_failed",
        vec![common::GeneratedCrateModule {
            name: "translated",
            rust: translated.rust,
            tests: r#"
mod failed_probe {
 use super::*;
 #[test] fn failed_native_configuration_cannot_be_mistaken_for_a_java_initializer_failure(){
  java_native_process_install_classpath_properties(vec![("user.extensions".encode_utf16().collect(),JavaString::from_units("u_ca_gregory".encode_utf16().collect()))]).unwrap();
  assert!(matches!(java_native_process_bootstrap_result(),Err(java_process_locale::JavaProcessBootError::UnsupportedExtensions)));
  assert!(std::panic::catch_unwind(||Failed::__java_class_init()).is_err());
  assert!(std::panic::catch_unwind(||Failed::run()).is_err());
  assert!(java_native_process_install_classpath_properties(vec![]).is_err());
  assert!(matches!(java_native_process_bootstrap_result(),Err(java_process_locale::JavaProcessBootError::UnsupportedExtensions)));
 }
}
"#,
        }],
        "2024",
        &[],
        1,
    );
}
