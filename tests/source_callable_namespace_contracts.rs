#[path = "common/mod.rs"]
mod common;
#[test]
fn source_callable_names_do_not_capture_rust_runtime_callable_traits() {
    common::verify_java_fixture_zero_contract(
        "source_callable_namespace",
        "callablenamespace.SourceCallableNamespaceAudit",
        "tests/corpus/callback/SourceCallableNamespaceAudit.java",
        include_str!("corpus/callback/SourceCallableNamespaceAudit.java"),
        r#"
mod callable_namespace_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn contract() { assert_eq!(super::SourceCallableNamespaceAudit::run().value(),0); }
}
"#,
    );
}
