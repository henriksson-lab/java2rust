//! Native DecimalFormatSymbols slots for the standard provider.
use super::*;

pub(crate) const OWNER: &str = "java.text.DecimalFormatSymbols";
pub(crate) const SHORT: &str = "DecimalFormatSymbols";
pub(crate) const PHYSICAL: &str = "JavaTextDecimalFormatSymbols";

#[derive(Clone, Copy)]
pub(crate) enum Value {
    CodeUnit,
    Text,
    NullableText,
}

impl Value {
    pub(crate) fn ty(self) -> JavaType {
        match self {
            Self::CodeUnit => JavaType::Primitive(PrimitiveType::Char),
            Self::Text => JavaType::String,
            Self::NullableText => crate::types::nullable_java_type(JavaType::String),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Operation {
    pub(crate) java: &'static str,
    pub(crate) descriptor: &'static str,
    pub(crate) rust: &'static str,
    pub(crate) input: Option<Value>,
    pub(crate) output: Option<Value>,
    pub(crate) checked: bool,
}

macro_rules! symbol {
    ($get:literal,$set:literal,$read:literal,$write:literal,$brand:ident,$arg:ident,$desc:literal,$checked:literal) => {
        [
            Operation { java: $get, descriptor: concat!("()", $desc), rust: $read,
                input: None, output: Some(Value::$brand), checked: false },
            Operation { java: $set, descriptor: concat!("(", $desc, ")V"), rust: $write,
                input: Some(Value::$arg), output: None, checked: $checked },
        ]
    };
}

const SYM: [[Operation; 2]; 7] = [
    symbol!("getZeroDigit","setZeroDigit","get_zero_digit","set_zero_digit",CodeUnit,CodeUnit,"C",false),
    symbol!("getDecimalSeparator","setDecimalSeparator","get_decimal_separator","set_decimal_separator",CodeUnit,CodeUnit,"C",false),
    symbol!("getGroupingSeparator","setGroupingSeparator","get_grouping_separator","set_grouping_separator",CodeUnit,CodeUnit,"C",false),
    symbol!("getMinusSign","setMinusSign","get_minus_sign","set_minus_sign",CodeUnit,CodeUnit,"C",false),
    symbol!("getExponentSeparator","setExponentSeparator","get_exponent_separator","set_exponent_separator_result",Text,NullableText,"Ljava/lang/String;",true),
    symbol!("getInfinity","setInfinity","get_infinity","set_infinity",NullableText,NullableText,"Ljava/lang/String;",false),
    symbol!("getNaN","setNaN","get_nan","set_nan",NullableText,NullableText,"Ljava/lang/String;",false),
];

pub(crate) fn selected(name: &str, facts: &FactSet) -> bool {
    matches!(name, OWNER | SHORT | PHYSICAL)
        && facts.java_string_identity_representation
        && crate::native_operation_backend::default_owner(OWNER, facts)
        && (name != SHORT || crate::effective_facts::EffectiveFacts::new(facts)
            .allows_platform_hierarchy_fallback(SHORT))
}

pub(crate) fn operation(name: &str, descriptor: &str) -> Option<Operation> {
    SYM.into_iter().flatten().find(|op| op.java == name && op.descriptor == descriptor)
}

pub(crate) fn member_candidate(name: &str, arity: usize) -> bool {
    SYM.into_iter().flatten().any(|op| usize::from(op.input.is_some()) == arity
        && (op.java == name || op.rust == name || crate::parser::to_snake_case(op.java) == name))
}

pub(super) fn add(facts: &mut FactSet) {
    for owner in [OWNER, SHORT] {
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: owner.into(),
            rust_type_name: PHYSICAL.into(),
            reference_identity_method: Some("java_identity_eq".into()),
            provenance: FactProvenance::BuiltinExternalModel,
        });
        for op in SYM.into_iter().flatten() {
            let arity = usize::from(op.input.is_some());
            for name in std::collections::BTreeSet::from([op.java.to_owned(), crate::parser::to_snake_case(op.java)]) {
                let mut effect = jdk_instance_api_fact(
                    owner, &name, arity,
                    op.output.map_or(JavaType::Void, |kind| crate::types::without_nullable(&kind.ty()).clone()),
                );
                if matches!(op.output, Some(Value::NullableText)) {
                    effect.return_nullability = NullabilityState::MaybeNull;
                }
                if op.checked {
                    effect.thrown.push(crate::parser::parse_type("java.lang.NullPointerException"));
                }
                facts.external_api_effect_facts.push(effect);
            }
        }
    }
}
