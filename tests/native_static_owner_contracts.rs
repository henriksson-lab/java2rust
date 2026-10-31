#[path = "common/mod.rs"]
mod common;

#[test]
fn native_type_owners_do_not_bind_normalized_fields_and_exact_values_keep_precedence() {
    common::verify_java_fixture_zero_contract(
        "native_static_owner_contracts",
        "NativeStaticOwnerProbe",
        "tests/corpus/commons-sweep/NativeStaticOwnerProbe.java",
        include_str!("corpus/commons-sweep/NativeStaticOwnerProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(NativeStaticOwnerProbe::run().value(), 0); }
"#,
    );
}
