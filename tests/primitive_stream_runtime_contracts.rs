#[path = "common/mod.rs"]
mod common;

#[test]
fn fused_int_range_terminals_keep_the_iterator_and_its_block_bound() {
    let source = include_str!("fixtures/PrimitiveRangeProbe.java");
    common::verify_java_sources_zero_contract(
        "PrimitiveRangeProbe",
        &[("tests/fixtures/PrimitiveRangeProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "fused_primitive_range_terminals",
        &[new_java2rust::BatchSource::new("PrimitiveRangeProbe.java", source)],
        r#"
mod probe_support {
    pub trait Value { fn value(self) -> i32; }
    impl Value for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
}
fn main() {
    use probe_support::Value;
    assert_eq!(translated::PrimitiveRangeProbe::run().value(), 0);
}
"#,
    );
}

#[test]
fn primitive_supplier_streams_keep_lazy_draws_aliases_and_checked_errors_in_production() {
    let source = include_str!("fixtures/RngLazyStreamProbe.java");
    common::verify_java_sources_zero_contract(
        "RngLazyStreamProbe",
        &[("tests/fixtures/RngLazyStreamProbe.java", source)],
    );
    // A separate consumer implements only the independent counter supplier.
    // Factory, lifecycle, limiting and terminal operations come from the
    // producer-owned runtime assembled by the production pipeline.
    common::cargo_run_translated_batch_sources(
        "primitive_stream_runtime",
        &[new_java2rust::BatchSource::new(
            "StreamInventory.java",
            "import java.util.stream.Stream; public class StreamInventory { static Stream<Integer> value() { return null; } }",
        )],
        r#"
use translated::*;
use std::{cell::Cell, rc::Rc};
fn source(count: Rc<Cell<i32>>, fail_at: i32) -> JavaStream<i32> {
    JavaStream::generate_result(Some(move || {
        let value = count.get().wrapping_add(1);
        count.set(value);
        if value == fail_at { return Err(JavaException::new("IllegalStateException", "draw failed".to_string())); }
        Ok(value)
    })).unwrap()
}
fn main() {
    let count = Rc::new(Cell::new(0));
    let stream = source(count.clone(), 0).sequential().limit_result(3).unwrap();
    let alias = stream.clone();
    assert_eq!(stream.java_reference_identity(), alias.java_reference_identity());
    assert_eq!(stream, stream.sequential());
    assert_eq!(count.get(), 0);
    count.set(count.get() + 1); // One external draw through the original owner.
    let values = stream.collect_result(()).unwrap();
    assert_eq!(values, vec![2, 3, 4]); assert_eq!(count.get(), 4);
    assert_eq!(alias.count_result().unwrap_err().class_name(), "IllegalStateException");
    assert!(source(count.clone(), 0).limit_result(0).unwrap().collect_result(()).unwrap().is_empty());
    assert_eq!(count.get(), 4);
    let upstream = source(count.clone(), 0);
    let invalid = upstream.limit_result(-1).unwrap_err();
    assert_eq!(invalid.class_name(), "IllegalArgumentException");
    assert_eq!(invalid.get_message().unwrap().java_text_view().units(), "-1".encode_utf16().collect::<Vec<_>>().as_slice());
    assert_eq!(count.get(), 4);
    let null = JavaStream::<i32>::generate_result(None::<fn() -> Result<i32, JavaException>>).unwrap_err();
    assert_eq!(null.class_name(), "NullPointerException"); assert!(null.get_message().is_none());
    let failures = Rc::new(Cell::new(0));
    let failing = source(failures.clone(), 2).limit_result(4).unwrap();
    let error = failing.collect_result(()).unwrap_err();
    assert_eq!(error.class_name(), "IllegalStateException");
    assert_eq!(error.get_message().unwrap().java_text_view().units(), "draw failed".encode_utf16().collect::<Vec<_>>().as_slice());
    assert_eq!(failures.get(), 2);
    let draws = Rc::new(Cell::new(0));
    let returned = source(draws.clone(), 0).limit_result(2).unwrap();
    assert_eq!(draws.get(), 0);
    assert_eq!(returned.collect_result(()).unwrap(), vec![1, 2]); assert_eq!(draws.get(), 2);
    let closed = source(count.clone(), 0); closed.close();
    assert_eq!(closed.count_result().unwrap_err().class_name(), "IllegalStateException"); assert_eq!(count.get(), 4);
    let long_draws = Rc::new(Cell::new(i64::MAX));
    let supplier = long_draws.clone();
    let large = JavaStream::generate_result(Some(move || { let value = supplier.get().wrapping_add(1); supplier.set(value); Ok(value) })).unwrap();
    assert_eq!(large.limit_result(2).unwrap().collect_result(()).unwrap(), vec![i64::MIN, i64::MIN + 1]);
    assert_eq!(long_draws.get(), i64::MIN + 1);
    let exact = JavaStream::generate_result(Some(|| Ok(-0.0_f64))).unwrap().limit_result(1).unwrap().collect_result(()).unwrap();
    assert_eq!(exact.len(), 1); assert_eq!(exact[0].to_bits(), 1u64 << 63);
    // Generic jump/split streams must not acquire a Clone bound on outputs.
    struct NonClone(i32);
    let mut next = 0;
    let unique = JavaStream::generate_result(Some(move || { next += 1; Ok(NonClone(next)) })).unwrap();
    let unique = unique.limit_result(2).unwrap().collect_result(()).unwrap();
    assert_eq!((unique[0].0, unique[1].0), (1, 2));
}
"#,
    );
}

#[test]
fn native_primitive_factories_keep_supplier_descriptors_state_and_checked_errors() {
    common::verify_java_fixture_zero_contract(
        "primitive_stream_factories",
        "RngLazyStreamProbe",
        "tests/fixtures/RngLazyStreamProbe.java",
        include_str!("fixtures/RngLazyStreamProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_lazy_streams() { assert_eq!(RngLazyStreamProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn native_primitive_factories_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/RngLazyStreamProbe.java");
    common::verify_java_sources_zero_contract(
        "RngLazyStreamProbe",
        &[("tests/fixtures/RngLazyStreamProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "primitive_stream_factories_production",
        &[new_java2rust::BatchSource::new("RngLazyStreamProbe.java", source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::RngLazyStreamProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn source_stream_lookalikes_and_qualified_native_factories_keep_distinct_contracts() {
    let source = include_str!("fixtures/PrimitiveStreamSourceShadowProbe.java");
    common::verify_java_sources_zero_contract(
        "PrimitiveStreamSourceShadowProbe",
        &[("tests/fixtures/PrimitiveStreamSourceShadowProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "primitive_stream_source_shadow",
        &[new_java2rust::BatchSource::new("PrimitiveStreamSourceShadowProbe.java", source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::PrimitiveStreamSourceShadowProbe::run().value(), 0); }
"#,
    );
}
