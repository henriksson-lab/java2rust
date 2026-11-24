use super::*;
use crate::{
    jvm_source_scaffold::{self as scaffold, CallbackKind, JavacRequest, SourceUnit},
    original_java_authority::{
        OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
    },
    source_input::SourceEncoding,
};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn caller_census_covers_all_original_ids_before_body_readiness_and_keeps_initializer_copies() {
    let work = std::env::temp_dir().join(format!(
        "jvm-caller-census-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("CallerProbe.java");
    std::fs::write(
        &source,
        r#"class CallerProbe {
 static int initialized=read();
 int field=read();
 {field=field+1;}
 final int finalValue;
 CallerProbe(){finalValue=read();}
 CallerProbe(int ignored){finalValue=read();}
 int later(){return field;}
 int[] unsupported(){return new int[1];}
 static int read(){return 3;}
}
class Base {Base(String text){}}
class Dynamic extends Base {Dynamic(String text){super(text.trim());}}
"#,
    )
    .unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![source.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("analysis"),
        })
        .unwrap(),
    );
    let plan = scaffold::plan(
        original,
        &[SourceUnit::read(&source, SourceEncoding::Utf8).unwrap()],
    )
    .unwrap();
    let expected = scaffold::compile_headers(
        &plan,
        &JavacRequest {
            jdk_home: jdk,
            workspace: work.join("headers"),
            classpath: vec![],
        },
    )
    .unwrap();
    let mut census = CallerSiteCensus::build(&expected).unwrap();
    assert_eq!(census.rows.len(), plan.callbacks().len());
    let mut duplicated_initializer = false;
    let mut constructor_argument = false;
    let mut clinit = false;
    for site in expected.plan().callbacks() {
        let tuples = census.for_site(site).unwrap();
        assert!(!tuples.is_empty());
        assert!(
            tuples
                .iter()
                .all(|call| call.callback_id() as u32 == site.id()
                    && !call.method_descriptor().is_empty())
        );
        if site.kind() == CallbackKind::FieldInitializerRhs
            && tuples.iter().all(|call| call.method_name() == "<init>")
        {
            let methods = tuples
                .iter()
                .map(|call| call.method_descriptor())
                .collect::<BTreeSet<_>>();
            duplicated_initializer |= methods.len() == 2;
        }
        if site.kind() == CallbackKind::ConstructorArgument {
            constructor_argument = true;
            assert!(tuples.iter().all(|call| call.method_name() == "<init>"));
        }
        clinit |= tuples.iter().any(|call| call.method_name() == "<clinit>");
        let copied = site.clone();
        assert!(
            census.for_site(&copied).is_err(),
            "copied ID is not a manifest identity"
        );
    }
    assert!(duplicated_initializer && constructor_argument && clinit);
    let unsupported = expected
        .plan()
        .callbacks()
        .iter()
        .find(|site| {
            site.declaration()
                .is_some_and(|id| id.original_name() == "unsupported")
        })
        .unwrap();
    assert!(
        !census.for_site(unsupported).unwrap().is_empty(),
        "Code mapping is independent of unsupported array body readiness"
    );
    // Feed an actual observed tuple to a deliberately wrong per-row rule: this is
    // a metadata validation negative, never a fabricated executable body receipt.
    let site = expected
        .plan()
        .callbacks()
        .iter()
        .find(|site| {
            site.declaration()
                .is_some_and(|id| id.original_name() == "later")
        })
        .unwrap();
    let actual = census.for_site(site).unwrap();
    let error = validate_manifest_calls(
        &ManifestCallerRule {
            binary: actual[0].caller_binary().into(),
            method: "wrongMethod".into(),
            one_constructor: false,
        },
        actual,
    )
    .unwrap_err();
    assert_eq!(error.code(), "jvm_callback_method");
    census.rows.get_mut(&site.id()).unwrap().error = Some(error);
    assert!(census.for_site(site).is_err());
    assert!(
        !census.observed_for_site(site).unwrap().is_empty(),
        "failed association retains diagnostic actual Code tuple"
    );
    assert!(
        !census.for_site(unsupported).unwrap().is_empty(),
        "one bad row cannot erase later independent rows"
    );
    std::fs::remove_dir_all(work).unwrap();
}
