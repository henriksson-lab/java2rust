//! Real prepared-body correspondence; literal syntax alone is not a body grant.
use super::*;
use crate::{
    jvm_component,
    jvm_source_scaffold::{self as scaffold, SourceUnit},
    original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest},
    source_input::SourceEncoding,
};
use std::sync::Arc;

fn field<'a>(owner: &'a TypeDecl, name: &str) -> &'a FieldDecl {
    owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == name => Some(field),
            _ => None,
        })
        .unwrap()
}
fn literal_site(
    field: &FieldDecl,
) -> &crate::original_java_authority::OriginalExecutableTypeSiteId {
    let Some(Expr::ClassLiteral(_, origin)) = &field.initializer else {
        panic!("direct literal");
    };
    origin.original_site().expect("genuine JVM literal origin")
}

#[test]
fn prepared_literal_transport_retains_context_and_rejects_copied_site_type_mutation() {
    let work = std::env::temp_dir().join(format!(
        "literal-prepared-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let path = work.join("LiteralTransportProbe.java");
    let source = r#"import java.util.Date;
import java.net.URL;
public class LiteralTransportProbe {
 static Class<?> fromStatic;
 final Class<?> date=Date.class;
 final Class<?> url=URL.class;
 static {fromStatic=Date.class;}
 public Class<?> method(){return URL.class;}
}"#;
    std::fs::write(&path, source).unwrap();
    let path = path.canonicalize().unwrap();
    let raw = crate::parser::parse_java_source_for_jvm(source);
    assert!(!raw.diagnostics.has_errors());
    let jdk = std::env::var_os("JAVA2RUST_JVM_JDK")
        .or_else(|| std::env::var_os("JAVA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap(),
    );
    let headers = scaffold::plan(
        original.clone(),
        &[SourceUnit::read(&path, SourceEncoding::Utf8).unwrap()],
    )
    .unwrap();
    let expected = Arc::new(
        scaffold::compile_headers(
            &headers,
            &scaffold::JavacRequest {
                jdk_home: jdk.clone(),
                workspace: work.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap(),
    );
    let request = jvm_component::Request {
        source_files: vec![path],
        jdk_home: jdk,
        workspace: work.clone(),
        canonical_owner: String::new(),
        methods: vec![],
    };
    jvm_component::with_prepared_callbacks(&request, &original, &expected, |frame| {
        let program = &frame.context.support_program;
        let owner = program.types.iter().find(|owner| owner.name == "LiteralTransportProbe").unwrap();
        for name in ["date", "url"] {
            assert_eq!(literal_site(field(owner, name)), literal_site(field(&raw.program.types[0], name)),
                "TYPE qualification must retain the original literal site");
        }
        // The original static block and its synthetic callable must transport
        // the same literal identity, whose lexical owner remains the block.
        let mut block_sites = Vec::new();
        for block in &owner.static_init_blocks {
            crate::semantic_analysis::walk_block_exprs(&block.block, &mut |expression| {
                if let Expr::ClassLiteral(_, origin) = expression {
                    block_sites.push(origin.original_site().unwrap().clone());
                }
            });
        }
        assert_eq!(block_sites.len(), 1);
        assert!(matches!(block_sites[0].executable_context(), OriginalExecutableContext::InitializerBlock {is_static:true,..}));
        let clinit = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "<clinit>" => method.body.as_ref(), _ => None,
        }).expect("actual prepared synthetic class initializer");
        let mut callable_sites = Vec::new();
        crate::semantic_analysis::walk_block_exprs(clinit, &mut |expression| {
            if let Expr::ClassLiteral(_, origin) = expression {
                callable_sites.push(origin.original_site().unwrap().clone());
            }
        });
        assert_eq!(callable_sites, block_sites);
        let session = crate::jvm_callback_selection::SelectorSession::new(program, &expected)
            .map_err(|error| error.detail().to_owned())?;
        let selections = session.select_each();
        let mut seen = std::collections::BTreeSet::new();
        for selection in &selections {
            let selected = selection.result.as_ref().map_err(|error| error.detail().to_owned())?;
            let plan = BodyPlan::build(BodyInput {
                unit: selected.unit, environment: &original, queries: Some(frame.queries), program,
                owner: selected.owner, fragment: selected.fragment, context: &selected.context,
                world: frame.world, census: frame.census, provenance: Some(frame.provenance),
            }).map_err(|error| error.detail().to_owned())?;
            assert!(plan.frontiers().is_empty(), "{:?}", plan.frontiers());
            if let BodyFragment::FieldRhs {field, ..} = selected.fragment {
                if field.name == "date" || field.name == "url" {
                    let descriptor = if field.name == "date" {"Ljava/util/Date;"} else {"Ljava/net/URL;"};
                    assert!(plan.expressions.iter().any(|entry| matches!(&entry.route,
                        Route::Planned(Operation::ClassLiteral(key)) if key.descriptor() == descriptor)));
                    seen.insert(field.name.clone());
                }
            }
        }
        assert_eq!(seen, std::collections::BTreeSet::from(["date".to_string(), "url".to_string()]));
        let mut changed = program.clone();
        let changed_owner = changed.types.iter_mut().find(|owner| owner.name == "LiteralTransportProbe").unwrap();
        let changed_field = changed_owner.members.iter_mut().find_map(|member| match member {
            Member::Field(field) if field.name == "date" => Some(field), _ => None,
        }).unwrap();
        let Some(Expr::ClassLiteral(ty, origin)) = &mut changed_field.initializer else {panic!("date literal")};
        let original_site = origin.clone();
        *ty = JavaType::Named {name: "java.net.URL".into(), args: vec![]};
        assert_eq!(*origin, original_site, "counterexample deliberately retains genuine copied site");
        // Replaying the real preparation against the changed program must not
        // mint a new certificate, even though the copied TYPE site is genuine.
        let mint = CurrentBodyProvenance::for_prepared_program(&changed, &original, frame.world,
            frame.census, frame.context.callable_context.prepared_original_types().unwrap(),
            &frame.context.external_facts);
        assert_eq!(mint.unwrap_err().code(), "jvm_body_provenance");
        // A previously minted certificate likewise cannot authorize that tree.
        let changed_owner = changed.types.iter().find(|owner| owner.name == "LiteralTransportProbe").unwrap();
        let changed_field = field(changed_owner, "date");
        let site = literal_site(changed_field);
        let rejected = BodyPlan::build(BodyInput {
            unit: &request.source_files[0], environment: &original, queries: Some(frame.queries),
            program: &changed, owner: changed_owner,
            fragment: BodyFragment::FieldRhs {field: changed_field, value: changed_field.initializer.as_ref().unwrap()},
            context: site.executable_context(), world: frame.world, census: frame.census,
            provenance: Some(frame.provenance),
        });
        assert_eq!(rejected.unwrap_err().code(), "jvm_body_provenance");
        Ok(())
    }).unwrap();
    std::fs::remove_dir_all(work).unwrap();
}
