use super::*;
use crate::java_ir::{Expr, Member, Stmt};
use std::time::{SystemTime, UNIX_EPOCH};

const SOURCE: &str = r#"package owned;
// Original UTF16 offsets differ from parser UTF8 offsets: 😀
class Host$Shell {
    private static class Box$Part {
        private <T extends Number> Box$Part(T number, String[] labels) {}
    }
    Host$Shell() { this(1); }
    Host$Shell(int number) {}
    Host$Shell(String text) { super(); }
    static Box$Part make() { return new Box$Part(1, new String[0]); }
    static Empty$Tail makeDefault() { return new Empty$Tail(); }
}
class Empty$Tail {}
"#;

fn workspace(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "original-constructor-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&path).unwrap();
    path
}
fn caller_id(parsed: &crate::parser::ParsedProgram, name: &str) -> OriginalDeclarationId {
    let owner = &parsed.program.types[0];
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap();
    parsed
        .original_syntax
        .named_declaration_at(method.span, "method_declaration")
        .unwrap()
        .clone()
}
fn new_site(parsed: &crate::parser::ParsedProgram, name: &str) -> Span {
    let method = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap();
    let Stmt::Return(Some(Expr::New { origin, .. })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual original new")
    };
    origin.source_span().unwrap()
}
fn decoded_rows(environment: &VerifiedOriginalEnvironment) -> Vec<Vec<String>> {
    environment
        .observations
        .lines()
        .filter_map(|line| {
            let mut columns = line.split('\t');
            (columns.next() == Some("CONSTRUCTOR_EDGE_V1")).then(|| {
                columns
                    .map(decode64)
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap()
            })
        })
        .collect()
}

#[test]
fn owned_javac_edges_keep_declared_erasure_private_nests_and_implicit_anchors() {
    let work = workspace("owned");
    let source = work.join("Host$Shell.java");
    std::fs::write(&source, SOURCE).unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let environment = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: jdk.clone(),
        source_files: vec![source.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("analysis"),
    })
    .unwrap();
    environment.validate_jdk_home(&jdk).unwrap();
    let wrong_jdk = work.join("other-jdk");
    std::fs::create_dir_all(wrong_jdk.join("bin")).unwrap();
    std::fs::write(wrong_jdk.join("bin/java"), b"unselected compiler world").unwrap();
    assert!(
        environment
            .validate_jdk_home(&wrong_jdk)
            .unwrap_err()
            .contains("not selected")
    );
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(decoded_rows(&environment).iter().all(|row| row.len() == 32));
    assert!(
        environment
            .observations
            .lines()
            .any(|line| line.starts_with("BIND\t")),
        "existing protocol retained"
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let owner = &parsed.program.types[0];
    let owner_id = parsed
        .original_syntax
        .named_type_declaration_at(owner.span)
        .unwrap();
    let constructors = owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .collect::<Vec<_>>();
    let ids = constructors
        .iter()
        .map(|ctor| {
            parsed
                .original_syntax
                .named_declaration_at(ctor.span, "constructor_declaration")
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert!(ids.iter().all(|id| id.is_direct_constructor_of(owner_id)));
    let same = environment
        .constructor_chain_selection(&source, ids[0], ConstructorEdgeKind::This)
        .unwrap()
        .unwrap();
    assert_eq!(same.declared_erasure_descriptor(), "(I)V");
    assert_eq!(
        same.target_origin(),
        ConstructorTargetOrigin::SourceDeclared
    );
    assert_eq!(same.target_source_declaration(), Some(ids[1]));
    assert_eq!(same.target_source_owner(), Some(owner_id));
    assert!(same.original_site().is_some());
    let implicit = environment
        .constructor_chain_selection(&source, ids[1], ConstructorEdgeKind::ImplicitSuper)
        .unwrap()
        .unwrap();
    assert_eq!(implicit.target_binary_owner(), "java.lang.Object");
    assert_eq!(implicit.target_module(), "java.base");
    assert_eq!(implicit.declared_erasure_descriptor(), "()V");
    assert_eq!(implicit.target_origin(), ConstructorTargetOrigin::Class);
    assert!(implicit.target_source_declaration().is_none() && implicit.original_site().is_none());
    let explicit = environment
        .constructor_chain_selection(&source, ids[2], ConstructorEdgeKind::Super)
        .unwrap()
        .unwrap();
    assert_eq!(explicit.target_binary_owner(), "java.lang.Object");
    assert!(explicit.original_site().is_some());
    assert!(
        environment
            .constructor_chain_selection(&source, ids[2], ConstructorEdgeKind::ImplicitSuper)
            .unwrap()
            .is_none()
    );
    let method = caller_id(&parsed, "make");
    let selection = environment
        .constructor_new_selection(&source, &method, new_site(&parsed, "make"))
        .unwrap()
        .unwrap();
    assert_eq!(selection.target_binary_owner(), "owned.Host$Shell$Box$Part");
    assert_eq!(
        selection.declared_erasure_descriptor(),
        "(Ljava/lang/Number;[Ljava/lang/String;)V",
        "declared bound erasure is independent of Integer argument/inference"
    );
    assert_eq!(selection.modifiers(), &["PRIVATE".to_string()]);
    assert!(
        selection
            .owner_modifiers()
            .iter()
            .any(|modifier| modifier == "STATIC")
    );
    assert_eq!(selection.caller_nest_host(), "owned.Host$Shell");
    assert_eq!(selection.target_nest_host(), "owned.Host$Shell");
    assert_eq!(selection.target_nesting(), "MEMBER");
    assert!(
        selection
            .target_source_declaration()
            .unwrap()
            .is_direct_constructor_of(selection.target_source_owner().unwrap())
    );
    let default = environment
        .constructor_new_selection(
            &source,
            &caller_id(&parsed, "makeDefault"),
            new_site(&parsed, "makeDefault"),
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        default.target_origin(),
        ConstructorTargetOrigin::SourceImplicitDefault
    );
    assert!(
        default.target_source_declaration().is_none(),
        "no fabricated original default constructor"
    );
    assert!(
        !environment
            .constructor_edges
            .iter()
            .any(|row| row.caller_binary == "owned.Empty$Tail"),
        "generated default caller has no original callable ID"
    );

    // A duplicate observation cannot select the first matching original edge.
    let mut ambiguous = environment.clone();
    let row = ambiguous
        .constructor_edges
        .iter()
        .find(|row| row.caller.as_ref() == Some(ids[0]) && row.kind == ConstructorEdgeKind::This)
        .unwrap()
        .clone();
    ambiguous.constructor_edges.push(row);
    assert!(
        ambiguous
            .constructor_chain_selection(&source, ids[0], ConstructorEdgeKind::This)
            .is_err()
    );
    let different = crate::parser::parse_java_source(&SOURCE.replace("this(1)", "this(2)"));
    let changed = different.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .unwrap();
    let changed_id = different
        .original_syntax
        .named_declaration_at(changed.span, "constructor_declaration")
        .unwrap();
    assert!(
        environment
            .constructor_chain_selection(&source, changed_id, ConstructorEdgeKind::This)
            .unwrap()
            .is_none()
    );
    std::fs::write(&source, SOURCE.replace("this(1)", "this(2)")).unwrap();
    assert!(
        environment
            .constructor_chain_selection(&source, ids[0], ConstructorEdgeKind::This)
            .is_err(),
        "input bytes stale"
    );
    std::fs::write(&source, SOURCE).unwrap();
    environment.validate_unchanged().unwrap();
    std::fs::remove_dir_all(work).unwrap();
}

#[test]
fn malformed_constructor_records_reject_descriptors_spans_origins_and_implicit_sites() {
    // Parser-only rejection data cannot create an owned execution witness.
    let work = workspace("malformed");
    let path = work.join("Host$Shell.java");
    std::fs::write(&path, SOURCE).unwrap();
    let path = path.canonicalize().unwrap();
    let sources = BTreeMap::from([(path.clone(), SOURCE.to_string())]);
    let parsed = crate::parser::parse_java_source(SOURCE);
    let owner = &parsed.program.types[0];
    let ctor = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(ctor) if ctor.params.len() == 1 => Some(ctor),
            _ => None,
        })
        .unwrap();
    let u16pos = |position| SOURCE[..position].encode_utf16().count().to_string();
    let slice = |span: Span| SOURCE[span.start()..span.end()].to_string();
    let mut row = vec![String::new(); 32];
    row[0] = format!("file://{}", path.display());
    row[1] = "CONSTRUCTOR".into();
    row[2] = u16pos(ctor.span.start());
    row[3] = u16pos(ctor.span.end());
    row[4] = slice(ctor.span);
    row[5] = "owned.Host$Shell".into();
    row[6] = u16pos(owner.span.start());
    row[7] = u16pos(owner.span.end());
    row[8] = slice(owner.span);
    row[9] = "IMPLICIT_SUPER".into();
    row[13] = "java.lang.Object".into();
    row[14] = "java.base".into();
    row[15] = "CLASS".into();
    row[16] = "()V".into();
    row[17] = "PUBLIC".into();
    row[18] = "PUBLIC".into();
    row[26] = "owned".into();
    row[28] = "owned.Host$Shell".into();
    row[29] = "java.lang.Object".into();
    row[30] = "TOP_LEVEL".into();
    row[31] = "DECLARED_ERASURE".into();
    assert!(parse_observation(false, &row, &sources, &mut BTreeMap::new()).is_ok());
    for (column, value) in [
        (16, "(Ljava.lang.String;)V"),
        (16, "(V)V"),
        (16, "()I"),
        (16, "(Ljava/lang/String)V"),
        (9, "GUESSED_SUPER"),
        (10, "0"),
        (4, "changed caller"),
        (5, "other.Host$Shell"),
        (28, "owned.Host"),
        (15, "SOURCE_DECLARED"),
        (17, "PRIVATE,PUBLIC"),
        (18, "PUBLIC,PUBLIC"),
        (31, "PHYSICAL_GUESSED"),
    ] {
        let mut malformed = row.clone();
        malformed[column] = value.into();
        assert!(
            parse_observation(false, &malformed, &sources, &mut BTreeMap::new()).is_err(),
            "column {column}: {value}"
        );
    }
    let mut missing = row;
    missing.pop();
    assert!(parse_observation(false, &missing, &sources, &mut BTreeMap::new()).is_err());
    std::fs::remove_dir_all(work).unwrap();
}
