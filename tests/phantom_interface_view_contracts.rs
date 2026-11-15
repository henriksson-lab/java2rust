#[path = "common/mod.rs"]
mod common;
#[test]
fn phantom_interface_view_keeps_typed_owner_identity_and_callback_state() {
    common::verify_java_fixture_zero_contract(
        "phantom_interface_view", "phantomview.PhantomInterfaceViewAudit",
        "tests/corpus/callback/PhantomInterfaceViewAudit.java",
        include_str!("corpus/callback/PhantomInterfaceViewAudit.java"),
        r#"
mod phantom_view_probe {
    trait Exit { fn value(self)->i32; }
    impl Exit for i32 {fn value(self)->i32{self}}
    impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
    #[test] fn contract(){assert_eq!(super::PhantomInterfaceViewAudit::run().value(),0);}
}
"#,
    );
}
