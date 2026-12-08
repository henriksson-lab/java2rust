//! Finite native reference APIs for CoderResult and CodingErrorAction.
//! Nominal/provider authority is separate from original FIELD/METHOD selection.
use crate::{
    facts::{FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi},
    java_ir::{JavaType, PrimitiveType},
    types::TypeEnv,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Result,
    Action,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Recipe {
    kind: Kind,
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct Operation {
    pub java: &'static str,
    pub rust: &'static str,
    pub descriptor: &'static str,
    pub result: &'static str,
    pub checked: bool,
    pub is_static: bool,
}
impl Kind {
    pub(crate) const ALL: [Self; 2] = [Self::Result, Self::Action];
    pub(crate) fn owner(self) -> &'static str {
        match self {
            Self::Result => "java.nio.charset.CoderResult",
            Self::Action => "java.nio.charset.CodingErrorAction",
        }
    }
    pub(crate) fn short(self) -> &'static str {
        match self {
            Self::Result => "CoderResult",
            Self::Action => "CodingErrorAction",
        }
    }
    pub(crate) fn physical(self) -> &'static str {
        match self {
            Self::Result => "JavaCoderResult",
            Self::Action => "JavaCodingErrorAction",
        }
    }
    pub(crate) fn constants(self) -> &'static [&'static str] {
        match self {
            Self::Result => &["UNDERFLOW", "OVERFLOW"],
            Self::Action => &["REPORT", "REPLACE", "IGNORE"],
        }
    }
    pub(crate) fn java_type(self) -> JavaType {
        JavaType::Named {
            name: self.owner().into(),
            args: vec![],
        }
    }
    pub(crate) fn operations(self) -> Vec<Operation> {
        let mut ops = vec![Operation {
            java: "toString",
            rust: "to_java_string",
            descriptor: "()Ljava/lang/String;",
            result: "Ljava/lang/String;",
            checked: false,
            is_static: false,
        }];
        if self == Self::Result {
            for (java, rust) in [
                ("isUnderflow", "is_underflow"),
                ("isOverflow", "is_overflow"),
                ("isError", "is_error"),
                ("isMalformed", "is_malformed"),
                ("isUnmappable", "is_unmappable"),
            ] {
                ops.push(Operation {
                    java,
                    rust,
                    descriptor: "()Z",
                    result: "Z",
                    checked: false,
                    is_static: false,
                });
            }
            for (java, rust) in [
                ("malformedForLength", "malformed_for_length"),
                ("unmappableForLength", "unmappable_for_length"),
            ] {
                ops.push(Operation {
                    java,
                    rust,
                    descriptor: "(I)Ljava/nio/charset/CoderResult;",
                    result: "Ljava/nio/charset/CoderResult;",
                    checked: true,
                    is_static: true,
                });
            }
            ops.push(Operation {
                java: "length",
                rust: "length",
                descriptor: "()I",
                result: "I",
                checked: true,
                is_static: false,
            });
            ops.push(Operation {
                java: "throwException",
                rust: "throw_exception",
                descriptor: "()V",
                result: "V",
                checked: true,
                is_static: false,
            });
        }
        ops
    }
    pub(crate) fn operation(self, name: &str) -> Option<Operation> {
        self.operations()
            .into_iter()
            .find(|op| crate::parser::to_snake_case(op.java) == crate::parser::to_snake_case(name))
    }
}
impl Operation {
    pub(crate) fn params(self) -> Vec<JavaType> {
        if self.is_static {
            vec![JavaType::Primitive(PrimitiveType::Int)]
        } else {
            vec![]
        }
    }
    pub(crate) fn returned(self) -> JavaType {
        match self.result {
            "Z" => JavaType::Primitive(PrimitiveType::Boolean),
            "I" => JavaType::Primitive(PrimitiveType::Int),
            "V" => JavaType::Void,
            "Ljava/lang/String;" => JavaType::String,
            _ => Kind::Result.java_type(),
        }
    }
}
pub(crate) fn kind(owner: &str) -> Option<Kind> {
    Kind::ALL
        .into_iter()
        .find(|k| owner == k.owner() || owner == k.short())
}
impl Recipe {
    pub(crate) fn kind(self) -> Kind {
        self.kind
    }
    pub(crate) fn owner(self) -> &'static str {
        self.kind.owner()
    }
    pub(crate) fn physical(self) -> &'static str {
        self.kind.physical()
    }
}
fn builtin(p: FactProvenance) -> bool {
    p == FactProvenance::BuiltinExternalModel
}
pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<Recipe> {
    let kind = kind(owner)?;
    if !facts.java_string_identity_representation
        || !crate::native_operation_backend::default_owner(owner, facts)
        || !crate::native_operation_backend::default_owner(kind.owner(), facts)
        || !facts.external_crate_type_mapping_facts.iter().any(|r| {
            r.type_name == kind.owner()
                && r.rust_type_name == kind.physical()
                && builtin(r.provenance)
        })
    {
        return None;
    }
    for op in kind.operations() {
        let params = op.params();
        if !crate::native_operation_backend::default_member(
            kind.owner(),
            op.java,
            params.len(),
            &params,
            facts,
        ) {
            return None;
        }
        let abi =
            facts.facade_abi_for_external_call(kind.owner(), op.java, params.len(), &params)?;
        if !builtin(abi.provenance)
            || abi.key.kind() != crate::facts::CallableKind::Method
            || abi.key.staticness()
                != if op.is_static {
                    crate::facts::Staticness::Static
                } else {
                    crate::facts::Staticness::Instance
                }
            || abi.key.owner_type() != kind.owner()
            || abi.key.arity() != params.len()
            || abi.rust_path != format!("{}::{}", kind.physical(), op.rust)
            || abi.receiver
                != if op.is_static {
                    ReceiverAbi::AssociatedFunction
                } else {
                    ReceiverAbi::BorrowedSelf
                }
            || abi.args != vec![FacadeSlot::Owned; params.len()]
            || abi.return_slot != FacadeSlot::Owned
            || abi.result
                != if op.checked {
                    ResultAbi::ResultWrapped
                } else {
                    ResultAbi::Plain
                }
            || abi.borrow_source.is_some()
            || abi.borrowed_return_recovery.is_some()
        {
            return None;
        }
        let effect = facts.external_api_effect_for_call(Some(kind.owner()), op.java, &params)?;
        if !builtin(effect.provenance) || effect.return_type != Some(op.returned()) {
            return None;
        }
    }
    for method in ["equals", "hashCode", "getClass"] {
        let args = if method == "equals" {
            vec![JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            }]
        } else {
            vec![]
        };
        if !crate::native_operation_backend::default_member(
            kind.owner(),
            method,
            args.len(),
            &args,
            facts,
        ) {
            return None;
        }
    }
    Some(Recipe { kind })
}
pub(crate) fn selected_in_env(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> Option<Recipe> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    let prefix = name.split('.').next()?;
    if !args.is_empty()
        || env.is_type_parameter_name(name)
        || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
    {
        return None;
    }
    let scope = env.scoped_type_prefix_bindings();
    if name.contains('.') && scope.is_some_and(|s| s.get(prefix).is_some()) {
        return None;
    }
    let scoped = scope.and_then(|s| s.get(name));
    if scoped.is_some_and(|s| s.is_none()) {
        return None;
    }
    let owner = env
        .static_type_alias(name)
        .or_else(|| scoped.flatten())
        .unwrap_or(name);
    if scoped.is_some_and(|s| s.as_deref() != Some(owner)) {
        return None;
    }
    selected(owner, facts)
}
pub(crate) fn constant_current(kind: Kind, name: &str, facts: &FactSet) -> bool {
    if !kind.constants().contains(&name) || selected(kind.owner(), facts).is_none() {
        return false;
    }
    let controls = |key: &crate::facts::FieldKey| {
        crate::facts::external_type_name_matches(key.type_name(), kind.owner())
            && crate::stdlib::canonical_external_field_name(key.field_name()) == name
    };
    !facts
        .external_field_facts
        .iter()
        .any(|r| !builtin(r.provenance) && controls(&r.field))
        && !facts
            .external_field_value_facts
            .iter()
            .any(|r| !builtin(r.provenance) && controls(&r.field))
        && !facts
            .unsupported_external_field_facts
            .iter()
            .any(|r| controls(&r.field))
}
