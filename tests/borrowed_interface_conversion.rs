#[path = "common/mod.rs"]
mod common;

#[test]
fn borrowed_generic_interface_conversion_keeps_owner_null_and_argument_order() {
    common::verify_java_fixture_zero_contract(
        "borrowed_interface_conversion",
        "BorrowedInterfaceConversionProbe",
        "tests/fixtures/BorrowedInterfaceConversionProbe.java",
        include_str!("fixtures/BorrowedInterfaceConversionProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn converted_owner_survives_call() { assert_eq!(BorrowedInterfaceConversionProbe::run().value(), 0); }
"#,
    );
}
