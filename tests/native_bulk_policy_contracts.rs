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
