#[path = "common/mod.rs"]
mod common;

#[test]
fn retained_getters_keep_owned_results_live_owner_state_and_zero_input_callback_contracts() {
    common::verify_java_fixture_zero_contract(
        "retained_native_getter_contracts",
        "RetainedNativeGetterProbe",
        "tests/corpus/commons-sweep/RetainedNativeGetterProbe.java",
        include_str!("corpus/commons-sweep/RetainedNativeGetterProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(RetainedNativeGetterProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn inherited_retained_getters_use_the_emitted_owned_return_contract() {
    common::verify_java_fixture_zero_contract(
        "inherited_retained_getter_contracts",
        "InheritedRetainedGetterProbe",
        "tests/corpus/commons-sweep/InheritedRetainedGetterProbe.java",
        include_str!("corpus/commons-sweep/InheritedRetainedGetterProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(InheritedRetainedGetterProbe::run().value(), 0); }
"#,
    );
}
