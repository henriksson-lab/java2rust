#[path = "common/mod.rs"]
mod common;
fn verify(name: &str, class: &str, path: &str, source: &str) {
    let probe: &'static str = match class {
        "DirectArrayFactoryAudit" => {
            r#"mod array_factory_probe{trait Exit{fn code(self)->i32;}impl Exit for i32{fn code(self)->i32{self}}impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn code(self)->i32{self.unwrap()}}#[test]fn contract(){assert_eq!(super::DirectArrayFactoryAudit::run().code(),0);}}"#
        }
        "StreamArrayFactoryAudit" => {
            r#"mod array_factory_probe{trait Exit{fn code(self)->i32;}impl Exit for i32{fn code(self)->i32{self}}impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn code(self)->i32{self.unwrap()}}#[test]fn contract(){assert_eq!(super::StreamArrayFactoryAudit::run().code(),0);}}"#
        }
        "ArrayFactoryHygieneAudit" => {
            r#"mod array_factory_probe{trait Exit{fn code(self)->i32;}impl Exit for i32{fn code(self)->i32{self}}impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn code(self)->i32{self.unwrap()}}#[test]fn contract(){assert_eq!(super::ArrayFactoryHygieneAudit::run().code(),0);}}"#
        }
        "StreamArrayStateAudit" => {
            r#"mod array_factory_probe{trait Exit{fn code(self)->i32;}impl Exit for i32{fn code(self)->i32{self}}impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn code(self)->i32{self.unwrap()}}#[test]fn contract(){assert_eq!(super::StreamArrayStateAudit::run().code(),0);}}"#
        }
        "CastArrayFactoryAudit" => {
            r#"mod array_factory_probe{trait Exit{fn code(self)->i32;}impl Exit for i32{fn code(self)->i32{self}}impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn code(self)->i32{self.unwrap()}}#[test]fn contract(){assert_eq!(super::CastArrayFactoryAudit::run().code(),0);}}"#
        }
        _ => panic!("unknown array fixture"),
    };
    common::verify_java_fixture_zero_contract(
        name,
        &format!("arrayfactory.{class}"),
        path,
        source,
        probe,
    );
}
#[test]
fn array_factory_native_and_source_sams_preserve_lazy_null_negative_and_identity() {
    verify(
        "direct_array_factory",
        "DirectArrayFactoryAudit",
        "tests/corpus/arrayfactory/DirectArrayFactoryAudit.java",
        include_str!("corpus/arrayfactory/DirectArrayFactoryAudit.java"),
    );
}
#[test]
fn array_factory_stream_generator_retains_returned_header_elements_and_errors() {
    verify(
        "stream_array_factory",
        "StreamArrayFactoryAudit",
        "tests/corpus/arrayfactory/StreamArrayFactoryAudit.java",
        include_str!("corpus/arrayfactory/StreamArrayFactoryAudit.java"),
    );
}
#[test]
fn array_factory_compiler_temporaries_do_not_shadow_java_captures() {
    verify(
        "array_factory_hygiene",
        "ArrayFactoryHygieneAudit",
        "tests/corpus/arrayfactory/ArrayFactoryHygieneAudit.java",
        include_str!("corpus/arrayfactory/ArrayFactoryHygieneAudit.java"),
    );
}

#[test]
fn array_factory_stream_size_metadata_preserves_null_failure_and_consumed_state() {
    verify(
        "array_factory_state",
        "StreamArrayStateAudit",
        "tests/corpus/arrayfactory/StreamArrayStateAudit.java",
        include_str!("corpus/arrayfactory/StreamArrayStateAudit.java"),
    );
}
#[test]
fn array_factory_explicit_raw_comparator_cast_keeps_parameterized_frame() {
    verify(
        "array_factory_cast",
        "CastArrayFactoryAudit",
        "tests/corpus/arrayfactory/CastArrayFactoryAudit.java",
        include_str!("corpus/arrayfactory/CastArrayFactoryAudit.java"),
    );
}
