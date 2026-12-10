//! Finite native reflection ABI for an explicitly requested compiled-source
//! deployment. The profile requests a producer-owned executable world; these
//! facts do not prove that a Class name has executable initialization/allocation.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{
        CallableKey, ExternalApiArgumentEffectFact, ExternalApiEffectFact, ExternalApiRole,
        ExternalArgumentAliasPolicy, ExternalCrateTypeMappingFact, ExternalRustResultFact,
        FacadeAbiFact, FacadeSlot, FactProvenance, FactSet, NullabilityState, ReceiverAbi,
        ReceiverMutabilityFact, ResultAbi, Staticness, TypePattern, UnsupportedExternalApiFact,
    },
    java_ir::JavaType,
};

pub(crate) const CONSTRUCTOR_PHYSICAL_OWNER: &str = "JavaNativeConstructor";
pub(crate) const METHOD_PHYSICAL_OWNER: &str = "JavaNativeMethod";
const CLASS: [&str; 2] = ["Class", "java.lang.Class"];
const CONSTRUCTOR: [&str; 2] = ["Constructor", "java.lang.reflect.Constructor"];
const METHOD: [&str; 2] = ["Method", "java.lang.reflect.Method"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PublicMethodOperation {
    Lookup,
    Invoke,
}

pub(crate) fn selected_public_method_type(ty: &JavaType, facts: &FactSet) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return false; };
    METHOD.contains(&name.as_str())
        && args.is_empty()
        && facts.java_string_identity_representation
        && crate::native_operation_backend::default_owner(METHOD[1], facts)
        && !EffectiveFacts::new(facts).has_parsed_source_type_capability_for_name(name)
        && current(name, &METHOD, facts)
        && current(CLASS[1], &CLASS, facts)
}

pub(crate) fn selected_public_method_operation(
    original: &crate::original_java_authority::PreparedOriginalMethodSelection,
    facts: &FactSet,
) -> Option<PublicMethodOperation> {
    use crate::original_java_authority::{ArgumentConversionKind, InvocationMode, ReceiverRole};
    let method = JavaType::Named { name: METHOD[1].into(), args: Vec::new() };
    if !selected_public_method_type(&method, facts)
        || original.target_module() != "java.base" || original.target_origin() != "CLASS"
        || original.invocation_mode() != InvocationMode::Virtual
        || original.receiver_role() != ReceiverRole::Expression
        || !original.declared_varargs()
    {
        return None;
    }
    let tail = original.empty_reflection_varargs()?;
    let fixed = &tail.fixed_operand;
    if fixed.argument_index() != 0 {
        return None;
    }
    match (original.target_binary_owner(), original.java_name(), original.declared_erasure_descriptor()) {
        ("java.lang.Class", "getMethod", "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;")
            if tail.array_descriptor == "[Ljava/lang/Class;"
                && tail.component_descriptor == "Ljava/lang/Class;"
                && fixed.target_descriptor() == "Ljava/lang/String;"
                && matches!(fixed.kind(), ArgumentConversionKind::Identity | ArgumentConversionKind::NullReference) =>
        {
            Some(PublicMethodOperation::Lookup)
        }
        ("java.lang.reflect.Method", "invoke", "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;")
            if tail.array_descriptor == "[Ljava/lang/Object;"
                && tail.component_descriptor == "Ljava/lang/Object;"
                && fixed.target_descriptor() == "Ljava/lang/Object;"
                && matches!(fixed.kind(), ArgumentConversionKind::Identity
                    | ArgumentConversionKind::ReferenceWiden | ArgumentConversionKind::NullReference) =>
        {
            Some(PublicMethodOperation::Invoke)
        }
        _ => None,
    }
}

pub(crate) fn originally_selected_public_method(
    expr: &crate::java_ir::Expr,
    prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    facts: &FactSet,
) -> Option<PublicMethodOperation> {
    let crate::java_ir::Expr::Call { receiver: Some(_), name, args, origin, .. } = expr
    else { return None; };
    if args.len() != 1 || !matches!(name.as_str(), "getMethod" | "get_method" | "invoke") {
        return None;
    }
    let original = prepared?.method_selections()?
        .selection_for_call_snapshot(origin.original_site()?).ok()??;
    selected_public_method_operation(original, facts)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    ForName,
    PublicZeroArgumentConstructor,
    /// Its physical ABI additionally requires the ORIGINAL invoking caller.
    /// The zero Java argument descriptor does not authorize omitting that input.
    ConstructorNewInstance,
}
fn builtin(p: FactProvenance) -> bool {
    p == FactProvenance::BuiltinExternalModel
}
fn replaces(p: FactProvenance) -> bool {
    !matches!(
        p,
        FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback
    )
}
fn current(owner: &str, family: &[&str; 2], facts: &FactSet) -> bool {
    let controls = |name: &str, p| {
        family.contains(&name)
            && !(owner == family[1] && name == family[0] && p == FactProvenance::ParsedSource)
    };
    !facts.external_library_packs.iter().any(|r| {
        r.mode == crate::facts::ExternalLibraryMode::RustCrateMapping
            && (family.contains(&r.package_prefix.as_str())
                || family[1]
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
            .external_constructor_facts
            .iter()
            .any(|r| controls(&r.type_name, r.provenance) && replaces(r.provenance))
        && !facts
            .external_constructor_argument_effect_facts
            .iter()
            .any(|r| controls(&r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts
            .external_constructor_rust_result_facts
            .iter()
            .any(|r| controls(&r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts
            .external_crate_constructor_mapping_facts
            .iter()
            .any(|r| controls(&r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts
            .unsupported_external_api_facts
            .iter()
            .any(|r| controls(&r.receiver_type, r.provenance) && !builtin(r.provenance))
        && !facts
            .external_crate_api_mapping_facts
            .iter()
            .any(|r| controls(&r.receiver_type, r.provenance) && !builtin(r.provenance))
}
fn profile_requested(facts: &FactSet) -> bool {
    facts.native_executable_class_profile.is_some()
        && facts.native_process_launch_profile.is_some()
        && facts.java_string_identity_representation
        && EffectiveFacts::new(facts)
            .native_jdk_string_owner(&JavaType::String)
            .is_some()
        && crate::native_class_header::owner(
            &crate::parser::parse_hierarchy_type(CLASS[1]),
            &EffectiveFacts::new(facts),
        )
        .is_some()
}
fn class_current(owner: &str, facts: &FactSet) -> bool {
    CLASS.contains(&owner) && profile_requested(facts) && current(owner, &CLASS, facts)
}
fn constructor_current(owner: &str, facts: &FactSet) -> bool {
    CONSTRUCTOR.contains(&owner)
        && profile_requested(facts)
        && current(CLASS[1], &CLASS, facts)
        && current(owner, &CONSTRUCTOR, facts)
}
fn names(operation: Operation) -> [&'static str; 2] {
    match operation {
        Operation::ForName => ["forName", "for_name"],
        Operation::PublicZeroArgumentConstructor => ["getConstructor", "get_constructor"],
        Operation::ConstructorNewInstance => ["newInstance", "new_instance"],
    }
}
fn params(operation: Operation) -> Vec<TypePattern> {
    if operation == Operation::ForName {
        vec![TypePattern::exact("java.lang.String")]
    } else {
        vec![]
    }
}
fn returned(operation: Operation) -> JavaType {
    crate::parser::parse_hierarchy_type(match operation {
        Operation::ForName => "java.lang.Class<?>",
        Operation::PublicZeroArgumentConstructor => "java.lang.reflect.Constructor<?>",
        Operation::ConstructorNewInstance => "java.lang.Object",
    })
}
fn abi(owner: &str, name: &str, operation: Operation) -> FacadeAbiFact {
    FacadeAbiFact {
        key: CallableKey::method_with_params(
            owner,
            name,
            if operation == Operation::ForName {
                Staticness::Static
            } else {
                Staticness::Instance
            },
            params(operation),
        ),
        rust_path: match operation {
            Operation::ForName => "JavaClass::<()>::for_native_name_result",
            Operation::PublicZeroArgumentConstructor => "JavaClass::native_get_constructor",
            Operation::ConstructorNewInstance => "JavaNativeConstructor::new_instance",
        }
        .into(),
        receiver: if operation == Operation::ForName {
            ReceiverAbi::AssociatedFunction
        } else {
            ReceiverAbi::BorrowedSelf
        },
        args: if operation == Operation::ForName {
            vec![FacadeSlot::Optional(Box::new(FacadeSlot::Owned))]
        } else {
            vec![]
        },
        return_slot: FacadeSlot::Owned,
        result: ResultAbi::ResultWrapped,
        borrow_source: None,
        borrowed_return_recovery: None,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn effect(owner: &str, name: &str, operation: Operation) -> ExternalApiEffectFact {
    ExternalApiEffectFact {
        method_name: name.into(),
        receiver_type: Some(owner.into()),
        arg_count: Some(params(operation).len()),
        parameter_patterns: Some(params(operation)),
        role: ExternalApiRole::Getter,
        receiver_mutability: ReceiverMutabilityFact::ReadOnly,
        return_type: Some(returned(operation)),
        return_nullability: NullabilityState::DefinitelyNonNull,
        // The runtime preserves checked reflection failures and initializer/
        // constructor Errors. A guessed infallible SAM must not erase them.
        thrown: vec![crate::parser::parse_hierarchy_type("java.lang.Throwable")],
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn argument(owner: &str, name: &str) -> ExternalApiArgumentEffectFact {
    ExternalApiArgumentEffectFact {
        null_message_function: None,
        method_name: name.into(),
        receiver_type: Some(owner.into()),
        arg_count: Some(1),
        parameter_index: 0,
        parameter_type: Some(JavaType::String),
        parameter_nullability: NullabilityState::MaybeNull,
        argument_mutability: ReceiverMutabilityFact::ReadOnly,
        alias_policy: ExternalArgumentAliasPolicy::NoAlias,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn install_operation(facts: &mut FactSet, owner: &str, operation: Operation) {
    for name in names(operation) {
        facts.facade_abi_facts.retain(|r| {
            !(r.key.owner_type() == owner && r.key.member_name() == name && builtin(r.provenance))
        });
        facts.external_api_effect_facts.retain(|r| {
            !(r.receiver_type.as_deref() == Some(owner)
                && r.method_name == name
                && builtin(r.provenance))
        });
        facts.external_api_argument_effect_facts.retain(|r| {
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
        facts.facade_abi_facts.push(abi(owner, name, operation));
        facts
            .external_api_effect_facts
            .push(effect(owner, name, operation));
        facts
            .external_rust_result_facts
            .push(ExternalRustResultFact {
                receiver_type: Some(owner.into()),
                method_name: name.into(),
                arg_count: Some(params(operation).len()),
                returns_result: true,
                provenance: FactProvenance::BuiltinExternalModel,
            });
        if operation == Operation::ForName {
            facts
                .external_api_argument_effect_facts
                .push(argument(owner, name));
        }
    }
}
fn refuse(facts: &mut FactSet, owner: &str, name: &str) {
    if facts
        .unsupported_external_api_facts
        .iter()
        .any(|r| r.receiver_type == owner && r.method_name == name && !builtin(r.provenance))
    {
        return;
    }
    facts
        .unsupported_external_api_facts
        .retain(|r| !(r.receiver_type == owner && r.method_name == name && builtin(r.provenance)));
    facts.unsupported_external_api_facts.push(UnsupportedExternalApiFact {pack_name:"native-compiled-reflection-finite".into(),receiver_type:owner.into(),method_name:name.into(),
        reason:"compiled-source reflection currently supplies Class.forName(String), public zero-argument getConstructor(), and zero-argument newInstance() only; this operation requires an additional native declaration/access/invocation implementation".into(),provenance:FactProvenance::BuiltinExternalModel});
}
/// Replaces only current builtin contracts. Calling this does not manufacture
/// a registry entry or executable definition; the producer must supply those.
pub(crate) fn install_profile_abis(facts: &mut FactSet) {
    if !profile_requested(facts) {
        return;
    }
    for owner in CLASS {
        if !class_current(owner, facts) {
            continue;
        }
        install_operation(facts, owner, Operation::ForName);
        if constructor_current(CONSTRUCTOR[1], facts) {
            install_operation(facts, owner, Operation::PublicZeroArgumentConstructor);
        }
        for name in [
            "getDeclaredConstructor",
            "getDeclaredConstructors",
            "getConstructors",
        ] {
            for name in [name.to_owned(), crate::parser::to_snake_case(name)] {
                refuse(facts, owner, &name);
            }
        }
    }
    for owner in CONSTRUCTOR {
        if !constructor_current(owner, facts) {
            continue;
        }
        facts
            .external_crate_type_mapping_facts
            .retain(|r| !(r.type_name == owner && builtin(r.provenance)));
        facts
            .external_crate_type_mapping_facts
            .push(ExternalCrateTypeMappingFact {
                type_name: owner.into(),
                rust_type_name: CONSTRUCTOR_PHYSICAL_OWNER.into(),
                reference_identity_method: None,
                provenance: FactProvenance::BuiltinExternalModel,
            });
        facts
            .type_capability_overrides
            .retain(|r| !(r.type_name == owner && builtin(r.provenance)));
        facts
            .type_capability_overrides
            .push(crate::facts::TypeCapabilityOverride {
                type_name: owner.into(),
                copy: Some(false),
                clone: Some(true),
                string_like: None,
                sequence_like: None,
                implements: vec![],
                extends: None,
                final_type: Some(true),
                object_safe_trait: None,
                provenance: FactProvenance::BuiltinExternalModel,
            });
        install_operation(facts, owner, Operation::ConstructorNewInstance);
        for name in ["setAccessible", "trySetAccessible"] {
            for name in [name.to_owned(), crate::parser::to_snake_case(name)] {
                refuse(facts, owner, &name);
            }
        }
    }
}
fn complete(owner: &str, operation: Operation, facts: &FactSet) -> bool {
    names(operation).into_iter().all(|name| {
        let expected = abi(owner, name, operation);
        facts
            .facade_abi_facts
            .iter()
            .rev()
            .find(|r| r.key == expected.key)
            == Some(&expected)
            && facts.external_api_effect_facts.iter().rev().find(|r| {
                r.receiver_type.as_deref() == Some(owner)
                    && r.method_name == name
                    && r.arg_count == Some(params(operation).len())
            }) == Some(&effect(owner, name, operation))
            && facts
                .external_rust_result_facts
                .iter()
                .rev()
                .find(|r| {
                    r.receiver_type.as_deref() == Some(owner)
                        && r.method_name == name
                        && r.arg_count == Some(params(operation).len())
                })
                .is_some_and(|r| builtin(r.provenance) && r.returns_result)
            && (operation != Operation::ForName
                || facts
                    .external_api_argument_effect_facts
                    .iter()
                    .rev()
                    .find(|r| {
                        r.receiver_type.as_deref() == Some(owner)
                            && r.method_name == name
                            && r.arg_count == Some(1)
                            && r.parameter_index == 0
                    })
                    == Some(&argument(owner, name)))
    })
}
pub(crate) fn selected_class(owner: &str, facts: &FactSet) -> bool {
    class_current(owner, facts)
        && [owner, CLASS[1]]
            .into_iter()
            .all(|owner| complete(owner, Operation::ForName, facts))
        && (!class_current(CLASS[0], facts) || complete(CLASS[0], Operation::ForName, facts))
}
pub(crate) fn selected_constructor(ty: &JavaType, facts: &FactSet) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return false;
    };
    args.len() <= 1
        && selected_class(CLASS[1], facts)
        && constructor_current(name, facts)
        && complete(name, Operation::ConstructorNewInstance, facts)
        && facts
            .type_capability_overrides
            .iter()
            .rev()
            .find(|r| r.type_name == *name)
            .is_some_and(|r| {
                builtin(r.provenance) && r.copy == Some(false) && r.clone == Some(true)
            })
        && facts
            .external_crate_type_mapping_facts
            .iter()
            .rev()
            .find(|r| r.type_name == *name)
            .is_some_and(|r| {
                builtin(r.provenance)
                    && r.rust_type_name == CONSTRUCTOR_PHYSICAL_OWNER
                    && r.reference_identity_method.is_none()
            })
}
/// Semantic argument proof for the sole admitted forName descriptor. A caller
/// must additionally prove the selected original Class owner and static call.
pub(crate) fn for_name_argument(ty: &JavaType, facts: &FactSet) -> bool {
    matches!(ty,JavaType::Unknown(name) if name=="null")
        || EffectiveFacts::new(facts)
            .native_jdk_string_owner(crate::types::without_nullable(ty))
            .is_some()
}
/// The original SAM descriptor, before synthetic callback argument names or
/// Rust ABI adaptation, selects Class::forName(String). A null value can flow
/// through that String formal; a null TYPE is not a Java formal descriptor.
/// Callers must first prove the referenced owner is the genuine native Class.
pub(crate) fn unsupported_for_name_sam(
    inputs: &[JavaType],
    facts: &FactSet,
) -> Option<&'static str> {
    if !selected_class(CLASS[1], facts) {
        return None;
    }
    let supported = matches!(inputs,[input] if EffectiveFacts::new(facts).native_jdk_string_owner(crate::types::without_nullable(input)).is_some());
    (!supported).then_some("native compiled-source Class::forName supports the one-String SAM descriptor only; another loader/module/parameter descriptor requires its own native invocation contract")
}

/// Caller must independently prove the actual Java owner/descriptor and carry
/// lexical SOURCE/type-parameter precedence. Names alone are not that proof.
pub(crate) fn operation(
    owner: &str,
    name: &str,
    arity: usize,
    facts: &FactSet,
) -> Option<Operation> {
    if selected_class(owner, facts) {
        if names(Operation::ForName).contains(&name) && arity == 1 {
            return Some(Operation::ForName);
        }
        if names(Operation::PublicZeroArgumentConstructor).contains(&name)
            && arity == 0
            && selected_constructor(&crate::parser::parse_hierarchy_type(CONSTRUCTOR[1]), facts)
            && complete(owner, Operation::PublicZeroArgumentConstructor, facts)
        {
            return Some(Operation::PublicZeroArgumentConstructor);
        }
    }
    if selected_constructor(&crate::parser::parse_hierarchy_type(owner), facts)
        && names(Operation::ConstructorNewInstance).contains(&name)
        && arity == 0
    {
        return Some(Operation::ConstructorNewInstance);
    }
    None
}
/// Unsupported overloads cannot borrow the supported member's arity-only
/// facade. Do this after precise owner proof, before generic call fallthrough.
pub(crate) fn unsupported_overload(
    owner: &str,
    name: &str,
    arity: usize,
    facts: &FactSet,
) -> Option<&'static str> {
    let managed = (selected_class(owner, facts)
        && (names(Operation::ForName).contains(&name)
            || (names(Operation::PublicZeroArgumentConstructor).contains(&name)
                && selected_constructor(
                    &crate::parser::parse_hierarchy_type(CONSTRUCTOR[1]),
                    facts,
                )
                && complete(owner, Operation::PublicZeroArgumentConstructor, facts))))
        || (selected_constructor(&crate::parser::parse_hierarchy_type(owner), facts)
            && names(Operation::ConstructorNewInstance).contains(&name));
    (managed && operation(owner,name,arity,facts).is_none()).then_some("native compiled-source reflection supports forName(String) and omitted empty-varargs public constructor lookup/invocation only; this overload requires an additional native loader/parameter/access/invocation contract")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn requested() -> FactSet {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.native_executable_class_profile =
            Some(crate::facts::NativeExecutableClassProfile::CompiledSourceClasspath);
        facts.native_process_launch_profile =
            Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        facts.java_string_identity_representation = true;
        facts
    }
    fn configured() -> FactSet {
        let mut facts = requested();
        install_profile_abis(&mut facts);
        facts
    }
    #[test]
    fn request_requires_native_process_managed_string_and_complete_builtin_contract() {
        let facts = configured();
        assert!(selected_class("java.lang.Class", &facts));
        assert!(selected_constructor(
            &crate::parser::parse_hierarchy_type("java.lang.reflect.Constructor<?>"),
            &facts
        ));
        for axis in 0..3 {
            let mut absent = requested();
            match axis {
                0 => absent.native_executable_class_profile = None,
                1 => absent.native_process_launch_profile = None,
                _ => absent.java_string_identity_representation = false,
            }
            let before = absent.clone();
            install_profile_abis(&mut absent);
            assert_eq!(absent, before);
            assert!(!selected_class("java.lang.Class", &absent));
        }
        let mut changed = facts.clone();
        changed
            .external_api_argument_effect_facts
            .iter_mut()
            .find(|r| r.receiver_type.as_deref() == Some("Class") && r.method_name == "forName")
            .unwrap()
            .parameter_nullability = NullabilityState::DefinitelyNonNull;
        assert!(
            !selected_class("java.lang.Class", &changed),
            "short aliases cannot lend contradictory call ABI authority"
        );
    }
    #[test]
    fn nullable_utf16_and_injected_caller_are_distinct_from_java_arity() {
        let facts = configured();
        let lookup = facts
            .facade_abi_facts
            .iter()
            .find(|r| r.key.owner_type() == "java.lang.Class" && r.key.member_name() == "forName")
            .unwrap();
        assert_eq!(lookup.rust_path, "JavaClass::<()>::for_native_name_result");
        assert_eq!(
            lookup.args,
            vec![FacadeSlot::Optional(Box::new(FacadeSlot::Owned))]
        );
        assert_eq!(lookup.result, ResultAbi::ResultWrapped);
        assert!(for_name_argument(&JavaType::String, &facts));
        assert!(for_name_argument(&JavaType::Unknown("null".into()), &facts));
        assert!(!for_name_argument(
            &crate::parser::parse_hierarchy_type("java.lang.Object"),
            &facts
        ));
        assert_eq!(
            operation("java.lang.reflect.Constructor", "newInstance", 0, &facts),
            Some(Operation::ConstructorNewInstance)
        );
        let invoke = facts
            .facade_abi_facts
            .iter()
            .find(|r| {
                r.key.owner_type() == "java.lang.reflect.Constructor"
                    && r.key.member_name() == "newInstance"
            })
            .unwrap();
        assert!(
            invoke.args.is_empty(),
            "caller is an implicit lowering input, not a fabricated Java parameter"
        );
        assert_eq!(invoke.result, ResultAbi::ResultWrapped);
        assert_eq!(
            operation("java.lang.Class", "getConstructor", 0, &facts),
            Some(Operation::PublicZeroArgumentConstructor)
        );
        assert!(unsupported_overload("java.lang.Class", "forName", 3, &facts).is_some());
        assert!(unsupported_overload("java.lang.Class", "getConstructor", 1, &facts).is_some());
        assert!(
            unsupported_overload("java.lang.reflect.Constructor", "newInstance", 1, &facts)
                .is_some()
        );
        assert!(unsupported_overload("q.Class", "forName", 3, &facts).is_none());
    }
    #[test]
    fn install_is_idempotent_and_preserves_custom_and_negative_authority() {
        let mut facts = configured();
        let before = facts.clone();
        install_profile_abis(&mut facts);
        assert_eq!(facts, before);
        for negative in [false, true] {
            let mut facts = requested();
            if negative {
                facts
                    .unsupported_external_api_facts
                    .push(UnsupportedExternalApiFact {
                        pack_name: "custom".into(),
                        receiver_type: "java.lang.Class".into(),
                        method_name: "forName".into(),
                        reason: "explicit user refusal".into(),
                        provenance: FactProvenance::UserOverride,
                    });
            } else {
                let mut replacement = abi("java.lang.Class", "forName", Operation::ForName);
                replacement.provenance = FactProvenance::UserOverride;
                replacement.rust_path = "CustomClass::load".into();
                facts.facade_abi_facts.push(replacement);
            }
            let before = facts.clone();
            install_profile_abis(&mut facts);
            assert_eq!(facts, before);
            assert!(!selected_class("java.lang.Class", &facts));
        }
    }
    #[test]
    fn class_for_name_method_reference_requires_the_original_string_descriptor() {
        let facts = configured();
        assert!(unsupported_for_name_sam(&[JavaType::String], &facts).is_none());
        assert!(
            unsupported_for_name_sam(
                &[crate::types::nullable_java_type(JavaType::String)],
                &facts
            )
            .is_none()
        );
        for inputs in [
            vec![],
            vec![crate::parser::parse_hierarchy_type("java.lang.Object")],
            vec![
                JavaType::String,
                crate::parser::parse_hierarchy_type("boolean"),
                crate::parser::parse_hierarchy_type("java.lang.ClassLoader"),
            ],
        ] {
            assert!(unsupported_for_name_sam(&inputs, &facts).is_some());
        }
        let mut absent = facts;
        absent.native_executable_class_profile = None;
        assert!(
            unsupported_for_name_sam(&[], &absent).is_none(),
            "legacy/custom profile owns its own admission"
        );
    }
    #[test]
    fn custom_constructor_layout_does_not_disable_for_name_or_admit_native_lookup() {
        let mut facts = requested();
        facts
            .external_crate_type_mapping_facts
            .push(ExternalCrateTypeMappingFact {
                type_name: "java.lang.reflect.Constructor".into(),
                rust_type_name: "CustomConstructor".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            });
        install_profile_abis(&mut facts);
        assert!(selected_class("java.lang.Class", &facts));
        assert_eq!(
            operation("java.lang.Class", "forName", 1, &facts),
            Some(Operation::ForName)
        );
        assert_eq!(
            operation("java.lang.Class", "getConstructor", 0, &facts),
            None
        );
        assert!(
            !facts
                .facade_abi_facts
                .iter()
                .any(|r| r.rust_path == "JavaClass::native_get_constructor")
        );
        assert!(!selected_constructor(
            &crate::parser::parse_hierarchy_type("java.lang.reflect.Constructor<?>"),
            &facts
        ));
    }
    #[test]
    fn source_constructor_leaf_keeps_its_own_layout_and_qualified_peer_survives() {
        let parsed =
            crate::parser::parse_java_source("class Constructor { Constructor(int value){} }");
        let mut facts = requested();
        facts.extend_from(crate::resolve::declaration_facts_from_program(
            &parsed.program,
        ));
        install_profile_abis(&mut facts);
        assert!(!selected_constructor(
            &crate::parser::parse_hierarchy_type("Constructor"),
            &facts
        ));
        assert!(selected_constructor(
            &crate::parser::parse_hierarchy_type("java.lang.reflect.Constructor<?>"),
            &facts
        ));
        assert!(
            !facts
                .external_crate_type_mapping_facts
                .iter()
                .any(|r| r.type_name == "Constructor"
                    && r.rust_type_name == CONSTRUCTOR_PHYSICAL_OWNER)
        );
    }
}
