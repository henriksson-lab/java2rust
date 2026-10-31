#[path = "common/mod.rs"]
mod common;

#[test]
fn shared_throwable_expressions_keep_their_runtime_class_message_cause_and_null_contract() {
    common::verify_java_fixture_zero_contract(
        "shared_throwable_expression",
        "SharedThrowableExpressionProbe",
        "tests/fixtures/SharedThrowableExpressionProbe.java",
        include_str!("fixtures/SharedThrowableExpressionProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_throwable_expressions() {
    assert_eq!(SharedThrowableExpressionProbe::run().value(), 0);
}
"#,
    );
}
