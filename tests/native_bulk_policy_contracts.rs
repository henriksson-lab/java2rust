#[path = "common/mod.rs"]
mod common;

const MINIMAL: &str = include_str!("fixtures/NativeBulkPolicyMinimalProbe.java");
const EFFECTS: &str = include_str!("fixtures/NativeBulkPolicyEffectsProbe.java");
const SYNC: &str = include_str!("fixtures/NativeBulkSyncPolicyProbe.java");
const REQUIRED_COPY: &str = include_str!("fixtures/RequiredToNullableBulkCopyProbe.java");
const FIELD_ORDER: &str = include_str!("fixtures/NativeBulkReceiverFieldOrderProbe.java");

fn original(owner: &str, source: &str) -> String {
    use std::{fs, process::Command, time::{SystemTime, UNIX_EPOCH}};
    let root = std::env::temp_dir().join(format!("java2rust-native-bulk-policy-{owner}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();
    fs::create_dir(root.join("empty")).unwrap();
    fs::write(root.join(format!("{owner}.java")), source).unwrap();
    let compiled = Command::new("javac").args(["-proc:none", "-encoding", "UTF-8", "-classpath"]).arg(root.join("empty"))
        .arg("-sourcepath").arg(root.join("empty")).arg("-d").arg(&root).arg(root.join(format!("{owner}.java"))).output().unwrap();
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut previous = None;
    for _ in 0..2 {
        let output = Command::new("java").arg("-cp").arg(&root).arg(owner).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let stdout = String::from_utf8(output.stdout).unwrap();
        if let Some(previous) = &previous { assert_eq!(previous, &stdout); }
        previous = Some(stdout);
    }
    previous.unwrap()
}

fn standalone(owner: &str, source: &str) {
    let expected = original(owner, source);
    assert!(!expected.is_empty());
    let translation = new_java2rust::translate_source(source);
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let tests = format!("#[test] fn original_main_checks_null_order_and_aliases() {{ {owner}::main(&[]).unwrap(); }}");
    common::cargo_test_generated_modules("native_bulk_policy_standalone", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translation.rust, tests: Box::leak(tests.into_boxed_str()),
    }]);
}

fn production(owner: &str, source: &str) {
    let expected = original(owner, source);
    let (output, _) = common::cargo_observe_translated_batch_sources(
        "native_bulk_policy_production",
        &[new_java2rust::BatchSource::new(format!("{owner}.java"), source)],
        &format!("fn main() {{ translated::{owner}::main(&[]).unwrap(); }}"),
    );
    assert_eq!(output.stdout, expected);
}

#[test]
fn receiver_field_order_standalone() {
    use std::{fs, process::Command, time::{SystemTime, UNIX_EPOCH}};
    let expected = original("NativeBulkReceiverFieldOrderProbe", FIELD_ORDER);
    let translation = new_java2rust::translate_source(FIELD_ORDER);
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let root = std::env::temp_dir().join(format!("java2rust-native-bulk-field-observer-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("generated.rs"), translation.rust).unwrap();
    // This original reports its checks as data, so compare all stdout rather
    // than merely asserting that main returned. The observer has no algorithm.
    fs::write(root.join("observer.rs"), r#"
#![allow(warnings)]
mod translated { include!("generated.rs"); }
fn main() { translated::NativeBulkReceiverFieldOrderProbe::main(&[]).unwrap(); }
"#).unwrap();
    let executable = root.join("observer");
    let compiled = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition=2024", "--crate-name", "native_bulk_field_observer"])
        .arg(root.join("observer.rs")).arg("-o").arg(&executable).output().unwrap();
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let output = Command::new(executable).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
#[test] fn receiver_field_order_production() { production("NativeBulkReceiverFieldOrderProbe", FIELD_ORDER); }

#[test] fn required_getters_standalone() { standalone("RequiredToNullableBulkCopyProbe", REQUIRED_COPY); }
#[test] fn required_getters_production() { production("RequiredToNullableBulkCopyProbe", REQUIRED_COPY); }

#[test] fn alias_null_standalone() { standalone("NativeBulkPolicyMinimalProbe", MINIMAL); }
#[test] fn alias_null_production() { production("NativeBulkPolicyMinimalProbe", MINIMAL); }
#[test] fn policies_and_effects_standalone() { standalone("NativeBulkPolicyEffectsProbe", EFFECTS); }
#[test] fn policies_and_effects_production() { production("NativeBulkPolicyEffectsProbe", EFFECTS); }
#[test] fn sync_alias_standalone() { standalone("NativeBulkSyncPolicyProbe", SYNC); }
#[test] fn sync_alias_production() { production("NativeBulkSyncPolicyProbe", SYNC); }

#[test]
fn pure_policy_has_no_clone_bound_and_releases_local_and_sync_guards() {
    let translation = new_java2rust::translate_source(MINIMAL);
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    common::cargo_test_generated_modules("native_bulk_policy_runtime", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translation.rust, tests: r#"
mod pure_policy_probe {
    use super::*;
    struct Token;
    #[test]
    fn no_clone_or_provider_read_for_preflight() {
        let source = std::rc::Rc::new(std::cell::RefCell::new(JavaNativeCollection::list(vec![Token], true)));
        let readonly = std::rc::Rc::new(std::cell::RefCell::new(JavaNativeCollection::unmodifiable_from_local_collection(source.clone())));
        let result = { readonly.borrow().preflight_add_all_result() };
        assert!(result.is_err());
        assert!(readonly.try_borrow_mut().is_ok());
        assert!(source.try_borrow_mut().is_ok());
        let fixed = JavaNativeCollection::list(vec![Token], false);
        assert!(fixed.preflight_add_all_result().is_ok());
        let empty: JavaNativeCollection<Token> = JavaNativeCollection::immutable_empty(true);
        assert!(empty.preflight_add_all_result().is_ok());
        let singleton = JavaNativeCollection::immutable_singleton(Token, true);
        assert!(singleton.preflight_add_all_result().is_ok());
        let source = std::sync::Arc::new(std::sync::Mutex::new(JavaSyncNativeCollection::list(vec![Token], true)));
        let readonly = std::sync::Arc::new(std::sync::Mutex::new(JavaSyncNativeCollection::unmodifiable_from_sync_collection(source.clone())));
        let result = { readonly.lock().unwrap().preflight_add_all_result() };
        assert!(result.is_err());
        assert!(readonly.try_lock().is_ok());
        assert!(source.try_lock().is_ok());
    }
}
"#,
    }]);
}

// This exact historical six-row original remains independent from the two-row
// retained-policy reduction. Both routes compare every output byte with JVM.
const FULL_SIX: &str = include_str!("fixtures/NativeBulkPolicyProbe.java");

#[test]
fn full_six_standalone() {
    use std::{fs, process::Command, time::{SystemTime, UNIX_EPOCH}};
    let expected = original("NativeBulkPolicyProbe", FULL_SIX);
    let translation = new_java2rust::translate_source(FULL_SIX);
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let root = std::env::temp_dir().join(format!("java2rust-native-bulk-full-six-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("generated.rs"), translation.rust).unwrap();
    fs::write(root.join("observer.rs"), r#"
#![allow(warnings)]
mod translated { include!("generated.rs"); }
fn main() { translated::NativeBulkPolicyProbe::main(&[]).unwrap(); }
"#).unwrap();
    let executable = root.join("observer");
    let compiled = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition=2024", "--crate-name", "native_bulk_full_six_observer"])
        .arg(root.join("observer.rs")).arg("-o").arg(&executable).output().unwrap();
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let output = Command::new(executable).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
#[test] fn full_six_production() { production("NativeBulkPolicyProbe", FULL_SIX); }


const IDENTITY_SET: &str = include_str!("fixtures/IdentitySetSnapshotProbe.java");

fn verify_certified_identity_set_snapshot(source: &str, sync_domain: bool) {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use std::{path::PathBuf, sync::Arc};
    let expected = original("IdentitySetSnapshotProbe", source);
    assert_eq!(expected, "0\n");
    let root = std::env::temp_dir().join(format!("java2rust-identity-set-owned-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("IdentitySetSnapshotProbe.java");
    std::fs::write(&path, source).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    // The opt-in owned universe is explicit. translate_source's default route
    // remains JVM-free; no test or translator-wide environment mutation.
    let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
        source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8,
        workspace: root.join("analysis"),
    }).unwrap());
    let mut facts = new_java2rust::facts::FactSet::default();
    facts.original_object_equals_context = Some(environment.object_equals_context(&[(path.clone(), &parsed)]).unwrap());
    facts.original_anonymous_class_context = Some(environment.anonymous_class_context(&[(path.clone(), &parsed)]).unwrap());
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let units = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let translated = new_java2rust::translate_source_with_facts_and_original_type_context(source, &facts,
        new_java2rust::OriginalTypeSelectionBinding { context: &context, units: &units });
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(translated.rust.contains("__java_identity_set_hash_witness"), "selected Set path must not be vacuous");
    assert!(translated.rust.contains("__java_identity_set_equals_witness"));
    assert!(translated.rust.contains(if sync_domain { "JavaSyncNativeCollection::set(" } else { "JavaNativeCollection::set(" }),
        "selected birth must use its actual final allocation domain");
    assert!(!translated.rust.contains("collect::<std::collections::HashSet"));
    let owner = translated.rust.find("impl IdentitySetSnapshotProbe").expect("actual source owner implementation");
    let owner_methods = &translated.rust[owner..];
    let forward = owner_methods.find("pub fn forward").expect("actual generic source forwarder");
    let forward_header = owner_methods[forward..].split('{').next().unwrap();
    assert!(!forward_header.contains("Clone"), "a retained header forwarder must not clone its generic payload: {forward_header}");
    // Full production crates currently use 2021. Its tail-expression drop
    // order must work as well as the suite's default 2024 behavior.
    for edition in ["2021", "2024"] {
    common::cargo_verify_generated_modules_with_edition("identity_set_snapshot", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translated.rust.clone(),
        tests: r#"
mod identity_set_snapshot_observer {
    use super::*;
    #[test] fn original_checks_all_retained_paths() { assert_eq!(IdentitySetSnapshotProbe::run().unwrap(), 0); }
}
"#,
    }], "test", edition);
    }
    std::fs::remove_dir_all(root).unwrap();
}


#[test]
fn certified_identity_set_snapshot_retains_collection_aliases_and_cursor_policy() {
    verify_certified_identity_set_snapshot(IDENTITY_SET, false);
}

#[test]
fn certified_identity_set_snapshot_joins_static_domain_without_rewrapping_aliases() {
    // A separate original Java program changes only where the collection root
    // is retained. Its unchanged checks still define the behavioral oracle.
    let source = IDENTITY_SET.replace("Collection<Key> saved;", "static Collection<Key> saved;")
        .replace("holder.saved", "IdentitySetSnapshotProbe.saved")
        .replace("private final Map<Integer, Key> retained;", "private static Map<Integer, Key> retained;");
    assert_ne!(source, IDENTITY_SET);
    verify_certified_identity_set_snapshot(&source, true);
}
