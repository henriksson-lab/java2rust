#[path = "common/mod.rs"]
mod common;

#[test]
fn collection_string_alias_preserves_original_array_headers_and_elements() {
    common::verify_java_fixture_zero_contract(
        "collection_string_alias", "arrayaliases.MixedStringArrayAliasAudit",
        "tests/corpus/callback/MixedStringArrayAliasAudit.java",
        include_str!("corpus/callback/MixedStringArrayAliasAudit.java"),
        r#"
mod string_array_alias_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test] fn contract() {
        assert_eq!(super::MixedStringArrayAliasAudit::run().code(), 0);
    }
}
"#,
    );
}
