//! A selected default-native File(String) member, independent of Rust arity names.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeFileStringConstructor {
    _selected: (),
}

pub(crate) fn native_file_string_constructor(
    ty: &JavaType,
    resolved: Option<&ResolvedConstructor>,
    args: &[Expr],
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<NativeFileStringConstructor> {
    let recipe = crate::external_original_reference_provider::selected(ty, types, facts)?;
    if !recipe.is_default_native_file() {
        return None;
    }
    let [argument] = args else {
        return None;
    };
    let argument_type = infer_expr_type(argument, types);
    let effective = EffectiveFacts::new(facts);
    effective.native_jdk_string_owner(crate::types::without_nullable(&argument_type))?;
    if let Some(call) = resolved {
        if !call.invocation_is_consistent()
            || !crate::external_original_reference_provider::selected(
                &call.constructed_type,
                types,
                facts,
            )?
            .is_default_native_file()
            || !matches!(call.declaring_type.as_str(), "File" | "java.io.File")
            || call.params.len() != 1
            || effective
                .native_jdk_string_owner(crate::types::without_nullable(&call.params[0].ty))
                .is_none()
            || call.params[0].is_varargs
            || java_type_owner_is_parsed_source(&call.declaring_type, types, facts)
        {
            return None;
        }
    }
    let target = plan_new_target_for_args_with_facts(
        ty,
        resolved,
        &RepresentationPlan::default(),
        facts,
        args,
        types,
    );
    if target.external_crate().is_some()
        || target.native_collection().is_some()
        || target.rust_name() != "new_1"
    {
        return None;
    }
    Some(NativeFileStringConstructor { _selected: () })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn facts() -> FactSet {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        facts
    }
    #[test]
    fn selected_string_member_accepts_nullable_string_but_not_uri_or_arity_alone() {
        let facts = facts();
        let mut env = TypeEnv::default();
        let file = crate::parser::parse_type("java.io.File");
        env.insert_local("text", crate::types::optional_java_type(JavaType::String));
        env.insert_local("uri", crate::parser::parse_type("java.net.URI"));
        let text = crate::parser::parse_expr("text");
        assert!(
            native_file_string_constructor(&file, None, &[text.clone()], &env, &facts).is_some()
        );
        assert!(
            native_file_string_constructor(
                &file,
                None,
                &[crate::parser::parse_expr("(String)null")],
                &env,
                &facts
            )
            .is_some()
        );
        for args in [
            vec![],
            vec![crate::parser::parse_expr("uri")],
            vec![text.clone(), text],
            vec![crate::parser::parse_expr("null")],
        ] {
            assert!(
                native_file_string_constructor(&file, None, &args, &env, &facts).is_none(),
                "{args:?}"
            );
        }
    }
    #[test]
    fn member_receipt_requires_current_native_provider_and_string_owner() {
        let facts = facts();
        let file = crate::parser::parse_type("File");
        let mut env = TypeEnv::default();
        env.insert_local("text", JavaType::String);
        let args = [crate::parser::parse_expr("text")];
        assert!(native_file_string_constructor(&file, None, &args, &env, &facts).is_some());
        env.insert_type_param_declaration("File", None);
        assert!(native_file_string_constructor(&file, None, &args, &env, &facts).is_none());
        let env = TypeEnv::default();
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.io.File".into(),
                rust_type_name: "File".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        assert!(
            native_file_string_constructor(
                &crate::parser::parse_type("java.io.File"),
                None,
                &[crate::parser::parse_expr("\"x\"")],
                &env,
                &replaced
            )
            .is_none()
        );
    }
}
