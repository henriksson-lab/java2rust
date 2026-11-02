#[path = "common/mod.rs"]
mod common;
const ORDER: &str = include_str!("fixtures/SourceCallOrderProbe.java");
const REBOUND: &str = include_str!("fixtures/SourceReboundReceiverProbe.java");
fn adapter(owner: &str) -> String {
    format!(r#"
mod source_order_probe {{
    use super::*;
    trait Completed {{ fn completed(self); }}
    impl Completed for () {{ fn completed(self) {{}} }}
    impl<E: std::fmt::Debug> Completed for Result<(), E> {{ fn completed(self) {{ self.unwrap(); }} }}
    pub fn check() {{ {owner}::main(&[]).completed(); }}
}}
"#)
}
fn standalone(name: &str, owner: &str, path: &str, source: &str) {
    let tests: &'static str = Box::leak(format!("{}\n#[test] fn source_call_order() {{ source_order_probe::check(); }}\n", adapter(owner)).into_boxed_str());
    common::verify_java_fixture_zero_contract(name, owner, path, source, tests);
}
fn production(name: &str, owner: &str, path: &str, source: &str) {
    common::verify_java_sources_zero_contract(owner, &[(path, source)]);
    let harness = format!("use translated::*;\n{}\nfn main() {{ source_order_probe::check(); }}\n", adapter(owner));
    let (observed, _) = common::cargo_observe_translated_batch_sources(name,
        &[new_java2rust::BatchSource::new(path, source)], &harness);
    assert_eq!(observed.stdout, "0\n");
}
#[test]
fn source_call_order_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        standalone("source_call_order", "SourceCallOrderProbe", "tests/fixtures/SourceCallOrderProbe.java", ORDER);
    }).unwrap().join().unwrap();
}
#[test]
fn source_call_order_production() {
    production("source_call_order_production", "SourceCallOrderProbe", "tests/fixtures/SourceCallOrderProbe.java", ORDER);
}
#[test]
fn source_rebound_receiver_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        standalone("source_rebound_receiver", "SourceReboundReceiverProbe", "tests/fixtures/SourceReboundReceiverProbe.java", REBOUND);
    }).unwrap().join().unwrap();
}
#[test]
fn source_rebound_receiver_production() {
    production("source_rebound_receiver_production", "SourceReboundReceiverProbe", "tests/fixtures/SourceReboundReceiverProbe.java", REBOUND);
}
