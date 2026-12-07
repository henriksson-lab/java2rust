use super::*;
use crate::call_plan::{CallTargetPlan, plan_call_target_with_external_index_and_args};
use crate::java_ir::Expr;
use crate::types::TypeEnv;

fn planned<'a>(receiver: &'a Expr, method: &'a str, facts: &FactSet, types: &TypeEnv) -> CallTargetPlan<'a> {
    plan_call_target_with_external_index_and_args(
        Some(receiver), method, &[], None, facts, &facts.external_lookup_index(), types,
    )
}

#[test]
fn mark_cursor_contracts_retain_fluent_headers_and_reset_completion() {
    let facts = rust_stdlib_signature_facts();
    let lookup = facts.external_lookup_index();
    for owner in ["ByteBuffer", "java.nio.ByteBuffer", "JavaNioByteBuffer"] {
        let mut types = TypeEnv::new();
        types.insert_local("buffer", crate::parser::parse_type(owner));
        let receiver = Expr::Var("buffer".into(), Default::default());
        for method in ["mark", "reset", "clear", "rewind", "flip"] {
            let abi = facts.facade_abi_for_external_call(owner, method, 0, &[]).unwrap();
            assert_eq!(abi.rust_path, format!("JavaNioByteBuffer::{method}"));
            assert_eq!(abi.receiver, ReceiverAbi::BorrowedSelf);
            assert_eq!(abi.return_slot, FacadeSlot::Owned);
            assert_eq!(abi.result, if method == "reset" { ResultAbi::ResultWrapped } else { ResultAbi::Plain });
            let effect = lookup.external_api_effect_for_call(Some(owner), method, &[]).unwrap();
            assert_eq!(effect.receiver_mutability, ReceiverMutabilityFact::MutatesReceiver);
            assert_eq!(effect.role, ExternalApiRole::FluentMutator);
            assert_eq!(effect.return_type, Some(crate::parser::parse_type("java.nio.ByteBuffer")));
            if method == "reset" {
                assert_eq!(effect.thrown, vec![crate::parser::parse_type("java.nio.InvalidMarkException")]);
            } else {
                assert!(effect.thrown.is_empty());
            }
            assert!(matches!(planned(&receiver, method, &facts, &types),
                CallTargetPlan::ExternalFacadeReceiver { rust_path, result_abi, .. }
                    if rust_path == abi.rust_path && result_abi == abi.result));
        }
    }
    assert_eq!(jdk_exception_binary_name("java.nio.InvalidMarkException"), Some("java.nio.InvalidMarkException"));
    assert!(is_known_throwable_carrier_type("java.nio.InvalidMarkException"));
    assert_eq!(jdk_exception_binary_name("InvalidMarkException"), None);
    assert!(!is_known_throwable_carrier_type("InvalidMarkException"));
    assert!(!native_exception_message_constructor_is_transparent("java.nio.InvalidMarkException"));
}

#[test]
fn cursor_models_cannot_claim_foreign_source_or_binder_owners_and_keep_providers() {
    let facts = rust_stdlib_signature_facts();
    let receiver = Expr::Var("buffer".into(), Default::default());
    for method in ["mark", "reset", "clear", "rewind", "position", "limit", "flip"] {
        for foreign in ["foreign.ByteBuffer", "another.package.ByteBuffer"] {
            assert!(facts.facade_abi_for_external_call(foreign, method, 0, &[]).is_none());
            let mut types = TypeEnv::new();
            types.insert_local("buffer", crate::parser::parse_type(foreign));
            assert!(!matches!(planned(&receiver, method, &facts, &types),
                CallTargetPlan::ExternalFacadeReceiver { rust_path, .. } if rust_path.starts_with("JavaNioByteBuffer::")));
        }
    }
    let mut source = facts.clone();
    let mut source_row = source.type_capability_overrides.iter()
        .find(|row| row.type_name == "ByteBuffer").unwrap().clone();
    source_row.provenance = FactProvenance::ParsedSource;
    source.type_capability_overrides.push(source_row);
    let mut types = TypeEnv::new();
    types.insert_local("buffer", crate::parser::parse_type("ByteBuffer"));
    for method in ["mark", "reset", "clear", "rewind"] {
        assert!(!matches!(planned(&receiver, method, &source, &types),
            CallTargetPlan::ExternalFacadeReceiver { rust_path, .. } if rust_path.starts_with("JavaNioByteBuffer::")));
    }
    types.insert_type_param_bound("ByteBuffer", crate::parser::parse_type("Object"));
    for method in ["mark", "reset", "clear", "rewind"] {
        assert!(!matches!(planned(&receiver, method, &facts, &types),
            CallTargetPlan::ExternalFacadeReceiver { rust_path, .. } if rust_path.starts_with("JavaNioByteBuffer::")));
    }
    for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
        let mut providers = facts.clone();
        for method in ["mark", "reset", "clear", "rewind"] {
            let mut row = facts.facade_abi_for_external_call("java.nio.ByteBuffer", method, 0, &[]).unwrap().clone();
            row.key = CallableKey::method("foreign.ByteBuffer", method, Staticness::Unknown, 0);
            row.provenance = provenance;
            row.rust_path = format!("ForeignProvider::{method}");
            providers.facade_abi_facts.push(row);
            let selected = providers.facade_abi_for_external_call("foreign.ByteBuffer", method, 0, &[]).unwrap();
            assert_eq!(selected.rust_path, format!("ForeignProvider::{method}"));
            assert_eq!(selected.provenance, provenance);
        }
    }
}

#[test]
fn marked_reset_and_caught_message_use_the_real_emitting_method() {
    let source = r#"import java.nio.ByteBuffer;
import java.nio.InvalidMarkException;
class Holder {
 InvalidMarkException value;
 Holder(InvalidMarkException value) { this.value = value; }
 InvalidMarkException get() { return value; }
}
class P {
 static InvalidMarkException capture(ByteBuffer value) {
  try { value.reset(); throw new Error("reset unexpectedly succeeded"); }
  catch (InvalidMarkException error) { return error; }
 }
 static InvalidMarkException echo(InvalidMarkException error) { return error; }
 static boolean run(ByteBuffer value) {
  try { value.reset(); return false; }
  catch (InvalidMarkException error) { return error.getMessage() == null; }
 }
 static boolean stored(ByteBuffer value) {
  InvalidMarkException first = capture(value);
  InvalidMarkException second = first;
  Holder holder = new Holder(second);
  return (Object) holder.get() == (Object) echo(first);
 }
}"#;
    let emitted = crate::lower::publication_test_lower_owner(
        vec![("P.java", source)], "P", "run", "P",
    );
    let method = emitted.split("fn run(").nth(1).expect("actual SOURCE method");
    assert!(!method.contains("compile_error!"), "{method}");
    assert!(method.contains(".reset()?") && method.contains("get_message"), "{method}");
    assert!(method.contains("java.nio.InvalidMarkException"), "{method}");
    for name in ["capture", "echo"] {
        let signature = emitted.lines().find(|line| line.contains(&format!("pub fn {name}(")))
            .expect("actual typed SOURCE signature");
        assert!(signature.contains("JavaException") && !signature.contains("InvalidMarkException"),
            "typed exception must share the caught header carrier: {signature}");
    }
    assert!(!emitted.contains("compile_error!"), "{emitted}");
    let holder = crate::lower::publication_test_lower_owner(
        vec![("P.java", source)], "P", "run", "Holder",
    );
    assert!(!holder.contains("compile_error!"), "{holder}");
    let field = holder.lines().find(|line| line.contains("value:") && !line.contains("fn "))
        .expect("actual typed SOURCE field");
    assert!(field.contains("JavaException") && !field.contains("InvalidMarkException"), "{field}");
    let getter = holder.lines().find(|line| line.contains("pub fn get("))
        .expect("actual typed SOURCE getter");
    assert!(getter.contains("JavaException") && !getter.contains("InvalidMarkException"), "{getter}");
}
