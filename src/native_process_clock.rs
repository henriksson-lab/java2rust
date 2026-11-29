//! The finite System wall-clock ABI for the selected native process backend.
//! No Date/URL state, executable-class profile or Java runtime is required.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{
        CallableKey, ExternalApiEffectFact, ExternalApiRole, ExternalRustResultFact, FacadeAbiFact,
        FacadeSlot, FactProvenance, FactSet, NullabilityState, ReceiverAbi, ReceiverMutabilityFact,
        ResultAbi, Staticness,
    },
    java_ir::{JavaType, PrimitiveType},
};
const OWNERS: [&str; 2] = ["System", "java.lang.System"];
const MEMBERS: [&str; 2] = ["currentTimeMillis", "current_time_millis"];
pub(crate) const RUST_PATH: &str = "java_native_process_current_time_millis";
fn builtin(p: FactProvenance) -> bool {
    p == FactProvenance::BuiltinExternalModel
}
fn member(name: &str) -> bool {
    MEMBERS.contains(&name)
}
fn requested(facts: &FactSet) -> bool {
    facts.native_process_launch_profile.is_some()
        && facts.java_string_identity_representation
        && EffectiveFacts::new(facts)
            .native_jdk_string_owner(&JavaType::String)
            .is_some()
}
fn current(owner: &str, facts: &FactSet) -> bool {
    system_backend_is_current(owner, &MEMBERS, facts)
}
pub(crate) fn system_backend_is_current(owner: &str, members: &[&str], facts: &FactSet) -> bool {
    let controls = |name: &str, p| {
        OWNERS.contains(&name)
            && !(owner == OWNERS[1] && name == OWNERS[0] && p == FactProvenance::ParsedSource)
    };
    let replaces = |p| {
        !matches!(
            p,
            FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback
        )
    };
    let op = |receiver: Option<&str>, name: &str, p| {
        members.contains(&name)
            && (receiver.is_some_and(|name| controls(name, p))
                || (receiver.is_none() && p == FactProvenance::UserOverride))
    };
    !facts.external_library_packs.iter().any(|r| {
        r.mode == crate::facts::ExternalLibraryMode::RustCrateMapping
            && (OWNERS.contains(&r.package_prefix.as_str())
                || OWNERS[1]
                    .strip_prefix(&r.package_prefix)
                    .is_some_and(|tail| tail.starts_with('.')))
    }) && !facts
        .hierarchy_overrides
        .iter()
        .any(|r| controls(&r.type_name, r.provenance) && replaces(r.provenance))
        && !facts
            .type_capability_overrides
            .iter()
            .any(|r| controls(&r.type_name, r.provenance) && replaces(r.provenance))
        && !facts
            .external_crate_type_mapping_facts
            .iter()
            .any(|r| controls(&r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts
            .external_original_reference_provider_facts
            .iter()
            .any(|r| controls(&r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts.facade_abi_facts.iter().any(|r| {
            op(Some(r.key.owner_type()), r.key.member_name(), r.provenance)
                && !builtin(r.provenance)
        })
        && !facts.external_api_effect_facts.iter().any(|r| {
            op(r.receiver_type.as_deref(), &r.method_name, r.provenance) && replaces(r.provenance)
        })
        && !facts.external_rust_result_facts.iter().any(|r| {
            op(r.receiver_type.as_deref(), &r.method_name, r.provenance) && !builtin(r.provenance)
        })
        && !facts.external_rust_return_type_facts.iter().any(|r| {
            op(r.receiver_type.as_deref(), &r.method_name, r.provenance) && !builtin(r.provenance)
        })
        && !facts.external_crate_api_mapping_facts.iter().any(|r| {
            op(Some(&r.receiver_type), &r.method_name, r.provenance) && !builtin(r.provenance)
        })
        && !facts.unsupported_external_api_facts.iter().any(|r| {
            op(Some(&r.receiver_type), &r.method_name, r.provenance) && !builtin(r.provenance)
        })
}
fn abi(owner: &str, name: &str) -> FacadeAbiFact {
    FacadeAbiFact {
        key: CallableKey::method_with_params(owner, name, Staticness::Static, vec![]),
        rust_path: RUST_PATH.into(),
        receiver: ReceiverAbi::AssociatedFunction,
        args: vec![],
        return_slot: FacadeSlot::Owned,
        result: ResultAbi::Plain,
        borrow_source: None,
        borrowed_return_recovery: None,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn effect(owner: &str, name: &str) -> ExternalApiEffectFact {
    ExternalApiEffectFact {
        method_name: name.into(),
        receiver_type: Some(owner.into()),
        arg_count: Some(0),
        parameter_patterns: Some(vec![]),
        role: ExternalApiRole::Getter,
        receiver_mutability: ReceiverMutabilityFact::ReadOnly,
        return_type: Some(JavaType::Primitive(PrimitiveType::Long)),
        return_nullability: NullabilityState::DefinitelyNonNull,
        thrown: vec![],
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
/// Deployments select the existing process runtime. Only builtin rows change;
/// SOURCE declarations and user/provider contracts keep their own clock ABI.
pub(crate) fn install_profile_abis(facts: &mut FactSet) {
    if !requested(facts) {
        return;
    }
    for owner in OWNERS {
        if !current(owner, facts) {
            continue;
        }
        for name in MEMBERS {
            facts.facade_abi_facts.retain(|r| {
                !(r.key.owner_type() == owner
                    && r.key.member_name() == name
                    && builtin(r.provenance))
            });
            facts.external_api_effect_facts.retain(|r| {
                !(r.receiver_type.as_deref() == Some(owner)
                    && r.method_name == name
                    && builtin(r.provenance))
            });
            facts.external_rust_result_facts.retain(|r| {
                !(r.receiver_type.as_deref() == Some(owner)
                    && r.method_name == name
                    && builtin(r.provenance))
            });
            facts.external_rust_return_type_facts.retain(|r| {
                !(r.receiver_type.as_deref() == Some(owner)
                    && r.method_name == name
                    && builtin(r.provenance))
            });
            facts.facade_abi_facts.push(abi(owner, name));
            facts.external_api_effect_facts.push(effect(owner, name));
            facts
                .external_rust_result_facts
                .push(ExternalRustResultFact {
                    receiver_type: Some(owner.into()),
                    method_name: name.into(),
                    arg_count: Some(0),
                    returns_result: false,
                    provenance: FactProvenance::BuiltinExternalModel,
                });
        }
    }
}
fn complete(owner: &str, facts: &FactSet) -> bool {
    MEMBERS.into_iter().all(|name| {
        let expected = abi(owner, name);
        facts
            .facade_abi_facts
            .iter()
            .rev()
            .find(|r| r.key == expected.key)
            == Some(&expected)
            && facts.external_api_effect_facts.iter().rev().find(|r| {
                r.receiver_type.as_deref() == Some(owner)
                    && r.method_name == name
                    && r.arg_count == Some(0)
            }) == Some(&effect(owner, name))
            && facts
                .external_rust_result_facts
                .iter()
                .rev()
                .find(|r| {
                    r.receiver_type.as_deref() == Some(owner)
                        && r.method_name == name
                        && r.arg_count == Some(0)
                })
                .is_some_and(|r| builtin(r.provenance) && !r.returns_result)
    })
}
pub(crate) fn selected(owner: &str, name: &str, arity: usize, facts: &FactSet) -> bool {
    OWNERS.contains(&owner)
        && member(name)
        && arity == 0
        && requested(facts)
        && current(owner, facts)
        && [owner, OWNERS[1]]
            .into_iter()
            .all(|owner| complete(owner, facts))
        && (!current(OWNERS[0], facts) || complete(OWNERS[0], facts))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn facts() -> FactSet {
        let mut f = crate::stdlib::rust_stdlib_signature_facts();
        f.native_process_launch_profile =
            Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        f.java_string_identity_representation = true;
        install_profile_abis(&mut f);
        f
    }
    #[test]
    fn process_clock_is_plain_long_and_does_not_request_reflection_or_date() {
        let mut f = facts();
        assert!(f.native_executable_class_profile.is_none());
        for owner in OWNERS {
            for name in MEMBERS {
                assert!(selected(owner, name, 0, &f));
                assert!(!selected(owner, name, 1, &f));
            }
        }
        let before = f.clone();
        install_profile_abis(&mut f);
        assert_eq!(f, before);
        f.native_process_launch_profile = None;
        assert!(!selected("System", "currentTimeMillis", 0, &f));
    }
    #[test]
    fn source_and_user_clock_authority_cannot_lend_builtin_abi() {
        let f = facts();
        let parsed = crate::parser::parse_java_source(
            "class System{static long currentTimeMillis(){return 47L;}}",
        );
        let mut source = f.clone();
        source.extend_from(crate::resolve::declaration_facts_from_program(
            &parsed.program,
        ));
        assert!(!selected("System", "currentTimeMillis", 0, &source));
        assert!(selected(
            "java.lang.System",
            "currentTimeMillis",
            0,
            &source
        ));
        let mut custom = f;
        let mut row = abi("java.lang.System", "currentTimeMillis");
        row.provenance = FactProvenance::UserOverride;
        row.rust_path = "CustomClock::now".into();
        custom.facade_abi_facts.push(row);
        let before = custom.clone();
        install_profile_abis(&mut custom);
        assert_eq!(custom, before);
        assert!(!selected(
            "java.lang.System",
            "currentTimeMillis",
            0,
            &custom
        ));
    }
}
