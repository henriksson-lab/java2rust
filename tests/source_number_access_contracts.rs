mod common;
#[test]
fn source_generic_number_inherited_effects_and_byte_short_overrides_preserve_runtime_contract() {
    let path="tests/fixtures/source_number_access/SourceNumberAccessProbe.java";
    let source=include_str!("fixtures/source_number_access/SourceNumberAccessProbe.java");
    common::verify_java_sources_zero_contract("p.SourceNumberAccessProbe",&[(path,source)]);
    common::cargo_run_translated_batch_sources("source_number_access",&[new_java2rust::BatchSource::new(path,source)],r#"
mod number_access_probe {
    trait Exit { fn code(self)->i32; }
    impl Exit for i32 {fn code(self)->i32{self}}
    impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn code(self)->i32{self.unwrap()}}
    struct NonClone;
    fn requires_number_access<H: translated::JavaNumberAccess>() {}
    pub fn check(){
        // The prepared fixture's actual local mutable source-header domain.
        // Only the owning Rc header is cloned; U has no Clone/numeric bound.
        requires_number_access::<std::rc::Rc<std::cell::RefCell<translated::DefaultNum<NonClone>>>>();
        requires_number_access::<std::rc::Rc<std::cell::RefCell<translated::OverrideNum<NonClone>>>>();
        assert_eq!(translated::SourceNumberAccessProbe::run().code(),0);
    }
}
fn main(){number_access_probe::check();}
"#);
}
