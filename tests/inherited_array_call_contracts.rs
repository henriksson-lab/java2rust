#[path = "common/mod.rs"]
mod common;

#[test]
fn inherited_array_arguments_keep_selected_allocation_and_live_result_views() {
    let source = include_str!("corpus/commons-sweep/InheritedArrayCallProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.inherited.InheritedArrayCallProbe",
        &[(
            "tests/corpus/commons-sweep/InheritedArrayCallProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_inherited_array_call",
        &[new_java2rust::BatchSource::new(
            "sweep/inherited/InheritedArrayCallProbe.java",
            source,
        )],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::InheritedArrayCallProbe::run().value(), 0); }
"#,
    );
}
