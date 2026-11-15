#[path = "common/mod.rs"]
mod common;

#[test]
fn source_class_view_direct_array_retains_typed_headers_and_nullable_elements() {
    common::verify_java_fixture_zero_contract(
        "source_class_view_direct_array",
        "directarray.DirectClassArrayProbe",
        "tests/corpus/callback/DirectClassArrayProbe.java",
        include_str!("corpus/callback/DirectClassArrayProbe.java"),
        r#"mod probe {
trait Exit { fn value(self)->i32; }
impl Exit for i32 { fn value(self)->i32{self} }
impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn value(self)->i32{self.unwrap()}}
#[test]fn contract(){assert_eq!(super::DirectClassArrayProbe::run().value(),0);}
}"#,
    );
}

#[test]
fn source_class_view_support_names_do_not_capture_source_members_or_types() {
    common::verify_java_fixture_zero_contract(
        "source_class_view_hygiene",
        "classhygiene.SourceClassViewHygieneProbe",
        "tests/corpus/callback/SourceClassViewHygieneProbe.java",
        include_str!("corpus/callback/SourceClassViewHygieneProbe.java"),
        r#"mod probe {
trait Exit { fn value(self)->i32; }
impl Exit for i32 { fn value(self)->i32{self} }
impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn value(self)->i32{self.unwrap()}}
#[test]fn contract(){assert_eq!(super::SourceClassViewHygieneProbe::run().value(),0);}
}"#,
    );
}
