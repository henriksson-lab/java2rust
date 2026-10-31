//! Shared proof for native builder append(Object). Display is a checked Java
//! callback after receiver/argument evaluation, not a Rust formatting borrow.
use crate::{
    call_plan::java_type_owner_is_parsed_source,
    facts::FactSet,
    java_ir::{Expr, JavaType},
    types::{TypeEnv, infer_expr_type, optional_element_type},
};

/// One Java overload family shared by generic-bound and native-interface calls.
/// Concrete builder append(Object) and append(char[], offset, length) retain
/// their own contracts and are deliberately excluded here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeAppendableOperation {
    Sequence,
    Character,
    Range,
}

impl NativeAppendableOperation {
    pub(crate) fn checked_method(self) -> &'static str {
        match self {
            Self::Sequence => "java_append_sequence",
            Self::Character => "java_append_character",
            Self::Range => "java_append_range",
        }
    }

    pub(crate) fn parameter_types(self) -> Vec<JavaType> {
        use crate::java_ir::PrimitiveType;
        let sequence = || crate::parser::parse_hierarchy_type("java.lang.CharSequence");
        match self {
            Self::Sequence => vec![sequence()],
            Self::Character => vec![JavaType::Primitive(PrimitiveType::Char)],
            Self::Range => vec![
                sequence(),
                JavaType::Primitive(PrimitiveType::Int),
                JavaType::Primitive(PrimitiveType::Int),
            ],
        }
    }

    pub(crate) fn with_selected_argument_type(self, ty: &JavaType, facts: &FactSet) -> Self {
        if self != Self::Sequence { return self; }
        let ty = optional_element_type(ty).unwrap_or_else(|| ty.clone());
        let character = ty == JavaType::Primitive(crate::java_ir::PrimitiveType::Char)
            || matches!(&ty, JavaType::Named { name, args } if args.is_empty()
                && matches!(name.as_str(), "Character" | "java.lang.Character")
                && !crate::effective_facts::EffectiveFacts::new(facts).parsed_source_controls_native_carrier(&ty));
        if character { Self::Character } else { self }
    }

    pub(crate) fn for_call(expr: &Expr, types: &TypeEnv, facts: &FactSet) -> Option<Self> {
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } = expr
        else {
            return None;
        };
        if name != "append" || !native_appendable_receiver(receiver, types, facts) {
            return None;
        }
        match args.as_slice() {
            [value] => match infer_expr_type(value, types) {
                JavaType::Primitive(crate::java_ir::PrimitiveType::Char) => Some(Self::Character),
                JavaType::Primitive(_) | JavaType::Array(_) => None,
                _ => Some(Self::Sequence),
            },
            [_, _, _] => Some(Self::Range),
            _ => None,
        }
    }
}

pub(crate) fn native_appendable_bound_name(name: &str) -> bool {
    matches!(name, "Appendable" | "java.lang.Appendable")
}

fn native_appendable_receiver(receiver: &Expr, types: &TypeEnv, facts: &FactSet) -> bool {
    if NativeAppendableOperation::for_call(receiver, types, facts).is_some() {
        return true;
    }
    let ty = infer_expr_type(receiver, types);
    let ty = optional_element_type(&ty).unwrap_or(ty);
    let bound = types.type_parameter_receiver_bound(&ty).unwrap_or(ty);
    fn has_capability(ty: &JavaType, types: &TypeEnv, facts: &FactSet) -> bool {
        match ty {
            JavaType::Nullable(inner) => has_capability(inner, types, facts),
            JavaType::Intersection(parts) => {
                parts.iter().any(|ty| has_capability(ty, types, facts))
            }
            JavaType::Named { name, args } => {
                args.is_empty()
                    && native_appendable_bound_name(name)
                    && !java_type_owner_is_parsed_source(name, types, facts)
            }
            JavaType::Unknown(name) => {
                native_appendable_bound_name(name)
                    && !java_type_owner_is_parsed_source(name, types, facts)
            }
            _ => false,
        }
    }
    has_capability(&bound, types, facts)
}

/// Exact platform interface identity; source declarations with the same simple
/// name remain authoritative in effective facts and lexical resolution.
pub(crate) fn source_type_implements_native_appendable(
    ty: &crate::java_ir::TypeDecl,
    program: &crate::java_ir::Program,
    facts: &FactSet,
) -> bool {
    crate::representation_lowering::implemented_interfaces_for_type(program, ty)
        .iter()
        .any(|name| {
            crate::effective_facts::EffectiveFacts::new(facts)
                .native_appendable_reference_carrier(&crate::parser::parse_hierarchy_type(name))
        })
}

pub(crate) fn appendable_override_operation(
    method: &crate::java_ir::MethodDecl,
    facts: &FactSet,
) -> Option<NativeAppendableOperation> {
    use crate::java_ir::{Modifier, PrimitiveType};
    if method.name != "append" || method.modifiers.contains(&Modifier::Static) {
        return None;
    }
    let sequence = |ty: &JavaType| {
        matches!(ty, JavaType::Named { name, args }
        if args.is_empty() && matches!(name.as_str(), "CharSequence" | "java.lang.CharSequence")
            && !crate::effective_facts::EffectiveFacts::new(facts).parsed_source_controls_native_carrier(ty))
    };
    match method.params.as_slice() {
        [value] if value.ty == JavaType::Primitive(PrimitiveType::Char) => {
            Some(NativeAppendableOperation::Character)
        }
        [value] if sequence(&value.ty) => Some(NativeAppendableOperation::Sequence),
        [value, start, end]
            if sequence(&value.ty)
                && start.ty == JavaType::Primitive(PrimitiveType::Int)
                && end.ty == JavaType::Primitive(PrimitiveType::Int) =>
        {
            Some(NativeAppendableOperation::Range)
        }
        _ => None,
    }
}

pub(crate) const NATIVE_BUILDER_TYPES: [&str; 2] = ["StringBuilder", "StringBuffer"];

pub(crate) fn qualified_native_builder_name(name: &str) -> Option<&'static str> {
    let suffix = name.strip_prefix("java.lang.")?;
    NATIVE_BUILDER_TYPES
        .into_iter()
        .find(|native| *native == suffix)
}

pub(crate) fn native_builder_receiver_type(
    receiver: &Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    let ty = infer_expr_type(receiver, types);
    if matches!(&ty, JavaType::Named { name, .. } | JavaType::Unknown(name)
        if java_type_owner_is_parsed_source(name, types, facts))
    { return None; }
    let ty = optional_element_type(&ty).unwrap_or(ty);
    native_builder_receiver_type_from_java_type(&ty, types, facts)
}

/// Accept a receiver type proved by source field/signature projection when a
/// context-free expression environment has only its nullable owner's carrier.
/// The original expression is still evaluated by the ordinary lowerer.
pub(crate) fn native_builder_receiver_type_from_java_type(
    actual: &JavaType,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    let ty = actual.clone();
    let ty = types.type_parameter_receiver_bound(&ty).unwrap_or(ty);
    let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = &ty else {
        return None;
    };
    if java_type_owner_is_parsed_source(name, types, facts)
        || !NATIVE_BUILDER_TYPES
            .iter()
            .any(|native| crate::call_plan::native_static_owner_matches(name, native))
    {
        return None;
    }
    Some(ty)
}

pub(crate) fn builder_scalar_append_type(
    expr: &Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<(JavaType, NativeAppendableOperation)> {
    let Expr::Call { receiver: Some(receiver), .. } = expr else { return None; };
    builder_scalar_append_type_with_receiver_type(expr,
        &native_builder_receiver_type(receiver, types, facts)?, types, facts)
}

pub(crate) fn builder_scalar_append_type_with_receiver_type(
    expr: &Expr,
    receiver_type: &JavaType,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<(JavaType, NativeAppendableOperation)> {
    let Expr::Call {
        receiver: Some(_),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    let [value] = args.as_slice() else {
        return None;
    };
    if name != "append" {
        return None;
    }
    let ty = native_builder_receiver_type_from_java_type(receiver_type, types, facts)?;
    let input = infer_expr_type(value, types);
    let input = optional_element_type(&input).unwrap_or(input);
    if input == JavaType::Primitive(crate::java_ir::PrimitiveType::Char) {
        Some((ty, NativeAppendableOperation::Character))
    } else if input == JavaType::String
        || crate::effective_facts::EffectiveFacts::new(facts).native_text_reference_carrier(&input)
        || facts.hierarchy_subtype_policy(
            &types.type_parameter_receiver_bound(&input).unwrap_or_else(|| input.clone()),
            &crate::parser::parse_hierarchy_type("java.lang.CharSequence"),
        ).reaches()
        || matches!(value, Expr::Literal(crate::java_ir::Literal::Null))
    {
        Some((ty, NativeAppendableOperation::Sequence))
    } else {
        None
    }
}

pub(crate) fn builder_sequence_range_type(
    expr: &Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    let [value, _, _] = args.as_slice() else {
        return None;
    };
    if name != "append"
        || matches!(
            infer_expr_type(value, types),
            JavaType::Array(_) | JavaType::Primitive(_)
        )
    {
        return None;
    }
    native_builder_receiver_type(receiver, types, facts)
}

pub(crate) struct ObjectAppend<'a> {
    pub receiver: &'a Expr,
    pub argument: &'a Expr,
    pub return_type: JavaType,
}

/// The char[] overload appends its code units, unlike append(Object)'s
/// identity display. Keep its receiver/argument evaluation order shared with
/// object append, without admitting it to the object-callback proof.
pub(crate) fn plan_char_array_append<'a>(
    expr: &'a Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<ObjectAppend<'a>> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    let [argument] = args.as_slice() else {
        return None;
    };
    if name != "append" {
        return None;
    }
    let return_type = native_builder_receiver_type(receiver, types, facts)?;
    let ty = infer_expr_type(argument, types);
    let ty = optional_element_type(&ty).unwrap_or(ty);
    if !matches!(ty, JavaType::Array(element) if *element == JavaType::Primitive(crate::java_ir::PrimitiveType::Char))
    {
        return None;
    }
    Some(ObjectAppend {
        receiver,
        argument,
        return_type,
    })
}

pub(crate) fn plan_object_append<'a>(
    expr: &'a Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<ObjectAppend<'a>> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    let [argument] = args.as_slice() else {
        return None;
    };
    if name != "append" {
        return None;
    }
    let receiver_ty = native_builder_receiver_type(receiver, types, facts)?;

    let argument_ty = infer_expr_type(argument, types);
    let argument_ty = optional_element_type(&argument_ty).unwrap_or(argument_ty);
    let argument_ty = types
        .type_parameter_receiver_bound(&argument_ty)
        .unwrap_or(argument_ty);
    // Primitive, String and array overloads retain their own native lowering.
    // An explicit Object cast has Object's static type and takes this route.
    if !matches!(
        argument_ty,
        JavaType::Named { .. } | JavaType::Unknown(_) | JavaType::Intersection(_)
    ) {
        return None;
    }
    let char_sequence = crate::parser::parse_hierarchy_type("java.lang.CharSequence");
    fn is_sequence(ty: &JavaType, sequence: &JavaType, facts: &FactSet) -> bool {
        if let JavaType::Intersection(bounds) = ty {
            return bounds
                .iter()
                .any(|bound| is_sequence(bound, sequence, facts));
        }
        facts.hierarchy_subtype_policy(ty, sequence).reaches()
    }
    if is_sequence(&argument_ty, &char_sequence, facts) {
        return None;
    }
    Some(ObjectAppend {
        receiver,
        argument,
        return_type: receiver_ty,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn generic_stream_builder_scalar_append_uses_proved_field_owner_without_rewriting_receiver() {
        let parse = crate::parser::parse_hierarchy_type;
        let facts = FactSet::default();
        let mut env = TypeEnv::new();
        env.insert_local("source", parse("Optional<Source>"));
        let expr = crate::parser::parse_expr("source.value.append('!')");
        let original = expr.clone();
        assert!(builder_scalar_append_type(&expr, &env, &facts).is_none());
        assert!(matches!(builder_scalar_append_type_with_receiver_type(
            &expr, &parse("java.lang.StringBuilder"), &env, &facts,
        ), Some((_, NativeAppendableOperation::Character))));
        assert_eq!(expr, original, "receiver evaluation and null-order remain owned by lowerer");
        assert!(builder_scalar_append_type_with_receiver_type(
            &expr, &parse("java.util.Optional<StringBuilder>"), &env, &facts,
        ).is_none(), "a genuine Optional is not its contained builder");
        let parsed = crate::parser::parse_java_source("class StringBuilder { int append(char value) { return 17; } }");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(builder_scalar_append_type_with_receiver_type(
            &expr, &parse("StringBuilder"), &env, &resolved.facts,
        ).is_none(), "source StringBuilder method authority wins");
    }

    use super::*;

    #[test]
    fn object_append_does_not_conflate_native_overloads_or_source_owners() {
        let facts = FactSet::default();
        let mut types = TypeEnv::default();
        types.insert_param(
            "builder",
            JavaType::Named {
                name: "java.lang.StringBuilder".into(),
                args: vec![],
            },
        );
        for (ty, object) in [
            ("Object", true),
            ("Widget", true),
            ("String", false),
            ("int", false),
            ("char[]", false),
            ("CharSequence", false),
            ("StringBuilder", false),
        ] {
            types.insert_param("value", crate::parser::parse_hierarchy_type(ty));
            assert_eq!(
                plan_object_append(
                    &crate::parser::parse_expr("builder.append(value)"),
                    &types,
                    &facts
                )
                .is_some(),
                object,
                "{ty}"
            );
        }
        types.insert_type_param_bound("T", char_sequence());
        types.insert_param("value", crate::parser::parse_hierarchy_type("T"));
        assert!(
            plan_object_append(
                &crate::parser::parse_expr("builder.append(value)"),
                &types,
                &facts
            )
            .is_none()
        );
        types.insert_param(
            "builder",
            JavaType::Named {
                name: "example.StringBuilder".into(),
                args: vec![],
            },
        );
        types.insert_param("value", crate::parser::parse_hierarchy_type("Object"));
        assert!(
            plan_object_append(
                &crate::parser::parse_expr("builder.append(value)"),
                &types,
                &facts
            )
            .is_none()
        );
    }

    #[test]
    fn appendable_overloads_keep_interface_identity_and_source_precedence() {
        let facts = FactSet::default();
        let mut types = TypeEnv::default();
        types.insert_type_param_bound(
            "A",
            JavaType::Intersection(vec![
                crate::parser::parse_hierarchy_type("java.lang.Appendable"),
                crate::parser::parse_hierarchy_type("java.io.Serializable"),
            ]),
        );
        types.insert_param("sink", crate::parser::parse_hierarchy_type("A"));
        types.insert_param("text", char_sequence());
        for (call, expected) in [
            (
                "sink.append(text)",
                Some(NativeAppendableOperation::Sequence),
            ),
            (
                "sink.append(null)",
                Some(NativeAppendableOperation::Sequence),
            ),
            (
                "sink.append('x')",
                Some(NativeAppendableOperation::Character),
            ),
            (
                "sink.append(text, 0, 3)",
                Some(NativeAppendableOperation::Range),
            ),
            ("sink.append(17)", None),
            ("sink.append()", None),
        ] {
            assert_eq!(
                NativeAppendableOperation::for_call(
                    &crate::parser::parse_expr(call),
                    &types,
                    &facts,
                ),
                expected,
                "{call}"
            );
        }
        assert_eq!(
            NativeAppendableOperation::Range.checked_method(),
            "java_append_range"
        );
        assert_eq!(NativeAppendableOperation::Range.parameter_types().len(), 3);
        types.insert_param(
            "sink",
            crate::parser::parse_hierarchy_type("example.Appendable"),
        );
        assert!(
            NativeAppendableOperation::for_call(
                &crate::parser::parse_expr("sink.append(text)"),
                &types,
                &facts,
            )
            .is_none()
        );
        types.insert_param("sink", crate::parser::parse_hierarchy_type("StringBuilder"));
        assert!(
            NativeAppendableOperation::for_call(
                &crate::parser::parse_expr("sink.append(text)"),
                &types,
                &facts,
            )
            .is_none()
        );
        // A parsed local Appendable owns its method contract, even with the
        // same simple spelling as the platform interface.
        let parsed =
            crate::parser::parse_java_source("interface Appendable { void append(int x); }");
        let mut emission = crate::source_emission::SourceEmissionPlan::default();
        emission.add_program(&parsed.program);
        types.set_source_emission(std::sync::Arc::new(emission));
        types.insert_param("sink", crate::parser::parse_hierarchy_type("Appendable"));
        assert!(
            NativeAppendableOperation::for_call(
                &crate::parser::parse_expr("sink.append(text)"),
                &types,
                &facts,
            )
            .is_none()
        );
    }

    fn char_sequence() -> JavaType {
        crate::parser::parse_hierarchy_type("java.lang.CharSequence")
    }
}
