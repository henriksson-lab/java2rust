#[path = "common/mod.rs"]
mod common;

#[test]
fn byte_buffer_views_retain_backing_and_independent_cursor_contracts() {
    common::verify_java_fixture_zero_contract(
        "native_byte_buffer_views_contracts",
        "ByteBufferViewsProbe",
        "tests/fixtures/native_byte_buffer_views/ByteBufferViewsProbe.java",
        include_str!("fixtures/native_byte_buffer_views/ByteBufferViewsProbe.java"),
        r#"
mod buffer_view_assertions {
    use super::*;
    trait Exit { fn value(self)->i32; }
    impl Exit for i32 { fn value(self)->i32{self} }
    impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn value(self)->i32{self.unwrap()} }
    #[test] fn java_semantics(){assert_eq!(ByteBufferViewsProbe::run().value(),0);}
}
"#,
    );
}
