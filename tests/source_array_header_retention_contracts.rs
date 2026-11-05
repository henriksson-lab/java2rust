#[path = "common/mod.rs"]
mod common;
const LOCAL: &str = include_str!("fixtures/SourceArrayHeaderLocalProbe.java");
const SYNC: &str = include_str!("fixtures/SourceArrayHeaderSyncProbe.java");
fn probe_adapter(owner: &str) -> String {
    r#"
mod source_header_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    trait MainExit { fn finish(self); }
    impl MainExit for () { fn finish(self) {} }
    impl<E: std::fmt::Debug> MainExit for Result<(), E> {
        fn finish(self) { self.unwrap(); }
    }
    pub fn check() { assert_eq!(__SOURCE_OWNER__::run().value(), 0); }
    pub fn run_main() { __SOURCE_OWNER__::main(&[]).finish(); }
}
"#.replace("__SOURCE_OWNER__", owner)
}
fn standalone(source: &str, owner: &str) {
    let translated = new_java2rust::translate_source(source);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let declaration = translated.rust.find(&format!("impl {owner}")).expect("actual source owner");
    assert!(!translated.rust[declaration..].contains("fresh reference array initializer has no proved owning element-erasure recipe"));
    let tests = Box::leak(format!("{}\n#[test]fn source_headers(){{source_header_probe::check();}}\n", probe_adapter(owner)).into_boxed_str());
    common::cargo_verify_generated_modules_with_edition(owner, vec![common::GeneratedCrateModule {
        name: "fixture", rust: translated.rust, tests,
    }], "test", "2021");
}
fn production(source: &str, owner: &str) {
    let (observed, _) = common::cargo_observe_translated_batch_sources(owner,
        &[new_java2rust::BatchSource::new(format!("{owner}.java"),source)],
        &format!("use translated::*;\n{}\nfn main(){{source_header_probe::run_main();}}", probe_adapter(owner)));
    assert_eq!(observed.stdout,"0\n");
}
#[test]fn source_array_header_local_standalone(){standalone(LOCAL,"SourceArrayHeaderLocalProbe");}
#[test]fn source_array_header_sync_standalone(){standalone(SYNC,"SourceArrayHeaderSyncProbe");}
#[test]fn source_array_header_local_production(){production(LOCAL,"SourceArrayHeaderLocalProbe");}
#[test]fn source_array_header_sync_production(){production(SYNC,"SourceArrayHeaderSyncProbe");}
#[test]fn source_array_header_interface_standalone(){standalone(include_str!("fixtures/SourceArrayInterfaceHeaderProbe.java"),"SourceArrayInterfaceHeaderProbe");}
#[test]fn source_array_header_interface_production(){production(include_str!("fixtures/SourceArrayInterfaceHeaderProbe.java"),"SourceArrayInterfaceHeaderProbe");}
#[test]fn source_array_header_nullable_getter_standalone(){standalone(include_str!("fixtures/NullableSourceGetterBoundaryProbe.java"),"NullableSourceGetterBoundaryProbe");}
#[test]fn source_array_header_nullable_getter_production(){production(include_str!("fixtures/NullableSourceGetterBoundaryProbe.java"),"NullableSourceGetterBoundaryProbe");}
#[test]
fn reference_array_typed_clone_runtime() {
    let translated=new_java2rust::translate_source("class ReferenceArrayCloneRuntime {static String format(){Object[] values={\"x\"};return String.format(\"%s\",values);}}");
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    common::cargo_verify_generated_modules_with_edition("reference_array_typed_clone_runtime",vec![common::GeneratedCrateModule{
        name:"fixture",rust:translated.rust,tests:include_str!("support/reference_array_typed_clone_runtime.rs"),
    }],"test","2021");
}
#[test]fn reference_array_clone_cast_standalone(){standalone(include_str!("fixtures/ReferenceArrayCloneCastProbe.java"),"ReferenceArrayCloneCastProbe");}
#[test]fn reference_array_clone_cast_production(){production(include_str!("fixtures/ReferenceArrayCloneCastProbe.java"),"ReferenceArrayCloneCastProbe");}
#[test]fn native_string_array_local_standalone(){standalone(include_str!("fixtures/NativeStringArrayLocalProbe.java"),"NativeStringArrayLocalProbe");}
#[test]fn native_string_array_local_production(){production(include_str!("fixtures/NativeStringArrayLocalProbe.java"),"NativeStringArrayLocalProbe");}
#[test]fn native_string_array_sync_standalone(){standalone(include_str!("fixtures/NativeStringArraySyncProbe.java"),"NativeStringArraySyncProbe");}
#[test]fn native_string_array_sync_production(){production(include_str!("fixtures/NativeStringArraySyncProbe.java"),"NativeStringArraySyncProbe");}
#[test]fn qualified_string_source_and_native_standalone(){standalone(include_str!("fixtures/QualifiedStringBindingProbe.java"),"QualifiedStringBindingProbe");}
#[test]fn qualified_string_source_and_native_production(){production(include_str!("fixtures/QualifiedStringBindingProbe.java"),"QualifiedStringBindingProbe");}
#[test]fn qualified_string_overload_binding_standalone(){standalone(include_str!("fixtures/StringOverloadBindingProbe.java"),"StringOverloadBindingProbe");}
#[test]fn qualified_string_overload_binding_production(){production(include_str!("fixtures/StringOverloadBindingProbe.java"),"StringOverloadBindingProbe");}
