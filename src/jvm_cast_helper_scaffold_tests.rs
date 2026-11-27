use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
#[test]
fn genuine_result_uses_add_only_standalone_helper_and_keep_definition_world_sealed() {
    genuine_helper_case(Some("helperprobe"));
}
#[test]
fn genuine_unnamed_source_targets_select_an_unnamed_standalone_helper() {
    genuine_helper_case(None);
}
fn genuine_helper_case(package: Option<&str>) {
    let package_clause = package
        .map(|name| format!("package {name};\n"))
        .unwrap_or_default();
    let target_binary = package
        .map(|name| format!("{name}.Target"))
        .unwrap_or_else(|| "Target".into());
    let target_internal = target_binary.replace('.', "/");
    let root = std::env::temp_dir().join(format!(
        "cast-helper-scaffold-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let probe = root.join("Probe.java");
    let target = root.join("Target.java");
    std::fs::write(
        &probe,
        format!(
            "{package_clause}{}",
            r#"public class Probe {
 @SuppressWarnings("unchecked") static <T> T id(Object value){return (T)value;}
 public static String text(Object value){return Probe.<String>id(value);}
 public static Target target(Object value){return Probe.<Target>id(value);}
 public static Target[] array(Object value){return Probe.<Target[]>id(value);}
 public static Object wide(Object value){return Probe.<String>id(value);}
 public static Target explicit(Object value){return (Target)value;}
 public static String explicitText(Object value){return (String)value;}
 public static boolean isTarget(Object value){return value instanceof Target;}
 public static boolean isText(Object value){return value instanceof String;}
}"#
        ),
    )
    .unwrap();
    std::fs::write(
        &target,
        format!("{package_clause}public final class Target {{}}"),
    )
    .unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let environment = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(
            &crate::original_java_authority::OwnedOriginalAnalysisRequest {
                jdk_home: jdk.clone(),
                source_files: vec![probe.clone(), target.clone()],
                encoding: crate::original_java_authority::OriginalEncoding::Utf8,
                workspace: root.join("original"),
            },
        )
        .unwrap(),
    );
    let units = vec![
        SourceUnit::read(&probe, SourceEncoding::Utf8).unwrap(),
        SourceUnit::read(&target, SourceEncoding::Utf8).unwrap(),
    ];
    let without_helpers = render(&units, Some(&environment)).unwrap();
    let headers = plan(environment.clone(), &units).unwrap();
    let (helper_path, helper_source) = headers.cast_helpers.generated_source().unwrap().unwrap();
    if package.is_none() {
        assert_eq!(helper_path.components().count(), 1);
        assert!(!helper_source.starts_with("package "));
    } else {
        assert!(helper_source.starts_with("package java2rust.generated;\n"));
        assert_eq!(helper_path.parent(), Some(Path::new("java2rust/generated")));
    }

    assert_eq!(headers.callbacks.len(), without_helpers.callbacks.len());
    assert_eq!(headers.sources.len(), without_helpers.sources.len() + 1);
    for original in &without_helpers.sources {
        let matching = headers
            .sources
            .iter()
            .filter(|s| s.relative_path == original.relative_path)
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1);
        assert_eq!(
            matching[0].text, original.text,
            "SOURCE nesting/body edits changed"
        );
    }
    let duplicate_headers = plan(environment.clone(), &units).unwrap();
    assert_eq!(
        headers.cast_helpers.generated_source().unwrap(),
        duplicate_headers.cast_helpers.generated_source().unwrap()
    );
    let first = Arc::new(
        compile_headers(
            &headers,
            &JavacRequest {
                jdk_home: jdk.clone(),
                workspace: root.join("headers-one"),
                classpath: vec![],
            },
        )
        .unwrap(),
    );
    let second = compile_headers(
        &headers,
        &JavacRequest {
            jdk_home: jdk,
            workspace: root.join("headers-two"),
            classpath: vec![],
        },
    )
    .unwrap();
    let catalog = first.cast_helpers();
    catalog.validate_environment(&environment).unwrap();
    let key = catalog.class_key().expect("cast helper");
    if package.is_none() {
        assert!(!key.binary_name().contains('.'));
    } else {
        assert!(key.binary_name().starts_with("java2rust.generated."));
    }
    assert_eq!(
        helper_path,
        PathBuf::from(format!("{}.java", key.binary_name().replace('.', "/")))
    );

    key.validate_in(&first).unwrap();
    assert!(
        key.validate_in(&second).is_err(),
        "same names/bytes from second definition epoch are not same loader-world authority"
    );
    assert_eq!(
        first.class_bytes(key.binary_name()),
        second.class_bytes(key.binary_name())
    );
    let mut seen = BTreeSet::new();
    let mut nocheck = false;
    for row in environment.result_use_inventory().unwrap() {
        if row.kind() == crate::original_java_authority::ResultUseKind::NoCheck {
            nocheck = true;
            assert!(row.targets().is_empty());
        }
        for target in row.targets() {
            let method = catalog
                .method_for_target(target)
                .expect("eligible positive cast target");
            catalog
                .validate_member(method.owner(), method.name(), method.descriptor())
                .unwrap();
            assert_eq!(method.target_descriptor(), target.descriptor());
            seen.insert(target.descriptor().to_string());
        }
    }
    assert!(nocheck);
    assert_eq!(
        seen,
        [
            "Ljava/lang/String;".to_owned(),
            format!("L{target_internal};"),
            format!("[L{target_internal};")
        ]
        .into_iter()
        .collect()
    );
    use crate::{
        jvm_cast_helpers::HelperOperation as Op, original_java_authority::TypeOperationCompletion,
    };
    let mut predicates = BTreeSet::new();
    let mut explicit_casts = BTreeSet::new();
    let mut identity = false;
    for row in environment.type_operation_inventory().unwrap() {
        let operation = match row.completion() {
            TypeOperationCompletion::ReferenceCast => Op::CheckCast,
            TypeOperationCompletion::InstanceOf => Op::InstanceOf,
            TypeOperationCompletion::ObjectIdentity => {
                identity = true;
                assert!(row.reference_target().is_none());
                continue;
            }
        };
        let target = row.reference_target().unwrap();
        let method = catalog
            .method_for_reference_target(target, operation)
            .unwrap();
        assert_eq!(method.operation(), operation);
        assert_eq!(method.descriptor(), operation.descriptor());
        catalog
            .validate_member(method.owner(), method.name(), method.descriptor())
            .unwrap();
        let wrong = match operation {
            Op::CheckCast => Op::InstanceOf,
            Op::InstanceOf => Op::CheckCast,
        };
        assert!(method
            .owner()
            .validate_method(method.name(), wrong.descriptor())
            .is_err());
        match operation {
            Op::CheckCast => {
                explicit_casts.insert(target.descriptor().to_owned());
                let result_method = catalog.method_for_target(target).unwrap();
                assert_eq!(
                    result_method, method,
                    "same target cast deduplicates across independent authorities"
                );
            }
            Op::InstanceOf => {
                predicates.insert(target.descriptor().to_owned());
            }
        }
    }
    assert!(
        identity,
        "the genuine erased T cast needs no mechanical operation"
    );
    let expected_types = BTreeSet::from([
        "Ljava/lang/String;".to_owned(),
        format!("L{target_internal};"),
    ]);
    assert_eq!(predicates, expected_types);
    assert_eq!(explicit_casts, expected_types);
    assert!(helper_source.contains(" instanceof "));
    assert!(!helper_source.contains("static {"));
    let definitions =
        crate::jvm_definition_plan::DefinitionPlan::from_expected(first.clone()).unwrap();
    let order = definitions.order();
    assert!(
        order.iter().position(|s| s == &target_binary).unwrap()
            < order.iter().position(|s| s == key.binary_name()).unwrap()
    );
    assert_eq!(
        first.classes().len(),
        4,
        "both Source types/Bridge/helper all retained"
    );
    std::fs::remove_dir_all(root).unwrap();
}
