#[path = "common/mod.rs"]
mod common;

#[test]
fn superclass_field_writes_mutate_the_original_subclass_allocation() {
    common::verify_java_fixture_zero_contract(
        "sweep_hierarchy_field_alias",
        "HierarchyFieldAliasProbe",
        "tests/corpus/commons-sweep/HierarchyFieldAliasProbe.java",
        include_str!("corpus/commons-sweep/HierarchyFieldAliasProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(HierarchyFieldAliasProbe::run().value(), 0); }
"#,
    );
}
