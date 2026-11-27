use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"import java.util.function.*;
public class FunctionalSelectionProbe {
 public static class Data { public String text(){return "value";} }
 static void sink(String value){}
 static final Consumer<Data> GOOD=data -> sink(data.text());
 static final Consumer<Data> TWIN=data -> sink(data.text());
 static final Consumer<Data> BLOCK=data -> {sink(data.text());};
 static final Function<String,String> REF=String::trim;
 static Supplier<String> capture(String value){return () -> String.valueOf(value);}
 Consumer<Data> receiver(){return data -> sink(this.toString());}
}
"#;
fn owned(label: &str) -> (PathBuf, VerifiedOriginalEnvironment) {
    let work = std::env::temp_dir().join(format!(
        "jvm-functional-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("FunctionalSelectionProbe.java");
    std::fs::write(&source, SOURCE).unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let env = VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
        jdk_home: jdk,
        source_files: vec![source.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("owned"),
    })
    .unwrap();
    (source, env)
}
fn enc(text: &str) -> String {
    let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in text.as_bytes().chunks(3) {
        out.push(abc[(c[0] >> 2) as usize] as char);
        out.push(abc[(((c[0] & 3) << 4) | (c.get(1).copied().unwrap_or(0) >> 4)) as usize] as char);
        out.push(if c.len() > 1 {
            abc[(((c[1] & 15) << 2) | (c.get(2).copied().unwrap_or(0) >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            abc[(c[2] & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
fn record(tag: &str, fields: &[String]) -> String {
    format!(
        "{tag}\t{}\n",
        fields.iter().map(|f| enc(f)).collect::<Vec<_>>().join("\t")
    )
}
fn rows(env: &VerifiedOriginalEnvironment) -> Vec<Vec<String>> {
    env.observations
        .lines()
        .filter(|l| l.starts_with("FUNCTIONAL_SELECTION_V1\t"))
        .map(|l| {
            l.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect()
}
#[test]
fn genuine_functional_epoch_keeps_all_sites_and_static_body_parameter_identity() {
    let (source, env) = owned("inventory");
    assert!(env.has_functional_epoch());
    let observations = env.functional_observations();
    assert_eq!(
        observations.len(),
        6,
        "method references/captured bodies remain in census"
    );
    assert_eq!(observations.iter().filter(|o| o.is_supported()).count(), 3);
    let inventory = env.functional_inventory().unwrap();
    assert_eq!(inventory.len(), 3);
    let good=inventory.iter().find(|s|matches!(s.context(),OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="GOOD")).unwrap();
    let twin=inventory.iter().find(|s|matches!(s.context(),OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="TWIN")).unwrap();
    assert_ne!(
        good.original_site(),
        twin.original_site(),
        "same spelling must not collapse distinct original sites"
    );
    assert_eq!(good.body_kind(), FunctionalBodyKind::Expression);
    assert_eq!(good.sam_name(), "accept");
    assert_eq!(good.sam_declared_descriptor(), "(Ljava/lang/Object;)V");
    assert_eq!(
        good.grounded_descriptor(),
        "(LFunctionalSelectionProbe$Data;)V"
    );
    assert_eq!(good.result_descriptor(), "V");
    assert_eq!(good.parameters().len(), 1);
    let p = &good.parameters()[0];
    assert_eq!(p.index(), 0);
    assert_eq!(p.name(), "data");
    assert_eq!(p.descriptor(), "LFunctionalSelectionProbe$Data;");
    assert_eq!(
        &SOURCE[p.source_span().start()..p.source_span().end()],
        "data"
    );
    assert!(good.captures().is_empty() && !good.lexical_this());
    assert!(good.is_supported_static_body());
    assert_eq!(good.implementation().flags() & 0x100f, 0x100a);
    assert_eq!(good.factory_sites().len(), 1);
    assert_eq!(good.factory_sites()[0].owner(), "FunctionalSelectionProbe");
    assert!(
        env.functional_selection(&source, good.context(), good.original_site())
            .unwrap()
            .is_some()
    );
    assert!(
        env.functional_selection(&source, twin.context(), good.original_site())
            .unwrap()
            .is_none(),
        "context is not interchangeable"
    );
    let parsed = crate::parser::parse_java_source(SOURCE);
    let methodref = parsed
        .original_syntax
        .functional_sites()
        .iter()
        .find(|s| s.kind() == FunctionalSiteKind::MethodReference)
        .unwrap();
    let context=parsed.original_syntax.executable_contexts().iter().find(|c|matches!(c,OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="REF")).unwrap();
    assert!(
        env.functional_selection(&source, context, methodref)
            .is_err(),
        "unsupported query is explicit, not a positive empty capture"
    );
    let foreign = crate::parser::parse_java_source(
        &SOURCE.replace("FunctionalSelectionProbe", "OtherFunctionalProbe"),
    );
    let site = &foreign.original_syntax.functional_sites()[0];
    assert!(
        env.functional_selection(&source, good.context(), site)
            .unwrap()
            .is_none()
    );
    std::fs::write(
        &source,
        SOURCE.replace("sink(String value)", "sink(String changed)"),
    )
    .unwrap();
    assert!(
        env.functional_inventory().is_err(),
        "public inventory rechecks source epoch"
    );
}
#[test]
fn genuine_functional_packets_reject_stale_typing_body_and_class_output_joins() {
    let (_source, env) = owned("strict");
    let (_, tail) = result_use::split_observations(&env.observations).unwrap();
    let (_, epoch) = parse_epoch(tail, &env.sources, &mut BTreeMap::new()).unwrap();
    assert_eq!(epoch.rows.len(), 6);
    let packets = rows(&env);
    let positive = packets
        .iter()
        .find(|f| f[42] == "POSITIVE" && f[5] == "GOOD")
        .unwrap();
    let twin = packets
        .iter()
        .find(|f| f[42] == "POSITIVE" && f[5] == "TWIN")
        .unwrap();
    for change in [
        "target",
        "module",
        "context",
        "parameter",
        "impl",
        "count",
        "opaque",
        "sam",
        "event",
    ] {
        let mut f = positive.clone();
        match change {
            "target" => f[19] = "Ljava/lang/Object;".into(),
            "module" => {
                let mut c = f[20].split('\t').map(str::to_owned).collect::<Vec<_>>();
                c[4] = enc("foreign.module");
                f[20] = c.join("\t");
            }
            "context" => f[1..10].clone_from_slice(&twin[1..10]),
            "parameter" => {
                let mut p = f[31].split('\t').map(str::to_owned).collect::<Vec<_>>();
                p[0] = enc("1");
                f[31] = p.join("\t");
            }
            "impl" => f[38] = "(Ljava/lang/Object;)V".into(),
            "count" => f[41] = "2".into(),
            "opaque" => f[49] = "true".into(),
            "sam" => f[30] = "ABSTRACT,STATIC".into(),
            "event" => f[44] = "OtherOwner".into(),
            _ => unreachable!(),
        }
        assert!(
            parse_row(&f, &env.sources, &mut BTreeMap::new()).is_err(),
            "forged {change}"
        );
    }
    for change in [
        "raw_sam",
        "duplicate",
        "omit_site",
        "omit_class",
        "class_hash",
        "summary_error",
    ] {
        let mut omitted = false;
        let mut text = String::new();
        for line in tail.split_inclusive('\n') {
            let mut c = line.trim_end_matches('\n').split('\t');
            let tag = c.next().unwrap();
            let mut f = c.map(decode64).collect::<Result<Vec<_>, _>>().unwrap();
            if tag == "FUNCTIONAL_SELECTION_V1" && f[5] == "GOOD" {
                if change == "omit_site" {
                    omitted = true;
                    continue;
                }
                if change == "duplicate" {
                    text.push_str(line);
                }
                if change == "raw_sam" {
                    f[25] = f[26].clone();
                    text.push_str(&record(tag, &f));
                    continue;
                }
            }
            if tag == "FUNCTIONAL_CLASS_BYTES_V1" && !omitted {
                if change == "omit_class" {
                    omitted = true;
                    continue;
                }
                if change == "class_hash" {
                    f[1] = "0".repeat(64);
                    omitted = true;
                    text.push_str(&record(tag, &f));
                    continue;
                }
            }
            if tag == "FUNCTIONAL_EPOCH_V1" {
                if change == "omit_site" {
                    f[0] = (f[0].parse::<usize>().unwrap() - 1).to_string();
                }
                if change == "omit_class" {
                    f[1] = (f[1].parse::<usize>().unwrap() - 1).to_string();
                }
                if change == "summary_error" {
                    f[2] = "1".into();
                }
                text.push_str(&record(tag, &f));
            } else {
                text.push_str(line);
            }
        }
        assert!(
            parse_epoch(&text, &env.sources, &mut BTreeMap::new()).is_err(),
            "broken epoch {change}"
        );
    }
}
