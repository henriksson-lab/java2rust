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
        changed.initializer = Some(Expr::ClassLiteral(crate::java_ir::JavaType::Primitive(
            crate::java_ir::PrimitiveType::Int,
        )));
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
