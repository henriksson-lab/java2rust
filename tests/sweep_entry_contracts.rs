#[path = "common/mod.rs"]
mod common;

fn verify(id: &str, class: &str, source: &str) {
    let driver = format!(r#"
trait Exit {{ fn value(self) -> i32; }}
impl Exit for i32 {{ fn value(self) -> i32 {{ self }} }}
impl<E: std::fmt::Debug> Exit for Result<i32,E> {{ fn value(self) -> i32 {{ self.unwrap() }} }}
#[test] fn java_semantics() {{ assert_eq!({class}::run().value(), 0); }}
"#);
    common::verify_java_fixture_zero_contract(
        id, class, &format!("tests/corpus/commons-sweep/{class}.java"), source,
        Box::leak(driver.into_boxed_str()),
    );
}

#[test]
fn generic_stream_results_keep_alias_consumption_identity_and_close_state() {
    verify("sweep_stream_reference", "StreamReferenceProbe", include_str!("corpus/commons-sweep/StreamReferenceProbe.java"));
}

#[test]
fn reflected_array_growth_preserves_component_identity_copy_and_errors() {
    verify("sweep_reflective_array", "ReflectiveArrayProbe", include_str!("corpus/commons-sweep/ReflectiveArrayProbe.java"));
}
