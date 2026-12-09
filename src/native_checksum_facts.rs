//! Checked ABI and array retention for the exact JDK Checksum overloads.
use super::*;
use crate::{class_initialization::CHECKSUM_OWNER, native_checksum_plan::Operation};

pub(super) fn add(facts: &mut FactSet) {
    for owner in [CHECKSUM_OWNER, "Checksum"] {
        for operation in Operation::ALL {
            let parameter_types = operation.params();
            let patterns = parameter_types.iter().map(|param| {
                TypePattern::exact(match param {
                    JavaType::Array(_) => "byte[]",
                    JavaType::Primitive(PrimitiveType::Int) => "int",
                    _ => "java.nio.ByteBuffer",
                })
            }).collect::<Vec<_>>();
            let slots: Vec<_> = parameter_types.iter().map(|param| match param {
                JavaType::Array(_) => FacadeSlot::Optional(Box::new(FacadeSlot::Owned)),
                JavaType::Named { .. } => FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed)),
                _ => FacadeSlot::Owned,
            }).collect();
            for name in std::collections::BTreeSet::from([
                operation.java_name().to_owned(), crate::parser::to_snake_case(operation.java_name())
            ]) {
                let mut effect = jdk_instance_api_fact(owner, &name, parameter_types.len(), operation.return_type());
                effect.parameter_patterns = Some(patterns.clone());
                // Source and linked virtual implementations can throw unchecked
                // Java objects even though the interface lists no checked throws.
                effect.thrown.push(JavaType::Named { name: "java.lang.Throwable".into(), args: vec![] });
                facts.external_api_effect_facts.push(effect);
                facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
                    receiver_type: Some(owner.into()), method_name: name.clone(),
                    arg_count: Some(parameter_types.len()), returns_result: true,
                    provenance: FactProvenance::BuiltinExternalModel,
                });
                let abi = jdk_result_method_abi_with_params(
                    owner, &name, &format!("JavaChecksum::{}", operation.rust_name()),
                    patterns.clone(), slots.clone(), FacadeSlot::Owned,
                );
                if operation.retained_array() {
                    facts.native_argument_allocations.insert(
                        abi.key.clone(), crate::facts::NativeArgumentAllocationContract {
                            rust_path: abi.rust_path.clone(),
                            arguments: vec![(0, vec![], crate::storage_strategy::StoragePlacement::new(true, true, true))],
                        },
                    );
                }
                facts.facade_abi_facts.push(abi);
            }
        }
    }
}
