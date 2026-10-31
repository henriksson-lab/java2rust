#[path = "common/mod.rs"]
mod common;

#[test]
fn escaping_map_view_copy_has_a_fresh_root_and_preserves_element_identity() {
    common::verify_java_fixture_zero_contract(
        "map_view_copy_contracts",
        "MapViewCopyProbe",
        "tests/corpus/commons-sweep/MapViewCopyProbe.java",
        include_str!("corpus/commons-sweep/MapViewCopyProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(MapViewCopyProbe::run().value(), 0); }
"#,
    );
}
