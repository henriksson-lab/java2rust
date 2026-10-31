#[path = "common/mod.rs"]
mod common;

#[test]
fn shared_builder_field_copy_keeps_nullable_callback_identity_after_alias_writes() {
    common::verify_java_fixture_zero_contract(
        "sweep_producer_builder_copy",
        "ProducerBuilderCopyProbe",
        "tests/corpus/commons-sweep/ProducerBuilderCopyProbe.java",
        include_str!("corpus/commons-sweep/ProducerBuilderCopyProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(ProducerBuilderCopyProbe::run().value(), 0); }
"#,
    );
}
