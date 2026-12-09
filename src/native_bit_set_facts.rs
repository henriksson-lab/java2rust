//! Signatures and ABI for the Java BitSet operations on the owning handle.
use super::*;

pub(crate) const OWNER: &str = "java.util.BitSet";
pub(crate) type Operation = (&'static str, &'static str, &'static [&'static str], JavaType, bool);

pub(crate) fn selected_operation(name: &str, descriptor: &str) -> Option<Operation> {
    let (params, result) = descriptor.strip_prefix('(')?.split_once(')')?;
    operations().into_iter().find(|(java_name, _, parameter_names, return_type, _)| {
        if *java_name != name || returns_descriptor(return_type) != result {
            return false;
        }
        let mut tail = params;
        for param in *parameter_names {
            let code = match *param {
                "int" => "I",
                "boolean" => "Z",
                OWNER => "Ljava/util/BitSet;",
                _ => return false,
            };
            let Some(remainder) = tail.strip_prefix(code) else { return false };
            tail = remainder;
        }
        tail.is_empty()
    })
}

fn returns_descriptor(java_type: &JavaType) -> &'static str {
    match java_type {
        JavaType::Void => "V",
        JavaType::Primitive(PrimitiveType::Boolean) => "Z",
        JavaType::Primitive(PrimitiveType::Int) => "I",
        JavaType::String => "Ljava/lang/String;",
        JavaType::Array(inner) if **inner == JavaType::Primitive(PrimitiveType::Byte) => "[B",
        JavaType::Array(inner) if **inner == JavaType::Primitive(PrimitiveType::Long) => "[J",
        JavaType::Named { name, .. } if name == OWNER => "Ljava/util/BitSet;",
        JavaType::Named { name, .. } if name == "java.lang.Object" => "Ljava/lang/Object;",
        JavaType::Named { name, .. } if name == "java.util.stream.IntStream" => "Ljava/util/stream/IntStream;",
        _ => "",
    }
}

fn operations() -> [Operation; 30] {
    use JavaType::{Primitive, String as JavaStringType, Void};
    use PrimitiveType::{Boolean, Byte, Int, Long};

    let bit_set = JavaType::Named { name: "java.util.BitSet".into(), args: Vec::new() };
    [
        ("get", "get_result", &["int"][..], Primitive(Boolean), false),
        ("clone", "clone_java", &[], JavaType::Named { name: "java.lang.Object".into(), args: Vec::new() }, false),
        ("get", "get_range_result", &["int", "int"], bit_set.clone(), false),
        ("set", "set_result", &["int"], Void, true),
        ("set", "set_2_result", &["int", "boolean"], Void, true),
        ("set", "set_range_result", &["int", "int"], Void, true),
        ("set", "set_range_value_result", &["int", "int", "boolean"], Void, true),
        ("clear", "clear_all", &[], Void, true),
        ("clear", "clear_result", &["int"], Void, true),
        ("clear", "clear_range_result", &["int", "int"], Void, true),
        ("flip", "flip_result", &["int"], Void, true),
        ("flip", "flip_range_result", &["int", "int"], Void, true),
        ("and", "and_result", &["java.util.BitSet"], Void, true),
        ("andNot", "and_not_result", &["java.util.BitSet"], Void, true),
        ("or", "or_result", &["java.util.BitSet"], Void, true),
        ("xor", "xor_result", &["java.util.BitSet"], Void, true),
        ("intersects", "intersects_result", &["java.util.BitSet"], Primitive(Boolean), false),
        ("cardinality", "cardinality", &[], Primitive(Int), false),
        ("length", "length", &[], Primitive(Int), false),
        ("size", "size", &[], Primitive(Int), false),
        ("isEmpty", "is_empty", &[], Primitive(Boolean), false),
        ("hashCode", "java_object_hash_code", &[], Primitive(Int), false),
        ("nextSetBit", "next_set_bit_result", &["int"], Primitive(Int), false),
        ("nextClearBit", "next_clear_bit_result", &["int"], Primitive(Int), false),
        ("previousSetBit", "previous_set_bit_result", &["int"], Primitive(Int), false),
        ("previousClearBit", "previous_clear_bit_result", &["int"], Primitive(Int), false),
        ("toByteArray", "to_byte_array", &[], JavaType::Array(Box::new(Primitive(Byte))), false),
        ("toLongArray", "to_long_array", &[], JavaType::Array(Box::new(Primitive(Long))), false),
        ("toString", "to_string_java", &[], JavaStringType, false),
        ("stream", "stream", &[], JavaType::Named { name: "java.util.stream.IntStream".into(), args: Vec::new() }, false),
    ]

}

pub(super) fn add(facts: &mut FactSet) {
    let operations = operations();

    for owner in ["BitSet", "java.util.BitSet"] {
        facts.external_constructor_rust_result_facts.push(jdk_constructor_result_fact(owner, 1));
        for (java_name, rust_name, params, returns, mutates) in &operations {
            if *java_name == "clone" {
                continue;
            }
            let patterns: Vec<_> = params.iter().map(|param| TypePattern::exact(*param)).collect();
            let slots: Vec<_> = params.iter().map(|param| {
                if *param == "java.util.BitSet" {
                    FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))
                } else {
                    FacadeSlot::Owned
                }
            }).collect();
            let arity = params.len();
            for name in std::collections::BTreeSet::from([
                (*java_name).to_owned(),
                crate::parser::to_snake_case(java_name),
            ]) {
                let mut effect = jdk_instance_api_fact(owner, &name, arity, returns.clone());
                effect.parameter_patterns = Some(patterns.clone());
                if *mutates {
                    effect.receiver_mutability = ReceiverMutabilityFact::MutatesReceiver;
                }
                let checked = rust_name.ends_with("_result");
                if checked {
                    let thrown = if params == &["java.util.BitSet"] {
                        "java.lang.NullPointerException"
                    } else {
                        "java.lang.IndexOutOfBoundsException"
                    };
                    effect.thrown.push(JavaType::Named { name: thrown.into(), args: Vec::new() });
                    facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
                        receiver_type: Some(owner.into()),
                        method_name: name.clone(),
                        arg_count: Some(arity),
                        returns_result: true,
                        provenance: FactProvenance::BuiltinExternalModel,
                    });
                }
                facts.external_api_effect_facts.push(effect);
                let mut abi = jdk_result_method_abi_with_params(
                    owner, &name, &format!("BitSet::{rust_name}"),
                    patterns.clone(), slots.clone(), FacadeSlot::Owned,
                );
                if !checked {
                    abi.result = ResultAbi::Plain;
                }
                facts.facade_abi_facts.push(abi);
            }
        }
    }
}
