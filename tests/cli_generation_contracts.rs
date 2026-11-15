#[path="common/mod.rs"]
mod common;

macro_rules! caller {
    ($owner:ident) => {concat!(r#"
mod cli_generation_probe {
    trait Exit { fn code(self)->i32; }
    impl Exit for i32 { fn code(self)->i32 { self } }
    impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn code(self)->i32 {self.unwrap()}}
    #[test] fn contract(){assert_eq!(super::"#,stringify!($owner),r#"::run().code(),0);}
}
"#)};
}
#[test]
fn cli_generation_selects_overloads_keeps_suppliers_lazy_and_preserves_headers(){
    common::verify_java_fixture_zero_contract(
        "cli_generation_overload", "cligeneration.CliGenerationOverloadAudit",
        "tests/corpus/callback/CliGenerationOverloadAudit.java",
        include_str!("corpus/callback/CliGenerationOverloadAudit.java"),
        caller!(CliGenerationOverloadAudit),
    );
}
#[test]
fn cli_generation_native_schemas_keep_canonical_strings_and_iterator_element_headers(){
    common::verify_java_fixture_zero_contract(
        "cli_generation_native_schema", "clinativeschema.CliNativeSchemaAudit",
        "tests/corpus/callback/CliNativeSchemaAudit.java",
        include_str!("corpus/callback/CliNativeSchemaAudit.java"),
        caller!(CliNativeSchemaAudit),
    );
}
