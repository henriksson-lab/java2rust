//! Finite ABI of the default native java.lang.Character owning header.
//! Primitive char/JavaCodeUnit and java.lang.Number are separate domains.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{FactProvenance, FactSet},
    java_ir::{JavaType, PrimitiveType},
    types::TypeEnv,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NativeCharacterRecipe {
    _private: (),
}

fn builtin(provenance: FactProvenance) -> bool {
    provenance == FactProvenance::BuiltinExternalModel
}
fn replaces_body(provenance: FactProvenance) -> bool {
    !matches!(provenance, FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback)
}

/// Facts-only carrier selection. Callers with a TYPE environment must also
/// replay it with selected_in_env (or their existing stricter namespace gate).
/// The positive builtin descriptor is independent of its former Copy flag.
pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<NativeCharacterRecipe> {
    if !matches!(owner, "Character" | "java.lang.Character") {
        return None;
    }
    let effective = EffectiveFacts::new(facts);
    let ty = JavaType::Named { name: owner.into(), args: vec![] };
    let capabilities = effective.type_capability_overrides_for(&ty).collect::<Vec<_>>();
    if !capabilities.iter().any(|row| builtin(row.provenance)
        && row.clone == Some(true) && row.final_type == Some(true))
        || capabilities.iter().any(|row| {
            replaces_body(row.provenance)
                && (row.provenance != FactProvenance::ParsedSource
                    || matches!(row.type_name.as_str(), "Character" | "java.lang.Character"))
        })
        || crate::stdlib::known_external_method_return_type(
            Some("java.lang.Character"), "charValue", 0,
        ) != Some(JavaType::Primitive(PrimitiveType::Char))
    {
        return None;
    }
    for owner in [owner, "java.lang.Character"] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || crate::native_jdk_string::replacement_backend_selected(owner, &effective)
            || facts.hierarchy_overrides.iter().any(|row|
                row.type_name == owner && !builtin(row.provenance))
        {
            return None;
        }
        for method in ["charValue", "char_value", "getClass", "get_class",
                       "toString", "to_string", "hashCode", "hash_code", "equals"] {
            let args = if method == "equals" {
                vec![JavaType::Named { name: "java.lang.Object".into(), args: vec![] }]
            } else { vec![] };
            let arity = args.len();
            if facts.external_api_effect_for_call(Some(owner), method, &args)
                .is_some_and(|row| replaces_body(row.provenance))
                || facts.facade_abi_for_external_call(owner, method, arity, &args)
                    .is_some_and(|row| !builtin(row.provenance))
                || facts.external_rust_return_type_for_receiver(Some(owner), method, Some(arity))
                    .is_some_and(|row| !builtin(row.provenance))
                || facts.external_rust_result_for_receiver(Some(owner), method, Some(arity))
                    .is_some_and(|row| !builtin(row.provenance))
                || facts.external_crate_api_mapping_for_receiver(owner, method, Some(arity))
                    .is_some_and(|row| !builtin(row.provenance))
            {
                return None;
            }
        }
    }
    Some(NativeCharacterRecipe { _private: () })
}

/// TYPE namespace replay: a binder, SOURCE owner or replacement alias cannot
/// acquire the native header merely because a Rust type renders similarly.
pub(crate) fn selected_in_env(
    ty: &JavaType, env: &TypeEnv, facts: &FactSet,
) -> Option<NativeCharacterRecipe> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return None; };
    if !args.is_empty() { return None; }
    let prefix = name.split('.').next()?;
    if env.is_type_parameter_name(name) || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
    { return None; }
    let scope = env.scoped_type_prefix_bindings();
    if name.contains('.') && scope.is_some_and(|scope| scope.get(prefix).is_some()) {
        return None;
    }
    let scoped_owner = scope.and_then(|scope| scope.get(name));
    if scoped_owner.is_some_and(|owner| owner.is_none()) { return None; }
    let owner = env.static_type_alias(name)
        .or_else(|| scoped_owner.flatten()).unwrap_or(name);
    if scoped_owner.is_some_and(|selected| selected.as_deref() != Some(owner)) {
        return None;
    }
    selected(owner, facts)
}

#[cfg(test)]
mod contracts {
    use super::*;
    use crate::facts::{ExternalCrateTypeMappingFact, ExternalRustResultFact};
    fn character() -> JavaType {
        JavaType::Named { name: "java.lang.Character".into(), args: vec![] }
    }
    #[test]
    fn owning_character_is_distinct_from_primitive_and_has_positive_current_authority() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        assert!(selected("Character", &facts).is_some());
        assert!(selected("java.lang.Character", &facts).is_some());
        assert!(selected("Character", &FactSet::default()).is_none());
        let effective = EffectiveFacts::new(&facts);
        assert!(effective.native_boxed_character(&character()));
        assert!(effective.native_boxed_character(&crate::types::optional_java_type(character())));
        assert!(!effective.native_boxed_character(&JavaType::Primitive(PrimitiveType::Char)));
        assert!(effective.native_boxed_number_primitive(&character()).is_none());
        assert!(effective.native_shared_reference_carrier(&character()));
        for owner in ["foreign.Character", "java.lang.Object", "Number"] {
            assert!(selected(owner, &facts).is_none());
        }
    }
    #[test]
    fn source_mapping_and_selected_member_replacements_invalidate_carrier() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut source = facts.clone();
        let mut row = source.type_capability_overrides.iter().find(|row|row.type_name == "Character").unwrap().clone();
        row.provenance = FactProvenance::ParsedSource;
        source.type_capability_overrides.push(row);
        assert!(selected("Character", &source).is_none());
        assert!(selected("java.lang.Character", &source).is_none());
        source.type_capability_overrides.last_mut().unwrap().type_name = "Probe.Character".into();
        assert!(selected("java.lang.Character", &source).is_some());
        let mut mapped = facts.clone();
        mapped.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
            type_name: "java.lang.Character".into(), rust_type_name: "JavaBoxedCharacter".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert!(selected("Character", &mapped).is_none());
        let mut replaced = facts.clone();
        replaced.external_rust_result_facts.push(ExternalRustResultFact {
            receiver_type: Some("java.lang.Character".into()), method_name: "charValue".into(),
            arg_count: Some(0), returns_result: true, provenance: FactProvenance::UserOverride,
        });
        assert!(selected("Character", &replaced).is_none());
    }
    #[test]
    fn type_scope_replays_binders_aliases_and_non_generic_shape() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut env = TypeEnv::new();
        assert!(selected_in_env(&character(), &env, &facts).is_some());
        env.insert_static_type_alias("C", "java.lang.Character");
        assert!(selected_in_env(&JavaType::Named { name: "C".into(), args: vec![] }, &env, &facts).is_some());
        env.insert_type_param_declaration("Character", None);
        assert!(selected_in_env(&JavaType::Named { name: "Character".into(), args: vec![] }, &env, &facts).is_none());
        env.insert_type_param_declaration("java", None);
        assert!(selected_in_env(&character(), &env, &facts).is_none());
        assert!(selected_in_env(&JavaType::Named { name: "java.lang.Character".into(), args: vec![JavaType::String] }, &TypeEnv::new(), &facts).is_none());
    }
    #[test]
    fn storage_nullable_generic_and_array_shapes_keep_the_character_header() {
        use crate::slot_shape::{RustSlotShape, OwnershipShape};
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let render = |ty:&JavaType| crate::emit::emit_type(
            &crate::slot_render::rust_type_for_java_type_with_facts(ty, &facts));
        assert_eq!(render(&character()), "JavaBoxedCharacter");
        let nullable = crate::types::optional_java_type(character());
        assert_eq!(render(&nullable), "Option<JavaBoxedCharacter>");
        assert_eq!(render(&JavaType::Named { name: "java.util.ArrayList".into(), args: vec![nullable.clone()] }),
            "Vec<Option<JavaBoxedCharacter>>");
        assert_eq!(render(&JavaType::Array(Box::new(character()))), "Vec<Option<JavaBoxedCharacter>>");
        assert_eq!(render(&JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Char)))), "Vec<JavaCodeUnit>");
        let mut shape = RustSlotShape::for_storage(nullable);
        shape.ownership = OwnershipShape::SharedBorrow;
        assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts)),
            "Option<&JavaBoxedCharacter>");
        let mut shape = RustSlotShape::for_storage(character());
        shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true,true,true);
        assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts)),
            "JavaBoxedCharacter", "the owner is intrinsic, never an extra mutable payload wrapper");
        assert!(!EffectiveFacts::new(&facts).is_copy_type(&character()));
        assert!(EffectiveFacts::new(&facts).is_copy_type(&JavaType::Primitive(PrimitiveType::Char)));
    }

    #[test]
    fn prepared_field_parameter_local_and_return_do_not_collapse_to_scalar() {
        use crate::java_ir::Member;
        let source = "class P { Character field; Character read(){return field;} static Character id(Character value){Character local=value;return local;} static Object run(){return id(null);} }";
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let raw = crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program, source)]).unwrap();
        crate::prepare_program_after_parse(&mut parsed.program, source);
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
        binders.normalize(&mut parsed.program);
        crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let replay = raw.seal_prepared(&parsed.program, &[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
        let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, replay).unwrap();
        let external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
        let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &parsed.program, crate::diagnostics::DiagnosticBag::new(), &symbols, &external);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut semantic = crate::semantic_analysis::analyze_program_with_config(
            &resolved.program, &resolved.facts, &external, crate::semantic_analysis_config_from_facts(&external));
        semantic.facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program, &semantic.usage, &resolved.facts);
        let aliases = symbols.current_prepared_source_aliases(&resolved.program);
        let representations = crate::representation::plan_representations_with_prepared_source_aliases(
            &resolved.program, &semantic.facts, aliases.as_ref());
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program, &representations, &semantic.usage, &semantic.facts);
        let owner = resolved.program.types.iter().find(|ty|ty.name == "P").unwrap();
        let render = |shape:&crate::slot_shape::RustSlotShape| crate::emit::emit_type(
            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, &semantic.facts, &representations));
        let field = owner.members.iter().find_map(|member|if let Member::Field(field)=member {Some(field)} else {None}).unwrap();
        let field_shape = signatures.field_shape_for_declared_field(owner, field).unwrap();
        assert!(field_shape.optional_element_type().is_some(), "uninitialized reference field defaults to Java null");
        assert!(render(field_shape).contains("JavaBoxedCharacter"), "field: {}", render(field_shape));
        let method = owner.members.iter().find_map(|member|if let Member::Method(method)=member {(method.name == "id").then_some(method)} else {None}).unwrap();
        let signature = signatures.method_signature(owner, method).unwrap();
        let parameter = signature.params()[0].shape();
        assert!(parameter.optional_element_type().is_some(), "actual null call must reach parameter");
        for shape in std::iter::once(parameter).chain(signature.return_shape())
            .chain(signature.locals().iter().map(|local|local.shape())) {
            assert!(render(shape).contains("JavaBoxedCharacter"), "actual final shape: {shape:?} -> {}", render(shape));
            assert!(!render(shape).contains("JavaCodeUnit"));
        }
    }

}
