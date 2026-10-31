#[path = "common/mod.rs"]
mod common;

#[test]
fn imported_source_constants_keep_declared_types_through_promotion_and_interface_slots() {
    common::verify_java_fixture_zero_contract(
        "sweep_imported_scalar",
        "sweep.imports.ImportedScalarProbe",
        "tests/corpus/commons-sweep/ImportedScalarProbe.java",
        include_str!("corpus/commons-sweep/ImportedScalarProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(ImportedScalarProbe::run().value(), 0); }
"#,
    );
}
