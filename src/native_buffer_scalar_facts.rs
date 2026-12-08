//! Exact scalar buffer descriptors. Overloaded get/put must not be admitted by
//! arity alone: their array/buffer overloads have different storage contracts.
use super::*;

pub(super) fn add(facts: &mut FactSet) {
    for (owners, runtime, element, indexed, write) in [
        (&["ByteBuffer", "java.nio.ByteBuffer", "JavaNioByteBuffer"][..],
         "JavaNioByteBuffer", PrimitiveType::Byte, "get_at", "put"),
        (&["CharBuffer", "java.nio.CharBuffer"][..],
         "CharBuffer", PrimitiveType::Char, "get_index", "put_char"),
    ] {
        let java_owner = if element == PrimitiveType::Byte { "java.nio.ByteBuffer" }
            else { "java.nio.CharBuffer" };
        let buffer = JavaType::Named { name: java_owner.into(), args: vec![] };
        for owner in owners {
            for (method, rust, params, returned, mutates, errors) in [
                ("get", "get", vec![], JavaType::Primitive(element), true,
                 vec!["java.nio.BufferUnderflowException"]),
                ("get", indexed, vec![PrimitiveType::Int], JavaType::Primitive(element), false,
                 vec!["IndexOutOfBoundsException"]),
                ("put", write, vec![element], buffer.clone(), true,
                 vec!["java.nio.ReadOnlyBufferException", "java.nio.BufferOverflowException"]),
            ] {
                install(facts, owner, runtime, method, rust, params, returned, mutates, &errors);
            }
            if element == PrimitiveType::Char {
                install(facts, owner, runtime, "position", "set_position",
                    vec![PrimitiveType::Int], buffer.clone(), true, &["IllegalArgumentException"]);
                let returned = JavaType::Primitive(PrimitiveType::Int);
                facts.external_api_effect_facts.push(jdk_instance_api_fact(owner, "position", 0, returned));
                let mut abi = rust_stdlib_method_abi(owner, "position", 0,
                    "CharBuffer::position", vec![], FacadeSlot::Owned);
                abi.key = CallableKey::method_with_params((*owner).to_string(), "position".to_string(),
                    Staticness::Unknown, vec![]);
                facts.facade_abi_facts.push(abi);
                facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
                    receiver_type: Some((*owner).into()), method_name: "position".into(),
                    arg_count: Some(0), returns_result: false,
                    provenance: FactProvenance::BuiltinExternalModel,
                });
                install(facts, owner, runtime, "limit", "set_limit",
                    vec![PrimitiveType::Int], buffer.clone(), true, &["IllegalArgumentException"]);
                for (method, rust, returned) in [
                    ("limit", "limit", JavaType::Primitive(PrimitiveType::Int)),
                    ("capacity", "capacity", JavaType::Primitive(PrimitiveType::Int)),
                    ("isReadOnly", "is_read_only", JavaType::Primitive(PrimitiveType::Boolean)),
                    ("duplicate", "duplicate", buffer.clone()),
                    ("asReadOnlyBuffer", "as_read_only_buffer", buffer.clone()),
                    ("clear", "clear", buffer.clone()),
                ] {
                    let mut effect = jdk_instance_api_fact(owner, method, 0, returned);
                    effect.parameter_patterns = Some(vec![]);
                    if method == "clear" {
                        effect.receiver_mutability = ReceiverMutabilityFact::MutatesReceiver;
                        effect.role = ExternalApiRole::FluentMutator;
                    }
                    facts.external_api_effect_facts.push(effect);
                    let mut abi = rust_stdlib_method_abi(owner, method, 0,
                        &format!("CharBuffer::{rust}"), vec![], FacadeSlot::Owned);
                    abi.key = CallableKey::method_with_params((*owner).to_string(), method.to_string(),
                        Staticness::Unknown, vec![]);
                    facts.facade_abi_facts.push(abi);
                    facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
                        receiver_type: Some((*owner).into()), method_name: method.into(),
                        arg_count: Some(0), returns_result: false,
                        provenance: FactProvenance::BuiltinExternalModel,
                    });
                }
            }
        }
    }
}

fn install(facts: &mut FactSet, owner: &str, runtime: &str, method: &str, rust: &str,
    params: Vec<PrimitiveType>, returned: JavaType, mutates: bool, errors: &[&str]) {
    let patterns = params.iter().map(|p| TypePattern::exact(match p {
        PrimitiveType::Int => "int", PrimitiveType::Byte => "byte", PrimitiveType::Char => "char",
        _ => unreachable!("scalar buffer inventory"),
    })).collect::<Vec<_>>();
    let mut effect = jdk_instance_api_fact(owner, method, params.len(), returned.clone());
    effect.parameter_patterns = Some(patterns.clone());
    effect.receiver_mutability = if mutates { ReceiverMutabilityFact::MutatesReceiver }
        else { ReceiverMutabilityFact::ReadOnly };
    effect.role = if mutates && matches!(returned, JavaType::Named { .. }) {
        ExternalApiRole::FluentMutator
    } else { ExternalApiRole::Getter };
    effect.thrown = errors.iter().map(|name| JavaType::Named { name: (*name).into(), args: vec![] }).collect();
    facts.external_api_effect_facts.push(effect);
    let path = format!("{runtime}::{rust}");
    facts.facade_abi_facts.push(jdk_result_method_abi_with_params(owner, method, &path,
        patterns, vec![FacadeSlot::Owned; params.len()], FacadeSlot::Owned));
    facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
        receiver_type: Some(owner.into()), method_name: method.into(), arg_count: Some(params.len()),
        returns_result: true, provenance: FactProvenance::BuiltinExternalModel,
    });
    let arity = params.len();
    for (index, primitive) in params.into_iter().enumerate() {
        facts.external_api_argument_effect_facts.push(ExternalApiArgumentEffectFact {
            null_message_function: None, receiver_type: Some(owner.into()), method_name: method.into(),
            arg_count: Some(arity), parameter_index: index,
            parameter_type: Some(JavaType::Primitive(primitive)),
            parameter_nullability: NullabilityState::DefinitelyNonNull,
            argument_mutability: ReceiverMutabilityFact::ReadOnly,
            alias_policy: ExternalArgumentAliasPolicy::NoAlias,
            provenance: FactProvenance::BuiltinExternalModel,
        });
    }
}
