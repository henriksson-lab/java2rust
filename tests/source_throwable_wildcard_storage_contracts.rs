#[path = "common/mod.rs"]
mod common;
#[test]
fn original_throwable_wildcard_copy_retains_child_headers_without_aliasing_list_roots() {
    const SOURCE: &str = include_str!("fixtures/ThrowableWildcardStoredGraphProbe.java");
    common::verify_java_sources_zero_contract("ThrowableWildcardStoredGraphProbe", &[("tests/fixtures/ThrowableWildcardStoredGraphProbe.java", SOURCE)]);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "throwable_wildcard_stored_graph",
        &[new_java2rust::BatchSource::new("ThrowableWildcardStoredGraphProbe.java", SOURCE)],
        r#"
use translated::*;
mod throwable_wildcard_stored_graph_probe {
 use super::*;
 trait Value { fn value(self)->i32; }
 impl Value for i32 { fn value(self)->i32 { self } }
 impl<E:std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
 pub fn check() { assert_eq!(ThrowableWildcardStoredGraphProbe::run().value(),0); }
}
fn main() { throwable_wildcard_stored_graph_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
