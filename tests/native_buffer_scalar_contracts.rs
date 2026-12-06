#[path = "common/mod.rs"]
mod common;

#[test]
fn scalar_buffer_facades_cannot_borrow_foreign_package_leaf_names() {
    use new_java2rust::facts::{CallableKey, FactProvenance, Staticness, TypePattern};
    use new_java2rust::java_ir::{JavaType, PrimitiveType};
    let mut facts = new_java2rust::stdlib::rust_stdlib_signature_facts();
    for (owners, primitive) in [
        (&["ByteBuffer", "java.nio.ByteBuffer", "JavaNioByteBuffer"][..], PrimitiveType::Byte),
        (&["CharBuffer", "java.nio.CharBuffer", "JavaNioCharBuffer"][..], PrimitiveType::Char),
    ] {
        for owner in owners {
            assert!(facts.facade_abi_for_external_method(owner, "get", 0).is_some());
            assert!(facts.facade_abi_for_external_call(owner, "get", 1,
                &[JavaType::Primitive(PrimitiveType::Int)]).is_some());
            assert!(facts.facade_abi_for_external_call(owner, "put", 1,
                &[JavaType::Primitive(primitive)]).is_some());
        }
        for owner in [format!("foreign.{}", owners[0]), format!("another.package.{}", owners[0])] {
            assert!(facts.facade_abi_for_external_method(&owner, "get", 0).is_none());
            assert!(facts.facade_abi_for_external_call(&owner, "get", 1,
                &[JavaType::Primitive(PrimitiveType::Int)]).is_none());
            assert!(facts.facade_abi_for_external_call(&owner, "put", 1,
                &[JavaType::Primitive(primitive)]).is_none());
        }
    }
    // An explicit foreign provider still owns its own executable mapping.
    let mut provider = facts.facade_abi_for_external_call("java.nio.ByteBuffer", "put", 1,
        &[JavaType::Primitive(PrimitiveType::Byte)]).unwrap().clone();
    provider.key = CallableKey::method_with_params("foreign.ByteBuffer".to_string(),
        "put".to_string(), Staticness::Unknown, vec![TypePattern::exact("byte")]);
    provider.provenance = FactProvenance::UserOverride;
    provider.rust_path = "ForeignProvider::put".into();
    facts.facade_abi_facts.push(provider);
    assert_eq!(facts.facade_abi_for_external_call("foreign.ByteBuffer", "put", 1,
        &[JavaType::Primitive(PrimitiveType::Byte)]).unwrap().rust_path, "ForeignProvider::put");
    for owner in ["CharBuffer", "java.nio.CharBuffer", "JavaNioCharBuffer"] {
        assert!(facts.facade_abi_for_external_method(owner, "position", 0).is_some());
        assert!(facts.facade_abi_for_external_call(owner, "position", 0, &[]).is_some());
        assert!(facts.facade_abi_for_external_call(owner, "position", 1,
            &[JavaType::Primitive(PrimitiveType::Int)]).is_some());
    }
    for owner in ["foreign.CharBuffer", "another.package.CharBuffer"] {
        assert!(facts.facade_abi_for_external_method(owner, "position", 0).is_none());
        assert!(facts.facade_abi_for_external_call(owner, "position", 0, &[]).is_none());
        assert!(facts.facade_abi_for_external_call(owner, "position", 1,
            &[JavaType::Primitive(PrimitiveType::Int)]).is_none());
    }
    for (params, path) in [
        (vec![], "ForeignProvider::position"),
        (vec![JavaType::Primitive(PrimitiveType::Int)], "ForeignProvider::set_position"),
    ] {
        let mut provider = facts.facade_abi_for_external_call(
            "java.nio.CharBuffer", "position", params.len(), &params).unwrap().clone();
        provider.key = CallableKey::method_with_params("foreign.CharBuffer",
            "position", Staticness::Unknown,
            params.iter().map(|_| TypePattern::exact("int")).collect());
        provider.provenance = FactProvenance::UserOverride;
        provider.rust_path = path.into();
        facts.facade_abi_facts.push(provider);
        assert_eq!(facts.facade_abi_for_external_call("foreign.CharBuffer", "position",
            params.len(), &params).unwrap().rust_path, path);
    }
}

#[test]
fn native_scalar_buffers_preserve_writes_cursors_identity_errors_and_evaluation_order() {
    let source = include_str!("fixtures/native_buffer_scalar/BufferScalarProbe.java");
    common::verify_java_sources_zero_contract(
        "BufferScalarProbe",
        &[(
            "tests/fixtures/native_buffer_scalar/BufferScalarProbe.java",
            source,
        )],
    );
    let harness = r#"use translated::*;
mod buffer_scalar_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_scalar_buffer_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(BufferScalarProbe::run().code(), 0);
    }
}
fn main() { buffer_scalar_probe::check(); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_buffer_scalar",
        &[new_java2rust::BatchSource::new(
            "BufferScalarProbe.java",
            source,
        )],
        harness,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
