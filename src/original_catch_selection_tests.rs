use super::*;
use crate::java_ir::{Member, Stmt};
const SOURCE: &str = r#"public class CatchProbe {
 static void fail() throws java.io.IOException,java.sql.SQLException {}
 static int singleton(){try{fail();return 1;}catch(java.io.IOException e){return 2;}catch(java.sql.SQLException e){return 3;}}
 static int multi(){try{fail();return 1;}catch(java.io.IOException|java.sql.SQLException e){return 2;}}
 static int nested(){try{try{throw new IllegalArgumentException();}catch(IllegalArgumentException e){throw e;}}catch(IllegalArgumentException e){return 3;}}
}"#;
fn origins(parsed: &crate::parser::ParsedProgram) -> Vec<CatchClauseOrigin> {
    fn visit(block: &crate::java_ir::Block, out: &mut Vec<CatchClauseOrigin>) {
        for stmt in &block.statements {
            if let Stmt::Try { body, catches, .. } = stmt {
                visit(body, out);
                for catch in catches {
                    out.push(catch.origin.clone());
                    visit(&catch.body, out);
                }
            }
        }
    }
    let mut out = vec![];
    for member in &parsed.program.types[0].members {
        if let Member::Method(method) = member {
            if let Some(body) = &method.body {
                visit(body, &mut out);
            }
        }
    }
    out
}
#[test]
fn catch_origins_are_policy_scoped_distinct_and_sticky() {
    let native = crate::parser::parse_java_source(SOURCE);
    let parsed = crate::parser::parse_java_source_for_jvm(SOURCE);
    assert!(!native.diagnostics.has_errors());
    assert!(!parsed.diagnostics.has_errors());
    assert!(origins(&native).iter().all(|o| o.original_site().is_none()));
    let origins = origins(&parsed);
    assert_eq!(origins.len(), 5);
    assert!(origins.iter().all(|o| o.original_site().is_some()));
    assert_ne!(origins[3].original_site(), origins[4].original_site());
    let mut origin = origins[3].clone();
    origin.attach(&parsed.original_syntax);
    assert_eq!(origin, origins[3]);
    let foreign =
        crate::parser::parse_java_source_for_jvm(&SOURCE.replace("CatchProbe", "OtherProbe"));
    origin.attach(&foreign.original_syntax);
    assert!(origin.original_site().is_none());
    origin.attach(&parsed.original_syntax);
    assert!(origin.original_site().is_none());
    assert_eq!(
        parsed.original_syntax.catch_sites()[2]
            .alternative_spans()
            .len(),
        2
    );
}
#[test]
fn owned_catch_epoch_proves_ordered_throwable_types_and_rejects_missing_foreign_and_tampered_rows()
{
    let work = std::env::temp_dir().join(format!(
        "owned-catches-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("CatchProbe.java");
    std::fs::write(&source, SOURCE).unwrap();
    // Rust raw string intentionally retains Java's source escape.
    let unicode_source = work.join("CatchUnicode.java");
    let unicode_text = r#"class CatchUnicode { static int f(){try{throw new IllegalArgumentException();}catch(IllegalArgumentException \u0065){return 4;}} }"#;
    assert!(unicode_text.contains(r"\u0065"));
    std::fs::write(&unicode_source, unicode_text).unwrap();
    let request = OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        source_files: vec![source.clone(), unicode_source.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("jvm"),
    };
    let mut legacy = request.clone();
    legacy.workspace = work.join("legacy");
    let legacy = VerifiedOriginalEnvironment::analyze(&legacy).unwrap();
    assert!(!legacy.has_catch_epoch());
    assert!(!legacy.observations().contains("CATCH_EPOCH"));
    let environment = VerifiedOriginalEnvironment::analyze_jvm(&request).unwrap();
    assert!(environment.has_catch_epoch());
    let unicode_rows = environment
        .catch_selections
        .as_ref()
        .unwrap()
        .iter()
        .filter(|row| row.source == unicode_source)
        .collect::<Vec<_>>();
    assert_eq!(unicode_rows.len(), 1);
    assert!(!unicode_rows[0].supported);
    assert_eq!(unicode_rows[0].parameter_name, "e");
    assert!(unicode_rows[0].frontier.contains("unicode-escaped"));
    let raw_unicode = crate::parser::parse_java_source_for_jvm(unicode_text);
    if let Some(site) = raw_unicode.original_syntax.catch_sites().first() {
        assert_eq!(unicode_rows[0].site.as_ref(), Some(site));
        assert!(
            environment
                .catch_selection(&unicode_source, site.executable_context(), site)
                .is_err()
        );
    }
    let parsed = crate::parser::parse_java_source_for_jvm(SOURCE);
    let sites = parsed.original_syntax.catch_sites();
    assert_eq!(sites.len(), 5);
    environment
        .with_planning_queries(|queries| {
            for site in sites {
                let selected = queries
                    .catch_selection(&source, site.executable_context(), site)?
                    .expect("genuine catch");
                assert_eq!(selected.original_site(), site);
                assert_eq!(selected.parameter_name(), "e");
                assert_eq!(selected.declaration_kind(), "EXCEPTION_PARAMETER");
                assert_eq!(
                    selected.alternatives().len(),
                    site.alternative_spans().len()
                );
            }
            assert!(
                queries
                    .catch_selection(&source, sites[0].executable_context(), &sites[2])?
                    .is_none()
            );
            Ok(())
        })
        .unwrap();
    let multi = environment
        .catch_selection(&source, sites[2].executable_context(), &sites[2])
        .unwrap()
        .unwrap();
    assert_eq!(
        multi.alternatives()[0].descriptor(),
        "Ljava/io/IOException;"
    );
    assert_eq!(
        multi.alternatives()[1].descriptor(),
        "Ljava/sql/SQLException;"
    );
    let foreign =
        crate::parser::parse_java_source_for_jvm(&SOURCE.replace("CatchProbe", "OtherProbe"));
    let site = &foreign.original_syntax.catch_sites()[0];
    assert!(
        environment
            .catch_selection(&source, site.executable_context(), site)
            .unwrap()
            .is_none()
    );
    let (_, tail) = result_use::split_observations(environment.observations()).unwrap();
    let line = tail
        .lines()
        .find(|line| line.starts_with("CATCH_SELECTION_V1\t"))
        .unwrap();
    let fields = line
        .split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    for index in [19usize, 20, 25, 26, 28] {
        let mut bad = fields.clone();
        bad[index] = "not-the-original-proof".into();
        assert!(
            parse_row(&bad, &environment.sources, &mut BTreeMap::new()).is_err(),
            "field {index}"
        );
    }
    let missing = tail
        .lines()
        .filter(|row| !row.starts_with("CATCH_SELECTION_V1\t"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(parse_epoch(&missing, &environment.sources, &mut BTreeMap::new()).is_err());
    let duplicate = tail.replacen("CATCH_EPOCH_V1", &format!("{line}\nCATCH_EPOCH_V1"), 1);
    assert!(parse_epoch(&duplicate, &environment.sources, &mut BTreeMap::new()).is_err());
    let source_original = std::fs::read(&source).unwrap();
    std::fs::write(&source, format!("{SOURCE}\n")).unwrap();
    assert!(
        environment
            .catch_selection(&source, sites[0].executable_context(), &sites[0])
            .is_err()
    );
    std::fs::write(&source, source_original).unwrap();
    std::fs::remove_dir_all(work).unwrap();
}
