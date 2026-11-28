//! Finite compiler-owned URL header and member ABI for a declared native
//! process profile. Neither names nor metadata rows grant a custom handler,
//! resolver SPI, resource loader, connection, or Java monitor implementation.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{
        CallableKey, CallableKind, ExternalApiArgumentEffectFact, ExternalApiEffectFact,
        ExternalApiRole, ExternalArgumentAliasPolicy, ExternalConstructorArgumentEffectFact,
        ExternalRustResultFact, FacadeAbiFact, FacadeSlot, FactProvenance, FactSet,
        NullabilityState, ReceiverAbi, ReceiverMutabilityFact, ResultAbi, Staticness, TypePattern,
        UnsupportedExternalApiFact,
    },
    java_ir::{JavaType, PrimitiveType},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NativeUrlRecipe {
    _private: (),
}

fn owns(owner: &str) -> bool {
    matches!(owner, "URL" | "java.net.URL")
}
fn builtin(provenance: FactProvenance) -> bool {
    provenance == FactProvenance::BuiltinExternalModel
}
fn profile_selected(facts: &FactSet) -> bool {
    facts.native_process_launch_profile.is_some()
        && facts.java_string_identity_representation
        && EffectiveFacts::new(facts)
            .native_jdk_string_owner(&JavaType::String)
            .is_some()
}

#[derive(Clone, Copy)]
enum Return {
    Text,
    NullableText,
    Int,
    Bool,
}
#[derive(Clone, Copy)]
struct Member {
    java: &'static str,
    rust: &'static str,
    returned: Return,
    parameter: Option<&'static str>,
    fallible: bool,
}
const MEMBERS: &[Member] = &[
    Member {
        java: "getProtocol",
        rust: "get_protocol",
        returned: Return::Text,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getHost",
        rust: "get_host",
        returned: Return::Text,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getAuthority",
        rust: "get_authority",
        returned: Return::NullableText,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getUserInfo",
        rust: "get_user_info",
        returned: Return::NullableText,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getPath",
        rust: "get_path",
        returned: Return::NullableText,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getQuery",
        rust: "get_query",
        returned: Return::NullableText,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getRef",
        rust: "get_ref",
        returned: Return::NullableText,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getFile",
        rust: "get_file",
        returned: Return::NullableText,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getPort",
        rust: "get_port",
        returned: Return::Int,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "getDefaultPort",
        rust: "get_default_port",
        returned: Return::Int,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "toExternalForm",
        rust: "to_external_form",
        returned: Return::Text,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "toString",
        rust: "java_object_to_string",
        returned: Return::Text,
        parameter: None,
        fallible: false,
    },
    Member {
        java: "equals",
        rust: "java_object_equals",
        returned: Return::Bool,
        parameter: Some("java.lang.Object"),
        fallible: true,
    },
    Member {
        java: "hashCode",
        rust: "java_object_hash_code",
        returned: Return::Int,
        parameter: None,
        fallible: true,
    },
    Member {
        java: "sameFile",
        rust: "same_file",
        returned: Return::Bool,
        parameter: Some("java.net.URL"),
        fallible: true,
    },
];
fn aliases(member: Member) -> std::collections::BTreeSet<String> {
    [
        member.java.to_owned(),
        crate::parser::to_snake_case(member.java),
    ]
    .into_iter()
    .collect()
}
fn params(member: Member) -> Vec<TypePattern> {
    member
        .parameter
        .into_iter()
        .map(TypePattern::exact)
        .collect()
}
fn return_type(member: Member) -> JavaType {
    match member.returned {
        Return::Text | Return::NullableText => JavaType::String,
        Return::Int => JavaType::Primitive(PrimitiveType::Int),
        Return::Bool => JavaType::Primitive(PrimitiveType::Boolean),
    }
}
fn return_slot(member: Member) -> FacadeSlot {
    if matches!(member.returned, Return::NullableText) {
        FacadeSlot::Optional(Box::new(FacadeSlot::Owned))
    } else {
        FacadeSlot::Owned
    }
}
fn return_nullability(member: Member) -> NullabilityState {
    if matches!(member.returned, Return::NullableText) {
        NullabilityState::MaybeNull
    } else {
        NullabilityState::DefinitelyNonNull
    }
}
fn argument_slots(member: Member) -> Vec<FacadeSlot> {
    member
        .parameter
        .into_iter()
        .map(|_| FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed)))
        .collect()
}
fn member_abi(owner: &str, name: &str, member: Member) -> FacadeAbiFact {
    FacadeAbiFact {
        key: CallableKey::method_with_params(owner, name, Staticness::Instance, params(member)),
        rust_path: format!("JavaNetURL::{}", member.rust),
        receiver: ReceiverAbi::BorrowedSelf,
        args: argument_slots(member),
        return_slot: return_slot(member),
        result: if member.fallible {
            ResultAbi::ResultWrapped
        } else {
            ResultAbi::Plain
        },
        borrow_source: None,
        borrowed_return_recovery: None,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}

fn member_effect(owner: &str, name: &str, member: Member) -> ExternalApiEffectFact {
    ExternalApiEffectFact {
        method_name: name.into(),
        receiver_type: Some(owner.into()),
        arg_count: Some(usize::from(member.parameter.is_some())),
        parameter_patterns: Some(params(member)),
        role: if matches!(member.returned, Return::Bool) {
            ExternalApiRole::BooleanGetter
        } else {
            ExternalApiRole::Getter
        },
        receiver_mutability: ReceiverMutabilityFact::ReadOnly,
        return_type: Some(return_type(member)),
        return_nullability: return_nullability(member),
        thrown: if member.fallible {
            vec![JavaType::Named {
                name: "java.lang.Throwable".into(),
                args: vec![],
            }]
        } else {
            vec![]
        },
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn member_argument(owner: &str, name: &str, parameter: &str) -> ExternalApiArgumentEffectFact {
    ExternalApiArgumentEffectFact {
        null_message_function: None,
        method_name: name.into(),
        receiver_type: Some(owner.into()),
        arg_count: Some(1),
        parameter_index: 0,
        parameter_type: Some(crate::parser::parse_hierarchy_type(parameter)),
        parameter_nullability: NullabilityState::MaybeNull,
        argument_mutability: ReceiverMutabilityFact::ReadOnly,
        alias_policy: ExternalArgumentAliasPolicy::NoAlias,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}

// Resource metadata is a separate capability from a URL value. A selected
// deployment profile does not supply an executable loader or origin catalogue.
fn resource_owner_current(short: &str, full: &str, selected: &str, facts: &FactSet) -> bool {
    let controls = |name: &str, provenance| {
        (name == short || name == full)
            && !(selected == full && name == short && provenance == FactProvenance::ParsedSource)
    };
    let replaces = |p| {
        !matches!(
            p,
            FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback
        )
    };
    !facts.external_library_packs.iter().any(|r| {
        r.mode == crate::facts::ExternalLibraryMode::RustCrateMapping
            && (r.package_prefix == short
                || r.package_prefix == full
                || full
                    .strip_prefix(&r.package_prefix)
                    .is_some_and(|s| s.starts_with('.')))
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
        && !facts
            .facade_abi_facts
            .iter()
            .any(|r| controls(r.key.owner_type(), r.provenance) && !builtin(r.provenance))
        && !facts.external_api_effect_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|n| controls(n, r.provenance))
                && replaces(r.provenance)
        })
        && !facts.external_api_argument_effect_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|n| controls(n, r.provenance))
                && !builtin(r.provenance)
        })
        && !facts.external_rust_result_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|n| controls(n, r.provenance))
                && !builtin(r.provenance)
        })
        && !facts.external_rust_return_type_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|n| controls(n, r.provenance))
                && !builtin(r.provenance)
        })
        && !facts
            .external_crate_api_mapping_facts
            .iter()
            .any(|r| controls(&r.receiver_type, r.provenance) && !builtin(r.provenance))
}
fn refuse_builtin_member(facts: &mut FactSet, owner: &str, name: &str, pack: &str, reason: &str) {
    if facts.unsupported_external_api_facts.iter().any(|row| {
        row.receiver_type == owner && row.method_name == name && !builtin(row.provenance)
    }) {
        return;
    }
    facts.unsupported_external_api_facts.retain(|row| {
        !(row.receiver_type == owner && row.method_name == name && builtin(row.provenance))
    });
    facts
        .unsupported_external_api_facts
        .push(UnsupportedExternalApiFact {
            pack_name: pack.into(),
            receiver_type: owner.into(),
            method_name: name.into(),
            reason: reason.into(),
            provenance: FactProvenance::BuiltinExternalModel,
        });
}
fn install_resource_refusals(facts: &mut FactSet) {
    for (short, full, members) in [
        (
            "Class",
            "java.lang.Class",
            &[
                "getClassLoader",
                "getProtectionDomain",
                "getResource",
                "getResourceAsStream",
            ][..],
        ),
        (
            "ClassLoader",
            "java.lang.ClassLoader",
            &[
                "getResource",
                "getResources",
                "getResourceAsStream",
                "getSystemResource",
                "getSystemResources",
                "getSystemResourceAsStream",
            ][..],
        ),
        (
            "ProtectionDomain",
            "java.security.ProtectionDomain",
            &["getCodeSource"][..],
        ),
        (
            "CodeSource",
            "java.security.CodeSource",
            &["getLocation"][..],
        ),
    ] {
        for owner in [short, full] {
            if !resource_owner_current(short, full, owner, facts) {
                continue;
            }
            for java in members {
                let snake = crate::parser::to_snake_case(java);
                for name in [*java, snake.as_str()] {
                    facts.facade_abi_facts.retain(|row| {
                        !(row.key.owner_type() == owner
                            && row.key.member_name() == name
                            && builtin(row.provenance))
                    });
                    facts.external_api_effect_facts.retain(|row| {
                        !(row.receiver_type.as_deref() == Some(owner)
                            && row.method_name == name
                            && builtin(row.provenance))
                    });
                    facts.external_api_argument_effect_facts.retain(|row| {
                        !(row.receiver_type.as_deref() == Some(owner)
                            && row.method_name == name
                            && builtin(row.provenance))
                    });
                    facts.external_rust_result_facts.retain(|row| {
                        !(row.receiver_type.as_deref() == Some(owner)
                            && row.method_name == name
                            && builtin(row.provenance))
                    });
                    facts.external_rust_return_type_facts.retain(|row| {
                        !(row.receiver_type.as_deref() == Some(owner)
                            && row.method_name == name
                            && builtin(row.provenance))
                    });
                    refuse_builtin_member(
                        facts,
                        owner,
                        name,
                        "native-resource-catalogue",
                        "native class-loader/resource/code-origin operations require a complete declared resource/origin catalogue and native loader implementation; this is missing implementation/input, not an intrinsic JVM requirement",
                    );
                }
            }
        }
    }
}

/// Only compiler-owned builtin rows are replaced. Source declarations and
/// explicit provider/ABI overrides remain terminal, never converted into
/// native authority. Invoke after merging the selected deployment facts.
pub(crate) fn install_profile_abis(facts: &mut FactSet) {
    if !profile_selected(facts) {
        return;
    }
    install_resource_refusals(facts);
    for owner in ["URL", "java.net.URL"] {
        if !crate::native_url_constructor::current(owner, facts) {
            continue;
        }
        let managed = |name: &str| {
            MEMBERS
                .iter()
                .copied()
                .any(|member| aliases(member).contains(name))
        };
        let removed = |name: &str| {
            managed(name)
                || matches!(
                    name,
                    "openConnection"
                        | "open_connection"
                        | "openStream"
                        | "open_stream"
                        | "toURI"
                        | "to_u_r_i"
                        | "getContent"
                        | "get_content"
                        | "setURLStreamHandlerFactory"
                        | "set_u_r_l_stream_handler_factory"
                )
        };
        facts.facade_abi_facts.retain(|row| {
            !(row.key.owner_type() == owner
                && builtin(row.provenance)
                && removed(row.key.member_name()))
        });
        facts.external_api_effect_facts.retain(|row| {
            !(row.receiver_type.as_deref() == Some(owner)
                && builtin(row.provenance)
                && removed(&row.method_name))
        });
        facts.external_api_argument_effect_facts.retain(|row| {
            !(row.receiver_type.as_deref() == Some(owner)
                && builtin(row.provenance)
                && removed(&row.method_name))
        });
        facts.external_rust_result_facts.retain(|row| {
            !(row.receiver_type.as_deref() == Some(owner)
                && builtin(row.provenance)
                && removed(&row.method_name))
        });
        facts.external_rust_return_type_facts.retain(|row| {
            !(row.receiver_type.as_deref() == Some(owner)
                && builtin(row.provenance)
                && removed(&row.method_name))
        });
        facts
            .external_constructor_argument_effect_facts
            .retain(|row| {
                !(row.type_name == owner
                    && row.arg_count == 1
                    && row.parameter_index == 0
                    && builtin(row.provenance))
            });
        facts.external_constructor_argument_effect_facts.push(
            ExternalConstructorArgumentEffectFact {
                type_name: owner.into(),
                arg_count: 1,
                parameter_index: 0,
                parameter_type: Some(JavaType::String),
                parameter_nullability: NullabilityState::MaybeNull,
                argument_mutability: ReceiverMutabilityFact::ReadOnly,
                alias_policy: ExternalArgumentAliasPolicy::NoAlias,
                provenance: FactProvenance::BuiltinExternalModel,
            },
        );
        // Removing an old ABI row alone would permit the generic fallback to
        // rediscover a successful facade. These are explicit implementation
        // gaps, not Java exceptions or claims that native support is impossible.
        for name in [
            "openConnection",
            "open_connection",
            "openStream",
            "open_stream",
            "toURI",
            "to_u_r_i",
            "getContent",
            "get_content",
            "setURLStreamHandlerFactory",
            "set_u_r_l_stream_handler_factory",
            "wait",
            "notify",
            "notifyAll",
            "notify_all",
        ] {
            refuse_builtin_member(
                facts,
                owner,
                name,
                "native-url-finite-operations",
                "native URL connection/URI/monitor operation requires its own proved implementation; retained URL ownership and Send/Sync transport do not grant that capability",
            );
        }
        for member in MEMBERS.iter().copied() {
            for name in aliases(member) {
                facts
                    .facade_abi_facts
                    .push(member_abi(owner, &name, member));
                facts
                    .external_api_effect_facts
                    .push(member_effect(owner, &name, member));
                facts
                    .external_rust_result_facts
                    .push(ExternalRustResultFact {
                        receiver_type: Some(owner.into()),
                        method_name: name.clone(),
                        arg_count: Some(usize::from(member.parameter.is_some())),
                        returns_result: member.fallible,
                        provenance: FactProvenance::BuiltinExternalModel,
                    });
                if let Some(parameter) = member.parameter {
                    facts
                        .external_api_argument_effect_facts
                        .push(member_argument(owner, &name, parameter));
                }
            }
        }
    }
}

/// A complete selected member ABI, not an execution claim from a type alias.
pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<NativeUrlRecipe> {
    if !owns(owner)
        || !profile_selected(facts)
        || !crate::native_url_constructor::current(owner, facts)
    {
        return None;
    }
    // Index the finite current URL rows once. Slot rendering queries this
    // contract frequently; repeatedly scanning every external fact per member
    // would multiply the whole-program catalogue cost by every getter alias.
    let abis = facts
        .facade_abi_facts
        .iter()
        .filter(|row| owns(row.key.owner_type()))
        .map(|row| {
            (
                (row.key.owner_type(), row.key.member_name(), row.key.arity()),
                row,
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let effects = facts
        .external_api_effect_facts
        .iter()
        .filter_map(|row| {
            let owner = row.receiver_type.as_deref()?;
            owns(owner).then_some(((owner, row.method_name.as_str(), row.arg_count?), row))
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let results = facts
        .external_rust_result_facts
        .iter()
        .filter_map(|row| {
            let owner = row.receiver_type.as_deref()?;
            owns(owner).then_some(((owner, row.method_name.as_str(), row.arg_count?), row))
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let arguments = facts
        .external_api_argument_effect_facts
        .iter()
        .filter_map(|row| {
            let owner = row.receiver_type.as_deref()?;
            owns(owner).then_some((
                (
                    owner,
                    row.method_name.as_str(),
                    row.arg_count?,
                    row.parameter_index,
                ),
                row,
            ))
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    // The two Java aliases select one physical implementation. Contradictory
    // builtin alias ABIs cannot lend each other partial authority. A genuine
    // SOURCE short-name peer does not replace the qualified java.net.URL.
    let owners = if crate::native_url_constructor::current("URL", facts) {
        vec!["URL", "java.net.URL"]
    } else {
        vec![owner]
    };
    for owner in owners {
        for member in MEMBERS.iter().copied() {
            for name in aliases(member) {
                let key = (
                    owner,
                    name.as_str(),
                    usize::from(member.parameter.is_some()),
                );
                let row = *abis.get(&key)?;
                let expected = member_abi(owner, &name, member);
                if row != &expected || row.key.kind() != CallableKind::Method {
                    return None;
                }
                let effect = *effects.get(&key)?;
                if effect != &member_effect(owner, &name, member) {
                    return None;
                }
                if let Some(parameter) = member.parameter {
                    let argument = *arguments.get(&(owner, name.as_str(), 1, 0))?;
                    if argument != &member_argument(owner, &name, parameter) {
                        return None;
                    }
                }
                let result = *results.get(&key)?;
                if !builtin(result.provenance) || result.returns_result != member.fallible {
                    return None;
                }
            }
        }
    }
    Some(NativeUrlRecipe { _private: () })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn configured() -> FactSet {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        facts.native_process_launch_profile =
            Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        install_profile_abis(&mut facts);
        facts
    }
    #[test]
    fn finite_native_url_requires_profile_managed_text_and_complete_current_abi() {
        let facts = configured();
        for owner in ["URL", "java.net.URL"] {
            assert!(selected(owner, &facts).is_some());
        }
        let mut absent = facts.clone();
        absent.native_process_launch_profile = None;
        assert!(selected("java.net.URL", &absent).is_none());
        let mut absent = facts.clone();
        absent.java_string_identity_representation = false;
        assert!(selected("java.net.URL", &absent).is_none());
        let mut changed = facts.clone();
        changed
            .facade_abi_facts
            .iter_mut()
            .find(|row| row.key.owner_type() == "URL" && row.key.member_name() == "getFile")
            .unwrap()
            .return_slot = FacadeSlot::Owned;
        assert!(
            selected("java.net.URL", &changed).is_none(),
            "aliases cannot lend contradictory ABI authority"
        );
        let mut changed = facts.clone();
        changed
            .external_api_argument_effect_facts
            .iter_mut()
            .find(|row| {
                row.receiver_type.as_deref() == Some("URL") && row.method_name == "sameFile"
            })
            .unwrap()
            .parameter_nullability = NullabilityState::DefinitelyNonNull;
        assert!(selected("java.net.URL", &changed).is_none());
    }
    #[test]
    fn source_resource_names_keep_ordinary_and_method_reference_authority() {
        for (owner, method) in [
            ("CodeSource", "getLocation"),
            ("ProtectionDomain", "getCodeSource"),
            ("ClassLoader", "getResource"),
            ("Class", "getClassLoader"),
        ] {
            let source = format!(
                "class {owner} {{ public int {method}() {{ return 7; }} }} interface Read {{ int get({owner} value); }} class Probe {{ static int ordinary({owner} value) {{ return value.{method}(); }} static Read reference() {{ return {owner}::{method}; }} }}"
            );
            let mut profile = FactSet::default();
            profile.java_string_identity_representation = true;
            profile.native_process_launch_profile =
                Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
            let translated = crate::translate_source_with_facts(&source, &profile);
            assert!(
                !translated
                    .diagnostics
                    .iter()
                    .any(|d| d.message().contains("native-resource-catalogue")),
                "SOURCE {owner}::{method}: {:?}",
                translated.diagnostics
            );
        }
    }
    #[test]
    fn resource_refusals_preserve_current_source_and_custom_owners() {
        let mut facts = configured();
        assert!(
            facts
                .unsupported_external_api_facts
                .iter()
                .any(|r| r.receiver_type == "java.security.CodeSource"
                    && r.method_name == "getLocation")
        );
        let parsed =
            crate::parser::parse_java_source("class CodeSource { int getLocation(){return 7;} }");
        let mut source = crate::stdlib::rust_stdlib_signature_facts();
        source.java_string_identity_representation = true;
        source.native_process_launch_profile = facts.native_process_launch_profile;
        source.extend_from(crate::resolve::declaration_facts_from_program(
            &parsed.program,
        ));
        install_profile_abis(&mut source);
        assert!(
            !source
                .unsupported_external_api_facts
                .iter()
                .any(|r| r.receiver_type == "CodeSource"
                    && r.method_name == "getLocation"
                    && r.pack_name == "native-resource-catalogue")
        );
        let mut custom = facts
            .unsupported_external_api_facts
            .iter()
            .find(|r| {
                r.receiver_type == "java.security.CodeSource" && r.method_name == "getLocation"
            })
            .unwrap()
            .clone();
        custom.provenance = FactProvenance::UserOverride;
        custom.reason = "custom policy".into();
        facts.unsupported_external_api_facts.push(custom.clone());
        install_profile_abis(&mut facts);
        assert_eq!(
            facts
                .unsupported_external_api_facts
                .iter()
                .rev()
                .find(|r| r.receiver_type == "java.security.CodeSource"
                    && r.method_name == "getLocation"),
            Some(&custom)
        );
    }
    #[test]
    fn profile_installation_is_idempotent_and_preserves_replacement_owners() {
        let mut facts = configured();
        let previous = facts.clone();
        install_profile_abis(&mut facts);
        assert_eq!(facts, previous);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        facts.native_process_launch_profile =
            Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        let mut replacement = facts
            .facade_abi_facts
            .iter()
            .find(|row| {
                row.key.owner_type() == "java.net.URL" && row.key.member_name() == "getFile"
            })
            .unwrap()
            .clone();
        replacement.provenance = FactProvenance::UserOverride;
        replacement.rust_path = "ReplacementUrl::file".into();
        facts.facade_abi_facts.push(replacement);
        let previous = facts.clone();
        install_profile_abis(&mut facts);
        assert_eq!(facts.facade_abi_facts, previous.facade_abi_facts);
        assert_eq!(
            facts
                .external_api_effect_facts
                .iter()
                .filter(|r| r.receiver_type.as_deref().is_some_and(owns))
                .collect::<Vec<_>>(),
            previous
                .external_api_effect_facts
                .iter()
                .filter(|r| r.receiver_type.as_deref().is_some_and(owns))
                .collect::<Vec<_>>()
        );
        assert!(selected("java.net.URL", &facts).is_none());
    }
    #[test]
    fn finite_native_url_keeps_nullable_fields_and_fallible_object_operations() {
        let facts = configured();
        let getter = facts
            .facade_abi_facts
            .iter()
            .find(|row| {
                row.key.owner_type() == "java.net.URL" && row.key.member_name() == "getFile"
            })
            .unwrap();
        assert_eq!(
            getter.return_slot,
            FacadeSlot::Optional(Box::new(FacadeSlot::Owned))
        );
        for name in ["equals", "hashCode", "sameFile"] {
            let row = facts
                .facade_abi_facts
                .iter()
                .find(|row| row.key.owner_type() == "java.net.URL" && row.key.member_name() == name)
                .unwrap();
            assert_eq!(row.result, ResultAbi::ResultWrapped);
        }
        for name in [
            "openConnection",
            "openStream",
            "toURI",
            "getContent",
            "wait",
            "notify",
        ] {
            assert!(
                !facts
                    .facade_abi_facts
                    .iter()
                    .any(|row| row.key.owner_type() == "java.net.URL"
                        && row.key.member_name() == name)
            );
            assert!(
                facts
                    .unsupported_external_api_facts
                    .iter()
                    .any(|row| row.receiver_type == "java.net.URL" && row.method_name == name)
            );
        }
        let recipe = crate::external_original_reference_provider::selected(
            &crate::parser::parse_hierarchy_type("java.net.URL"),
            &crate::types::TypeEnv::default(),
            &facts,
        )
        .unwrap();
        assert_eq!(
            recipe.operations().equals_abi,
            crate::facts::ExternalOriginalOperationAbi::JavaResult
        );
        assert_eq!(
            recipe.operations().hash_abi,
            crate::facts::ExternalOriginalOperationAbi::JavaResult
        );
        assert_eq!(
            recipe.operations().text_kind,
            crate::external_original_reference_provider::TextKind::LogicalStringHeader
        );
    }
}
