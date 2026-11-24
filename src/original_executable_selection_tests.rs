use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"package owned;
import java.util.*;
class Edges {
  List<String> values=new ArrayList<>();
  static String cached=String.valueOf(3);
  { values.add("instance"); }
  static { cached=String.valueOf(4); }
  static Edges effect(){ return null; }
  static int number(){return 7;}
  static <T> T identity(T value){return value;}
  String run(String text, Runnable callback){
    effect().number();
    callback.run();
    return identity(text).trim();
  }
  String parent(){return super.toString();}
  String args(){return String.format("%s", 1);}
}
"#;
fn work() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "original-executable-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&p).unwrap();
    p
}
fn rows(env: &VerifiedOriginalEnvironment) -> Vec<Vec<String>> {
    env.observations
        .lines()
        .filter_map(|line| {
            let mut cols = line.split('\t');
            (cols.next() == Some("EXECUTABLE_EDGE_V1"))
                .then(|| cols.map(decode64).collect::<Result<Vec<_>, _>>().unwrap())
        })
        .collect()
}
#[test]
fn executable_syntax_contexts_and_call_origins_cannot_rebind() {
    let parsed = crate::parser::parse_java_source(SOURCE);
    let index = &parsed.original_syntax;
    assert!(index.executable_contexts().iter().any(|c|matches!(c,OriginalExecutableContext::FieldInitializer{field,..} if field.original_name()=="values")));
    assert_eq!(
        index
            .executable_contexts()
            .iter()
            .filter(|c| matches!(c, OriginalExecutableContext::InitializerBlock { .. }))
            .count(),
        2
    );
    assert!(index.executable_contexts().iter().any(|c| matches!(
        c,
        OriginalExecutableContext::InitializerBlock {
            is_static: true,
            ..
        }
    )));
    let site = index.call_sites().first().unwrap();
    let mut origin = CallExprOrigin::parsed(site.source_span());
    origin.attach(index);
    assert_eq!(origin.original_site(), Some(site));
    let foreign = crate::parser::parse_java_source(&SOURCE.replace("return 7", "return 8"));
    origin.attach(&foreign.original_syntax);
    assert!(origin.original_site().is_none());
    origin.attach(index);
    assert!(origin.original_site().is_none());
    let mut synthetic = CallExprOrigin::default();
    synthetic.attach(index);
    assert!(synthetic.original_site().is_none());
}
#[test]
fn owned_executable_edges_keep_initializer_context_dispatch_and_declared_vs_instantiated() {
    let w = work();
    let source = w.join("Edges.java");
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
    let all = rows(&env);
    assert!(!all.is_empty());
    assert!(all.iter().all(|r| r.len() == 45));
    let mut selections = Vec::new();
    for site in index.call_sites() {
        let s = env
            .method_selection(&source, site.executable_context(), site)
            .unwrap()
            .expect("exact original method site");
        selections.push(s);
    }
    let generic = selections.iter().find(|s| s.name() == "identity").unwrap();
    assert_eq!(
        generic.declared_erasure_descriptor(),
        "(Ljava/lang/Object;)Ljava/lang/Object;"
    );
    assert_eq!(
        generic.instantiated_descriptor(),
        "(Ljava/lang/String;)Ljava/lang/String;"
    );
    assert_eq!(generic.invocation_result_descriptor(), "Ljava/lang/String;");
    assert_eq!(generic.instantiation_provenance(), "SELECT_EXECUTABLE");
    let static_expr = selections.iter().find(|s| s.name() == "number").unwrap();
    assert_eq!(static_expr.invocation_mode(), InvocationMode::Static);
    assert_eq!(static_expr.receiver_role(), ReceiverRole::Expression);
    assert!(static_expr.receiver_span().is_some());
    let interface = selections.iter().find(|s| s.name() == "run").unwrap();
    assert_eq!(interface.invocation_mode(), InvocationMode::Interface);
    let special = selections.iter().find(|s| s.name() == "toString").unwrap();
    assert_eq!(special.invocation_mode(), InvocationMode::Special);
    assert_eq!(special.receiver_role(), ReceiverRole::Super);
    assert!(
        selections
            .iter()
            .any(|s| s.declared_varargs() && s.name() == "format")
    );
    let (context,span)=index.executable_new_sites.iter().find(|(c,_)|matches!(c,OriginalExecutableContext::FieldInitializer{field,..} if field.original_name()=="values")).unwrap();
    let new = env
        .constructor_new_selection_in_context(&source, context, *span)
        .unwrap()
        .unwrap();
    assert_eq!(new.target_binary_owner(), "java.util.ArrayList");
    assert_eq!(new.declared_erasure_descriptor(), "()V");
    assert!(all.iter().any(|r| r[1] == "STATIC_INITIALIZER"));
    assert!(all.iter().any(|r| r[1] == "INSTANCE_INITIALIZER"));
    let mut units = BTreeMap::new();
    for at in [0, 1, 2, 4, 10, 11, 13, 18, 33, 34, 38, 39, 42, 43, 44] {
        let mut corrupt = all[0].clone();
        corrupt[at] = "broken".into();
        assert!(
            parse_observation(&corrupt, &env.sources, &mut units).is_err(),
            "malformed column {at}"
        );
    }
    let site = index.call_sites().first().unwrap();
    let mut ambiguous = env.clone();
    let row = ambiguous
        .executable_edges
        .iter()
        .find(|r| r.site == site.source_span() && r.edge == "METHOD")
        .unwrap()
        .clone();
    ambiguous.executable_edges.push(row);
    assert!(
        ambiguous
            .method_selection(&source, site.executable_context(), site)
            .unwrap_err()
            .contains("ambiguous")
    );
    std::fs::write(&source, SOURCE.replace("return 7", "return 8")).unwrap();
    assert!(
        env.method_selection(&source, site.executable_context(), site)
            .is_err()
    );
    std::fs::remove_dir_all(w).unwrap();
}
