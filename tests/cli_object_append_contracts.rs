#[path="common/mod.rs"]
mod common;
const SOURCE:&str=include_str!("fixtures/CliObjectAppendProbe.java");
#[test]
fn wildcard_object_append_preserves_null_original_display_exception_and_reentry(){
    common::verify_java_sources_zero_contract("CliObjectAppendProbe",&[("tests/fixtures/CliObjectAppendProbe.java",SOURCE)]);
    let harness=r#"
mod object_append_entry {
 trait Completion{fn value(self)->i32;}
 impl Completion for i32{fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Completion for Result<i32,E>{fn value(self)->i32{self.expect("Object append caller")}}
 pub fn run(){assert_eq!(translated::CliObjectAppendProbe::run().value(),0);println!("0");}
}
fn main(){object_append_entry::run();}
"#;
    let(observed,_)=common::cargo_observe_translated_batch_sources_with_original_analysis("cli_object_append",&[new_java2rust::BatchSource::new("CliObjectAppendProbe.java",SOURCE)],harness);
    assert_eq!(observed.stdout,"0\n");
}
