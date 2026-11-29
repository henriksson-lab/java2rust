use super::*;
use crate::java_ir::{Expr, Member};
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"public class TypeOperationProbe {
 static Object keep(Object value){return value;}
 Object callBeforeOpaque(Object value){return keep(value);}
 Object cast(Object value){return (String)value;}
 boolean test(Object value){return value instanceof String;}
 Object source(Object value){return (Target)value;}
 static <T> T identity(Object value){return (T)value;}
 Object object(Object value){return (Object)value;}
 static <T extends Object & java.io.Serializable> T multi(Object value){return (T)value;}
 Object boxed(){return (String)(Object)1;}
 int primitive(Object value){return (int)value;}
 boolean pattern(Object value){return value instanceof String text;}
 static <T> Object array(Object value){return (T[])value;}
 Object nested(Object value){return (String)(String)value;}
 Object localCast(Object value){class Local {} return (Local)value;}
 Object localMemberCast(Object value){class Local{class Member<T>{Object localMemberIdentity(Object value){return (T)value;}}} return (Local.Member)value;}
 void localBinder(){class Local<T>{Object localIdentity(Object value){return (T)value;}}}
 Object anonymous(){return new Object(){Object anonymousCast(Object value){return (String)value;}};}
}
"#;
fn origins(parsed: &crate::parser::ParsedProgram) -> Vec<TypeOperationExprOrigin> {
    let mut found = vec![];
    for member in &parsed.program.types[0].members {
        if let Member::Method(method) = member {
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(
                    body,
                    &mut |expression| match expression {
                        Expr::Cast { origin, .. } | Expr::InstanceOf { origin, .. } => {
                            found.push(origin.clone())
                        }
                        _ => {}
                    },
                );
            }
        }
    }
    found
}
#[test]
fn explicit_operator_origin_is_native_syntax_kind_exact_and_sticky() {
    let native = crate::parser::parse_java_source(SOURCE);
    let jvm = crate::parser::parse_java_source_for_jvm(SOURCE);
    assert!(!native.diagnostics.has_errors());
    assert!(!jvm.diagnostics.has_errors());
    let captured = origins(&jvm);
    assert!(!captured.is_empty());
    assert_eq!(origins(&native), captured,
        "operator syntax provenance is shared without enabling JVM execution");
    let origin = captured
        .iter()
        .find(|origin| {
            origin
                .original_site()
                .is_some_and(|site| site.kind() == TypeOperationKind::Cast)
        })
        .unwrap();
    let mut clone = origin.clone();
    clone.attach(&jvm.original_syntax, TypeOperationKind::Cast);
    assert_eq!(&clone, origin);
    clone.attach(&jvm.original_syntax, TypeOperationKind::InstanceOf);
    assert!(clone.original_site().is_none());
    clone.attach(&jvm.original_syntax, TypeOperationKind::Cast);
    assert!(clone.original_site().is_none());
    let foreign = crate::parser::parse_java_source_for_jvm(
        &SOURCE.replace("TypeOperationProbe", "DifferentClass"),
    );
    let mut clone = origin.clone();
    clone.attach(&foreign.original_syntax, TypeOperationKind::Cast);
    assert!(clone.original_site().is_none());
    clone.attach(&jvm.original_syntax, TypeOperationKind::Cast);
    assert!(clone.original_site().is_none());
    let nested = captured
        .iter()
        .filter_map(|origin| origin.original_site())
        .filter(|site| {
            SOURCE[site.whole_span().start()..site.whole_span().end()].ends_with("(String)value")
        })
        .collect::<Vec<_>>();
    assert!(nested.len() >= 2);
    assert_ne!(nested[0].whole_span(), nested[1].whole_span());
}
#[test]
fn owned_explicit_operator_epoch_retains_reference_binder_and_closed_frontiers() {
    let work = std::env::temp_dir().join(format!(
        "owned-type-operations-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("TypeOperationProbe.java");
    let target = work.join("Target.java");
    std::fs::write(&source, SOURCE).unwrap();
    std::fs::write(&target, "public class Target { static Object keep(Object value){return value;} public Object unaffected(Object value){return keep(value);} }").unwrap();
    let request = OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        source_files: vec![source.clone(), target],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("jvm"),
    };
    let mut legacy_request = request.clone();
    legacy_request.workspace = work.join("legacy");
    let legacy = VerifiedOriginalEnvironment::analyze(&legacy_request).unwrap();
    assert!(!legacy.has_type_operation_epoch());
    assert!(legacy.type_operation_inventory().unwrap().is_empty());
    assert!(!legacy.observations().contains("TYPE_OPERATION"));
    let env = VerifiedOriginalEnvironment::analyze_jvm(&request).unwrap();
    assert!(env.has_type_operation_epoch());
    let parsed = crate::parser::parse_java_source_for_jvm(SOURCE);
    let inventory = env.type_operation_inventory().unwrap();
    assert_eq!(inventory.len(), 8);
    assert!(inventory.iter().any(|row| {
        row.reference_target()
            .is_some_and(|target| target.source_declaration().is_some())
    }));
    assert_eq!(
        inventory
            .iter()
            .filter(|row| row.completion() == TypeOperationCompletion::ObjectIdentity)
            .count(),
        2
    );
    let mut supported = 0;
    let mut refused = 0;
    env.with_planning_queries(|queries|{
        for site in parsed.original_syntax.type_operation_sites(){
            let spelling=&SOURCE[site.whole_span().start()..site.whole_span().end()];
            let found=queries.type_operation_selection(&source,site.executable_context(),site);
            if spelling=="(T)value"&&matches!(site.executable_context(),OriginalExecutableContext::NamedCallable(id)if matches!(id.original_name(),"multi"|"localIdentity"|"localMemberIdentity"))
                ||matches!(spelling,"(Object)1"|"(int)value"|"(T[])value"|"(Local)value"|"(Local.Member)value")
                ||spelling.contains("instanceof String text")
                ||matches!(site.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()=="anonymousCast"){
                assert!(!matches!(found,Ok(Some(_))),"unsupported {spelling}");refused+=1;continue;
            }
            let selected=found.unwrap().expect(spelling);assert_eq!(selected.original_site(),site);
            if selected.completion()==TypeOperationCompletion::ObjectIdentity{assert!(selected.reference_target().is_none());assert_eq!(selected.target_erasure_descriptor(),"Ljava/lang/Object;");}
            supported+=1;
        }
        Ok(())
    }).unwrap();
    assert_eq!(supported, 8);
    assert!(refused >= 4);
    let first = inventory[0].original_site();
    assert!(
        env.type_operation_selection(&source, first.executable_context(), first)
            .unwrap()
            .is_some()
    );
    let other = inventory
        .iter()
        .find(|entry| entry.context() != first.executable_context())
        .unwrap();
    assert!(
        env.type_operation_selection(&source, other.context(), first)
            .unwrap()
            .is_none()
    );
    let foreign = crate::parser::parse_java_source_for_jvm(
        &SOURCE.replace("TypeOperationProbe", "DifferentClass"),
    );
    let site = &foreign.original_syntax.type_operation_sites()[0];
    assert!(
        env.type_operation_selection(&source, site.executable_context(), site)
            .unwrap()
            .is_none()
    );
    let (_, tail) = result_use::split_observations(env.observations()).unwrap();
    let rows = tail
        .lines()
        .filter(|line| line.starts_with("EXECUTABLE_TYPE_OPERATION_V1\t"))
        .map(|line| {
            line.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect::<Vec<_>>();
    let unsupported_locals = rows
        .iter()
        .filter(|row| {
            row[9].contains('$')
                || matches!(row[13].as_str(), "(Local)value" | "(Local.Member)value")
        })
        .collect::<Vec<_>>();
    assert_eq!(
        unsupported_locals.len(),
        5,
        "local/anonymous and their member caller/target ancestry all observed"
    );
    for row in unsupported_locals {
        assert_eq!(row[37], "UNSUPPORTED");
        assert!(row[38].starts_with("local/anonymous"));
        assert!(row[28].is_empty(), "no local target helper authority");
        assert!(
            row[29..37].iter().all(|field| field.is_empty()),
            "no unrepresented binder identity"
        );
    }
    // The original keep() call is visited before javac's opaque lowered
    // expression. Revoking the WHOLE owner must clear that earlier NoCheck.
    let uses = tail
        .lines()
        .filter(|line| line.starts_with("EXECUTABLE_RESULT_USE_V1\t"))
        .map(|line| {
            line.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect::<Vec<_>>();
    let affected = uses
        .iter()
        .filter(|row| row[18] == "TypeOperationProbe")
        .collect::<Vec<_>>();
    assert_eq!(affected.len(), 1);
    assert!(affected[0][4].contains("callBeforeOpaque"));
    assert_eq!(affected[0][24], "UNSUPPORTED");
    assert_eq!(affected[0][25], "NON_PUBLIC_GENERATE_SUBTREE");
    assert_eq!(
        affected[0][26], "1",
        "earlier original call was genuinely observed"
    );
    assert!(
        affected[0][27].is_empty(),
        "no stale cast tape/NoCheck survives"
    );
    let unaffected = uses
        .iter()
        .filter(|row| row[18] == "Target")
        .collect::<Vec<_>>();
    assert_eq!(unaffected.len(), 1);
    assert!(unaffected[0][4].contains("unaffected"));
    assert_eq!(unaffected[0][24], "POSITIVE_NO_CHECK");
    assert_eq!(unaffected[0][26], "1");
    let completed = env.result_use_inventory().unwrap();
    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].selected_owner(), "Target");
    assert!(
        tail.lines()
            .any(|line| line.starts_with("RESULT_USE_CLASS_OUTPUT_V1\t")),
        "generation continued to actual class outputs"
    );
    let positive = rows.iter().find(|row| row[37] == "REFERENCE_CAST").unwrap();
    for index in [
        1, 9, 10, 11, 13, 14, 16, 17, 19, 20, 21, 22, 23, 24, 25, 28, 37, 39, 40,
    ] {
        let mut changed = positive.clone();
        changed[index] = "broken".into();
        assert!(
            parse_row(&changed, &env.sources, &mut BTreeMap::new()).is_err(),
            "malformed column{index}"
        );
    }
    let identity = rows
        .iter()
        .find(|row| row[42] == "SINGLE_JAVA_BASE_OBJECT_BOUND_V1")
        .unwrap();
    for index in [29, 30, 32, 33, 34, 35, 36, 41, 42] {
        let mut changed = identity.clone();
        changed[index] = "broken".into();
        assert!(
            parse_row(&changed, &env.sources, &mut BTreeMap::new()).is_err(),
            "binder column{index}"
        );
    }
    let first_line = tail
        .lines()
        .find(|line| line.starts_with("EXECUTABLE_TYPE_OPERATION_V1\t"))
        .unwrap();
    assert!(
        parse_epoch(
            &format!("{first_line}\n{tail}"),
            &env.sources,
            &mut BTreeMap::new()
        )
        .is_err()
    );
    let missing = tail
        .lines()
        .filter(|line| !line.starts_with("TYPE_OPERATION_EPOCH_V1\t"))
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    assert!(parse_epoch(&missing, &env.sources, &mut BTreeMap::new()).is_err());
    assert!(
        parse_epoch(
            &format!("{tail}{first_line}\n"),
            &env.sources,
            &mut BTreeMap::new()
        )
        .is_err()
    );
    std::fs::write(&source, format!("{SOURCE}\n//stale")).unwrap();
    assert!(
        env.type_operation_selection(&source, first.executable_context(), first)
            .is_err()
    );
    std::fs::remove_dir_all(work).unwrap();
}
