use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"class VarargProof {
 static <T>T id(Object value){return (T)value;}
 static String first(){return "a";}
 static String second(){return "b";}
 static String both(){return String.format("%s/%s",first(),second());}
 static String erased(Object value){return String.format("%s",VarargProof.<String>id(value));}
 static String assigned(Object value){String checked=VarargProof.<String>id(value);return checked;}
 static void sink(String format,Object... values){}
 static void voidUse(){sink("%s",first());}
 static int count(Object... values){return values.length;}
 static int primitiveUse(){return count(second());}
 static Object local(){class Local {String render(){return String.format("%s",String.valueOf(1));}}return new Local();}
 static String explicit(Object value){return String.format("%s",(String)VarargProof.<String>id(value));}
}"#;
struct Fixture {
    work: PathBuf,
    environment: VerifiedOriginalEnvironment,
}
impl Fixture {
    fn new() -> Self {
        let work = std::env::temp_dir().join(format!(
            "owned-vararg-consumers-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&work).unwrap();
        let source = work.join("VarargProof.java");
        std::fs::write(&source, SOURCE).unwrap();
        let environment = VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA2RUST_JVM_JDK")
                .or_else(|| std::env::var_os("JAVA_HOME"))
                .map(PathBuf::from)
                .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files: vec![source],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap();
        Self { work, environment }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.work).unwrap();
    }
}
#[test]
fn original_expanded_tail_consumers_keep_actual_no_check_and_assignment_cast_distinct() {
    let f = Fixture::new();
    validate(&f.environment).unwrap();
    let epoch = f.environment.result_uses.as_ref().unwrap();
    assert_eq!(epoch.vararg_consumers.len(), 5);
    let mut originals = Vec::new();
    for sidecar in &epoch.vararg_consumers {
        assert!(matches!(
            sidecar.outer.original_name(),
            "format" | "sink" | "count"
        ));
        assert_eq!(
            sidecar.fixed,
            usize::from(sidecar.outer.original_name() != "count")
        );
        assert_eq!(sidecar.array, "[Ljava/lang/Object;");
        let row = epoch
            .rows
            .iter()
            .find(|row| sidecar.matches_result(row))
            .unwrap();
        assert_eq!(row.kind, Some(ResultUseKind::NoCheck));
        assert!(row.targets.is_empty());
        originals.push((
            sidecar
                .child
                .site
                .as_ref()
                .unwrap()
                .original_name()
                .to_owned(),
            sidecar.argument_index,
        ));
    }
    assert!(originals.contains(&("first".into(), 1)));
    assert!(originals.contains(&("second".into(), 2)));
    assert!(originals.contains(&("id".into(), 1)));
    let local = epoch
        .rows
        .iter()
        .find(|row| row.name == "valueOf" && row.expected_event_owner.contains("Local"))
        .unwrap();
    assert!(
        local.kind.is_none() && !local.vararg_consumer,
        "unrepresented callers remain explicit frontiers, not epoch failures or positive consumers"
    );
    let assigned=epoch.rows.iter().find(|row|row.name=="id"&&row.context.as_ref().is_some_and(|c|matches!(c,OriginalExecutableContext::NamedCallable(id)if id.original_name()=="assigned"))).unwrap();
    assert_eq!(assigned.kind, Some(ResultUseKind::ReferenceTape));
    assert_eq!(
        assigned.targets.last().unwrap().descriptor(),
        "Ljava/lang/String;"
    );
    assert!(!assigned.vararg_consumer);
    let explicit=epoch.rows.iter().find(|row|row.name=="id"&&row.context.as_ref().is_some_and(|c|matches!(c,OriginalExecutableContext::NamedCallable(id)if id.original_name()=="explicit"))).unwrap();
    assert!(
        !explicit.vararg_consumer,
        "an original explicit cast remains its own original consumer"
    );
}
#[test]
fn expanded_consumer_sidecars_reject_missing_tags_wrong_layout_and_foreign_argument_identity() {
    let f = Fixture::new();
    let epoch = f.environment.result_uses.as_ref().unwrap();
    let selected = &epoch.vararg_consumers[0];
    let encoded = f
        .environment
        .observations()
        .lines()
        .find(|line| line.starts_with("RESULT_USE_VARARG_CONSUMER_V1\t"))
        .unwrap();
    let fields = encoded
        .split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    parse(&fields, &f.environment.sources, &mut BTreeMap::new()).unwrap();
    for (column, value) in [
        (26, "999"),
        (27, "999"),
        (28, "Ljava/lang/Object;"),
        (29, "unknown proof"),
    ] {
        let mut altered = fields.clone();
        altered[column] = value.into();
        assert!(
            parse(&altered, &f.environment.sources, &mut BTreeMap::new()).is_err(),
            "column{column}"
        );
    }
    for mode in [
        "missing",
        "tag",
        "layout",
        "array",
        "outer",
        "outer_repeat",
        "outer_owner",
    ] {
        let mut changed = f.environment.clone();
        let epoch = changed.result_uses.as_mut().unwrap();
        match mode {
            "missing" => {
                epoch.vararg_consumers.remove(0);
            }
            "tag" => {
                let child = epoch
                    .rows
                    .iter_mut()
                    .find(|row| selected.matches_result(row))
                    .unwrap();
                child.vararg_consumer = false;
            }
            "layout" => epoch.vararg_consumers[0].fixed += 1,
            "array" => epoch.vararg_consumers[0].array = "[Ljava/lang/String;".into(),
            "outer" => {
                epoch.vararg_consumers[0].outer = selected.child.site.as_ref().unwrap().clone()
            }
            "outer_repeat" => {
                let outer = epoch
                    .rows
                    .iter_mut()
                    .find(|row| row.site.as_ref() == Some(&selected.outer))
                    .unwrap();
                outer.observations = 2;
            }
            "outer_owner" => {
                let outer = epoch
                    .rows
                    .iter_mut()
                    .find(|row| row.site.as_ref() == Some(&selected.outer))
                    .unwrap();
                outer.observed_event_owner = "foreign.GeneratedOwner".into();
                outer.kind = None;
                outer.observed_positive = false;
                outer.reason = "PRIMITIVE_RESULT_NOT_SUPPORTED".into();
            }
            _ => unreachable!(),
        }
        assert!(validate(&changed).is_err(), "{mode}");
    }
    // Simulate the parser's deliberate unsupported-logical-graph tier on a real
    // observed site. Its structural GEN sidecar is diagnostic, never NoCheck.
    let mut unsupported = f.environment.clone();
    let epoch = unsupported.result_uses.as_mut().unwrap();
    let child = epoch
        .rows
        .iter_mut()
        .find(|row| selected.matches_result(row))
        .unwrap();
    child.logical_graph = None;
    child.kind = None;
    child.reason = "UNSUPPORTED_LOGICAL_RESULT_GRAPH".into();
    epoch.vararg_consumers[0].prefix[17] = "UNREPRESENTABLE_GRAPH_FOR_NEGATIVE_TEST".into();
    validate(&unsupported).unwrap();
    let context = selected.child.context.as_ref().unwrap();
    let site = selected.child.site.as_ref().unwrap();
    let selection = unsupported
        .method_selection_snapshot(&selected.child.source, context, site)
        .unwrap()
        .unwrap();
    assert!(
        unsupported
            .result_use_for_selected_snapshot(&selected.child.source, context, site, selection)
            .is_err()
    );
}
