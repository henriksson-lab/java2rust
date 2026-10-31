#[path = "common/mod.rs"]
mod common;

#[test]
fn cached_destinations_keep_identity_across_return_boundaries_and_preserve_element_aliases() {
    let source = include_str!("corpus/commons-sweep/CachedCollectionArrayProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.arrays.CachedCollectionArrayProbe",
        &[("tests/corpus/commons-sweep/CachedCollectionArrayProbe.java", source)],
    );
    // Use the standard assembled crate and its real support dependencies;
    // nested primitive Class tokens also name the numerical array carrier.
    common::cargo_run_translated_batch_sources(
        "sweep_cached_collection_array",
        &[new_java2rust::BatchSource::new("sweep/arrays/CachedCollectionArrayProbe.java", source)],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::CachedCollectionArrayProbe::run().value(), 0); }
"#,
    );
}
