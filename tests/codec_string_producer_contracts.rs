#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CodecStringProducerProbe.java");
const ADAPTER: &str = r#"
mod codec_string_producer_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(CodecStringProducerProbe::run().value(), 0); }
}
"#;
#[test]
fn codec_string_producers_standalone_contract() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!("{ADAPTER}\n#[test] fn codec_string_values() {{ codec_string_producer_probe::check(); }}\n").into_boxed_str());
        common::verify_java_fixture_zero_contract("codec_string_producers", "CodecStringProducerProbe", "tests/fixtures/CodecStringProducerProbe.java", SOURCE, tests);
    }).unwrap().join().unwrap();
}
#[test]
fn codec_string_producers_production_contract() {
    common::verify_java_sources_zero_contract("CodecStringProducerProbe", &[("tests/fixtures/CodecStringProducerProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ codec_string_producer_probe::check(); println!(\"0\"); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources("codec_string_producers_production", &[new_java2rust::BatchSource::new("CodecStringProducerProbe.java", SOURCE)], &harness);
    assert_eq!(observed.stdout, "0\n");
}
