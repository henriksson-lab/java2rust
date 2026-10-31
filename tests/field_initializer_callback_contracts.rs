#[path = "common/mod.rs"]
mod common;

#[test]
fn field_callback_scopes_keep_nullable_aliases_native_owners_and_deferred_effects() {
    let source = include_str!("corpus/commons-sweep/FieldScopeProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.sinks.FieldScopeProbe",
        &[("tests/corpus/commons-sweep/FieldScopeProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_field_callback_scopes",
        &[new_java2rust::BatchSource::new(
            "sweep/sinks/FieldScopeProbe.java",
            source,
        )],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::FieldScopeProbe::run().value(), 0); }
"#,
    );
}
