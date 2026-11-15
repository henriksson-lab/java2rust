#[path = "common/mod.rs"]
mod common;

#[test]
fn contextual_varargs_keep_runtime_component_null_layout_and_primitive_assignment() {
    common::verify_java_fixture_zero_contract(
        "result_target_varargs",
        "resulttargets.ContextualVarargsAudit",
        "tests/corpus/callback/ContextualVarargsAudit.java",
        include_str!("corpus/callback/ContextualVarargsAudit.java"),
        r#"
mod contextual_varargs_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test] fn contract() {
        assert_eq!(super::ContextualVarargsAudit::run().code(), 0);
    }
}
"#,
    );
}
