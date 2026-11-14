mod common;

fn verify(label: &str, class: &str, path: &str, source: &str) {
    common::verify_java_sources_zero_contract(class, &[(path, source)]);
    common::cargo_run_translated_batch_sources(label, &[new_java2rust::BatchSource::new(path, source)], if class == "p.ParentViewContractProbe" {
        r#"
mod parent_view_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(translated::ParentViewContractProbe::run().code(), 0); }
}
fn main() { parent_view_probe::check(); }
"#
    } else {
        r#"
mod parent_view_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(translated::CovariantDiamondProbe::run().code(), 0); }
}
fn main() { parent_view_probe::check(); }
"#
    });
}
#[test]
fn original_minimal_covariant_diamond_retains_original_source_headers() {
    verify("covariant_parent_minimal", "p.CovariantDiamondProbe", "tests/fixtures/covariant_parent_minimal/CovariantDiamondProbe.java", include_str!("fixtures/covariant_parent_minimal/CovariantDiamondProbe.java"));
}
#[test]
fn original_stateful_covariant_diamond_retains_original_source_headers() {
    verify("covariant_parent_stateful", "p.CovariantDiamondProbe", "tests/fixtures/covariant_parent_stateful/CovariantDiamondProbe.java", include_str!("fixtures/covariant_parent_stateful/CovariantDiamondProbe.java"));
}
#[test]
fn source_parent_alias_return_preserves_mutation_identity_null_throw_and_evaluation_count() {
    verify("covariant_parent_contract", "p.ParentViewContractProbe", "tests/fixtures/covariant_parent_contract/ParentViewContractProbe.java", include_str!("fixtures/covariant_parent_contract/ParentViewContractProbe.java"));
}

#[test]
fn inherited_covariant_parent_return_preserves_declaring_effect_alias_null_and_throw() {
    const PATH: &str = "tests/fixtures/covariant_parent_inherited_throw/InheritedThrowingCovariantProbe.java";
    const SOURCE: &str = include_str!("fixtures/covariant_parent_inherited_throw/InheritedThrowingCovariantProbe.java");
    common::verify_java_sources_zero_contract("p.InheritedThrowingCovariantProbe", &[(PATH, SOURCE)]);
    common::cargo_run_translated_batch_sources(
        "covariant_parent_inherited_throw", &[new_java2rust::BatchSource::new(PATH, SOURCE)],
        r#"
mod inherited_covariant_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(translated::InheritedThrowingCovariantProbe::run().code(), 0); }
}
fn main() { inherited_covariant_probe::check(); }
"#,
    );
}
