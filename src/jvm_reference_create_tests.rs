use crate::{
    jvm_component, jvm_source_scaffold as scaffold, original_java_authority::*,
    source_input::SourceEncoding,
};
use std::{path::PathBuf, sync::Arc};
#[test]
fn language_factories_bind_source_members_and_require_actual_source_target_bodies() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source = repo.join("tests/fixtures/jvm_method_references/source/refprobe");
    let files = vec![source.join("RefProbe.java"), source.join("Loader.java")];
    let root = std::env::temp_dir().join(format!(
        "reference-create-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let env = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: files.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        })
        .unwrap(),
    );
    let units = files
        .iter()
        .map(|p| scaffold::SourceUnit::read(p, SourceEncoding::Utf8).unwrap())
        .collect::<Vec<_>>();
    let headers = scaffold::plan(env.clone(), &units).unwrap();
    assert_eq!(headers.callbacks().len(), 10);
    let expected = Arc::new(
        scaffold::compile_headers(
            &headers,
            &scaffold::JavacRequest {
                jdk_home: jdk.clone(),
                workspace: root.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap(),
    );
    assert_eq!(expected.source_members().references().len(), 7);
    let request = jvm_component::Request {
        source_files: files,
        jdk_home: jdk,
        workspace: root.join("component"),
        canonical_owner: "refprobe.RefProbe".into(),
        methods: vec![],
    };
    let ids = headers
        .callbacks()
        .iter()
        .map(|s| s.id())
        .collect::<Vec<_>>();
    let all = jvm_component::compile_selected_callbacks(&request, env.clone(), expected.clone(), &ids).unwrap();
    assert!(all.unbound_callbacks.is_empty());
    assert!(all.rust.contains("__jvm_reference_receiver"));
    let add = headers
        .callbacks()
        .iter()
        .find(|s| {
            s.declaration()
                .is_some_and(|id| id.original_name() == "add")
        })
        .unwrap()
        .id();
    let incomplete = ids.into_iter().filter(|id| *id != add).collect::<Vec<_>>();
    let error = jvm_component::compile_selected_callbacks(&request, env.clone(), expected.clone(), &incomplete)
        .err()
        .expect("Source reference cannot omit its Rust algorithm");
    assert!(
        error.contains("requires its complete original Rust callback"),
        "{error}"
    );
    std::fs::remove_dir_all(root).unwrap();
}
