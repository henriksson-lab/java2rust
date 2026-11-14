#[path = "common/mod.rs"]
mod common;

fn contract(name: &str, path: &str, source: &str) {
    common::verify_java_sources_zero_contract(name, &[(path, source)]);
    common::cargo_run_translated_batch_sources(name, &[new_java2rust::BatchSource::new(path, source)],
        &format!(r#"
mod probe {{
    trait Exit {{ fn value(self) -> i32; }}
    impl Exit for i32 {{ fn value(self) -> i32 {{ self }} }}
    impl<E: std::fmt::Debug> Exit for Result<i32,E> {{ fn value(self) -> i32 {{ self.unwrap() }} }}
    pub fn check() {{ assert_eq!(translated::{name}::run().value(), 0); }}
}}
fn main() {{ probe::check(); }}
"#));
}

#[test]
fn instance_blocks_interleave_fields_parent_phases_and_this_delegation_once() {
    contract("InstanceOrderProbe", "tests/fixtures/instance_initialization/InstanceOrderProbe.java",
        include_str!("fixtures/instance_initialization/InstanceOrderProbe.java"));
}
#[test]
fn initializer_throw_preserves_original_exception_and_skips_later_phases() {
    contract("InstanceThrowProbe", "tests/fixtures/instance_initialization/InstanceThrowProbe.java",
        include_str!("fixtures/instance_initialization/InstanceThrowProbe.java"));
}
#[test]
fn initializer_publication_and_super_virtual_calls_keep_default_then_live_child_identity() {
    contract("InstanceEscapeProbe", "tests/fixtures/instance_initialization/InstanceEscapeProbe.java",
        include_str!("fixtures/instance_initialization/InstanceEscapeProbe.java"));
}
#[test]
fn root_initializer_publishes_one_default_frame_before_later_fields_and_body() {
    contract("InstanceRootEscapeProbe", "tests/fixtures/instance_initialization/InstanceRootEscapeProbe.java",
        include_str!("fixtures/instance_initialization/InstanceRootEscapeProbe.java"));
}
