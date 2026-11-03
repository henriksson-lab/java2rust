#[path = "common/mod.rs"]
mod common;

const CASES: &[(&str, &str, bool)] = &[
    ("AnonymousObjectEqualsProbe", include_str!("fixtures/AnonymousObjectEqualsProbe.java"), false),
    ("AnonymousInterfaceEqualsProbe", include_str!("fixtures/AnonymousInterfaceEqualsProbe.java"), true),
];
const MAIN_CASES: &[(&str,&str,bool)] = &[
    ("AnonymousNestedGetterProbe",include_str!("fixtures/AnonymousNestedGetterProbe.java"),false),
    ("AnonymousStaticLexicalScopeProbe",include_str!("fixtures/AnonymousStaticLexicalScopeProbe.java"),false),
    ("AnonymousStaticAliasProbe",include_str!("fixtures/AnonymousStaticAliasProbe.java"),false),
    ("AnonymousStaticAliasMutationProbe",include_str!("fixtures/AnonymousStaticAliasMutationProbe.java"),false),
];

fn probe(owner: &str, interface: bool, production: bool) -> String {
    if MAIN_CASES.iter().any(|case|case.0==owner) {
        let body=format!("mod probe {{ use super::*; trait Completion {{fn check(self);}} impl Completion for () {{fn check(self){{}}}} impl<E:std::fmt::Debug> Completion for Result<(),E> {{fn check(self){{self.unwrap();}}}} fn complete<T:Completion>(value:T){{value.check();}} pub fn check(){{complete({owner}::main(&[]));}} }}");
        return if production{format!("use translated::*;\n{body}\nfn main(){{probe::check();}}\n")}else{format!("{body}\n#[test] fn actual_original_anonymous_runtime(){{probe::check();}}\n")};
    }
    let raw = if interface { "value.clone_any()" } else { "value" };
    let body = r#"
mod probe {
    use super::*;
    pub fn check() {
        assert_eq!(__OWNER__::run().unwrap(), 0);
        let value = __OWNER__::make();
        let header = JavaErasedValue::from_boxed_object(__RAW__);
        let original_id = JavaReferenceIdentity::java_reference_identity(&header);
        let copy = header.clone();
        let transported = JavaErasedValue::from_boxed_object(Box::new(copy));
        assert_eq!(original_id, JavaReferenceIdentity::java_reference_identity(&transported));
        let query = JavaObjectEqualsQuery::try_from_erased(Some(&transported)).expect("actual emitted anonymous equals factory");
        let calls = __OWNER__::__static_calls();
        assert!(query.matches_result(None).unwrap());
        assert!(!query.matches_result(Some(&header)).unwrap(), "same identity still invokes source override");
        assert_eq!(__OWNER__::__static_calls(), calls + 2);
        let token = java_erased_any_class_known(&transported).expect("actual original anonymous class");
        assert_eq!(token.get_name(), "__OWNER__$1");
        assert_eq!(token.get_simple_name(), "");
        assert_eq!(token.naming_if_known(), Some(("", None)));
        assert!(matches!(token.get_known_java_canonical_name(), Some(None)));
        let copied_token = token.clone();
        let retyped = JavaClass::<bool>::from_token(&copied_token).retarget::<()>();
        assert_eq!(retyped.naming_if_known(), Some(("", None)));
        assert_eq!(retyped.get_name(), token.get_name());
        let name_only = JavaClass::<()>::for_name(token.get_name().to_owned());
        assert_eq!(name_only.naming_if_known(), None, "name alone is not anonymous naming authority");
        assert!(matches!(name_only.get_known_java_canonical_name(), None));
        let another = __OWNER__::make();
        let other_header = JavaErasedValue::from_boxed_object(__ANOTHER__);
        assert_ne!(original_id, JavaReferenceIdentity::java_reference_identity(&other_header));
        assert_eq!(java_erased_any_class_known(&other_header).unwrap().get_name(), token.get_name());
    }
}
"#;
    let body = body.replace("__OWNER__", owner).replace("__RAW__", raw)
        .replace("__ANOTHER__", if interface { "another.clone_any()" } else { "another" });
    if production { format!("use translated::*;\n{body}\nfn main() {{ probe::check(); println!(\"0\"); }}\n") }
    else { format!("{body}\n#[test] fn actual_original_anonymous_runtime() {{ probe::check(); }}\n") }
}

fn temporary(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("java2rust-anonymous-{name}-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap(); root
}

#[test]
fn anonymous_original_two_standalone_runtime_and_complete_headers() {
    std::thread::Builder::new().stack_size(16*1024*1024).spawn(|| {
        use new_java2rust::original_java_authority::*;
        for &(owner, source, interface) in CASES.iter().chain(MAIN_CASES) {
            let root=temporary("standalone");let file=root.join(format!("{owner}.java"));std::fs::write(&file,source).unwrap();
            let parsed=new_java2rust::parser::parse_java_source(source);
            let env=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
            let units=[(file,&parsed)];let mut facts=new_java2rust::facts::FactSet::default();facts.java_string_identity_representation=true;
            facts.original_anonymous_class_context=Some(env.anonymous_class_context(&units).unwrap());
            facts.original_object_equals_context=Some(env.object_equals_context(&units).unwrap());
            facts.original_raw_collection_context=Some(env.raw_collection_context(&units).unwrap());
            let output=new_java2rust::translate_source_with_facts(source,&facts);
            std::fs::write(root.join("generated.rs"),&output.rust).unwrap();assert!(!output.diagnostics.has_errors(),"{}: {:?}",root.display(),output.diagnostics);
            let tests=probe(owner,interface,false);
            common::cargo_test_generated_modules("anonymous_original_headers",vec![common::GeneratedCrateModule{name:"fixture",rust:output.rust,tests:Box::leak(tests.into_boxed_str())}]);
        }
    }).unwrap().join().unwrap();
}

#[test]
fn anonymous_original_two_production_runtime_and_complete_headers() {
    use std::process::Command;
    for &(owner,source,interface) in CASES.iter().chain(MAIN_CASES) {
        let root=temporary("production");std::fs::create_dir(root.join("java")).unwrap();std::fs::write(root.join(format!("java/{owner}.java")),source).unwrap();
        let mut command=Command::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"));
        command.arg("--primary").arg(root.join("java")).arg("--out").arg(root.join("out")).args(["--jobs","1","--skip-resolver-bench","--offline-cargo"])
            .env("NEW_JAVA2RUST_BIN",env!("CARGO_BIN_EXE_new-java2rust"))
            .env("JAVA2RUST_ORIGINAL_ANALYSIS_JDK","/usr/lib/jvm/java-19-openjdk-amd64")
            .env("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE",root.join("owned"));
        let result=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());
        assert!(result.status.is_some_and(|s|s.success()),"{}\n{}\n{}",root.display(),result.stdout,result.stderr);
        std::fs::create_dir_all(root.join("probe/src")).unwrap();
        std::fs::write(root.join("probe/Cargo.toml"),format!("[package]\nname=\"anonymous-original-headers\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",root.join("out/generated-crate"))).unwrap();
        std::fs::write(root.join("probe/src/main.rs"),probe(owner,interface,true)).unwrap();
        let mut command=Command::new(env!("CARGO"));command.args(["run","--quiet","--offline"]).current_dir(root.join("probe")).env("CARGO_TARGET_DIR",root.join("target")).env_remove("CARGO_MAKEFLAGS");
        let result=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());
        assert!(result.status.is_some_and(|s|s.success()),"{}\n{}\n{}",root.display(),result.stdout,result.stderr);assert_eq!(result.stdout,"0\n");
    }
}
