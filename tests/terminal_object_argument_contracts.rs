#[path="common/mod.rs"]
mod common;

#[test]
fn original_java_and_generated_rust_preserve_object_contract() {
    let source=include_str!("fixtures/TerminalObjectProbe.java");
    common::verify_java_sources_zero_contract("TerminalObjectProbe",&[("tests/fixtures/TerminalObjectProbe.java",source)]);
    common::cargo_run_translated_batch_sources("terminal_object_argument_contracts",&[new_java2rust::BatchSource::new("TerminalObjectProbe.java",source)],r#"
mod probe {
    pub trait Code {fn code(self)->i32;}
    impl Code for i32 {fn code(self)->i32{self}}
    impl<E:std::fmt::Debug> Code for Result<i32,E> {fn code(self)->i32{self.unwrap()}}
}
use probe::Code;
fn main(){assert_eq!(translated::TerminalObjectProbe::run().code(),0);}
"#);
}
