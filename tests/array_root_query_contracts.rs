#[path="common/mod.rs"] mod common;
const SOURCE:&str=include_str!("fixtures/ArrayRootQueryProbe.java");
const ADAPTER:&str=r#"
mod array_root_query_probe_contract {
    use super::*;
    trait Completed {fn completed(self);}
    impl Completed for (){fn completed(self){}}
    impl<E:std::fmt::Debug> Completed for Result<(),E>{fn completed(self){self.unwrap();}}
    pub fn check(){ArrayRootQueryProbe::main(&[]).completed();}
}
"#;
// The standalone contract uses the exact production ndarray support, not a
// replacement array algorithm. The assembly runner installs the same heredoc.
fn production_ndarray_support()->String{
    let script=include_str!("../scripts/translate-focused-package.sh");
    let body=script.split("cat > \"$shim_dir/src/lib.rs\" <<'RUST'\n").nth(1).expect("actual production ndarray support").split("\nRUST\n").next().unwrap();
    format!("mod ndarray {{\n{body}\n}}")
}
#[test]
fn array_root_query_original_order_and_domains_standalone(){
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{
        let shim=production_ndarray_support();
        let tests:&'static str=Box::leak(format!("{shim}\n{ADAPTER}\n#[test]fn original_array_root_query_cases(){{array_root_query_probe_contract::check();}}\n").into_boxed_str());
        common::verify_java_fixture_zero_contract("array_root_query","ArrayRootQueryProbe","tests/fixtures/ArrayRootQueryProbe.java",SOURCE,tests);
    }).unwrap().join().unwrap();
}
#[test]
fn array_root_query_original_order_and_domains_production(){
    common::verify_java_sources_zero_contract("ArrayRootQueryProbe",&[("tests/fixtures/ArrayRootQueryProbe.java",SOURCE)]);
    let harness=format!("use translated::*;\n{ADAPTER}\nfn main(){{array_root_query_probe_contract::check();}}\n");
    let(observed,_)=common::cargo_observe_translated_batch_sources("array_root_query_production",&[new_java2rust::BatchSource::new("ArrayRootQueryProbe.java",SOURCE)],&harness);
    assert_eq!(observed.stdout,"0\n");
}
const BIRTH_SOURCE:&str=include_str!("fixtures/ReferenceArrayBirthProbe.java");
#[test]
fn array_root_query_fresh_birth_effects_and_aliases_standalone(){
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{
        let shim=production_ndarray_support();
        let adapter=ADAPTER.replace("ArrayRootQueryProbe","ReferenceArrayBirthProbe");
        let tests:&'static str=Box::leak(format!("{shim}\n{adapter}\n#[test]fn original_reference_array_birth_cases(){{array_root_query_probe_contract::check();}}\n").into_boxed_str());
        common::verify_java_fixture_zero_contract("reference_array_birth","ReferenceArrayBirthProbe","tests/fixtures/ReferenceArrayBirthProbe.java",BIRTH_SOURCE,tests);
    }).unwrap().join().unwrap();
}
#[test]
fn array_root_query_fresh_birth_effects_and_aliases_production(){
    common::verify_java_sources_zero_contract("ReferenceArrayBirthProbe",&[("tests/fixtures/ReferenceArrayBirthProbe.java",BIRTH_SOURCE)]);
    let adapter=ADAPTER.replace("ArrayRootQueryProbe","ReferenceArrayBirthProbe");
    let harness=format!("use translated::*;\n{adapter}\nfn main(){{array_root_query_probe_contract::check();}}\n");
    let(observed,_)=common::cargo_observe_translated_batch_sources("reference_array_birth_production",&[new_java2rust::BatchSource::new("ReferenceArrayBirthProbe.java",BIRTH_SOURCE)],&harness);
    assert_eq!(observed.stdout,"0\n");
}

const NEGATIVE_SIZE_MESSAGES_SOURCE:&str=include_str!("fixtures/NegativeSizeMessageProbe.java");
#[test]
fn array_root_query_negative_size_messages_standalone(){
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{
        let shim=production_ndarray_support();let adapter=ADAPTER.replace("ArrayRootQueryProbe","NegativeSizeMessageProbe");
        let tests:&'static str=Box::leak(format!("{shim}\n{adapter}\n#[test]fn original_negative_size_messages_cases(){{array_root_query_probe_contract::check();}}\n").into_boxed_str());
        common::verify_java_fixture_zero_contract("negative_size_messages","NegativeSizeMessageProbe","tests/fixtures/NegativeSizeMessageProbe.java",NEGATIVE_SIZE_MESSAGES_SOURCE,tests);
    }).unwrap().join().unwrap();
}
#[test]
fn array_root_query_negative_size_messages_production(){
    common::verify_java_sources_zero_contract("NegativeSizeMessageProbe",&[("tests/fixtures/NegativeSizeMessageProbe.java",NEGATIVE_SIZE_MESSAGES_SOURCE)]);
    let adapter=ADAPTER.replace("ArrayRootQueryProbe","NegativeSizeMessageProbe");
    let harness=format!("use translated::*;\n{adapter}\nfn main(){{array_root_query_probe_contract::check();}}\n");
    let(observed,_)=common::cargo_observe_translated_batch_sources("negative_size_messages_production",&[new_java2rust::BatchSource::new("NegativeSizeMessageProbe.java",NEGATIVE_SIZE_MESSAGES_SOURCE)],&harness);
    assert_eq!(observed.stdout,"0\n");
}

const CANONICAL_SOURCE_INITIALIZER_SOURCE:&str=include_str!("fixtures/SourceInitializerIdentityProbe.java");
#[test]
fn array_root_query_canonical_source_initializer_standalone(){
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{
        let shim=production_ndarray_support();let adapter=ADAPTER.replace("ArrayRootQueryProbe","SourceInitializerIdentityProbe");
        let tests:&'static str=Box::leak(format!("{shim}\n{adapter}\n#[test]fn original_canonical_source_initializer_cases(){{array_root_query_probe_contract::check();}}\n").into_boxed_str());
        common::verify_java_fixture_zero_contract("canonical_source_initializer","SourceInitializerIdentityProbe","tests/fixtures/SourceInitializerIdentityProbe.java",CANONICAL_SOURCE_INITIALIZER_SOURCE,tests);
    }).unwrap().join().unwrap();
}
#[test]
fn array_root_query_canonical_source_initializer_production(){
    common::verify_java_sources_zero_contract("SourceInitializerIdentityProbe",&[("tests/fixtures/SourceInitializerIdentityProbe.java",CANONICAL_SOURCE_INITIALIZER_SOURCE)]);
    let adapter=ADAPTER.replace("ArrayRootQueryProbe","SourceInitializerIdentityProbe");
    let harness=format!("use translated::*;\n{adapter}\nfn main(){{array_root_query_probe_contract::check();}}\n");
    let(observed,_)=common::cargo_observe_translated_batch_sources("canonical_source_initializer_production",&[new_java2rust::BatchSource::new("SourceInitializerIdentityProbe.java",CANONICAL_SOURCE_INITIALIZER_SOURCE)],&harness);
    assert_eq!(observed.stdout,"0\n");
}

// The old idiom assertions still require String/Vec<char> spelling. Preserve
// those controls unchanged. The unchanged uppercase/count source also has a
// REQUIRED held E0599 in frozen R32 and R22; its failed runtime attempts stay
// in the immutable diagnostic epoch. These active observers exercise the
// unchanged constructor body through JavaString/JavaCodeUnit instead.
const LEGACY_CHAR_COUNT_SOURCE:&str=include_str!("fixtures/JavaStringUppercaseCharArrayReplace.java");
const LEGACY_CHAR_CONSTRUCTOR_SOURCE:&str=include_str!("fixtures/CharArrayStringConstructor.java");
const LEGACY_CHAR_CALLERS:&str=include_str!("fixtures/LegacyCharArrayPreservationCallers.java");
fn verify_legacy_char_original(caller:&str){
    common::verify_java_sources_zero_contract(caller,&[
        ("tests/fixtures/JavaStringUppercaseCharArrayReplace.java",LEGACY_CHAR_COUNT_SOURCE),
        ("tests/fixtures/CharArrayStringConstructor.java",LEGACY_CHAR_CONSTRUCTOR_SOURCE),
        ("tests/fixtures/LegacyCharArrayPreservationCallers.java",LEGACY_CHAR_CALLERS),
    ]);
}
const LEGACY_CHAR_CONSTRUCTOR_OBSERVER:&str=r#"
mod historical_char_constructor_observer {
    use super::*;
    pub fn check(){
        let value=CharArrayStringConstructor::new();
        let text=JavaString::from_units(vec![0xd800,0xd83d,0xde00,0xdc00]);
        let fresh=value.from_local(text.clone()).unwrap();
        assert_eq!(fresh.units(),text.units());
        assert_ne!(JavaReferenceIdentity::java_reference_identity(&fresh),JavaReferenceIdentity::java_reference_identity(&text));
        assert!(value.get_letters().is_none());
        assert_eq!(value.from_field().unwrap_err().class_name(),"NullPointerException");
        assert_eq!(value.from_getter().unwrap_err().class_name(),"NullPointerException");
    }
}
"#;
fn observe_historical_char_standalone(name:&str,source:&str,observer:&str,module:&str){
    let translated=new_java2rust::translate_source(source);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let tests:&'static str=Box::leak(format!("{observer}\n#[test]fn original_char_behavior(){{{module}::check();}}\n").into_boxed_str());
    common::cargo_test_generated_modules(name,vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests}]);
}
fn observe_historical_char_production(name:&str,source:&str,observer:&str,module:&str){
    let harness=format!("use translated::*;\n{observer}\nfn main(){{{module}::check();println!(\"0\");}}\n");
    let(observed,_)=common::cargo_observe_translated_batch_sources(name,&[new_java2rust::BatchSource::new(format!("{name}.java"),source)],&harness);
    assert_eq!(observed.stdout,"0\n");
}
#[test]
fn array_root_query_historical_char_constructor_standalone(){
    verify_legacy_char_original("LegacyCharConstructorCaller");
    observe_historical_char_standalone("historical_char_constructor",LEGACY_CHAR_CONSTRUCTOR_SOURCE,LEGACY_CHAR_CONSTRUCTOR_OBSERVER,"historical_char_constructor_observer");
}
#[test]
fn array_root_query_historical_char_constructor_production(){
    verify_legacy_char_original("LegacyCharConstructorCaller");
    observe_historical_char_production("historical_char_constructor_production",LEGACY_CHAR_CONSTRUCTOR_SOURCE,LEGACY_CHAR_CONSTRUCTOR_OBSERVER,"historical_char_constructor_observer");
}
