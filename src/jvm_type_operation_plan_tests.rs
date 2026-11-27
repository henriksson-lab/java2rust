//! Exact current-body leases must survive neither operator/site substitution
//! nor changes to an otherwise genuine original target receipt.
use super::*;
use crate::{
    java_ir::{Member, MethodDecl, Program, Stmt, TypeDecl},
    jvm_component,
    jvm_source_scaffold::{self as scaffold, SourceUnit},
    original_java_authority::{
        OriginalEncoding, OwnedOriginalAnalysisRequest, TypeOperationExprOrigin,
    },
    source_input::SourceEncoding,
};
use std::{path::PathBuf, sync::Arc};

const SOURCE: &str = r#"public class TypeOperationProofProbe {
 public String cast(Object value){return (String)value;}
 public boolean test(Object value){return value instanceof String;}
 public String nested(Object value){return (String)((String)value);}
}"#;
fn method<'a>(program: &'a Program, name: &str) -> (&'a TypeDecl, &'a MethodDecl) {
    let owner = program
        .types
        .iter()
        .find(|ty| ty.name == "TypeOperationProofProbe")
        .unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap();
    (owner, method)
}
fn value(method: &MethodDecl) -> &Expr {
    let Some(Stmt::Return(Some(expr))) = method.body.as_ref().unwrap().statements.first() else {
        panic!("return expression")
    };
    expr
}
fn value_mut<'a>(program: &'a mut Program, name: &str) -> &'a mut Expr {
    let owner = program
        .types
        .iter_mut()
        .find(|ty| ty.name == "TypeOperationProofProbe")
        .unwrap();
    let method = owner
        .members
        .iter_mut()
        .find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap();
    let Some(Stmt::Return(Some(expr))) = method.body.as_mut().unwrap().statements.first_mut()
    else {
        panic!("return expression")
    };
    expr
}
fn origin(expr: &Expr) -> &TypeOperationExprOrigin {
    match expr {
        Expr::Cast { origin, .. } | Expr::InstanceOf { origin, .. } => origin,
        _ => panic!("type operator"),
    }
}
#[test]
fn parsed_operator_foreign_rebind_and_wrong_kind_are_sticky() {
    let original = crate::parser::parse_java_source_for_jvm(SOURCE);
    let foreign_source = SOURCE.replace("TypeOperationProofProbe", "ElseOperationProofProbe");
    assert_eq!(
        SOURCE.len(),
        foreign_source.len(),
        "foreign unit retains the same site offsets"
    );
    let foreign = crate::parser::parse_java_source_for_jvm(&foreign_source);
    assert!(!original.diagnostics.has_errors() && !foreign.diagnostics.has_errors());
    let owned = origin(value(method(&original.program, "cast").1));
    assert!(owned.original_site().is_some());
    let mut wrong_kind = owned.clone();
    wrong_kind.attach(&original.original_syntax, TypeOperationKind::InstanceOf);
    assert!(wrong_kind.original_site().is_none());
    wrong_kind.attach(&original.original_syntax, TypeOperationKind::Cast);
    assert!(
        wrong_kind.original_site().is_none(),
        "wrong-kind rebind cannot restore authority"
    );
    let mut rebound = owned.clone();
    rebound.attach(&foreign.original_syntax, TypeOperationKind::Cast);
    assert!(rebound.original_site().is_none());
    rebound.attach(&original.original_syntax, TypeOperationKind::Cast);
    assert!(
        rebound.original_site().is_none(),
        "foreign rebind cannot restore authority"
    );
}
#[test]
fn genuine_prepared_operators_reject_absent_swapped_and_modified_current_sites() {
    let work = std::env::temp_dir().join(format!(
        "type-operation-plan-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let path = work.join("TypeOperationProofProbe.java");
    std::fs::write(&path, SOURCE).unwrap();
    let path = path.canonicalize().unwrap();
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
    // A second completed original execution over identical SOURCE bytes has
    // semantically equal String targets, but cannot lend its helper catalog.
    let foreign_original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: request.jdk_home.clone(),
            source_files: request.source_files.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("foreign-owned"),
        })
        .unwrap(),
    );
    assert!(!original.same_owned_execution(&foreign_original));
    let foreign_headers = scaffold::plan(
        foreign_original.clone(),
        &[SourceUnit::read(&request.source_files[0], SourceEncoding::Utf8).unwrap()],
    )
    .unwrap();
    let foreign_expected = scaffold::compile_headers(
        &foreign_headers,
        &scaffold::JavacRequest {
            jdk_home: request.jdk_home.clone(),
            workspace: work.join("foreign-headers"),
            classpath: vec![],
        },
    )
    .unwrap();
    assert!(
        !foreign_expected
            .cast_helpers()
            .matches_environment(&original)
    );
    jvm_component::with_prepared_callbacks(&request, &original, &expected, |frame| {
        let program = &frame.context.support_program;
        let mut mixed_census = frame.census.clone();
        mixed_census.helpers = foreign_expected.cast_helpers().clone();
        for name in ["cast", "test"] {
            let (owner, method) = method(program, name);
            let site = origin(value(method)).original_site().unwrap();
            let selected = frame
                .queries
                .type_operation_selection(
                    &request.source_files[0],
                    site.executable_context(),
                    site,
                )?
                .unwrap();
            let operation = if name == "cast" {
                HelperOperation::CheckCast
            } else {
                HelperOperation::InstanceOf
            };
            assert!(
                mixed_census
                    .helpers
                    .method_for_reference_target(selected.reference_target().unwrap(), operation,)
                    .is_some(),
                "equal target DTO alone would otherwise find the foreign helper"
            );
            let rejected = BodyPlan::build(BodyInput {
                unit: &request.source_files[0],
                environment: &original,
                queries: Some(frame.queries),
                program,
                owner,
                fragment: BodyFragment::Method(method),
                context: site.executable_context(),
                world: frame.world,
                census: &mixed_census,
                provenance: Some(frame.provenance),
            })
            .unwrap();
            assert!(
                rejected
                    .frontiers()
                    .iter()
                    .any(|error| error.code() == "jvm_operation_proof"
                        && error.detail().contains(
                            "cast helper catalog belongs to another owned original execution"
                        )),
                "foreign helper receipt must not compose with current body: {:?}",
                rejected.frontiers()
            );
            assert!(rejected.expressions.iter().all(|entry| !matches!(
                entry.route,
                Route::Planned(
                    Operation::ReferenceCast { helper: Some(_) } | Operation::InstanceOf { .. }
                )
            )));
        }
        for name in ["cast", "test", "nested"] {
            let (owner, method) = method(program, name);
            let context = origin(value(method))
                .original_site()
                .unwrap()
                .executable_context();
            let body = BodyPlan::build(BodyInput {
                unit: &request.source_files[0],
                environment: &original,
                queries: Some(frame.queries),
                program,
                owner,
                fragment: BodyFragment::Method(method),
                context,
                world: frame.world,
                census: frame.census,
                provenance: Some(frame.provenance),
            })
            .unwrap();
            assert!(
                body.frontiers().is_empty(),
                "{name}: {:?}",
                body.frontiers()
            );
            assert!(body.expressions.iter().any(|entry| match &entry.route {
                Route::Planned(
                    Operation::ReferenceCast { helper: Some(_) } | Operation::InstanceOf { .. },
                ) => true,
                _ => false,
            }));
        }
        let predicate_origin = origin(value(method(program, "test").1)).clone();
        for mutation in ["missing", "kind", "nested", "target", "operand"] {
            let mut changed = program.clone();
            let name = if mutation == "nested" {
                "nested"
            } else {
                "cast"
            };
            let current = value_mut(&mut changed, name);
            let Expr::Cast { origin, ty, expr } = current else {
                panic!("source cast")
            };
            match mutation {
                "missing" => *origin = Default::default(),
                "kind" => *origin = predicate_origin.clone(),
                "nested" => {
                    let inner = match expr.as_mut() {
                        Expr::Cast { origin, .. } => origin,
                        _ => panic!("nested cast"),
                    };
                    assert_ne!(origin.original_site(), inner.original_site());
                    std::mem::swap(origin, inner);
                }
                "target" => {
                    *ty = JavaType::Named {
                        name: "java.lang.Object".into(),
                        args: vec![],
                    }
                }
                "operand" => *expr = Box::new(Expr::Literal(crate::java_ir::Literal::Null)),
                _ => unreachable!(),
            }
            let mint = CurrentBodyProvenance::for_prepared_program(
                &changed,
                &original,
                frame.world,
                frame.census,
                frame
                    .context
                    .callable_context
                    .prepared_original_types()
                    .unwrap(),
                &frame.context.external_facts,
            );
            assert_eq!(
                mint.unwrap_err().code(),
                "jvm_body_provenance",
                "{mutation}"
            );
            let (changed_owner, changed_method) = method(&changed, name);
            let context = origin_for_method(program, name);
            let rejected = BodyPlan::build(BodyInput {
                unit: &request.source_files[0],
                environment: &original,
                queries: Some(frame.queries),
                program: &changed,
                owner: changed_owner,
                fragment: BodyFragment::Method(changed_method),
                context,
                world: frame.world,
                census: frame.census,
                provenance: Some(frame.provenance),
            });
            assert_eq!(
                rejected.unwrap_err().code(),
                "jvm_body_provenance",
                "{mutation}"
            );
        }
        Ok(())
    })
    .unwrap();
    std::fs::remove_dir_all(work).unwrap();
}
fn origin_for_method<'a>(
    program: &'a Program,
    name: &str,
) -> &'a crate::original_java_authority::OriginalExecutableContext {
    origin(value(method(program, name).1))
        .original_site()
        .unwrap()
        .executable_context()
}
