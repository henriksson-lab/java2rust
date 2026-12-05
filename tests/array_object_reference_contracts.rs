mod common;

fn verify_both_editions(crate_name:&str, java_class:&str, relative_path:&str, source:&str, tests:&'static str) {
    common::verify_java_sources_zero_contract(java_class,&[(relative_path,source)]);
    let translated=new_java2rust::translate_source(source);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    for edition in ["2021","2024"] {
        common::cargo_verify_generated_modules_with_edition(
            &format!("{crate_name}_{edition}"),
            vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust.clone(),tests}],
            "test",edition,
        );
    }
}

#[test]
fn erased_array_object_headers_preserve_aliases_nulls_casts_and_operand_order() {
    const SOURCE: &str = include_str!("fixtures/array_object_reference/ArrayObjectReferenceProbe.java");
    verify_both_editions(
        "array_object_reference_headers", "ArrayObjectReferenceProbe",
        "tests/fixtures/array_object_reference/ArrayObjectReferenceProbe.java", SOURCE,
        r#"
mod array_reference_consumer {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn original_header_contract() { JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().expect("explicit JDK19 classpath origin profile"); assert_eq!(ArrayObjectReferenceProbe::run().value(), 0); }
}
"#,
    );
}

#[test]
fn fresh_shared_primitive_array_object_headers_preserve_original_identity() {
    const SOURCE: &str = include_str!("fixtures/array_object_reference/SharedPrimitiveArrayObjectProbe.java");
    verify_both_editions(
        "shared_primitive_array_object_headers", "SharedPrimitiveArrayObjectProbe",
        "tests/fixtures/array_object_reference/SharedPrimitiveArrayObjectProbe.java", SOURCE,
        r#"
mod primitive_array_consumer {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn original_primitive_header_contract() { assert_eq!(SharedPrimitiveArrayObjectProbe::run().value(), 0); }
}
"#,
    );
}
