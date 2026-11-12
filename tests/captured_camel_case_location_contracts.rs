#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CapturedCamelCaseLocationProbe.java");
fn verify(java_class: &str, path: &str, source: &str) {
    let tests = format!(r#"
mod captured_location_observer {{
    use super::*;
    trait Exit {{ fn value(self) -> i32; }}
    impl Exit for i32 {{ fn value(self) -> i32 {{ self }} }}
    impl<E:std::fmt::Debug> Exit for Result<i32,E> {{ fn value(self) -> i32 {{ self.unwrap() }} }}
    #[test] fn inherited_camel_case_updates_and_assignment_results() {{
        assert_eq!({java_class}::run().value(), 0);
    }}
}}
"#);
    common::verify_java_fixture_zero_contract(
        "captured_camel_case_location", java_class, path, source,
        Box::leak(tests.into_boxed_str()),
    );
}
#[test]
fn inherited_camel_case_location_local_keeps_aliases_and_assignment_values() {
    verify("CapturedCamelCaseLocationProbe", "tests/fixtures/CapturedCamelCaseLocationProbe.java", SOURCE);
}
#[test]
fn inherited_camel_case_location_sync_keeps_aliases_and_assignment_values() {
    const SYNC: &str = include_str!("fixtures/CapturedCamelCaseSyncLocationProbe.java");
    verify("CapturedCamelCaseSyncLocationProbe", "tests/fixtures/CapturedCamelCaseSyncLocationProbe.java", SYNC);
}
