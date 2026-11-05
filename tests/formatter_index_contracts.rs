#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/FormatterIndexSelectionProbe.java");
const EXPECTED: &str = include_str!("support/formatter_index_reference.txt");
const CONTRACT: &str = r#"
mod formatter_runtime_probe {
    use super::*;
    #[derive(Debug)] enum Failure { Java(JavaException), Callback }
    impl From<JavaException> for Failure {fn from(value:JavaException)->Self{Self::Java(value)}}
    pub fn check() {
        let mut seen=Vec::new();
        let text=java_string_format_with_arguments("%2$s|%s|%<s|%s",|index|->Result<String,Failure>{seen.push(index);Ok(index.to_string())}).unwrap();
        assert_eq!(text.java_text_view().scalar_string().unwrap(),"1|0|0|1");
        assert_eq!(seen,vec![1,0,0,1]);
        let mut invoked=false;
        let error=java_string_format_with_arguments("%<s",|_|->Result<String,Failure>{invoked=true;Ok("wrong".into())}).unwrap_err();
        assert!(!invoked);
        match error {Failure::Java(error)=>assert!(error.is_instance(&["java.util.MissingFormatArgumentException"])),_=>panic!("intrinsic formatter error lost")}
        let error=java_string_format_with_counted_arguments("%<s",None,|_|Ok("null".to_string())).unwrap_err();
        assert!(error.is_instance(&["java.util.MissingFormatArgumentException"]));
        let error=java_string_format_with_counted_arguments("%0$s",None,|_|Ok("null".to_string())).unwrap_err();
        assert!(error.is_instance(&["java.util.IllegalFormatArgumentIndexException"]));
        assert!(error.is_instance(&["IllegalArgumentException"]));
        for template in ["%s %0$s","%s %2147483648$s","%<s %0$s"] {
            let mut seen=Vec::new();
            let error=java_string_format_with_arguments(template,|index|->Result<String,Failure>{seen.push(index);Err(Failure::Callback)}).unwrap_err();
            assert!(seen.is_empty(),"index syntax must be validated before display");
            match error {Failure::Java(error)=>assert!(error.is_instance(&["java.util.IllegalFormatArgumentIndexException"])),_=>panic!("late syntax lost to callback error")}
        }
        let mut seen=Vec::new();
        let error=java_string_format_with_counted_arguments("%s %3$s",Some(2),|index|{seen.push(index);Ok("x".to_string())}).unwrap_err();
        assert_eq!(seen,vec![0]);
        assert!(error.is_instance(&["java.util.MissingFormatArgumentException"]));
        let mut seen=Vec::new();
        let error=java_string_format_with_arguments("%s/%<s/%s",|index|->Result<String,Failure>{seen.push(index);if seen.len()==2 {Err(Failure::Callback)}else{Ok("x".into())}}).unwrap_err();
        assert!(matches!(error,Failure::Callback));assert_eq!(seen,vec![0,0]);
    }
}
"#;

#[test]
fn formatter_index_original_java_and_standalone_contract() {
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{
        let translated=new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        let tests=Box::leak(format!("{CONTRACT}\n#[test]fn formatter_runtime(){{formatter_runtime_probe::check();FormatterIndexSelectionProbe::main(&[]).unwrap();}}\n").into_boxed_str());
        common::cargo_verify_generated_modules_with_edition("formatter_index_standalone",vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests}],"test","2021");
    }).unwrap().join().unwrap();
}

#[test]
fn formatter_index_production_matches_original_jvm() {
    let harness = format!(
        "use translated::*;\nfn main(){{FormatterIndexSelectionProbe::main(&[]).unwrap();}}\n"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "formatter_index_production",
        &[new_java2rust::BatchSource::new(
            "FormatterIndexSelectionProbe.java",
            SOURCE,
        )],
        &harness,
    );
    assert_eq!(observed.stdout, EXPECTED);
}

const THROW_SOURCE: &str = include_str!("fixtures/FormatterIndexThrowProbe.java");

#[test]
fn formatter_index_throwing_display_standalone() {
    let translated = new_java2rust::translate_source(THROW_SOURCE);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    common::cargo_verify_generated_modules_with_edition(
        "formatter_throw_standalone",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translated.rust,
            tests: "#[test]fn throwing_display(){assert_eq!(FormatterIndexThrowProbe::run().unwrap(),0);}",
        }],
        "test",
        "2021",
    );
}

#[test]
fn formatter_index_throwing_display_production() {
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "formatter_throw_production",
        &[new_java2rust::BatchSource::new(
            "FormatterIndexThrowProbe.java",
            THROW_SOURCE,
        )],
        "use translated::*;fn main(){FormatterIndexThrowProbe::main(&[]).unwrap();}",
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn formatter_index_late_syntax_standalone() {
    let translated =
        new_java2rust::translate_source(include_str!("fixtures/FormatterLateIndexProbe.java"));
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    common::cargo_verify_generated_modules_with_edition(
        "formatter_late_index_standalone",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translated.rust,
            tests: "#[test]fn late_index(){FormatterLateIndexProbe::main(&[]).unwrap();}",
        }],
        "test",
        "2021",
    );
}

#[test]
fn formatter_index_late_syntax_production() {
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "formatter_late_index_production",
        &[new_java2rust::BatchSource::new(
            "FormatterLateIndexProbe.java",
            include_str!("fixtures/FormatterLateIndexProbe.java"),
        )],
        "use translated::*;fn main(){FormatterLateIndexProbe::main(&[]).unwrap();}",
    );
    assert_eq!(
        observed.stdout,
        include_str!("support/formatter_late_index_reference.txt")
    );
}

#[test]
#[ignore = "requires the complete pinned RNG 1.6 client API; run explicitly with source-root guard"]
fn formatter_index_rng_original_range_production() {
    // Load all eight immutable original units; the auxiliary Java caller alone
    // provides observations. No RNG implementation is reconstructed in Rust.
    let root = std::env::var_os("RNG_FACTORY_DIAGNOSTIC_SOURCE_ROOT")
        .expect("set RNG_FACTORY_DIAGNOSTIC_SOURCE_ROOT to the pinned RNG client source root");
    let fixtures = common::load_java_fixtures(root).unwrap();
    assert_eq!(
        fixtures.len(),
        8,
        "full original client API scope is required"
    );
    let mut sources = fixtures
        .into_iter()
        .map(|fixture| {
            new_java2rust::BatchSource::new(
                fixture.relative_path.to_string_lossy().into_owned(),
                fixture.source,
            )
        })
        .collect::<Vec<_>>();
    sources.push(new_java2rust::BatchSource::new(
        "org/apache/commons/rng/FormatterRngRangeProbe.java",
        include_str!("fixtures/FormatterRngRangeProbe.java"),
    ));
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "formatter_rng_range",
        &sources,
        "use translated::*;fn main(){FormatterRngRangeProbe::main(&[]).unwrap();}",
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn formatter_index_scalar_normal_and_generated_kernel_standalone() {
    // Normal Java translation always selects lossless reference Strings. The
    // raw identity-off whole-program failure remains an archived diagnostic.
    // Separately test only that generator's callback ABI and exact kernel.
    let parsed = new_java2rust::parser::parse_java_source(include_str!(
        "fixtures/ScalarFormatterProbe.java"
    ));
    let resolved = new_java2rust::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let mut facts = new_java2rust::stdlib::rust_stdlib_signature_facts();
    facts.extend_from(resolved.facts);
    facts.java_string_identity_representation = false;
    let lowered = new_java2rust::lower::lower_program_with_facts(
        &resolved.program,
        resolved.diagnostics,
        &facts,
    );
    assert!(
        !lowered.diagnostics().has_errors(),
        "{:?}",
        lowered.diagnostics()
    );
    let rust = new_java2rust::emit::emit_file(lowered.file());
    let owner = rust
        .find("impl ScalarFormatterProbe")
        .expect("source owner impl");
    assert!(rust[owner..].contains("java_string_format_with_counted_arguments"));
    assert!(
        rust[owner..].contains("-> Result<String, JavaException>"),
        "actual scalar callback ABI"
    );
    let support = lowered
        .file()
        .items
        .iter()
        .find_map(|item| match item {
            new_java2rust::rust_ir::RustItem::Raw(text)
                if text.starts_with("pub type JavaFormatString = String;") =>
            {
                Some(text)
            }
            _ => None,
        })
        .expect("exact generator-owned scalar formatter support");
    let tests=Box::leak(format!(r#"
mod scalar_generator_contract {{
    use super::*;
    {support}
    pub fn check() {{
        let mut seen=Vec::new();
        let result=java_string_format_with_counted_arguments("%2$s|%s|%<s|%s",Some(2),|index|->Result<String,JavaException>{{seen.push(index);Ok(if index==0 {{"a".into()}}else{{"b".into()}})}}).unwrap();
        let _: &String=&result;assert_eq!(result,"b|a|a|b");assert_eq!(seen,vec![1,0,0,1]);
        let mut called=false;
        let error=java_string_format_with_counted_arguments("%s %0$s",Some(1),|_|->Result<String,JavaException>{{called=true;Ok("x".into())}}).unwrap_err();
        assert!(!called);assert!(error.is_instance(&["java.util.IllegalFormatArgumentIndexException"]));
        let error=java_string_format_with_counted_arguments("%<s",None,|_|Ok("null".to_string())).unwrap_err();
        assert!(error.is_instance(&["java.util.MissingFormatArgumentException"]));
    }}
}}
#[test]fn normal_scalar_original_and_generator_contract(){{assert_eq!(ScalarFormatterProbe::run().unwrap(),0);scalar_generator_contract::check();}}
"#).into_boxed_str());
    let normal =
        new_java2rust::translate_source(include_str!("fixtures/ScalarFormatterProbe.java"));
    assert!(!normal.diagnostics.has_errors(), "{:?}", normal.diagnostics);
    common::cargo_verify_generated_modules_with_edition(
        "formatter_scalar_normal_and_generator",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: normal.rust,
            tests,
        }],
        "test",
        "2021",
    );
}

#[test]
fn formatter_index_scalar_normal_production() {
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "formatter_scalar_normal",
        &[new_java2rust::BatchSource::new(
            "ScalarFormatterProbe.java",
            include_str!("fixtures/ScalarFormatterProbe.java"),
        )],
        "use translated::*;fn main(){ScalarFormatterProbe::main(&[]).unwrap();}",
    );
    assert_eq!(observed.stdout, "0\n");
}
