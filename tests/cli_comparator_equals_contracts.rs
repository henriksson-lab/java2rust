#[path = "common/mod.rs"]
mod common;

#[test]
fn original_comparator_and_inherited_equals_publish_only_actual_runtime_operations() {
    const SOURCE: &str = include_str!("fixtures/ComparatorEqualsPublicationProbe.java");
    common::verify_java_sources_zero_contract("ComparatorEqualsPublicationProbe", &[
        ("tests/fixtures/ComparatorEqualsPublicationProbe.java", SOURCE),
    ]);
    let harness = r#"
mod comparator_equals_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32,E> {
        fn value(self) -> i32 { self.expect("translated original Comparator equals") }
    }
    pub fn run() {
        assert_eq!(translated::ComparatorEqualsPublicationProbe::run().value(), 0);
        println!("0");
    }
}
fn main() { comparator_equals_entry::run(); }
"#;
    let (observed, directory) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "cli_comparator_equals_publication", &[
            new_java2rust::BatchSource::new("ComparatorEqualsPublicationProbe.java", SOURCE),
        ], harness);
    assert_eq!(observed.stdout, "0\n");
    let registry = std::fs::read_to_string(directory.join("out/generated-shared-support.rs")).unwrap();
    for owner in ["ComparatorEqualsPublicationProbe_IdentityComparator", "ComparatorEqualsPublicationProbe_Flag"] {
        let arm = registry.lines().find(|line| line.contains("left.downcast_ref::<") && line.contains(owner))
            .unwrap_or_else(|| panic!("actual emitted operation registry entry missing for {owner}"));
        assert!(arm.contains("JavaObjectEquals::"), "registration must reference the actual emitted protocol: {arm}");
    }
}
