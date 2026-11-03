#[path = "common/mod.rs"]
mod common;
#[test]
fn nullable_owned_generic_keys_query_the_existing_carrier_without_a_clone_bound() {
    common::verify_java_fixture_zero_contract(
        "generic_nullable_map_query",
        "GenericNullableMapLookupProbe",
        "tests/fixtures/GenericNullableMapLookupProbe.java",
        include_str!("fixtures/GenericNullableMapLookupProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn lookup_and_null_keys() { assert_eq!(GenericNullableMapLookupProbe::run().value(), 0); }
"#,
    );
}

const COMPUTED_QUERY_SOURCE: &str = include_str!("fixtures/NullableMapQueryProbe.java");
#[test]
fn computed_nullable_map_queries_keep_their_carrier_through_staging() {
    common::verify_java_fixture_zero_contract(
        "computed_nullable_map_query", "NullableMapQueryProbe",
        "tests/fixtures/NullableMapQueryProbe.java", COMPUTED_QUERY_SOURCE,
        r#"
mod computed_query_observer {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    #[test] fn original_computed_queries() { NullableMapQueryProbe::main(&[]).completed(); }
}
"#,
    );
}
#[test]
fn computed_nullable_map_queries_run_in_production_assembly() {
    common::verify_java_sources_zero_contract("NullableMapQueryProbe", &[
        ("tests/fixtures/NullableMapQueryProbe.java", COMPUTED_QUERY_SOURCE),
    ]);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "computed_nullable_map_query_production",
        &[new_java2rust::BatchSource::new("NullableMapQueryProbe.java", COMPUTED_QUERY_SOURCE)],
        "fn main() { translated::NullableMapQueryProbe::main(&[]).unwrap(); }",
    );
    assert_eq!(observed.stdout, "0\n");
}

const ORDER_QUERY_SOURCE: &str = include_str!("fixtures/ComputedMapQueryOrderProbe.java");
#[test]
fn computed_map_query_order_keep_their_carrier_through_staging() {
    common::verify_java_fixture_zero_contract(
        "computed_map_query_order", "ComputedMapQueryOrderProbe",
        "tests/fixtures/ComputedMapQueryOrderProbe.java", ORDER_QUERY_SOURCE,
        r#"
mod computed_query_observer {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    #[test] fn original_computed_queries() { ComputedMapQueryOrderProbe::main(&[]).completed(); }
}
"#,
    );
}
#[test]
fn computed_map_query_order_run_in_production_assembly() {
    common::verify_java_sources_zero_contract("ComputedMapQueryOrderProbe", &[
        ("tests/fixtures/ComputedMapQueryOrderProbe.java", ORDER_QUERY_SOURCE),
    ]);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "computed_map_query_order_production",
        &[new_java2rust::BatchSource::new("ComputedMapQueryOrderProbe.java", ORDER_QUERY_SOURCE)],
        "fn main() { translated::ComputedMapQueryOrderProbe::main(&[]).unwrap(); }",
    );
    assert_eq!(observed.stdout, "0\n");
}
