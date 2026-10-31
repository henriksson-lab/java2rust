#[path = "common/mod.rs"]
mod common;

#[test]
fn byte_string_constructors_preserve_typed_overloads_snapshots_and_exceptions() {
    with_production_lowering_stack(|| {
        common::verify_java_fixture_zero_contract(
            "string_byte_constructor_contracts",
            "StringByteConstructorProbe",
            "tests/corpus/commons-sweep/StringByteConstructorProbe.java",
            include_str!("corpus/commons-sweep/StringByteConstructorProbe.java"),
            r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(StringByteConstructorProbe::run().value(), 0); }
"#,
        );
    });
}

#[test]
fn byte_string_constructor_support_survives_production_crate_assembly() {
    with_production_lowering_stack(|| {
        common::cargo_run_translated_batch_sources(
            "string_byte_constructor_batch",
            &[new_java2rust::BatchSource::new(
                "StringByteConstructorProbe.java",
                include_str!("corpus/commons-sweep/StringByteConstructorProbe.java"),
            )],
            r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::StringByteConstructorProbe::run().value(), 0); }
"#,
        );
    });
}

// Recursive debug lowering uses the same 8 MiB budget as production batch
// workers (src/lib.rs). Keep every Java/Rust assertion inside that budget;
// the default 2 MiB test thread is recorded separately as a diagnostic limit.
fn with_production_lowering_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap();
}
