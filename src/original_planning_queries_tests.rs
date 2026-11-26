use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

const SOURCE: &str = r#"package epoch;
class Probe {
 static final Class<?> KIND=java.lang.String.class;
 static final String TEXT="café";
 int value;
 Probe(int n){this.value=n;}
 static char echo(char c){return c;}
 static char call(char c){return echo(c);}
 static Object birth(){return new Probe(2);}
 int own(){return this.value;}
 static Object choose(boolean b,Object a,Object z){return b?a:z;}
}
"#;

struct Fixture {
    source: PathBuf,
    environment: VerifiedOriginalEnvironment,
    release: PathBuf,
    manifest: PathBuf,
    alias: PathBuf,
}
fn fixture() -> Fixture {
    fixture_with_encoding(SourceEncoding::Utf8)
}
fn fixture_with_encoding(encoding: SourceEncoding) -> Fixture {
    let work = std::env::temp_dir().join(format!(
        "planning-queries-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("Probe.java");
    let raw = if encoding == SourceEncoding::Utf8 {
        SOURCE.as_bytes().to_vec()
    } else {
        SOURCE
            .chars()
            .map(|c| u8::try_from(c as u32).unwrap())
            .collect()
    };
    std::fs::write(&source, raw).unwrap();
    let actual = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    // Real compiler/runtime/modules, but an owned release-file copy for a
    // meaningful retained-JDK-input mutation test without touching the JDK.
    let jdk = work.join("jdk");
    std::fs::create_dir(&jdk).unwrap();
    #[cfg(unix)]
    for name in ["bin", "lib"] {
        std::os::unix::fs::symlink(actual.join(name), jdk.join(name)).unwrap();
    }
    #[cfg(not(unix))]
    panic!("planning query original-JDK fixture requires the maintained Unix recipe");
    let release = jdk.join("release");
    std::fs::copy(actual.join("release"), &release).unwrap();
    let alias = work.join("Alias.java");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&source, &alias).unwrap();
    let manifest = work.join("codecs.json");
    std::fs::write(
        &manifest,
        serde_json::to_vec(&serde_json::json!([
            "java2rust-source-encodings",
            2,
            [["Alias.java", encoding.name(), null]]
        ]))
        .unwrap(),
    )
    .unwrap();
    let plan = LoadedSourcePlan::load_manifest(&manifest, &[alias.clone()]).unwrap();
    let environment = VerifiedOriginalEnvironment::analyze_inputs(
        &jdk,
        &plan,
        &[alias.clone()],
        &work.join("analysis"),
    )
    .unwrap();
    Fixture {
        source: source.canonicalize().unwrap(),
        environment,
        release,
        manifest,
        alias,
    }
}
fn call<'a>(index: &'a OriginalSyntaxIndex) -> &'a OriginalCallSiteId {
    index.call_sites().iter().find(|s|s.original_name()=="echo"&&matches!(s.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()=="call")).unwrap()
}
fn field<'a>(index: &'a OriginalSyntaxIndex) -> &'a OriginalFieldSiteId {
    index.field_sites().iter().find(|s|s.original_name()=="value"&&s.kind()==FieldSiteKind::Field&&matches!(s.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()=="own")).unwrap()
}

#[test]
fn planning_queries_reuse_exact_raw_products_and_preserve_selected_recipes() {
    let f = fixture();
    let parsed = crate::parser::parse_java_source(SOURCE);
    let site = call(&parsed.original_syntax);
    let ordinary = f
        .environment
        .method_selection(&f.source, site.executable_context(), site)
        .unwrap()
        .unwrap();
    let ordinary_adaptation = f
        .environment
        .method_invocation_adaptation(&f.source, site.executable_context(), site)
        .unwrap()
        .unwrap();
    let expected_bindings = f
        .environment
        .bind_index(&f.source, &parsed.original_syntax)
        .unwrap();
    f.environment.with_planning_queries(|queries| {
        queries.validate_environment(&f.environment)?;
        let first=queries.raw_unit(&f.source)?;let second=queries.raw_unit(&f.source)?;
        assert!(Arc::ptr_eq(&first,&second));assert_eq!(first.program,parsed.program);
        assert_eq!(first.original_syntax,parsed.original_syntax);
        assert_eq!(queries.bind_index(&f.source,&first.original_syntax)?,expected_bindings);
        let (selected,adaptation)=queries.method_selection_and_adaptation(&f.source,site.executable_context(),site)?.unwrap();
        assert_eq!(selected.declared_erasure_descriptor(),ordinary.declared_erasure_descriptor());
        assert_eq!(selected.target_binary_owner(),ordinary.target_binary_owner());
        assert_eq!(adaptation.unwrap().conversions(),ordinary_adaptation.conversions());
        let birth=first.original_syntax.executable_contexts().iter().find(|c|matches!(c,OriginalExecutableContext::NamedCallable(id)if id.original_name()=="birth")).unwrap();
        let method=first.program.types[0].members.iter().find_map(|m|match m {crate::java_ir::Member::Method(m)if m.name=="birth"=>Some(m),_=>None}).unwrap();
        let crate::java_ir::Stmt::Return(Some(crate::java_ir::Expr::New{origin,..}))=&method.body.as_ref().unwrap().statements[0] else {panic!("new producer")};
        let pair=queries.constructor_new_selection_and_adaptation_in_context(&f.source,birth,origin.source_span().unwrap())?.unwrap();
        assert_eq!(pair.0.declared_erasure_descriptor(),"(I)V");assert!(pair.1.is_some());
        let field_site=field(&first.original_syntax);
        let selected=queries.field_selection(&f.source,field_site.executable_context(),field_site)?.unwrap();
        assert_eq!(selected.declared_erasure_descriptor(),"I");
        let conditional=&first.original_syntax.conditional_sites()[0];
        assert!(queries.conditional_selection(&f.source,conditional.executable_context(),conditional)?.is_some());
        let literal=first.original_syntax.executable_contexts().iter().find(|c|matches!(c,OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="KIND")).unwrap();
        let field=first.program.types[0].members.iter().find_map(|m|match m {crate::java_ir::Member::Field(f)if f.original_type_use.as_ref().is_some_and(|u|u.declaration().original_name()=="KIND")=>Some(f),_=>None}).unwrap();
        assert!(queries.field_rhs_class_literal_selection(&f.source,literal,field)?.is_some());
        let foreign=f.environment.clone();assert!(queries.validate_environment(&foreign).is_err());
        assert!(queries.raw_unit(Path::new("Probe.java")).is_err());
        let changed=crate::parser::parse_java_source(&SOURCE.replace("return echo(c)","return echo('z')"));
        assert!(queries.bind_index(&f.source,&changed.original_syntax).is_err());
        Ok(())
    }).unwrap();
    // Same matching logic as the public selectors: a snapshot cannot make
    // duplicate observations or missing argument adaptation disappear.
    let mut duplicate = f.environment.clone();
    duplicate
        .executable_edges
        .extend(f.environment.executable_edges.clone());
    duplicate
        .with_planning_queries(|queries| {
            assert!(
                queries
                    .method_selection_and_adaptation(&f.source, site.executable_context(), site)
                    .is_err()
            );
            Ok(())
        })
        .unwrap();
    let mut duplicate = f.environment.clone();
    duplicate
        .invocation_adaptations
        .extend(f.environment.invocation_adaptations.clone());
    duplicate
        .with_planning_queries(|queries| {
            assert!(
                queries
                    .method_selection_and_adaptation(&f.source, site.executable_context(), site)
                    .is_err()
            );
            Ok(())
        })
        .unwrap();
    let mut missing = f.environment.clone();
    missing.invocation_adaptations.clear();
    missing
        .with_planning_queries(|queries| {
            let pair = queries
                .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                .unwrap();
            assert!(
                pair.1.is_none(),
                "absence must remain an explicit downstream frontier"
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn planning_queries_reject_stale_entry_and_postcheck_even_callback_error() {
    let f = fixture();
    let mut entered = false;
    std::fs::write(&f.source, SOURCE.replace("return c;", "return 'z';")).unwrap();
    let result = f.environment.with_planning_queries(|_| {
        entered = true;
        Ok(())
    });
    assert!(result.is_err());
    assert!(!entered);
    std::fs::write(&f.source, SOURCE).unwrap();
    let release = std::fs::read(&f.release).unwrap();
    for callback_error in [false, true] {
        let result = f.environment.with_planning_queries(|queries| {
            let parsed = queries.raw_unit(&f.source)?;
            let site = call(&parsed.original_syntax);
            std::fs::write(&f.release, b"changed captured JDK release").unwrap();
            // Snapshot semantics are deliberate; no accepted owned output may
            // cross the mandatory postcheck after the file changes.
            assert!(
                queries
                    .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                    .is_some()
            );
            assert!(
                f.environment
                    .method_selection(&f.source, site.executable_context(), site)
                    .is_err()
            );
            if callback_error {
                Err("original callback failure".into())
            } else {
                Ok(17)
            }
        });
        let error = result.unwrap_err();
        assert!(error.contains("postbookend"));
        if callback_error {
            assert!(error.contains("original callback failure"));
        }
        std::fs::write(&f.release, &release).unwrap();
    }
    f.environment.validate_unchanged().unwrap();
}

#[test]
fn planning_queries_keep_v2_decoding_manifest_and_alias_bookends() {
    let f = fixture_with_encoding(SourceEncoding::Iso8859_1);
    assert!(std::fs::read_to_string(&f.source).is_err());
    let original_manifest = std::fs::read(&f.manifest).unwrap();
    let result = f.environment.with_planning_queries(|queries| {
        let parsed = queries.raw_unit(&f.source)?;
        assert_eq!(parsed.original_syntax.unit.as_ref(), SOURCE);
        std::fs::write(&f.manifest, b"changed encoding manifest").unwrap();
        assert_eq!(
            queries.raw_unit(&f.source)?.original_syntax,
            parsed.original_syntax
        );
        Ok(())
    });
    assert!(result.unwrap_err().contains("postbookend"));
    std::fs::write(&f.manifest, &original_manifest).unwrap();
    let raw = std::fs::read(&f.source).unwrap();
    let other = f.source.with_file_name("Other.java");
    std::fs::write(&other, raw).unwrap();
    let result = f
        .environment
        .with_planning_queries(|_| -> Result<(), String> {
            std::fs::remove_file(&f.alias).unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(&other, &f.alias).unwrap();
            Err("keep the source failure too".into())
        });
    let error = result.unwrap_err();
    assert!(error.contains("postbookend"));
    assert!(error.contains("keep the source failure too"));
    std::fs::remove_file(&f.alias).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&f.source, &f.alias).unwrap();
    f.environment.validate_unchanged().unwrap();
}
