#[path="common/mod.rs"]
mod common;
const SOURCE:&str=include_str!("fixtures/CheckedStringReaderProbe.java");
#[test]
fn checked_string_reader_preserves_null_utf16_and_shared_cursor_state(){
    common::verify_java_sources_zero_contract("CheckedStringReaderProbe",&[("tests/fixtures/CheckedStringReaderProbe.java",SOURCE)]);
    let harness=r#"
mod checked_reader_entry {
    trait Completion{fn value(self)->i32;}
    impl Completion for i32{fn value(self)->i32{self}}
    impl<E:std::fmt::Debug> Completion for Result<i32,E>{fn value(self)->i32{self.expect("checked StringReader caller")}}
    pub fn run(){assert_eq!(translated::CheckedStringReaderProbe::run().value(),0);println!("0");}
}
fn main(){checked_reader_entry::run();}
"#;
    let(observed,_)=common::cargo_observe_translated_batch_sources_with_original_analysis("cli_checked_string_reader",&[new_java2rust::BatchSource::new("CheckedStringReaderProbe.java",SOURCE)],harness);
    assert_eq!(observed.stdout,"0\n");
}
