#[path = "common/mod.rs"]
mod common;

#[test]
fn guarded_array_constructors_capture_the_refined_reference_before_argument_effects() {
    common::verify_java_fixture_zero_contract(
        "guardedarrayconstructor_contracts",
        "GuardedArrayConstructorProbe",
        "tests/corpus/commons-sweep/GuardedArrayConstructorProbe.java",
        include_str!("corpus/commons-sweep/GuardedArrayConstructorProbe.java"),
        r#"
trait Exit { fn value(self)->i32; }
impl Exit for i32 { fn value(self)->i32{self} }
impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn value(self)->i32{self.unwrap()} }
#[test] fn java_semantics(){assert_eq!(GuardedArrayConstructorProbe::run().value(),0);}
"#,
    );
}

#[test]
fn byte_buffer_wrap_keeps_header_backing_range_state_and_exception_contracts() {
    common::verify_java_fixture_zero_contract(
        "bytebufferwrap_contracts",
        "ByteBufferWrapProbe",
        "tests/corpus/commons-sweep/ByteBufferWrapProbe.java",
        include_str!("corpus/commons-sweep/ByteBufferWrapProbe.java"),
        r#"
trait Exit { fn value(self)->i32; }
impl Exit for i32 { fn value(self)->i32{self} }
impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn value(self)->i32{self.unwrap()} }
#[test] fn java_semantics(){assert_eq!(ByteBufferWrapProbe::run().value(),0);}
"#,
    );
}

#[test]
fn byte_buffer_wrap_propagates_canonical_backing_through_fields_parameters_and_fresh_arrays() {
    common::verify_java_fixture_zero_contract(
        "bytebufferrawwrap_contracts",
        "ByteBufferRawWrapProbe",
        "tests/corpus/commons-sweep/ByteBufferRawWrapProbe.java",
        include_str!("corpus/commons-sweep/ByteBufferRawWrapProbe.java"),
        r#"
trait Exit { fn value(self)->i32; }
impl Exit for i32 { fn value(self)->i32{self} }
impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn value(self)->i32{self.unwrap()} }
#[test] fn java_semantics(){assert_eq!(ByteBufferRawWrapProbe::run().value(),0);}
"#,
    );
}

#[test]
fn constructor_and_wrapping_runtime_survives_production_crate_assembly() {
    common::cargo_run_translated_batch_sources(
        "buffer_wrap_constructor_batch",
        &[
            new_java2rust::BatchSource::new(
                "GuardedArrayConstructorProbe.java",
                include_str!("corpus/commons-sweep/GuardedArrayConstructorProbe.java"),
            ),
            new_java2rust::BatchSource::new(
                "ByteBufferWrapProbe.java",
                include_str!("corpus/commons-sweep/ByteBufferWrapProbe.java"),
            ),
            new_java2rust::BatchSource::new(
                "ByteBufferRawWrapProbe.java",
                include_str!("corpus/commons-sweep/ByteBufferRawWrapProbe.java"),
            ),
            new_java2rust::BatchSource::new(
                "StaticNativeFactoryProbe.java",
                include_str!("corpus/commons-sweep/StaticNativeFactoryProbe.java"),
            ),
        ],
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
fn main(){
 assert_eq!(translated::GuardedArrayConstructorProbe::run().value(),0);
 assert_eq!(translated::ByteBufferWrapProbe::run().value(),0);
 assert_eq!(translated::ByteBufferRawWrapProbe::run().value(),0);
 assert_eq!(translated::StaticNativeFactoryProbe::run().value(),0);
}
"#,
    );
}
