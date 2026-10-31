#[path = "common/mod.rs"]
mod common;

#[test]
fn map_view_callbacks_keep_nullable_synchronized_rows_and_escaping_aliases() {
    common::verify_java_fixture_zero_contract(
        "map_view_callback_contracts",
        "MapViewCallbackProbe",
        "tests/corpus/commons-sweep/MapViewCallbackProbe.java",
        include_str!("corpus/commons-sweep/MapViewCallbackProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(MapViewCallbackProbe::run().value(), 0); }
"#,
    );
}
