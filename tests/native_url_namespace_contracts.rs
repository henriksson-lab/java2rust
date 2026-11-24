#[path = "common/mod.rs"]
mod common;
#[test]
fn source_url_constructor_remains_independent_of_native_classloader_url() {
    let source=include_str!("fixtures/URL.java");
    common::verify_java_sources_zero_contract("URL",&[("tests/fixtures/URL.java",source)]);
    common::cargo_run_translated_batch_sources("source_url_namespace",&[new_java2rust::BatchSource::new("URL.java",source)],r#"
mod source_url_probe {
    trait Exit { fn value(self)->i32; }
    impl Exit for i32 {fn value(self)->i32{self}}
    impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
    pub fn run(){assert_eq!(translated::URL::run().value(),0);}
}
fn main(){source_url_probe::run();}
"#);
}
