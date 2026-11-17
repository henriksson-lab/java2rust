#[path = "common/mod.rs"]
mod common;

#[test]
fn retained_sort_preserves_original_headers_read_reentry_cursor_and_backing_policies() {
    const SOURCE: &str = include_str!("fixtures/CliRetainedListSortProbe.java");
    common::verify_java_sources_zero_contract("CliRetainedListSortProbe", &[("tests/fixtures/CliRetainedListSortProbe.java", SOURCE)]);
    let harness = r#"
mod retained_sort_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32, E> { fn value(self) -> i32 { self.expect("retained list sort") } }
    pub fn run() { assert_eq!(translated::CliRetainedListSortProbe::run().value(), 0); println!("0"); }
}
fn main() { retained_sort_entry::run(); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "cli_retained_list_sort", &[new_java2rust::BatchSource::new("CliRetainedListSortProbe.java", SOURCE)], harness);
    assert_eq!(observed.stdout, "0\n");
}
