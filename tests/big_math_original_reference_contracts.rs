#[path = "common/mod.rs"]
mod common;

#[test]
fn original_big_math_owners_survive_object_number_and_escaping_constructor_bridges() {
    const SOURCE: &str = include_str!("fixtures/BigMathOriginalReferenceProbe.java");
    common::verify_java_sources_zero_contract("BigMathOriginalReferenceProbe", &[
        ("tests/fixtures/BigMathOriginalReferenceProbe.java", SOURCE),
    ]);
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("runtime/java-math/manifests/big-integer.facts");
    // This helper preserves caller original-analysis environment. The guarded
    // production controller supplies native declaration/TYPE authority;
    // metadata-limited callers retain their independently measured behavior.
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_external_pack(
        "big_math_original_reference",
        &[new_java2rust::BatchSource::new("BigMathOriginalReferenceProbe.java", SOURCE)],
        r#"
use translated::*;
mod original_big_math_probe {
 use super::*;
 trait Value { fn value(self)->i32; }
 impl Value for i32 { fn value(self)->i32 { self } }
 impl<E:std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
 pub fn check() {
  assert_eq!(BigMathOriginalReferenceProbe::core().value(),0,"ordinary original owner contracts");
  assert_eq!(BigMathOriginalReferenceProbe::references().value(),0,"escaping constructor reference contracts");
 }
}
fn main() { original_big_math_probe::check(); println!("0"); }
"#,
        &manifest,
    );
    assert_eq!(observed.stdout, "0\n");
}
