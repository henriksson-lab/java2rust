#[path = "common/mod.rs"]
mod common;

const ROOT: &str = include_str!("fixtures/inherited_handle/Root.java");
const CLIENT: &str = include_str!("fixtures/inherited_handle/InheritedHandleProbe.java");

#[test]
fn cross_package_inherited_supplier_retains_original_child_state_and_identity() {
    let sources=[
        ("tests/fixtures/inherited_handle/Root.java",ROOT),
        ("tests/fixtures/inherited_handle/InheritedHandleProbe.java",CLIENT),
    ];
    common::verify_java_sources_zero_contract("InheritedHandleProbe",&sources);
    common::cargo_run_translated_batch_sources(
        "cross_package_inherited_supplier_identity",
        &sources.iter().map(|(path,source)|new_java2rust::BatchSource::new(*path,*source)).collect::<Vec<_>>(),
        r#"
mod contract_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(translated::InheritedHandleProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
