#[path = "common/mod.rs"]
mod common;

#[test]
fn floating_narrowing_uses_java_int_stage_in_all_expression_positions() {
    common::verify_java_fixture_zero_contract(
        "floating_narrowing",
        "NumericNarrowingContracts",
        "tests/corpus/numbers/field-entry/NumericNarrowingContracts.java",
        include_str!("corpus/numbers/field-entry/NumericNarrowingContracts.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn narrowing() { assert_eq!(NumericNarrowingContracts::run().value(), 0); }
"#,
    );
}
