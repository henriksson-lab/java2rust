#[path = "common/mod.rs"]
mod common;

// Self-checking original Java is the oracle. The Rust probe only calls the
// translated entry point; it does not reconstruct packing or boxing itself.
const OBJECT_SOURCE: &str = include_str!("fixtures/selected_varargs/SelectedObjectVarargsProbe.java");

const STRING_SOURCE: &str = include_str!("fixtures/selected_varargs/SelectedStringVarargsProbe.java");

#[test]
fn selected_object_varargs_preserve_boxes_nulls_aliases_and_evaluation_order() {
    common::verify_java_fixture_zero_contract(
        "selected_object_varargs_storage",
        "SelectedObjectVarargsProbe",
        "tests/fixtures/selected_varargs/SelectedObjectVarargsProbe.java",
        OBJECT_SOURCE,
        r#"
mod contract_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    #[test]
    fn original_java_array_pack_contract() {
        assert_eq!(SelectedObjectVarargsProbe::run().value(), 0);
    }
}
"#,
    );
}

#[test]
fn selected_string_varargs_keep_one_nullable_element_shell_and_explicit_arrays() {
    common::verify_java_fixture_zero_contract(
        "selected_string_varargs_storage",
        "SelectedStringVarargsProbe",
        "tests/fixtures/selected_varargs/SelectedStringVarargsProbe.java",
        STRING_SOURCE,
        r#"
mod contract_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    #[test]
    fn original_java_nullable_string_pack_contract() {
        assert_eq!(SelectedStringVarargsProbe::run().value(), 0);
    }
}
"#,
    );
}
