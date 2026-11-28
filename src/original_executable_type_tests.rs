use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"package owned;
class LiteralOwner {
  Class<?> type=String.class;
  Class<?> array=String[].class;
  Class<?> local=LiteralOwner.class;
  Class<?> nothing=void.class;
  Class<?> primitive=int[].class;
}
interface ConverterLike {
  java.util.function.Function<String,String> DEFAULT=s -> s.trim();
  Class<?> TYPE=String.class;
}
@interface Mark { Class<?> TYPE=String.class; }
enum Mode { ONE; Class<?> token=String.class; }
"#;
#[test]
fn interface_annotation_enum_fields_have_exact_original_contexts() {
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let index = &parsed.original_syntax;
    for owner in ["ConverterLike", "Mark", "Mode"] {
        assert!(index.executable_contexts().iter().any(|c|matches!(c,OriginalExecutableContext::FieldInitializer{field,..} if field.lexical_owners.iter().any(|s|s.contains(&format!(":{owner}@"))))),"owner {owner}");
    }
    let trim = index
        .call_sites()
        .iter()
        .find(|s| s.original_name() == "trim")
        .unwrap();
    assert!(
        matches!(trim.executable_context(),OriginalExecutableContext::FieldInitializer{field,..} if field.original_name()=="DEFAULT")
    );
    assert!(index.executable_type_sites().len() >= 8);
}
#[test]
fn owned_field_rhs_class_literal_requires_exact_field_and_genuine_type_site() {
    let w = std::env::temp_dir().join(format!(
        "original-executable-type-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&w).unwrap();
    let source = w.join("LiteralOwner.java");
    std::fs::write(&source, SOURCE).unwrap();
    let env = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        source_files: vec![source.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: w.join("analysis"),
    })
    .unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    let index = &parsed.original_syntax;
    for (field_name, expected) in [
        ("type", "Ljava/lang/String;"),
        ("array", "[Ljava/lang/String;"),
        ("local", "Lowned/LiteralOwner;"),
        ("nothing", "V"),
        ("primitive", "[I"),
    ] {
        let field = parsed.program.types[0]
            .members
            .iter()
            .find_map(|m| match m {
                Member::Field(f) if f.name == field_name => Some(f),
                _ => None,
            })
            .unwrap();
        let context=index.executable_contexts().iter().find(|c|matches!(c,OriginalExecutableContext::FieldInitializer{field:id,..} if id.original_name()==field_name)).unwrap();
        let selected = env
            .field_rhs_class_literal_selection(&source, context, field)
            .unwrap()
            .unwrap();
        assert_eq!(selected.erasure_descriptor(), expected);
        assert_eq!(selected.original_site().executable_context(), context);
        let mut changed = field.clone();
        changed.initializer = Some(Expr::ClassLiteral(
            crate::java_ir::JavaType::Primitive(crate::java_ir::PrimitiveType::Int),
            Default::default(),
        ));
        assert!(
            env.field_rhs_class_literal_selection(&source, context, &changed)
                .unwrap()
                .is_none()
        );
        let mut moved = field.clone();
        moved.name = "other".into();
        assert!(
            env.field_rhs_class_literal_selection(&source, context, &moved)
                .unwrap()
                .is_none()
        );
    }
    let type_field = parsed.program.types[0]
        .members
        .iter()
        .find_map(|m| match m {
            Member::Field(f) if f.name == "type" => Some(f),
            _ => None,
        })
        .unwrap();
    let context=index.executable_contexts().iter().find(|c|matches!(c,OriginalExecutableContext::FieldInitializer{field,..} if field.original_name()=="type")).unwrap();
    let mut duplicate = env.clone();
    let row = duplicate
        .executable_type_rows
        .iter()
        .find(|r| r.context.as_ref() == Some(context))
        .unwrap()
        .clone();
    duplicate.executable_type_rows.push(row);
    assert!(
        duplicate
            .field_rhs_class_literal_selection(&source, context, type_field)
            .unwrap_err()
            .contains("ambiguous")
    );
    let lines = env
        .observations
        .lines()
        .filter(|s| s.starts_with("EXECUTABLE_TYPE_V1\t"))
        .map(|line| {
            line.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert!(lines.len() >= 8);
    let mut units = BTreeMap::new();
    for at in [1, 2, 4, 10, 11, 13, 14, 16, 17, 20, 21] {
        let mut malformed = lines[0].clone();
        malformed[at] = "broken".into();
        assert!(
            parse_observation(&malformed, &env.sources, &mut units).is_err(),
            "column {at}"
        );
    }
    let trim = index
        .call_sites()
        .iter()
        .find(|s| s.original_name() == "trim")
        .unwrap();
    assert!(
        env.method_selection(&source, trim.executable_context(), trim)
            .unwrap()
            .is_some()
    );
    std::fs::remove_dir_all(w).unwrap();
}

#[test]
fn literal_type_origin_is_native_and_jvm_exact_and_sticky_across_foreign_reattachment() {
    let source = "class P { Class<?> a=String.class; Class<?> b=String.class; }";
    let native = crate::parser::parse_java_source(source);
    let jvm = crate::parser::parse_java_source_for_jvm(source);
    let origins = |parsed: &crate::parser::ParsedProgram| {
        parsed.program.types[0]
            .members
            .iter()
            .filter_map(|member| match member {
                Member::Field(field) => match &field.initializer {
                    Some(Expr::ClassLiteral(_, origin)) => Some(origin.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(!native.original_syntax.captures_value_origins());
    assert!(jvm.original_syntax.captures_value_origins());
    assert_eq!(origins(&native), origins(&jvm));
    let captured = origins(&jvm);
    assert_eq!(captured.len(), 2);
    assert!(
        captured
            .iter()
            .all(|origin| origin.original_site().is_some())
    );
    assert_ne!(captured[0].original_site(), captured[1].original_site());
    let mut cloned = captured[0].clone();
    cloned.attach(&jvm.original_syntax);
    assert_eq!(cloned, captured[0]);
    let foreign = crate::parser::parse_java_source_for_jvm(&source.replace("class P", "class Q"));
    cloned.attach(&foreign.original_syntax);
    assert!(cloned.original_site().is_none());
    cloned.attach(&jvm.original_syntax);
    assert!(
        cloned.original_site().is_none(),
        "foreign rebinding cannot be repaired into authority"
    );
    let mut synthetic = crate::original_java_authority::ClassLiteralExprOrigin::default();
    synthetic.attach(&jvm.original_syntax);
    assert!(synthetic.original_site().is_none());

    // TYPE syntax identity does not opt native values, fields or conditional
    // expressions into the separate JVM-origin representation policy.
    let values = crate::parser::parse_java_source(
        "class P { Object x; Object read(boolean b) { return b ? x : this.x; } }",
    );
    let mut value_count = 0;
    let mut conditional_count = 0;
    crate::semantic_analysis::walk_program_exprs(&values.program, &mut |expr| {
        if let Some(origin) = expr.value_origin() {
            value_count += 1;
            assert_eq!(origin, &Default::default());
        }
        if let Expr::Ternary { origin, .. } = expr {
            conditional_count += 1;
            assert_eq!(origin, &Default::default());
        }
    });
    assert!(value_count >= 2);
    assert_eq!(conditional_count, 1);
}

#[test]
fn owned_literal_queries_cover_exact_executable_sites_without_current_field_equality() {
    const CONTEXTS: &str = r#"package owned;
import java.util.Date;
import java.net.URL;
class String {}
class LiteralContexts {
 Class<?> date=Date.class;
 Class<?> url=URL.class;
 static Class<?> field;
 LiteralContexts(){field=java.lang.String.class;}
 Class<?> method(){return Date.class;}
 Class<?> again(){return Date.class;}
 {field=java.io.File[].class;}
 static {field=String.class;}
 void use(){java.util.Collections.singletonList(Date.class);}
}
"#;
    let work = std::env::temp_dir().join(format!(
        "literal-query-contexts-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("LiteralContexts.java");
    std::fs::write(&source, CONTEXTS).unwrap();
    let env = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        source_files: vec![source.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("analysis"),
    })
    .unwrap();
    let parsed = crate::parser::parse_java_source_for_jvm(CONTEXTS);
    assert!(!parsed.diagnostics.has_errors());
    let sites = parsed.original_syntax.executable_type_sites();
    assert_eq!(sites.len(), 8);
    let spelling = |site: &OriginalExecutableTypeSiteId| {
        &CONTEXTS[site.anchor_span().start()..site.anchor_span().end()]
    };
    env.with_planning_queries(|queries| {
        for site in sites {
            let context = site.executable_context();
            let selected = queries
                .class_literal_selection(&source, context, site)?
                .unwrap();
            let expected = match spelling(site) {
                "Date.class" => "Ljava/util/Date;",
                "URL.class" => "Ljava/net/URL;",
                "java.lang.String.class" => "Ljava/lang/String;",
                "String.class" => "Lowned/String;",
                "java.io.File[].class" => "[Ljava/io/File;",
                other => panic!("unexpected original literal {other}"),
            };
            assert_eq!(selected.erasure_descriptor(), expected);
            assert_eq!(selected.original_site(), site);
        }
        assert!(
            queries
                .class_literal_selection(&source, sites[1].executable_context(), &sites[0])?
                .is_none()
        );
        Ok(())
    })
    .unwrap();
    let first = &sites[0];
    assert!(
        env.class_literal_selection(&source, first.executable_context(), first)
            .unwrap()
            .is_some()
    );
    let mut missing = env.clone();
    missing
        .executable_type_rows
        .retain(|row| row.site.as_ref() != Some(first));
    assert!(
        missing
            .class_literal_selection(&source, first.executable_context(), first)
            .unwrap()
            .is_none()
    );
    let mut duplicate = env.clone();
    let row = duplicate
        .executable_type_rows
        .iter()
        .find(|row| row.site.as_ref() == Some(first))
        .unwrap()
        .clone();
    duplicate.executable_type_rows.push(row);
    assert!(
        duplicate
            .class_literal_selection(&source, first.executable_context(), first)
            .unwrap_err()
            .contains("ambiguous")
    );
    let foreign = crate::parser::parse_java_source_for_jvm(
        &CONTEXTS.replace("LiteralContexts", "ForeignContexts"),
    );
    let foreign_site = &foreign.original_syntax.executable_type_sites()[0];
    assert!(
        env.class_literal_selection(&source, foreign_site.executable_context(), foreign_site)
            .unwrap()
            .is_none()
    );
    assert!(
        env.class_literal_selection_snapshot(&source, first.executable_context(), first, &foreign)
            .unwrap()
            .is_none()
    );
    std::fs::write(&source, format!("{CONTEXTS}\n// changed")).unwrap();
    assert!(
        env.class_literal_selection(&source, first.executable_context(), first)
            .unwrap_err()
            .contains("stale")
    );
    std::fs::remove_dir_all(work).unwrap();
}
