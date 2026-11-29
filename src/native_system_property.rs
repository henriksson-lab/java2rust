//! Read-only System property ABI for an explicitly installed native process.
use crate::{effective_facts::EffectiveFacts, facts::*, java_ir::JavaType};
const OWNERS: [&str; 2] = ["System", "java.lang.System"];
const MEMBERS: [&str; 2] = ["getProperty", "get_property"];
fn builtin(p: FactProvenance) -> bool { p == FactProvenance::BuiltinExternalModel }
fn requested(f: &FactSet) -> bool {
    f.native_process_launch_profile.is_some() && f.java_string_identity_representation
        && EffectiveFacts::new(f).native_jdk_string_owner(&JavaType::String).is_some()
}
fn current(owner: &str, f: &FactSet) -> bool {
    crate::native_process_clock::system_backend_is_current(owner, &MEMBERS, f)
        && !f.external_api_argument_effect_facts.iter().any(|row|
            MEMBERS.contains(&row.method_name.as_str()) && !builtin(row.provenance)
                && (row.receiver_type.as_deref().is_some_and(|name|
                    OWNERS.contains(&name) && !(owner == OWNERS[1] && name == OWNERS[0]
                        && row.provenance == FactProvenance::ParsedSource))
                    || row.receiver_type.is_none() && row.provenance == FactProvenance::UserOverride))
}
fn params(arity: usize) -> Vec<TypePattern> { vec![TypePattern::exact("java.lang.String"); arity] }
fn abi(owner: &str, name: &str, arity: usize) -> FacadeAbiFact {
    FacadeAbiFact {
        key: CallableKey::method_with_params(owner, name, Staticness::Static, params(arity)),
        rust_path: if arity == 1 { "java_native_system_get_property" } else { "java_native_system_get_property_or_default" }.into(),
        receiver: ReceiverAbi::AssociatedFunction,
        args: vec![FacadeSlot::Optional(Box::new(FacadeSlot::Owned)); arity],
        return_slot: FacadeSlot::Optional(Box::new(FacadeSlot::Owned)),
        result: ResultAbi::ResultWrapped, borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn effect(owner: &str, name: &str, arity: usize) -> ExternalApiEffectFact {
    ExternalApiEffectFact {
        method_name: name.into(), receiver_type: Some(owner.into()), arg_count: Some(arity),
        parameter_patterns: Some(params(arity)), role: ExternalApiRole::Getter,
        receiver_mutability: ReceiverMutabilityFact::ReadOnly,
        return_type: Some(JavaType::String), return_nullability: NullabilityState::MaybeNull,
        thrown: vec![crate::parser::parse_hierarchy_type("java.lang.RuntimeException")],
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
pub(crate) fn install_profile_abis(f: &mut FactSet) {
    if !requested(f) { return; }
    for owner in OWNERS {
        if !current(owner, f) { continue; }
        for name in MEMBERS {
            for arity in [1, 2] {
                f.facade_abi_facts.retain(|r| !(r.key.owner_type() == owner && r.key.member_name() == name && r.key.arity() == arity && builtin(r.provenance)));
                f.external_api_effect_facts.retain(|r| !(r.receiver_type.as_deref() == Some(owner) && r.method_name == name && r.arg_count == Some(arity) && builtin(r.provenance)));
                f.external_rust_result_facts.retain(|r| !(r.receiver_type.as_deref() == Some(owner) && r.method_name == name && r.arg_count == Some(arity) && builtin(r.provenance)));
                f.external_rust_return_type_facts.retain(|r| !(r.receiver_type.as_deref() == Some(owner) && r.method_name == name && r.arg_count == Some(arity) && builtin(r.provenance)));
                f.external_api_argument_effect_facts.retain(|r| !(r.receiver_type.as_deref() == Some(owner) && r.method_name == name && r.arg_count == Some(arity) && builtin(r.provenance)));
                f.facade_abi_facts.push(abi(owner, name, arity));
                f.external_api_effect_facts.push(effect(owner, name, arity));
                f.external_rust_result_facts.push(ExternalRustResultFact {
                    receiver_type: Some(owner.into()), method_name: name.into(), arg_count: Some(arity),
                    returns_result: true, provenance: FactProvenance::BuiltinExternalModel,
                });
                for parameter_index in 0..arity {
                    f.external_api_argument_effect_facts.push(ExternalApiArgumentEffectFact {
                        null_message_function: None, receiver_type: Some(owner.into()), method_name: name.into(),
                        arg_count: Some(arity), parameter_index, parameter_type: Some(JavaType::String),
                        parameter_nullability: NullabilityState::MaybeNull,
                        argument_mutability: ReceiverMutabilityFact::ReadOnly,
                        alias_policy: ExternalArgumentAliasPolicy::NoAlias,
                        provenance: FactProvenance::BuiltinExternalModel,
                    });
                }
            }
        }
    }
}
pub(crate) fn selected(owner: &str, name: &str, arity: usize, f: &FactSet) -> bool {
    OWNERS.contains(&owner) && MEMBERS.contains(&name) && matches!(arity, 1 | 2)
        && requested(f) && current(owner, f)
        && f.facade_abi_facts.iter().rev().find(|r| r.key == abi(owner, name, arity).key) == Some(&abi(owner, name, arity))
        && f.external_api_effect_facts.iter().rev().find(|r| r.receiver_type.as_deref() == Some(owner) && r.method_name == name && r.arg_count == Some(arity)) == Some(&effect(owner, name, arity))
        && f.external_rust_result_facts.iter().rev().find(|r| r.receiver_type.as_deref() == Some(owner) && r.method_name == name && r.arg_count == Some(arity)).is_some_and(|r| builtin(r.provenance) && r.returns_result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn facts() -> FactSet {
        let mut f = crate::stdlib::rust_stdlib_signature_facts();
        f.native_process_launch_profile = Some(NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        f.java_string_identity_representation = true;
        install_profile_abis(&mut f); f
    }
    #[test]
    fn property_profile_has_nullable_checked_header_abi_and_is_idempotent() {
        let mut f = facts();
        for owner in OWNERS { for name in MEMBERS { for arity in [1, 2] {
            assert!(selected(owner, name, arity, &f));
            assert_eq!(abi(owner, name, arity).result, ResultAbi::ResultWrapped);
            assert_eq!(abi(owner, name, arity).return_slot, FacadeSlot::Optional(Box::new(FacadeSlot::Owned)));
        } } }
        let before = f.clone(); install_profile_abis(&mut f); assert_eq!(f, before);
        f.native_process_launch_profile = None;
        assert!(!selected("java.lang.System", "getProperty", 1, &f));
    }
    #[test]
    fn property_profile_does_not_borrow_source_or_replacement_authority() {
        let f = facts();
        let parsed = crate::parser::parse_java_source("class System{static String getProperty(String k){return k;}}");
        let mut source = f.clone();
        source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
        assert!(!selected("System", "getProperty", 1, &source));
        assert!(selected("java.lang.System", "getProperty", 1, &source));
        let mut custom = f;
        let mut row = abi("java.lang.System", "getProperty", 1);
        row.provenance = FactProvenance::UserOverride;
        custom.facade_abi_facts.push(row);
        let before = custom.clone(); install_profile_abis(&mut custom);
        assert_eq!(custom, before);
        assert!(!selected("java.lang.System", "getProperty", 1, &custom));
    }
}
