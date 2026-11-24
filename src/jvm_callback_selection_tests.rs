use super::*;
use crate::{
    jvm_source_scaffold::{self as scaffold, JavacRequest},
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
const SOURCE: &str = r#"package selected;
class SelectionProbe {
 static int stat=read();
 static {stat++;}
 final String name;
 int value=1;
 final int initFinal;
 {value++;initFinal=3;value++;}
 SelectionProbe(String name){this.name=name;value++;}
 SelectionProbe(){this("x");}
 int run(int someValue){return someValue+value;}
 static int read(){return 3;}
}
class Base {Base(String text){}}
class Dynamic extends Base {Dynamic(String text){super(text.trim());}}
"#;
#[test]
fn exact_callback_selection_preserves_identity_actions_abi_and_unbound_remainder() {
    let w = std::env::temp_dir().join(format!(
        "jvm-callback-selection-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&w).unwrap();
    let source = w.join("SelectionProbe.java");
    std::fs::write(&source, SOURCE).unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let env = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![source.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: w.join("analysis"),
        })
        .unwrap(),
    );
    let unit = SourceUnit::read(&source, SourceEncoding::Utf8).unwrap();
    let plan = scaffold::plan(env, &[unit]).unwrap();
    let closure = scaffold::compile_headers(
        &plan,
        &JavacRequest {
            jdk_home: jdk,
            workspace: w.join("headers"),
            classpath: vec![],
        },
    )
    .unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    let ids = plan
        .callbacks()
        .iter()
        .filter(|site| site.kind() != CallbackKind::ConstructorArgument)
        .map(CallbackSite::id)
        .collect::<Vec<_>>();
    let selected = select(&parsed.program, &closure, &ids).unwrap();
    assert_eq!(selected.len(), ids.len());
    assert!(
        selected
            .iter()
            .any(|s| matches!(s.fragment, BodyFragment::Method(_)))
    );
    assert!(
        selected
            .iter()
            .any(|s| matches!(s.fragment, BodyFragment::FieldRhs { .. }))
    );
    assert!(
        selected
            .iter()
            .any(|s| matches!(s.fragment, BodyFragment::ConstructorStatements { .. }))
    );
    assert!(
        selected
            .iter()
            .any(|s| matches!(s.fragment, BodyFragment::ConstructorFinalRhs { .. }))
    );
    assert!(
        selected
            .iter()
            .any(|s| matches!(s.fragment, BodyFragment::InitializerStatements { .. }))
    );
    assert!(
        selected
            .iter()
            .any(|s| matches!(s.fragment, BodyFragment::InitializerFinalRhs { .. }))
    );
    assert!(
        selected
            .iter()
            .any(|s| matches!(s.fragment, BodyFragment::StaticBlock { .. }))
    );
    for selected in &selected {
        assert_eq!(selected.unit, source.canonicalize().unwrap());
        assert_eq!(owner_id(selected.owner), Some(selected.site.owner()));
        assert!(
            closure
                .plan()
                .frontiers()
                .contains(&scaffold::Frontier::UnboundCallback(selected.site.id()))
        );
    }
    let argument = plan
        .callbacks()
        .iter()
        .find(|s| s.kind() == CallbackKind::ConstructorArgument)
        .unwrap();
    assert!(
        select(&parsed.program, &closure, &[argument.id()])
            .unwrap_err()
            .contains("jvm_constructor_argument_fragment")
    );
    assert!(select(&parsed.program, &closure, &[u32::MAX]).is_err());
    assert!(
        select(&parsed.program, &closure, &[ids[0], ids[0]])
            .unwrap_err()
            .contains("duplicate")
    );
    let mut duplicate = parsed.program.clone();
    duplicate.types.push(duplicate.types[0].clone());
    assert!(
        select(&duplicate, &closure, &ids)
            .unwrap_err()
            .contains("ambiguous")
    );
    let method = selected
        .iter()
        .find(|s| matches!(s.fragment,BodyFragment::Method(m)if !m.params.is_empty()))
        .unwrap();
    let mut changed = parsed.program.clone();
    for member in &mut changed.types[0].members {
        if let Member::Method(m) = member {
            if let Some(p) = m.params.first_mut() {
                p.ty = JavaType::Primitive(PrimitiveType::Char);
            }
        }
    }
    assert!(
        select(&changed, &closure, &[method.site.id()])
            .unwrap_err()
            .contains("ABI")
    );
    let static_id = selected
        .iter()
        .find(|s| matches!(s.fragment, BodyFragment::StaticBlock { .. }))
        .unwrap()
        .site
        .id();
    let mut moved = parsed.program.clone();
    moved.types[0].static_init_blocks[0].member_index += 1;
    assert!(
        select(&moved, &closure, &[static_id])
            .unwrap_err()
            .contains("position")
    );
    std::fs::write(&source, SOURCE.replace("return 3", "return 4")).unwrap();
    assert!(select(&parsed.program, &closure, &ids).is_err());
    std::fs::remove_dir_all(w).unwrap();
}
#[test]
fn callback_parameter_abi_is_exact_for_primitives_and_retains_original_source_names() {
    let parsed =
        crate::parser::parse_java_source("class ParameterProbe {void take(int someValue){}}");
    let Member::Method(method) = &parsed.program.types[0].members[0] else {
        panic!("actual parsed method");
    };
    let original = method.params[0].clone();
    let mut current = original.clone();
    assert!(
        parameters(
            &[original.clone()],
            &[current.clone()],
            &["someValue".into()]
        )
        .is_ok()
    );
    current.ty = JavaType::Primitive(PrimitiveType::Char);
    assert!(
        parameters(
            &[original.clone()],
            &[current.clone()],
            &["someValue".into()]
        )
        .is_err()
    );
    current = original.clone();
    current.source_name = "other".into();
    assert!(parameters(&[original], &[current], &["someValue".into()]).is_err());
}
