#[path = "common/mod.rs"]
mod common;

#[test]
fn original_class_tokens_survive_legacy_canonical_and_escaping_value_boundaries() {
    const SOURCE: &str = include_str!("fixtures/ClassOriginalReferenceProbe.java");
    common::verify_java_sources_zero_contract(
        "ClassOriginalReferenceProbe",
        &[("tests/fixtures/ClassOriginalReferenceProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "class_original_reference",
        &[new_java2rust::BatchSource::new(
            "ClassOriginalReferenceProbe.java",
            SOURCE,
        )],
        r#"
use translated::*;
mod original_class_reference_probe {
    use super::*;
    trait Finish { fn finish(self)->i32; }
    impl Finish for i32 { fn finish(self)->i32 {self} }
    impl<E:std::fmt::Debug> Finish for Result<i32,E> { fn finish(self)->i32 {self.unwrap()} }
    pub fn check() { assert_eq!(ClassOriginalReferenceProbe::run().finish(),0); }
}
fn main() { original_class_reference_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
