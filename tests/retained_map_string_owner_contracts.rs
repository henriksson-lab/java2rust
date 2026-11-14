#[path = "common/mod.rs"]
mod common;

#[test]
fn intrinsic_native_string_self_copy_preserves_aliases_and_receiver_argument_order() {
    common::verify_java_fixture_zero_contract(
        "intrinsic_retained_map_owner", "IntrinsicRetainedMapOwnerProbe",
        "tests/fixtures/retained_map_string_owner/IntrinsicRetainedMapOwnerProbe.java",
        include_str!("fixtures/retained_map_string_owner/IntrinsicRetainedMapOwnerProbe.java"),
        r#"
mod contract_probe {
use super::*;
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
#[test] fn original_java_retained_map_contract() { assert_eq!(IntrinsicRetainedMapOwnerProbe::run().value(),0); }
}
"#,
    );
}

#[test]
fn qualified_native_string_self_copy_preserves_aliases_and_receiver_argument_order() {
    common::verify_java_fixture_zero_contract(
        "qualified_retained_map_owner", "QualifiedRetainedMapOwnerProbe",
        "tests/fixtures/retained_map_string_owner/QualifiedRetainedMapOwnerProbe.java",
        include_str!("fixtures/retained_map_string_owner/QualifiedRetainedMapOwnerProbe.java"),
        r#"
mod contract_probe {
use super::*;
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
#[test] fn original_java_retained_map_contract() { assert_eq!(QualifiedRetainedMapOwnerProbe::run().value(),0); }
}
"#,
    );
}

mod negative_contract_probe {
    fn method<'a>(rust: &'a str, owner: &str) -> &'a str {
        let marker = format!("impl {owner} {{");
        let actual_owner = rust.split(&marker).nth(1).expect("actual source-owner implementation")
            .split("\n}\n").next().unwrap();
        actual_owner.split("pub fn transfer").nth(1).expect("actual source transfer method")
            .split("\n    }\n").next().unwrap()
    }
    #[test]
    fn source_string_key_does_not_acquire_native_pure_key_admission() {
        let translated = new_java2rust::translate_source("import java.util.Map; class SourceStringMapGuard {static class String{} Map<String,Integer> values;void transfer(){values.putAll(values);}}");
        assert!(!method(&translated.rust,"SourceStringMapGuard").contains("java_native_pure_key_map_put_all_result"));
    }
    #[test]
    fn declared_key_binder_does_not_acquire_native_pure_key_admission() {
        let translated = new_java2rust::translate_source("import java.util.Map; class BinderStringMapGuard {static <String>void transfer(Map<String,Integer> values){Map<String,Integer> alias=values;alias.putAll(values);}}");
        assert!(!method(&translated.rust,"BinderStringMapGuard").contains("java_native_pure_key_map_put_all_result"));
    }
    #[test]
    fn selected_string_backend_override_does_not_acquire_builtin_pure_key_admission() {
        let mut facts = new_java2rust::stdlib::rust_stdlib_signature_facts();
        facts.external_crate_type_mapping_facts.push(new_java2rust::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(), rust_type_name: "JavaString".into(),
            reference_identity_method: None, provenance: new_java2rust::facts::FactProvenance::UserOverride,
        });
        let translated = new_java2rust::translate_source_with_facts("import java.util.Map; class SelectedStringMapGuard {Map<String,Integer> values;void transfer(){values.putAll(values);}}", &facts);
        assert!(!method(&translated.rust,"SelectedStringMapGuard").contains("java_native_pure_key_map_put_all_result"));
    }
}
