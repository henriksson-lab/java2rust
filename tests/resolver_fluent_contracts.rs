#[path = "common/mod.rs"]
mod common;

#[test]
fn long_native_and_source_fluent_chains_preserve_values_mutation_and_overload_choice() {
    // Match the batch emitter's reserved stack for recursive debug IR lowering.
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            common::verify_java_fixture_zero_contract(
                "sweep_fluent_resolver",
                "FluentResolverProbe",
                "tests/corpus/commons-sweep/FluentResolverProbe.java",
                include_str!("corpus/commons-sweep/FluentResolverProbe.java"),
                r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(FluentResolverProbe::run().value(), 0); }
"#,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
