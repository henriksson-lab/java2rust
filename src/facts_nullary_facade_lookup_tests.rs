//! Nullary arity determines the complete argument descriptor. Nonzero arity
//! still cannot choose between typed overloads without argument types.
use super::*;
use crate::java_ir::{Expr, JavaType};
use crate::types::TypeEnv;

fn row(owner: &str, method: &str, params: Vec<TypePattern>, staticness: Staticness,
    path: &str, provenance: FactProvenance) -> FacadeAbiFact
{
    FacadeAbiFact {
        key: CallableKey::method_with_params(owner, method, staticness, params.clone()),
        rust_path: path.into(),
        receiver: if staticness == Staticness::Static { ReceiverAbi::AssociatedFunction } else { ReceiverAbi::BorrowedSelf },
        args: vec![FacadeSlot::Owned; params.len()], return_slot: FacadeSlot::Owned,
        result: ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None, provenance,
    }
}
fn agree<'a>(facts: &'a FactSet, owner: &str, method: &str) -> Option<&'a FacadeAbiFact> {
    let arity = facts.facade_abi_for_external_method(owner, method, 0);
    let actual = facts.facade_abi_for_external_call(owner, method, 0, &[]);
    assert_eq!(arity, actual, "same complete empty-argument invocation: {owner}.{method}");
    arity
}

#[test]
fn nullary_method_lookup_selects_the_same_typed_instance_and_static_descriptors() {
    for staticness in [Staticness::Instance, Staticness::Static] {
        let mut facts = FactSet::default();
        facts.facade_abi_facts.push(row("sample.Widget", "read", vec![], staticness,
            "sample_runtime::read", FactProvenance::BuiltinExternalModel));
        let selected = agree(&facts, "sample.Widget", "read").expect("complete nullary descriptor");
        assert_eq!(selected.key.staticness(), staticness);
        assert_eq!(selected.rust_path, "sample_runtime::read");
    }
}

#[test]
fn nonzero_method_lookup_does_not_guess_a_typed_overload_from_arity() {
    let mut facts = FactSet::default();
    for (argument, path) in [("String", "sample_runtime::text"), ("int", "sample_runtime::number")] {
        facts.facade_abi_facts.push(row("sample.Widget", "read", vec![TypePattern::exact(argument)],
            Staticness::Instance, path, FactProvenance::BuiltinExternalModel));
    }
    assert!(facts.facade_abi_for_external_method("sample.Widget", "read", 1).is_none());
    assert_eq!(facts.facade_abi_for_external_call("sample.Widget", "read", 1, &[JavaType::String])
        .unwrap().rust_path, "sample_runtime::text");
    assert!(facts.facade_abi_for_external_method("sample.Widget", "read", 2).is_none());
}

#[test]
fn nullary_lookup_preserves_explicit_provider_priority_over_builtin_rows() {
    let mut facts = FactSet::default();
    // A legacy builtin leaf alias yields to the external provider's exact
    // qualified owner. Preserve the actual-call selector's existing policy.
    for (owner, provenance, path) in [
        ("Widget", FactProvenance::BuiltinExternalModel, "builtin::read"),
        ("sample.Widget", FactProvenance::ExternalLibraryPack, "external::read"),
        ("sample.Widget", FactProvenance::UserOverride, "user::read"),
    ] {
        facts.facade_abi_facts.push(row(owner, "read", vec![], Staticness::Instance, path, provenance));
        assert_eq!(agree(&facts, "sample.Widget", "read").unwrap().rust_path, path);
    }
    // Insertion order does not promote a later builtin over an explicit user.
    facts.facade_abi_facts.push(row("sample.Widget", "read", vec![], Staticness::Instance,
        "late_builtin::read", FactProvenance::BuiltinExternalModel));
    assert_eq!(agree(&facts, "sample.Widget", "read").unwrap().rust_path, "user::read");
}

#[test]
fn nullary_lookup_keeps_actual_call_source_and_native_operation_owner_vetoes() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    assert!(agree(&facts, "StringReader", "read").is_some());
    assert!(agree(&facts, "java.io.StringReader", "read").is_some());
    assert!(agree(&facts, "foreign.StringReader", "read").is_none(),
        "a familiar leaf must not gain the builtin native Reader backend");
    let parsed = crate::parser::parse_java_source("class StringReader { int read() { return 7; } }");
    let mut source = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics).facts;
    source.facade_abi_facts.extend(facts.facade_abi_facts);
    assert!(agree(&source, "StringReader", "read").is_none());
    source.facade_abi_facts.push(row("StringReader", "read", vec![], Staticness::Instance,
        "explicit_source_backend::read", FactProvenance::UserOverride));
    assert_eq!(agree(&source, "StringReader", "read").unwrap().rust_path,
        "explicit_source_backend::read", "explicit authority remains intentional");
}

#[test]
fn builtin_byte_array_nullary_text_plan_uses_its_selected_logical_string_endpoint() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    for owner in ["ByteArrayOutputStream", "java.io.ByteArrayOutputStream"] {
        assert_eq!(agree(&facts, owner, "toString").unwrap().rust_path,
            "ByteArrayOutputStream::to_java_string");
        let mut env = TypeEnv::new();
        env.insert_local("bytes", JavaType::Named { name: owner.into(), args: vec![] });
        let receiver = Expr::Var("bytes".into(), Default::default());
        let plan = crate::call_plan::plan_call_expr(Some(&receiver), "toString", &[], None, &facts, &env);
        let crate::call_plan::CallExprPlan::Target(crate::call_plan::CallTargetPlan::ExternalFacadeReceiver { rust_path, .. }) = plan
            else { panic!("typed nullary ABI must precede provisional SourceObjectToString: {plan:?}"); };
        assert_eq!(rust_path, "ByteArrayOutputStream::to_java_string");
    }
}
