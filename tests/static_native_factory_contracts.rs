#[path = "common/mod.rs"]
mod common;
#[test]
fn static_native_factories_evaluate_value_receivers_before_arguments_without_null_checks() {
    common::verify_java_fixture_zero_contract(
        "static_native_factory_contracts",
        "StaticNativeFactoryProbe",
        "tests/corpus/commons-sweep/StaticNativeFactoryProbe.java",
        include_str!("corpus/commons-sweep/StaticNativeFactoryProbe.java"),
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
#[test]fn java_semantics(){assert_eq!(StaticNativeFactoryProbe::run().value(),0);}
"#,
    );
}
