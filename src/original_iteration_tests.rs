use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const CLASS:&str="DERIVED_ITERATION_MEMBER_V1	SVRFUkFUT1I=	amF2YS51dGlsLkFycmF5TGlzdA==	amF2YS5iYXNl	Q0xBU1M=	aXRlcmF0b3I=	KClMamF2YS91dGlsL0l0ZXJhdG9yOw==	KClMamF2YS91dGlsL0l0ZXJhdG9yOw==	dHJ1ZQ==	dHJ1ZQ==	ZmFsc2U=	dHJ1ZQ==	ZmFsc2U=	UFVCTElDX0pBVkFDX0RFUklWRURfTUVNQkVSX1Yx";
const INTERFACE:&str="DERIVED_ITERATION_MEMBER_V1	SVRFUkFUT1I=	amF2YS51dGlsLkxpc3Q=	amF2YS5iYXNl	Q0xBU1M=	aXRlcmF0b3I=	KClMamF2YS91dGlsL0l0ZXJhdG9yOw==	KClMamF2YS91dGlsL0l0ZXJhdG9yOw==	dHJ1ZQ==	dHJ1ZQ==	dHJ1ZQ==	dHJ1ZQ==	ZmFsc2U=	UFVCTElDX0pBVkFDX0RFUklWRURfTUVNQkVSX1Yx";
#[test]
fn derived_member_frames_keep_class_interface_role_and_full_abi_distinct() {
    let class = member(CLASS, IterationMemberRole::Iterator).unwrap();
    let interface = member(INTERFACE, IterationMemberRole::Iterator).unwrap();
    assert!(!class.owner_is_interface());
    assert!(interface.owner_is_interface());
    assert_ne!(class, interface);
    assert_eq!(
        class.declared_erasure_descriptor(),
        "()Ljava/util/Iterator;"
    );
    assert!(member(CLASS, IterationMemberRole::Next).is_err());
    assert!(member(INTERFACE, IterationMemberRole::HasNext).is_err());
    assert!(member("DERIVED_ITERATION_MEMBER_V2", IterationMemberRole::Iterator).is_err());
    let missing = CLASS.rsplit_once('\t').unwrap().0;
    assert!(member(missing, IterationMemberRole::Iterator).is_err());
}
const SOURCE: &str = r#"import java.util.List; import java.util.ArrayList;
public class IterationProof {
 static <T> T keep(T value){return value;}
 void refs(List<String> xs){for(String value:xs){}}
 void concrete(ArrayList<String> xs){for(String value:xs){}}
 void generic(List<String> xs){for(String value:IterationProof.<List<String>>keep(xs)){}}
 void array(String[] xs){for(String value:xs){}}
 void unbox(List<Integer> xs){for(int value:xs){}}
}"#;
#[test]
fn genuine_iteration_epoch_checks_exact_syntax_members_and_receiver_sidecars() {
    let work = std::env::temp_dir().join(format!(
        "original-iteration-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let unit = work.join("IterationProof.java");
    std::fs::write(&unit, SOURCE).unwrap();
    let jdk = std::env::var_os("JAVA2RUST_JVM_JDK")
        .or_else(|| std::env::var_os("JAVA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let env = VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
        jdk_home: jdk,
        source_files: vec![unit.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("owned"),
    })
    .unwrap();
    assert!(env.has_iteration_epoch());
    let observed = env.iteration_observations();
    assert_eq!(observed.len(), 5);
    assert_eq!(
        observed
            .iter()
            .filter(|r| r.kind() == IterationKind::Array)
            .count(),
        1
    );
    assert_eq!(observed.iter().filter(|r| !r.is_supported()).count(), 1);
    assert!(observed
        .iter()
        .any(|r| r.frontier().contains("ELEMENT_UNBOXING_FRONTIER")));
    let inventory = env.iteration_inventory().unwrap();
    assert_eq!(inventory.len(), 4);
    let iterable = inventory
        .iter()
        .filter(|r| r.kind() == IterationKind::Iterable)
        .collect::<Vec<_>>();
    assert_eq!(iterable.len(), 3);
    assert!(iterable
        .iter()
        .any(|r| !r.iterator_member().unwrap().owner_is_interface()));
    assert!(iterable
        .iter()
        .any(|r| r.iterator_member().unwrap().owner_is_interface()));
    for row in &iterable {
        assert_eq!(
            row.element_targets().last().unwrap().descriptor(),
            "Ljava/lang/String;"
        );
    }
    let canonical = unit.canonicalize().unwrap();
    env.with_planning_queries(|queries| {
        for row in &inventory {
            let site = row.original_site();
            let selected = queries
                .iteration_selection(&canonical, site.executable_context(), site)?
                .unwrap();
            assert_eq!(selected.original_site(), site);
        }
        let foreign = crate::parser::parse_java_source(
            SOURCE.replace("IterationProof", "OtherProofName").as_str(),
        );
        let site = &foreign.original_syntax.enhanced_for_sites()[0];
        assert!(queries
            .iteration_selection(&canonical, site.executable_context(), site)?
            .is_none());
        Ok(())
    })
    .unwrap();
    let wire = env.observations();
    let fields = wire
        .lines()
        .filter(|s| s.starts_with("EXECUTABLE_ITERATION_V1\t"))
        .map(|line| {
            line.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .find(|f| f[41] == "POSITIVE" && !f[38].is_empty())
        .unwrap();
    let mut parsed = BTreeMap::new();
    parse_row(&fields, &env.sources, &mut parsed).unwrap();
    for mutation in ["kind", "count", "binding", "abi", "root", "target", "proof"] {
        let mut f = fields.clone();
        match mutation {
            "kind" => f[26] = "INVENTED_KIND".into(),
            "count" => f[44] = "2".into(),
            "binding" => f[45] = "false".into(),
            "abi" => f[35] = f[34].clone(),
            "root" => {
                f[38..41].fill(String::new());
            }
            "target" => f[31] = "Ljava/lang/Object;".into(),
            "proof" => f[43] = "NAME_ONLY".into(),
            _ => unreachable!(),
        }
        assert!(
            parse_row(&f, &env.sources, &mut parsed).is_err(),
            "mutation {mutation}"
        );
    }
    let mut no_sidecar = env.clone();
    no_sidecar.iterations.as_mut().unwrap().consumers.clear();
    assert!(
        no_sidecar.validate_iteration_consumers().is_err(),
        "positive receiver result may not borrow a loop without its exact sidecar"
    );
    let mut wrong_tape = env.clone();
    let epoch = wrong_tape.iterations.as_mut().unwrap();
    let row = epoch
        .rows
        .iter_mut()
        .find(|r| !r.pre.is_empty())
        .expect("generic original return cast retained");
    row.pre.clear();
    assert!(wrong_tape.validate_iteration_consumers().is_err());
    let mut cloned = env.clone();
    let epoch = cloned.iterations.as_mut().unwrap();
    let duplicate = epoch.consumers.first().unwrap().clone();
    epoch.consumers.push(duplicate);
    assert!(cloned.validate_iteration_consumers().is_err());
    let parsed_epoch = parse_epoch(wire, &env.sources, &mut parsed).unwrap();
    assert_eq!(parsed_epoch.1.rows.len(), 5);
    let duplicated = wire
        .lines()
        .find(|line| line.starts_with("EXECUTABLE_ITERATION_V1\t"))
        .unwrap();
    assert!(parse_epoch(&format!("{duplicated}\n{wire}"), &env.sources, &mut parsed).is_err());
    let omitted = wire
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("EXECUTABLE_ITERATION_V1\t"))
        .collect::<String>();
    assert!(parse_epoch(&omitted, &env.sources, &mut parsed).is_err());
    env.validate_unchanged().unwrap();
    std::fs::remove_dir_all(work).unwrap();
}
