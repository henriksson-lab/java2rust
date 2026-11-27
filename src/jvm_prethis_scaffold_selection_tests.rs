//! Real owned chain receipts gate structural selection, not Source execution.
use super::*;
use crate::original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest};
use crate::{jvm_callback_selection, jvm_operation_plan::BodyFragment};
use std::time::{SystemTime, UNIX_EPOCH};

const SOURCE: &str = r#"package prethis;
class Base {Base(String left,String right){}}
public class Probe extends Base {
 Probe(final String left, final String right) { /* before chain */ super("kept", /* index1 */ left.trim()); }
 Probe(final String one) {this(one.trim(),one.trim());}
}
"#;
fn fixture(source: &str, jvm: bool) -> (PathBuf, ForwardingHeaderPlan) {
    let work = std::env::temp_dir().join(format!(
        "prethis-scaffold-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let path = work.join("Probe.java");
    std::fs::write(&path, source).unwrap();
    let request = OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        source_files: vec![path.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("owned"),
    };
    let environment = Arc::new(
        if jvm {
            VerifiedOriginalEnvironment::analyze_jvm(&request)
        } else {
            VerifiedOriginalEnvironment::analyze(&request)
        }
        .unwrap(),
    );
    let planned = plan(
        environment,
        &[SourceUnit::read(&path, SourceEncoding::Utf8).unwrap()],
    )
    .unwrap();
    (work, planned)
}
#[test]
fn owned_prethis_manifest_retains_real_index_kind_null_frame_and_argument_borrows() {
    let (work, planned) = fixture(SOURCE, true);
    let args = planned
        .callbacks()
        .iter()
        .filter(|site| site.kind() == CallbackKind::ConstructorArgument)
        .collect::<Vec<_>>();
    assert_eq!(args.len(), 3);
    assert_eq!(
        args.iter()
            .map(|site| site.argument_index().unwrap())
            .collect::<Vec<_>>(),
        [1, 0, 1]
    );
    assert_eq!(
        args[0].chain_kind(),
        Some(java_ir::ConstructorInvocationKind::Super)
    );
    assert!(
        args[1..]
            .iter()
            .all(|site| site.chain_kind() == Some(java_ir::ConstructorInvocationKind::This))
    );
    for site in &args {
        assert!(site.action_index().is_none());
        assert_eq!(
            site.constructor_descriptor(),
            Some("(Ljava/lang/String;Ljava/lang/String;)V")
        );
        assert_eq!(site.java_result_type(), "java.lang.String");
        assert!(
            !planned
                .frontiers()
                .contains(&Frontier::ConstructorArgumentState(site.id()))
        );
        let generated = planned
            .sources()
            .iter()
            .map(|source| source.text())
            .collect::<String>();
        assert!(generated.contains(&format!(
            "{BRIDGE}.invoke({}, null, new java.lang.Object[]",
            site.id()
        )));
    }
    assert_ne!(args[1].original_range(), args[2].original_range());
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let closure = compile_headers(
        &planned,
        &JavacRequest {
            jdk_home: jdk,
            workspace: work.join("headers"),
            classpath: vec![],
        },
    )
    .unwrap();
    let parsed = crate::parser::parse_java_source_for_jvm(SOURCE);
    let ids = args.iter().map(|site| site.id()).collect::<Vec<_>>();
    let selected = jvm_callback_selection::select(&parsed.program, &closure, &ids).unwrap();
    for row in &selected {
        let BodyFragment::ConstructorArgument {
            constructor,
            chain_kind,
            argument_index,
            value,
        } = row.fragment
        else {
            panic!("actual argument fragment")
        };
        assert_eq!(Some(argument_index), row.site.argument_index());
        assert_eq!(Some(chain_kind), row.site.chain_kind());
        let crate::constructor_plan::ConstructorChainEntry::Explicit { args, .. } =
            crate::constructor_plan::constructor_phases(row.owner, constructor)
                .unwrap()
                .chain
        else {
            panic!("explicit chain")
        };
        assert!(std::ptr::eq(value, &args[argument_index]));
    }
    // Corrupt only private test manifests; none can redirect a genuine origin
    // to another argument or masquerade as an ordinary body action.
    for change in 0..3 {
        let mut bad = closure.clone();
        let site = bad
            .plan
            .callbacks
            .iter_mut()
            .find(|site| site.id() == ids[0])
            .unwrap();
        match change {
            0 => site.argument_index = Some(0),
            1 => site.chain_kind = Some(java_ir::ConstructorInvocationKind::This),
            _ => site.action_index = Some(0),
        }
        assert!(jvm_callback_selection::select(&parsed.program, &bad, &[ids[0]]).is_err());
    }
}
#[test]
fn legacy_or_written_parameter_frames_keep_constructor_argument_frontier() {
    let (_, legacy) = fixture(SOURCE, false);
    assert!(
        legacy
            .callbacks()
            .iter()
            .filter(|site| site.kind() == CallbackKind::ConstructorArgument)
            .all(|site| legacy
                .frontiers()
                .contains(&Frontier::ConstructorArgumentState(site.id())))
    );
    let mutated = r#"package prethis; class Base {Base(String left){}} public class Probe extends Base {Probe(String x){super(x.trim());x=x.trim();}}"#;
    let (_, planned) = fixture(mutated, true);
    let site = planned
        .callbacks()
        .iter()
        .find(|site| site.kind() == CallbackKind::ConstructorArgument)
        .unwrap();
    assert_eq!(site.argument_index(), Some(0));
    assert!(
        planned
            .frontiers()
            .contains(&Frontier::ConstructorArgumentState(site.id())),
        "first tier does not share written constructor parameter frames"
    );
}
