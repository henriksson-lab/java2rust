//! Whole-manifest diagnostic inspection; no Rust build or behavioral acceptance.
use crate::{
    jvm_component::{JvmAuditRequest, audit},
    source_input::{LoadedSourcePlan, SourceEncoding},
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

fn work(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "jvm-audit-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&path).unwrap();
    path
}
fn header_ids(path: &Path, ids: &mut BTreeSet<u32>) {
    for entry in std::fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            header_ids(&path, ids);
        } else if path.extension().and_then(|s| s.to_str()) == Some("java") {
            // These are retained compiler-generated UTF-8 headers, not decoded original sources.
            let header = std::fs::read_to_string(&path).unwrap();
            for tail in header
                .split("java2rust.generated.SourceBridge.invoke(")
                .skip(1)
            {
                ids.insert(tail.split(',').next().unwrap().trim().parse().unwrap());
            }
        }
    }
}

#[test]
fn mixed_frontiers_keep_every_manifest_row_and_later_lowering() {
    let work = work("mixed");
    let primary = work.join("AuditProbe.java");
    let latin = work.join("Latin.java");
    std::fs::write(
        &primary,
        r#"public class AuditProbe {
 int seed = 3;
 int value;
 { value = seed; }
 static int boot = 4;
 static { boot++; }
 public AuditProbe() { this(2); }
 public AuditProbe(int x) { this(x, true); }
 public AuditProbe(int x, boolean b) { value = x; }
 public AuditProbe(boolean b) { value = b ? 1 : 2; }
 public AuditProbe(String text) { this(parse(text), true); }
 static int parse(String text) { return text.length(); }
 public int structural(int x) { try { return x; } finally { value++; } }
 public int[] array(int n) { return new int[n]; }
 public long wide(long x) { return x + 1L; }
 public int later() { return value; }
 public void fail(RuntimeException error) { throw error; }
}
"#,
    )
    .unwrap();
    std::fs::write(
        &latin,
        b"class Latin { int laterLatin() { return 5; } } // caf\xe9\n",
    )
    .unwrap();
    let manifest = work.join("codecs.json");
    std::fs::write(
        &manifest,
        serde_json::to_vec(&serde_json::json!([
            "java2rust-source-encodings",
            2,
            [
                [primary.to_str().unwrap(), "UTF-8", null],
                [latin.to_str().unwrap(), "ISO-8859-1", null]
            ]
        ]))
        .unwrap(),
    )
    .unwrap();
    let paths = vec![
        primary.canonicalize().unwrap(),
        latin.canonicalize().unwrap(),
    ];
    let inputs = Arc::new(LoadedSourcePlan::load_manifest(&manifest, &paths).unwrap());
    let jdk_home = std::env::var_os("JAVA2RUST_JVM_JDK")
        .or_else(|| std::env::var_os("JAVA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let request = JvmAuditRequest {
        source_inputs: Arc::clone(&inputs),
        source_files: paths,
        jdk_home,
        workspace: work.join("audit"),
    };
    let report = audit(&request);
    std::fs::write(
        work.join("report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    assert_eq!(
        report.status,
        "complete_with_frontiers",
        "{report:#?}\nartifacts: {}",
        work.display()
    );
    assert!(report.has_frontiers());
    assert!(report.global_diagnostics.is_empty(), "{report:#?}");
    assert!(report.final_inputs_unchanged);
    assert!(!report.whole_cli_accepted);
    assert_eq!(report.rust_compilation, "not_attempted");
    assert_eq!(report.behavioral_parity, "not_attempted");
    assert_eq!(report.sources.len(), 2);
    for source in &report.sources {
        let unit = inputs.unit(&source.path).unwrap();
        assert_eq!(source.encoding, unit.encoding().name());
        assert_eq!(source.raw_sha256, unit.raw_sha256());
    }
    assert!(report.sources.iter().any(|s| s.encoding == "ISO-8859-1"));
    assert!(report.definitions.contains_key("AuditProbe"));
    assert!(report.definitions.contains_key("Latin"));
    assert!(!report.tools.is_empty());
    let mut manifest_ids = BTreeSet::new();
    header_ids(
        &request.workspace.join("headers/sources"),
        &mut manifest_ids,
    );
    assert!(!manifest_ids.is_empty());
    let row_ids = report.rows.iter().map(|r| r.id).collect::<BTreeSet<_>>();
    assert_eq!(row_ids.len(), report.rows.len(), "duplicate report rows");
    assert_eq!(
        row_ids, manifest_ids,
        "every retained generated callback must have exactly one audit row"
    );
    for row in &report.rows {
        assert_eq!(
            row.stages
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            [
                "caller_metadata",
                "selection",
                "planning",
                "metadata",
                "binding",
                "lowering"
            ]
            .into_iter()
            .collect()
        );
        for stage in row.stages.values() {
            assert!(["ok", "frontier", "not_attempted"].contains(&stage.status.as_str()));
            if stage.status == "not_attempted" {
                assert!(
                    stage
                        .not_attempted_reason
                        .as_ref()
                        .is_some_and(|r| !r.is_empty())
                );
            }
        }
    }
    let diagnostics = report
        .rows
        .iter()
        .flat_map(|row| row.stages.values())
        .flat_map(|stage| &stage.diagnostics)
        .map(|d| d.code.as_str())
        .collect::<BTreeSet<_>>();
    for code in [
        "jvm_constructor_argument_fragment",
        "jvm_try_completion",
        "jvm_array_type",
        "jvm_callback_codec",
    ] {
        assert!(diagnostics.contains(code), "missing {code}: {report:#?}");
    }
    let later = report
        .rows
        .iter()
        .filter(|r| {
            r.original_declaration_identity
                .as_deref()
                .is_some_and(|id| {
                    id.contains("raw_name: \"later\"") && id.contains("method_declaration")
                })
        })
        .collect::<Vec<_>>();
    assert_eq!(later.len(), 1, "{report:#?}");
    assert!(
        later[0].stages.values().all(|s| s.status == "ok"),
        "later valid method must still be fully inspected: {:#?}",
        later[0]
    );
    let throwing = report
        .rows
        .iter()
        .find(|r| {
            r.original_declaration_identity
                .as_deref()
                .is_some_and(|id| id.contains("raw_name: \"fail\""))
        })
        .expect("original throw callback");
    assert!(
        throwing.stages.values().all(|s| s.status == "ok"),
        "actual Throwable check must remain inspectable structured IR: {throwing:#?}"
    );
    assert!(
        report.rows.iter().any(|r| r.kind == "FieldInitializerRhs"
            && r.callers
                .iter()
                .filter(|c| c.method_name == "<init>")
                .map(|c| c.method_descriptor.as_str())
                .collect::<BTreeSet<_>>()
                .len()
                == 2),
        "field initializer must retain both terminal constructor callers"
    );
    assert!(
        report.rows.iter().any(|r| r.kind == "InitializerStatements"
            && r.callers
                .iter()
                .filter(|c| c.method_name == "<init>")
                .map(|c| c.method_descriptor.as_str())
                .collect::<BTreeSet<_>>()
                .len()
                == 2),
        "instance initializer must retain both constructor callers"
    );
    assert!(report.rows.iter().any(|r| r.kind == "InitializerStatements"
        && r.callers.len() == 1
        && r.callers[0].method_name == "<clinit>"));
    let retained: serde_json::Value = serde_json::from_slice(
        &std::fs::read(request.workspace.join("audit-progress.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(retained, serde_json::to_value(&report).unwrap());
    inputs.validate_unchanged().unwrap();
}

#[test]
fn existing_workspace_and_stale_inputs_fail_without_forged_rows_or_overwrite() {
    let work = work("failures");
    let source = work.join("Probe.java");
    std::fs::write(&source, "class Probe { int later() { return 3; } }").unwrap();
    let paths = vec![source.canonicalize().unwrap()];
    let inputs = Arc::new(LoadedSourcePlan::load_uniform(&paths, SourceEncoding::Utf8).unwrap());
    let existing = work.join("existing");
    std::fs::create_dir(&existing).unwrap();
    let sentinel = existing.join("audit-progress.json");
    std::fs::write(&sentinel, b"must not overwrite").unwrap();
    let mut request = JvmAuditRequest {
        source_inputs: inputs,
        source_files: paths,
        jdk_home: work.join("must-not-launch-jdk"),
        workspace: existing.clone(),
    };
    let report = audit(&request);
    assert_eq!(report.status, "global_failure");
    assert!(report.has_frontiers());
    assert!(report.rows.is_empty());
    assert!(!report.global_diagnostics.is_empty());
    assert_eq!(std::fs::read(&sentinel).unwrap(), b"must not overwrite");
    assert_eq!(std::fs::read_dir(&existing).unwrap().count(), 1);
    std::fs::write(source, "class Probe { int later() { return 4; } }").unwrap();
    request.workspace = work.join("stale");
    let stale = audit(&request);
    assert_eq!(stale.status, "global_failure");
    assert!(stale.has_frontiers());
    assert!(stale.rows.is_empty());
    assert!(stale.definitions.is_empty());
    assert!(stale.tools.is_empty());
    assert!(!stale.final_inputs_unchanged);
    assert!(
        stale
            .global_diagnostics
            .iter()
            .any(|d| d.code == "jvm_audit_input_bookend")
    );
    assert!(
        !request.workspace.join("owned-original").exists(),
        "stale inputs must fail before original analysis"
    );
    assert!(request.workspace.join("audit-progress.json").is_file());
}
