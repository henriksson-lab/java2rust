#[path="common/mod.rs"] mod common;
const SOURCE:&str=include_str!("fixtures/KnownManagedFactoryProbe.java");
#[test]
fn known_managed_factory_preserves_sized_lazy_count_production(){
    let harness="use translated::*; mod borrowed_count_probe {pub fn run(){let value=std::string::String::from(\"borrowed\");let stream=super::JavaStream::from_iter([value.as_str()]);assert_eq!(stream.count_result().unwrap(),1);}} fn main(){borrowed_count_probe::run();let code=KnownManagedFactoryProbe::run().unwrap();assert_eq!(code,0);println!(\"known-managed-factory={}\",code);}";
    let (observed,_)=common::cargo_observe_translated_batch_sources(
        "known_managed_factory_production",&[new_java2rust::BatchSource::new("KnownManagedFactoryProbe.java",SOURCE)],harness);
    assert_eq!(observed.stdout,"known-managed-factory=0\n");
}

#[test]
fn known_managed_factory_preserves_eager_characteristics_exception_production(){
    const SOURCE:&str=include_str!("fixtures/KnownFactoryCharacteristicsThrowProbe.java");
    let harness=r#"use translated::*;
mod effect_probe {
 pub trait Code {fn code(self)->i32;}
 impl Code for i32 {fn code(self)->i32{self}}
 impl Code for Result<i32,super::JavaException>{fn code(self)->i32{self.unwrap()}}
}
fn main(){let code=effect_probe::Code::code(KnownFactoryCharacteristicsThrowProbe::run());assert_eq!(code,0);println!("characteristics-effect={}",code);}"#;
    let(observed,_)=common::cargo_observe_translated_batch_sources("known_factory_characteristics_effect_production",&[new_java2rust::BatchSource::new("KnownFactoryCharacteristicsThrowProbe.java",SOURCE)],harness);
    assert_eq!(observed.stdout,"characteristics-effect=0\n");
}
