#[path="common/mod.rs"]
mod common;

#[test]
fn java_and_generated_rust_select_the_same_original_default_body() {
    let source=include_str!("fixtures/MostSpecificDefaultProbe.java");
    common::verify_java_sources_zero_contract("MostSpecificDefaultProbe",&[("tests/fixtures/MostSpecificDefaultProbe.java",source)]);
    common::cargo_run_translated_batch_sources("most_specific_default",&[new_java2rust::BatchSource::new("MostSpecificDefaultProbe.java",source)],r#"
mod probe {
    pub trait Code {fn code(self)->i32;}
    impl Code for i32 {fn code(self)->i32{self}}
    impl<E:std::fmt::Debug> Code for Result<i32,E> {fn code(self)->i32{self.unwrap()}}
}
use probe::Code;
fn main(){assert_eq!(translated::MostSpecificDefaultProbe::run().code(),0);}
"#);
}
