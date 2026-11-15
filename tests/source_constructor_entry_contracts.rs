#[path = "common/mod.rs"]
mod common;

#[test]
fn source_constructor_reference_enum_callback_checked_and_void_execute() {
    common::verify_java_fixture_zero_contract(
        "source_constructor_entry",
        "constructorentry.SourceConstructorEntryAudit",
        "tests/corpus/callback/SourceConstructorEntryAudit.java",
        include_str!("corpus/callback/SourceConstructorEntryAudit.java"),
        r#"
trait ProbeExit { fn value(self) -> i32; }
impl ProbeExit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ProbeExit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn contract() { assert_eq!(SourceConstructorEntryAudit::run().value(),0); }
"#,
    );
}
