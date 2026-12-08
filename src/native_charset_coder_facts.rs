//! Native coder root ABI only. Protected constructors/SOURCE factories are not
//! external recipes; six constant factories need independent original receipts.
use super::*;
use crate::native_charset_coder_provider::{Kind, Operation};
fn pattern(ty: &JavaType) -> TypePattern {
    match ty {
        JavaType::Primitive(p) => TypePattern::exact(match p {
            PrimitiveType::Boolean => "boolean",
            PrimitiveType::Char => "char",
            PrimitiveType::Float => "float",
            _ => unreachable!(),
        }),
        JavaType::Array(_) => TypePattern::exact("byte[]"),
        JavaType::String => TypePattern::exact("String"),
        JavaType::Named { name, .. } => TypePattern::exact(name),
        _ => unreachable!(),
    }
}
fn add_op(facts: &mut FactSet, owner: &str, kind: Kind, op: Operation) {
    let params = op.params();
    let patterns = params.iter().map(pattern).collect::<Vec<_>>();
    for name in std::collections::BTreeSet::from([
        op.java.to_string(),
        crate::parser::to_snake_case(op.java),
    ]) {
        let mut effect = jdk_instance_api_fact(owner, &name, params.len(), op.returned());
        effect.parameter_patterns = Some(patterns.clone());
        effect.return_nullability = if op.nullable {
            NullabilityState::MaybeNull
        } else {
            NullabilityState::DefinitelyNonNull
        };
        facts.external_api_effect_facts.push(effect);
        let mut abi = rust_stdlib_method_abi(
            owner,
            &name,
            params.len(),
            &format!("{}::{}", kind.physical(false), op.rust),
            op.args(),
            op.return_slot(),
        );
        abi.key = CallableKey::method_with_params(
            owner.to_string(),
            name.clone(),
            Staticness::Instance,
            patterns.clone(),
        );
        abi.result = if op.checked {
            ResultAbi::ResultWrapped
        } else {
            ResultAbi::Plain
        };
        if kind == Kind::Encoder && op.java == "replacement" {
            facts.native_return_allocations.insert(
                abi.key.clone(),
                crate::facts::NativeReturnAllocationContract {
                    rust_path: abi.rust_path.clone(),
                    allocations: vec![(
                        vec![],
                        crate::storage_strategy::StoragePlacement::new(true, true, true),
                    )],
                },
            );
        }
        let array_arguments = params
            .iter()
            .enumerate()
            .filter(|(_, ty)| matches!(ty, JavaType::Array(_)))
            .map(|(index, _)| {
                (
                    index,
                    vec![],
                    crate::storage_strategy::StoragePlacement::new(true, true, true),
                )
            })
            .collect::<Vec<_>>();
        if !array_arguments.is_empty() {
            facts.native_argument_allocations.insert(
                abi.key.clone(),
                crate::facts::NativeArgumentAllocationContract {
                    rust_path: abi.rust_path.clone(),
                    arguments: array_arguments,
                },
            );
        }
        facts.facade_abi_facts.push(abi);
        facts
            .external_rust_result_facts
            .push(crate::facts::ExternalRustResultFact {
                receiver_type: Some(owner.into()),
                method_name: name.clone(),
                arg_count: Some(params.len()),
                returns_result: op.checked,
                provenance: FactProvenance::BuiltinExternalModel,
            });
        for (index, param) in params.iter().enumerate() {
            let mut effect =
                jdk_owned_argument_effect(owner, &name, params.len(), index, param.clone());
            if !matches!(param, JavaType::Primitive(_)) {
                effect.parameter_nullability = NullabilityState::MaybeNull;
            }
            if matches!(param, JavaType::Array(_))
                || matches!(param, JavaType::Named { name, .. } if matches!(name.as_str(), "java.nio.ByteBuffer" | "java.nio.CharBuffer"))
            {
                effect.alias_policy = ExternalArgumentAliasPolicy::Borrowed;
                if matches!(param, JavaType::Named { .. }) {
                    effect.argument_mutability = ReceiverMutabilityFact::MutatesReceiver;
                }
            }
            facts.external_api_argument_effect_facts.push(effect);
        }
    }
}
pub(super) fn add(facts: &mut FactSet) {
    for kind in Kind::ALL {
        for owner in [kind.owner(), kind.short()] {
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: kind.physical(false).into(),
                    reference_identity_method: Some("java_identity_eq".into()),
                    provenance: FactProvenance::BuiltinExternalModel,
                },
            );
            facts
                .type_capability_overrides
                .push(TypeCapabilityOverride {
                    type_name: owner.into(),
                    copy: Some(false),
                    clone: Some(true),
                    string_like: None,
                    sequence_like: None,
                    implements: vec![],
                    extends: None,
                    final_type: None,
                    object_safe_trait: None,
                    provenance: FactProvenance::BuiltinExternalModel,
                });
            for op in kind.operations() {
                add_op(facts, owner, kind, op);
            }
        }
    }
    // The external ABI describes checked physical return, not permission to call
    // every descriptor. The lowerer still requires an original standard FIELD6.
    for (name, kind) in [("newEncoder", Kind::Encoder), ("newDecoder", Kind::Decoder)] {
        for owner in ["Charset", "java.nio.charset.Charset"] {
            for spelling in std::collections::BTreeSet::from([
                name.to_string(),
                crate::parser::to_snake_case(name),
            ]) {
                let mut effect = jdk_instance_api_fact(owner, &spelling, 0, kind.java_type());
                effect.parameter_patterns = Some(vec![]);
                facts.external_api_effect_facts.push(effect);
                let mut abi = rust_stdlib_method_abi(
                    owner,
                    &spelling,
                    0,
                    match kind {
                        Kind::Encoder => "java_builtin_charset_new_encoder",
                        Kind::Decoder => "java_builtin_charset_new_decoder",
                    },
                    vec![],
                    FacadeSlot::Owned,
                );
                abi.key = CallableKey::method_with_params(
                    owner.to_string(),
                    spelling.clone(),
                    Staticness::Instance,
                    vec![],
                );
                abi.result = ResultAbi::ResultWrapped;
                facts.facade_abi_facts.push(abi);
                facts
                    .external_rust_result_facts
                    .push(crate::facts::ExternalRustResultFact {
                        receiver_type: Some(owner.into()),
                        method_name: spelling,
                        arg_count: Some(0),
                        returns_result: true,
                        provenance: FactProvenance::BuiltinExternalModel,
                    });
            }
        }
    }
}
