#[path = "common/mod.rs"]
mod common;
#[test]
fn native_throwable_identity_suppression_and_reentrant_operands_match_java() {
    common::verify_java_fixture_zero_contract(
        "native_throwable_identity",
        "NativeThrowableIdentityProbe",
        "tests/fixtures/NativeThrowableIdentityProbe.java",
        include_str!("fixtures/NativeThrowableIdentityProbe.java"),
        r#"
mod native_throwable_identity_probe {
 use super::*;
 trait Value { fn value(self) -> i32; }
 impl Value for i32 { fn value(self) -> i32 { self } }
 impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
 #[test] fn native_throwable_identity() { assert_eq!(NativeThrowableIdentityProbe::run().value(),0); }
}
"#,
    );
}
