#[path = "common/mod.rs"]
mod common;

#[test]
fn null_guarded_borrowed_results_preserve_original_references_and_branch_effects() {
    common::verify_java_fixture_zero_contract(
        "nullable_borrowed_return",
        "NullableBorrowedReturnProbe",
        "tests/fixtures/NullableBorrowedReturnProbe.java",
        include_str!("fixtures/NullableBorrowedReturnProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_nullable_returns() {
    assert_eq!(NullableBorrowedReturnProbe::run().value(), 0);
}
"#,
    );
}

#[test]
fn null_guarded_borrowed_results_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/NullableBorrowedReturnProbe.java");
    common::verify_java_sources_zero_contract(
        "NullableBorrowedReturnProbe",
        &[("tests/fixtures/NullableBorrowedReturnProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "nullable_borrowed_return_production",
        &[new_java2rust::BatchSource::new("NullableBorrowedReturnProbe.java", source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::NullableBorrowedReturnProbe::run().value(), 0); }
"#,
    );
}
