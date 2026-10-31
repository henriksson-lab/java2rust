#[path = "common/mod.rs"]
mod common;

#[test]
fn qualified_static_objects_return_original_owners_across_packages() {
    let files = [
        (
            "producer/Atom.java",
            include_str!("corpus/numbers/field-entry/producer/Atom.java"),
        ),
        (
            "producer/Peer.java",
            include_str!("corpus/numbers/field-entry/producer/Peer.java"),
        ),
        (
            "consumer/StaticOwnerProbe.java",
            include_str!("corpus/numbers/field-entry/consumer/StaticOwnerProbe.java"),
        ),
    ];
    let paths = files
        .iter()
        .map(|(path, source)| (format!("tests/corpus/numbers/field-entry/{path}"), *source))
        .collect::<Vec<_>>();
    let oracle = paths
        .iter()
        .map(|(path, source)| (path.as_str(), *source))
        .collect::<Vec<_>>();
    common::verify_java_sources_zero_contract("consumer.StaticOwnerProbe", &oracle);
    let sources = files
        .iter()
        .map(|(path, source)| new_java2rust::BatchSource::new(*path, *source))
        .collect::<Vec<_>>();
    common::cargo_run_translated_batch_sources(
        "field_static_owner",
        &sources,
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::StaticOwnerProbe::run().value(), 0); }
"#,
    );
}
