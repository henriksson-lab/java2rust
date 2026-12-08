//! Exact immutable reference-value APIs, with no coder factory permission.
use super::*;
use crate::native_coder_value_provider::Kind;
pub(super) fn add(facts: &mut FactSet) {
    for kind in Kind::ALL {
        for owner in [kind.owner(), kind.short()] {
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: kind.physical().into(),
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
            for constant in kind.constants() {
                facts.external_field_facts.push(jdk_static_final_field_fact(
                    owner,
                    constant,
                    kind.java_type(),
                ));
            }
            for op in kind.operations() {
                for name in std::collections::BTreeSet::from([
                    op.java.to_string(),
                    crate::parser::to_snake_case(op.java),
                ]) {
                    let params = op.params();
                    let patterns = params
                        .iter()
                        .map(|_| TypePattern::exact("int"))
                        .collect::<Vec<_>>();
                    let mut effect =
                        jdk_instance_api_fact(owner, &name, params.len(), op.returned());
                    effect.parameter_patterns = Some(patterns.clone());
                    if op.checked {
                        let thrown: &[&str] = if op.is_static {
                            &["java.lang.IllegalArgumentException"]
                        } else if op.java == "length" {
                            &["java.lang.UnsupportedOperationException"]
                        } else {
                            &[
                                "java.nio.BufferUnderflowException",
                                "java.nio.BufferOverflowException",
                                "java.nio.charset.MalformedInputException",
                                "java.nio.charset.UnmappableCharacterException",
                            ]
                        };
                        effect.thrown = thrown
                            .iter()
                            .map(|name| JavaType::Named {
                                name: (*name).into(),
                                args: vec![],
                            })
                            .collect();
                    }
                    facts.external_api_effect_facts.push(effect);
                    let path = format!("{}::{}", kind.physical(), op.rust);
                    let mut abi = if op.is_static {
                        rust_stdlib_static_abi(
                            owner,
                            &name,
                            params.len(),
                            &path,
                            vec![FacadeSlot::Owned; params.len()],
                            FacadeSlot::Owned,
                        )
                    } else {
                        rust_stdlib_method_abi(
                            owner,
                            &name,
                            params.len(),
                            &path,
                            vec![],
                            FacadeSlot::Owned,
                        )
                    };
                    abi.key = CallableKey::method_with_params(
                        owner.to_string(),
                        name.clone(),
                        if op.is_static {
                            Staticness::Static
                        } else {
                            Staticness::Instance
                        },
                        patterns,
                    );
                    abi.result = if op.checked {
                        ResultAbi::ResultWrapped
                    } else {
                        ResultAbi::Plain
                    };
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
                    for (index, param) in params.into_iter().enumerate() {
                        facts
                            .external_api_argument_effect_facts
                            .push(jdk_owned_argument_effect(owner, &name, 1, index, param));
                    }
                }
            }
        }
    }
}
