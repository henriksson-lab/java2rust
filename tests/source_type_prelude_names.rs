#[path = "common/mod.rs"]
mod common;

#[test]
fn mutable_source_option_companions_keep_nominal_and_outer_identity() {
    common::verify_java_fixture_zero_contract(
        "mutable_source_option_name",
        "MutableOptionNameProbe",
        "tests/corpus/commons-sweep/MutableOptionNameProbe.java",
        include_str!("corpus/commons-sweep/MutableOptionNameProbe.java"),
        r#"
#[test] fn canonical_source_companion_owners() { assert_eq!(MutableOptionNameProbe::run().unwrap(), 0); }
"#,
    );
}

#[test]
fn generic_source_option_companions_infer_owner_from_receiver() {
    common::verify_java_fixture_zero_contract(
        "generic_source_option_name",
        "GenericOptionNameProbe",
        "tests/corpus/commons-sweep/GenericOptionNameProbe.java",
        include_str!("corpus/commons-sweep/GenericOptionNameProbe.java"),
        r#"
#[test] fn generic_source_companion_owners() { assert_eq!(GenericOptionNameProbe::run().unwrap(), 0); }
"#,
    );
}

#[test]
fn source_option_identity_is_distinct_from_nullable_envelope() {
    common::verify_java_fixture_zero_contract(
        "source_option_name",
        "OptionNameProbe",
        "tests/corpus/commons-sweep/OptionNameProbe.java",
        include_str!("corpus/commons-sweep/OptionNameProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn source_names_and_nullable_values() { assert_eq!(OptionNameProbe::run().value(), 0); }
"#,
    );
}
