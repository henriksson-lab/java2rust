#[path = "common/mod.rs"]
mod common;

#[test]
fn exact_add_subtract_preserve_width_overflow_messages_and_operand_effects() {
    common::verify_java_fixture_zero_contract(
        "sweep_exact_arithmetic",
        "ExactArithmeticProbe",
        "tests/corpus/commons-sweep/ExactArithmeticProbe.java",
        include_str!("corpus/commons-sweep/ExactArithmeticProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(ExactArithmeticProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn source_factory_result_comparisons_observe_identity_with_equal_payloads() {
    common::verify_java_fixture_zero_contract(
        "sweep_factory_identity",
        "FactoryIdentityProbe",
        "tests/corpus/commons-sweep/FactoryIdentityProbe.java",
        include_str!("corpus/commons-sweep/FactoryIdentityProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(FactoryIdentityProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn static_ragged_rows_keep_aliases_during_initialization_and_rhs_rebinding() {
    common::verify_java_fixture_zero_contract(
        "sweep_static_ragged_cache",
        "StaticRaggedCacheProbe",
        "tests/corpus/commons-sweep/StaticRaggedCacheProbe.java",
        include_str!("corpus/commons-sweep/StaticRaggedCacheProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(StaticRaggedCacheProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn adapted_iterators_discharge_constructor_effects_and_keep_escaping_state() {
    common::verify_java_fixture_zero_contract(
        "sweep_conditional_iterator",
        "ConditionalIteratorProbe",
        "tests/corpus/commons-sweep/ConditionalIteratorProbe.java",
        include_str!("corpus/commons-sweep/ConditionalIteratorProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(ConditionalIteratorProbe::run().value(), 0); }
"#,
    );
}
