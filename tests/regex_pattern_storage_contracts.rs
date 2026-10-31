#[path = "common/mod.rs"]
mod common;

#[test]
fn pattern_factory_preserves_text_identity_flags_and_static_enum_storage() {
    common::verify_java_fixture_zero_contract(
        "regex_pattern_storage_contracts", "PatternStorageProbe",
        "tests/corpus/commons-sweep/PatternStorageProbe.java",
        include_str!("corpus/commons-sweep/PatternStorageProbe.java"),
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
#[test]fn java_semantics(){assert_eq!(PatternStorageProbe::run().value(),0);}
"#,
    );
}

#[test]
fn pattern_storage_runtime_survives_production_crate_assembly() {
    common::cargo_run_translated_batch_sources(
        "regex_pattern_storage_batch",
        &[new_java2rust::BatchSource::new("PatternStorageProbe.java",
            include_str!("corpus/commons-sweep/PatternStorageProbe.java"))],
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
fn main(){assert_eq!(translated::PatternStorageProbe::run().value(),0);}
"#,
    );
}
