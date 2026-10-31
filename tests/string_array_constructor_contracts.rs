#[path = "common/mod.rs"]
mod common;

#[test]
fn array_string_constructors_preserve_units_snapshot_timing_identity_and_errors() {
    common::verify_java_fixture_zero_contract(
        "string_array_constructor_contracts",
        "StringArrayConstructorProbe",
        "tests/corpus/commons-sweep/StringArrayConstructorProbe.java",
        include_str!("corpus/commons-sweep/StringArrayConstructorProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(StringArrayConstructorProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn array_string_constructor_runtime_survives_production_crate_assembly() {
    common::cargo_run_translated_batch_sources(
        "string_array_constructor_batch",
        &[new_java2rust::BatchSource::new(
            "StringArrayConstructorProbe.java",
            include_str!("corpus/commons-sweep/StringArrayConstructorProbe.java"),
        )],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::StringArrayConstructorProbe::run().value(), 0); }
"#,
    );
}
