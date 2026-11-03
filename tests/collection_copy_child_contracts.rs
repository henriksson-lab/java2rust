#[path = "common/mod.rs"]
mod common;

fn observe_original_standalone(name: &str, source: &str) {
    let path = format!("tests/fixtures/{name}.java");
    let observer = format!(r#"
mod copy_child_observer {{
    use super::*;
    trait Completed {{ fn completed(self); }}
    impl Completed for () {{ fn completed(self) {{}} }}
    impl<E: std::fmt::Debug> Completed for Result<(), E> {{
        fn completed(self) {{ self.unwrap(); }}
    }}
    #[test] fn original_copy_alias_cases() {{ {name}::main(&[]).completed(); }}
}}
"#);
    common::verify_java_fixture_zero_contract(
        &format!("{name}_copy_child"), name, &path, source,
        Box::leak(observer.into_boxed_str()),
    );
}

fn observe_original_production(name: &str, source: &str) {
    let path = format!("tests/fixtures/{name}.java");
    common::verify_java_sources_zero_contract(name, &[(path.as_str(), source)]);
    let driver = format!("fn main() {{ translated::{name}::main(&[]).unwrap(); }}");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        &format!("{name}_copy_child_production"),
        &[new_java2rust::BatchSource::new(format!("{name}.java"), source)], &driver,
    );
    assert_eq!(observed.stdout, "0\n");
}

const STRING_ALIAS: &str = include_str!("fixtures/SetCopyAliasProbe.java");
const SOURCE_ALIAS: &str = include_str!("fixtures/SetCopyReferenceAliasProbe.java");

#[test]
fn copied_set_nullable_string_children_preserve_escaping_aliases_standalone() {
    observe_original_standalone("SetCopyAliasProbe", STRING_ALIAS);
}
#[test]
fn copied_set_nullable_string_children_preserve_escaping_aliases_production() {
    observe_original_production("SetCopyAliasProbe", STRING_ALIAS);
}
#[test]
fn copied_set_nullable_source_children_preserve_original_headers_standalone() {
    observe_original_standalone("SetCopyReferenceAliasProbe", SOURCE_ALIAS);
}
#[test]
fn copied_set_nullable_source_children_preserve_original_headers_production() {
    observe_original_production("SetCopyReferenceAliasProbe", SOURCE_ALIAS);
}
