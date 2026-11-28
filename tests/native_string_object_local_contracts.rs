#[path = "common/mod.rs"]
mod common;

#[test]
fn known_string_object_ingress_retains_failed_cast_identity_and_null_aliases() {
    const SOURCE: &str = include_str!("fixtures/NativeStringObjectLocalProbe.java");
    common::verify_java_fixture_zero_contract(
        "native_string_object_local",
        "NativeStringObjectLocalProbe",
        "tests/fixtures/NativeStringObjectLocalProbe.java",
        SOURCE,
        r#"
mod native_string_object_local_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn retained_headers() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        assert_eq!(NativeStringObjectLocalProbe::run().value(), 0);
    }
}
"#,
    );
}

#[test]
fn generic_field_source_preserves_its_original_wrong_string_cast_then_equals() {
    common::verify_java_fixture_zero_contract(
        "native_string_object_generic_field",
        "GenericErasedFieldProbe",
        "tests/corpus/numbers/GenericErasedFieldProbe.java",
        include_str!("corpus/numbers/GenericErasedFieldProbe.java"),
        r#"
mod native_string_object_generic_field_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn original_generic_field() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        assert_eq!(GenericErasedFieldProbe::run().value(), 0);
    }
}
"#,
    );
}
