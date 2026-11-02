#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/IntrinsicIterableProbe.java");
fn original() {
    common::verify_java_sources_zero_contract("IntrinsicIterableProbe", &[("tests/fixtures/IntrinsicIterableProbe.java",SOURCE)]);
}
const CHECK: &str = r#"mod probe { use super::*;
trait Done {fn done(self);}
impl Done for () {fn done(self){}}
impl<E:std::fmt::Debug> Done for Result<(),E>{fn done(self){self.unwrap()}}
#[test]fn original_main(){IntrinsicIterableProbe::main(Default::default()).done();}
}"#;
#[test]
fn intrinsic_generic_storage_standalone_preserves_actual_mutable_sequence_aliases() {
    original();
    let result=new_java2rust::translate_source(SOURCE);
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    common::cargo_verify_generated_modules("intrinsic_generic_storage",vec![common::GeneratedCrateModule{name:"fixture",rust:result.rust,tests:CHECK}],"test");
}
#[test]
fn intrinsic_generic_storage_production_preserves_actual_mutable_sequence_aliases() {
    original();
    let (observed,_)=common::cargo_observe_translated_batch_sources("intrinsic_generic_storage_production",&[new_java2rust::BatchSource::new("IntrinsicIterableProbe.java",SOURCE)],r#"
trait Done {fn done(self);}
impl Done for () {fn done(self){}}
impl<E:std::fmt::Debug> Done for Result<(),E>{fn done(self){self.unwrap()}}
fn main(){translated::IntrinsicIterableProbe::main(Default::default()).done();}
"#);
    assert_eq!(observed.stdout,"0\n");
}
