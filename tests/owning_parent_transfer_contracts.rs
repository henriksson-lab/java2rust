#[path = "common/mod.rs"] mod common;
const PARENT: &str = include_str!("fixtures/parent_transfer/contract/Parent.java");
const CLIENT: &str = include_str!("fixtures/parent_transfer/OwningParentTransferProbe.java");
#[test]
fn qualified_parent_alias_copies_original_live_child_header() {
    let sources = [("tests/fixtures/parent_transfer/contract/Parent.java", PARENT),
        ("tests/fixtures/parent_transfer/OwningParentTransferProbe.java", CLIENT)];
    common::verify_java_sources_zero_contract("OwningParentTransferProbe", &sources);
    common::cargo_run_translated_batch_sources("owning_parent_transfer", &sources.iter()
        .map(|(path, source)| new_java2rust::BatchSource::new(*path, *source)).collect::<Vec<_>>(), r#"
mod contract_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(translated::OwningParentTransferProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#);
}
