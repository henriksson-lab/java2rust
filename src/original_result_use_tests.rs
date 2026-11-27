use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

const SOURCE: &str = r#"package resultuse;
class Probe {
 @SuppressWarnings("unchecked") static <T>T get(Object value){return (T)value;}
 static Object wide(Object value){return Probe.<String>get(value);}
 static java.io.Serializable serial(Object value){return Probe.<String>get(value);}
 static String narrow(Object value){return Probe.<String>get(value);}
 static Target source(Object value){return Probe.<Target>get(value);}
 static Target[] array(Object value){return Probe.<Target[]>get(value);}
 static int[] primitiveArray(Object value){return Probe.<int[]>get(value);}
 static int unbox(Object value){return Probe.<Integer>get(value);}
 static <T extends java.io.Serializable & CharSequence> T pass(T value){return value;}
 static <T extends java.io.Serializable & CharSequence> int consume(T value){return pass(value).length();}
 static <T extends java.io.Serializable & CharSequence> T relay(T value){return pass(value);}
}
"#;
struct Fixture {
    source: PathBuf,
    request: OwnedOriginalAnalysisRequest,
}
fn fixture() -> Fixture {
    let work = std::env::temp_dir().join(format!(
        "owned-result-use-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("Probe.java");
    std::fs::write(&source, SOURCE).unwrap();
    let target = work.join("Target.java");
    std::fs::write(&target, "package resultuse; public class Target {}\n").unwrap();
    Fixture {
        source: source.canonicalize().unwrap(),
        request: OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
            source_files: vec![source, target],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("analysis"),
        },
    }
}
fn site<'a>(unit: &'a crate::parser::ParsedProgram, method: &str) -> &'a OriginalCallSiteId {
    unit.original_syntax.call_sites().iter().find(|site|site.original_name()=="get"&&matches!(site.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()==method)).unwrap()
}
fn encoded(value: &str) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in value.as_bytes().chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(A[((n >> 18) & 63) as usize] as char);
        out.push(A[((n >> 12) & 63) as usize] as char);
        out.push(if c.len() > 1 {
            A[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            A[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
fn fields(line: &str) -> Vec<String> {
    line.split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn owned_result_use_is_opt_in_and_keeps_no_check_casts_arrays_and_unboxing_frontier() {
    let f = fixture();
    let legacy = VerifiedOriginalEnvironment::analyze(&f.request).unwrap();
    assert!(!legacy.has_result_use_epoch());
    assert!(legacy.result_use_inventory().unwrap().is_empty());
    assert!(
        !legacy.observations().lines().any(
            |line| line.starts_with("RESULT_USE_") || line.starts_with("EXECUTABLE_RESULT_USE")
        )
    );
    let mut request = f.request.clone();
    request.workspace = request.workspace.with_file_name("jvm-analysis");
    let env = VerifiedOriginalEnvironment::analyze_jvm(&request).unwrap();
    assert!(env.has_result_use_epoch());
    assert!(!env.same_owned_execution(&legacy));
    assert!(env.same_owned_execution(&env.clone()));
    let (old, _) = split_observations(env.observations()).unwrap();
    let old_rows = legacy.observations().lines().collect::<Vec<_>>();
    let jvm_rows = old.lines().collect::<Vec<_>>();
    assert_eq!(old_rows.len(), 203);
    assert_eq!(jvm_rows.len(), old_rows.len());
    let normalized_options = |row: &str, workspace: &std::path::Path| {
        assert_eq!(row.split('\t').next(), Some("OPTIONS"));
        let decoded = fields(row);
        assert_eq!(decoded.len(), 1);
        let mut options = decoded[0]
            .split('\0')
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let empty = workspace.join("empty").to_str().unwrap().to_owned();
        assert_eq!(
            options,
            vec![
                "-proc:none",
                "-implicit:none",
                "-encoding",
                "UTF-8",
                "--class-path",
                &empty,
                "--source-path",
                &empty,
                "-Xlint:none",
            ]
        );
        // Normalize only the two exact owned empty search paths. Every other
        // option and every remaining protocol row must remain byte identical.
        options[5] = "<owned-empty>".into();
        options[7] = "<owned-empty>".into();
        options
    };
    assert_eq!(
        normalized_options(old_rows[0], &f.request.workspace),
        normalized_options(jvm_rows[0], &request.workspace),
    );
    assert_eq!(old_rows[1..].len(), 202);
    let selected_edges = jvm_rows
        .iter()
        .filter(|row| row.starts_with("EXECUTABLE_EDGE_V1\t"))
        .map(|row| {
            let edge = fields(row);
            assert_eq!(edge.len(), 45);
            assert_eq!(edge[10], "METHOD", "this fixture contains no NEW sites");
            edge
        })
        .collect::<Vec<_>>();
    for (legacy_row, jvm_row) in old_rows[1..].iter().zip(&jvm_rows[1..]) {
        if legacy_row.starts_with("EXECUTABLE_ADAPTATION_V1\t") {
            let legacy_fields = fields(legacy_row);
            let jvm_fields = fields(jvm_row);
            assert_eq!(legacy_fields.len(), 28);
            assert_eq!(jvm_fields.len(), 29);
            assert_eq!(jvm_fields[10], "METHOD");
            // Exact source, executable context, site, name, owner and module.
            // The selected signature is joined too; no same-name/arity lookup.
            let matches = selected_edges
                .iter()
                .filter(|edge| {
                    edge[..17] == jvm_fields[..17]
                        && edge[18] == jvm_fields[17]
                        && edge[38] == jvm_fields[18]
                        && edge[39] == jvm_fields[19]
                })
                .collect::<Vec<_>>();
            assert_eq!(matches.len(), 1, "adaptation needs one exact selected edge");
            assert_eq!(jvm_fields[28], matches[0][44]);
            assert_eq!(jvm_fields[28], "SELECT_EXECUTABLE");
            assert_eq!(legacy_fields, jvm_fields[..28]);
            // Compare the original encoded protocol bytes, removing only the
            // validated additive JVM provenance field.
            assert_eq!(*legacy_row, jvm_row.rsplit_once('\t').unwrap().0);
        } else {
            assert_eq!(
                legacy_row, jvm_row,
                "every non-adaptation legacy row must remain byte identical"
            );
        }
    }
    env.with_planning_queries(|queries| {
        let unit = queries.raw_unit(&f.source)?;
        for (method, kind, descriptor, origin, depth) in [
            ("wide", ResultUseKind::NoCheck, "", "", 0),
            (
                "serial",
                ResultUseKind::ReferenceTape,
                "Ljava/io/Serializable;",
                "CLASS",
                0,
            ),
            (
                "narrow",
                ResultUseKind::ReferenceTape,
                "Ljava/lang/String;",
                "CLASS",
                0,
            ),
            (
                "source",
                ResultUseKind::ReferenceTape,
                "Lresultuse/Target;",
                "SOURCE",
                0,
            ),
            (
                "array",
                ResultUseKind::ReferenceTape,
                "[Lresultuse/Target;",
                "SOURCE",
                1,
            ),
            (
                "primitiveArray",
                ResultUseKind::ReferenceTape,
                "[I",
                "PRIMITIVE",
                1,
            ),
        ] {
            let site = site(&unit, method);
            let (selected, _) = queries
                .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                .unwrap();
            let proof = queries
                .result_use_for_selected(&f.source, site.executable_context(), site, selected)?
                .unwrap();
            assert_eq!(proof.kind(), kind);
            assert_eq!(proof.declared_result_descriptor(), "Ljava/lang/Object;");
            if kind == ResultUseKind::NoCheck {
                assert!(proof.targets().is_empty());
            } else {
                let [target] = proof.targets() else {
                    panic!("one observed cast")
                };
                assert_eq!(target.descriptor(), descriptor);
                assert_eq!(target.origin(), origin);
                assert_eq!(target.array_depth(), depth);
                if origin == "SOURCE" {
                    assert!(target.is_public() && target.is_top_level());
                    assert_eq!(
                        target.source_declaration().unwrap().original_name(),
                        "Target"
                    );
                }
            }
        }
        let unbox = site(&unit, "unbox");
        let (selected, _) = queries
            .method_selection_and_adaptation(&f.source, unbox.executable_context(), unbox)?
            .unwrap();
        assert!(
            queries
                .result_use_for_selected(&f.source, unbox.executable_context(), unbox, selected)
                .unwrap_err()
                .contains("SYNTHETIC_CONSUMER")
        );
        let foreign = legacy
            .method_selection(&f.source, unbox.executable_context(), unbox)?
            .unwrap();
        assert!(
            queries
                .result_use_for_selected(&f.source, unbox.executable_context(), unbox, foreign)
                .is_err()
        );
        for (method,kind) in [("consume",ResultUseKind::ReferenceTape),("relay",ResultUseKind::NoCheck)] {
            let site=unit.original_syntax.call_sites().iter().find(|site|site.original_name()=="pass"&&matches!(site.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()==method)).unwrap();
            let(selected,_)=queries.method_selection_and_adaptation(&f.source,site.executable_context(),site)?.unwrap();
            assert_eq!(selected.declared_erasure_descriptor(),selected.instantiated_descriptor(),"same erasure must not imply absence of an original result cast");
            let proof=queries.result_use_for_selected(&f.source,site.executable_context(),site,selected)?.unwrap();
            assert_eq!(proof.kind(),kind);
            if kind==ResultUseKind::ReferenceTape {assert_eq!(proof.targets()[0].descriptor(),"Ljava/lang/CharSequence;");}
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(env.result_use_inventory().unwrap().len(), 8);
    fn no_original_classfiles(path: &Path) {
        for entry in std::fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                no_original_classfiles(&path);
            } else {
                assert!(
                    !matches!(
                        path.file_name().unwrap().to_str(),
                        Some("Probe.class" | "Target.class")
                    ),
                    "original algorithm class output escaped memory"
                );
            }
        }
    }
    no_original_classfiles(f.source.parent().unwrap());
}

#[test]
fn owned_result_use_rejects_duplicate_missing_malformed_and_foreign_selection_receipts() {
    let f = fixture();
    let env = VerifiedOriginalEnvironment::analyze_jvm(&f.request).unwrap();
    let (_, tail) = split_observations(env.observations()).unwrap();
    let lines = tail.lines().collect::<Vec<_>>();
    let row = lines
        .iter()
        .find(|line| {
            line.starts_with("EXECUTABLE_RESULT_USE_V1\t")
                && fields(line)[12].contains("<Target>get")
        })
        .unwrap();
    let genuine = fields(row);
    let parse = |f: &[String]| parse_row(f, &env.sources, &mut BTreeMap::new());
    assert!(parse(&genuine).is_ok());
    for (column, value) in [
        (28, "unknown proof"),
        (24, "UNKNOWN"),
        (26, "0"),
        (23, "foreign.Event"),
        (16, "I"),
    ] {
        let mut changed = genuine.clone();
        changed[column] = value.into();
        assert!(parse(&changed).is_err(), "malformed column{column}");
    }
    let mut changed = genuine.clone();
    changed[19] = "java.lang.System".into();
    let row = parse(&changed).unwrap();
    let mut corrupt = env.clone();
    let epoch = corrupt.result_uses.as_mut().unwrap();
    let slot = epoch
        .rows
        .iter_mut()
        .find(|r| r.source == row.source && r.span == row.span)
        .unwrap();
    *slot = row;
    assert!(corrupt.validate_result_use_selections().is_err());
    let mut changed = genuine.clone();
    let target = changed[27].split('\t').collect::<Vec<_>>();
    let mut values = target[1..]
        .iter()
        .map(|x| decode64(x).unwrap())
        .collect::<Vec<_>>();
    values[8] = "false".into();
    changed[27] = std::iter::once("ERASED_TARGET_V2".to_owned())
        .chain(values.iter().map(|x| encoded(x)))
        .collect::<Vec<_>>()
        .join("\t");
    assert!(
        parse(&changed).is_err(),
        "Source public flag must match its exact declaration"
    );
    let first = lines
        .iter()
        .find(|line| line.starts_with("EXECUTABLE_RESULT_USE_V1\t"))
        .unwrap();
    let duplicated = format!("{first}\n{tail}");
    assert!(parse_epoch(&duplicated, &env.sources, &mut BTreeMap::new()).is_err());
    let missing = lines
        .iter()
        .filter(|line| *line != first)
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(parse_epoch(&missing, &env.sources, &mut BTreeMap::new()).is_err());
    assert!(
        parse_epoch(
            &format!("{tail}UNRECOGNIZED\n"),
            &env.sources,
            &mut BTreeMap::new()
        )
        .is_err()
    );
    let mut absent = env.clone();
    absent.result_uses.as_mut().unwrap().rows.retain(|row|row.site.as_ref().is_none_or(|site|!matches!(site.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()=="narrow")));
    absent
        .with_planning_queries(|queries| {
            let unit = queries.raw_unit(&f.source)?;
            let site = site(&unit, "narrow");
            let (selected, _) = queries
                .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                .unwrap();
            assert!(
                queries
                    .result_use_for_selected(&f.source, site.executable_context(), site, selected)
                    .is_err()
            );
            Ok(())
        })
        .unwrap();
    let mut altered = env.observations().to_owned();
    altered.push_str("untrusted extra record");
    assert!(!env.matches_untrusted_observations(&altered));
}
