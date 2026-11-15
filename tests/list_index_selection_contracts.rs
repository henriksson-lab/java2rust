#[path = "common/mod.rs"]
mod common;

#[test]
fn list_index_removal_keeps_the_original_header_null_slot_bounds_and_evaluation_order() {
    common::verify_java_fixture_zero_contract(
        "list_index_selection",
        "listindexselection.ListIndexSelectionAudit",
        "tests/corpus/callback/ListIndexSelectionAudit.java",
        include_str!("corpus/callback/ListIndexSelectionAudit.java"),
        r#"
mod list_index_selection_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test] fn contract() {
        assert_eq!(super::ListIndexSelectionAudit::run().code(), 0);
    }
}
"#,
    );
}
