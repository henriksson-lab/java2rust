#[path = "common/mod.rs"]
mod common;
#[test]
fn original_throwable_stored_raw_graph_preserves_list_group_map_and_writer_aliases() {
    const SOURCE: &str = include_str!("fixtures/ThrowableStoredGraphProbe.java");
    common::verify_java_sources_zero_contract("ThrowableStoredGraphProbe", &[("tests/fixtures/ThrowableStoredGraphProbe.java", SOURCE)]);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "throwable_stored_graph",
        &[new_java2rust::BatchSource::new("ThrowableStoredGraphProbe.java", SOURCE)],
        r#"
use translated::*;
mod throwable_stored_graph_probe {
 use super::*;
 trait Value { fn value(self)->i32; }
 impl Value for i32 { fn value(self)->i32 { self } }
 impl<E:std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
 pub fn check() { assert_eq!(ThrowableStoredGraphProbe::run().value(),0); }
}
fn main() { throwable_stored_graph_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout,"0\n");
}
