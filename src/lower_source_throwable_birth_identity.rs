//! Constructor-time Throwable class identity belongs to the final SOURCE
//! allocation. Lexical constructor/field selection remains in its own frame.
use super::*;

/// Resolve only an authenticated current constructor frame. This grants class
/// identity, not early publication, a new allocation, or a conversion guard.
pub(super) fn owner<'a>(lexical: &'a TypeDecl, ctx: LowerCtx<'a>) -> Option<&'a TypeDecl> {
    let frame = ctx.constructor_frame_owner?;
    if ctx.current_method_decl.is_some() || ctx.current_method.is_some() {
        return None;
    }
    let constructor_name = ctx.current_constructor?;
    let current_name = ctx.current_type?;
    let current = ctx.representations.current_source_declaration_in_program(
        current_name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    let actual = ctx.representations.current_source_declaration_in_program(
        &frame.name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    let selected_lexical = ctx.representations.current_source_declaration_in_program(
        &lexical.name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    // The context's final frame cannot borrow a declaration lease after its
    // constructor/field bodies have drifted. Inherited methods may be expanded
    // separately; those are irrelevant to this construction identity receipt.
    let construction_members = |ty: &TypeDecl| {
        ty.members
            .iter()
            .filter(|member| {
                matches!(
                    member,
                    Member::Constructor(_) | Member::Field(_) | Member::InstanceInitializer(_)
                )
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    if frame.name != actual.name
        || frame.source_names != actual.source_names
        || construction_members(frame) != construction_members(actual)
        || lexical.source_names != selected_lexical.source_names
        || construction_members(lexical) != construction_members(selected_lexical)
        || [actual, current, selected_lexical].into_iter().any(|ty| {
            ty.kind != TypeKind::Class
                || !ty.type_params.is_empty()
                || !ctx.source_emission.contains_exact_named_declaration(ty)
        })
    {
        return None;
    }
    match ctx.current_constructor_decl {
        Some(constructor) => {
            if constructor.body.is_none()
                || constructor.rust_name.as_deref().unwrap_or("new") != constructor_name
                || !current.members.iter().any(|member|
                    matches!(member, Member::Constructor(selected) if selected == constructor))
                || ctx.signatures.constructor_signature(current, constructor).is_none()
            { return None; }
            let _original = constructor
                .original_type_context
                .as_ref()?
                .named_declaration_at(constructor.span, "constructor_declaration")?;
            let names = current.source_names.as_ref()?;
            if names.original_declaration.as_ref().is_none() {
                return None;
            }
        }
        None => {
            if constructor_name != "new"
                || current
                    .members
                    .iter()
                    .any(|member| matches!(member, Member::Constructor(_)))
            {
                return None;
            }
        }
    }
    // One exact prepared original chain must contain all lexical replay
    // owners. A same-leaf name, unrelated SOURCE class or native replacement
    // cannot assert a dynamic Throwable class identity.
    let proof = ctx
        .signatures
        .native_contract_inventory()
        .source_throwable_owners
        .iter()
        .find(|proof| proof.owner() == actual.name)?;
    if !proof.current(
        ctx.support_local_type_program,
        ctx.prepared_original_types,
        Some(ctx.source_emission),
        ctx.facts,
    ) || !proof.owners().any(|name| name == current.name)
        || !proof.owners().any(|name| name == selected_lexical.name)
        || !source_throwable::authenticated(
            &JavaType::Named {
                name: actual.name.clone(),
                args: vec![],
            },
            ctx,
        )
    {
        return None;
    }
    if proof.owners().any(|name| {
        ctx.facts
            .external_crate_constructor_mapping_facts
            .iter()
            .filter(|row| crate::facts::external_type_name_matches(&row.type_name, name))
            .any(|row| {
                ctx.facts
                    .external_crate_constructor_mapping_for(name, row.arg_count)
                    .is_some_and(|selected| {
                        selected.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                    })
            })
    }) {
        return None;
    }
    Some(frame)
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
class RootFault extends Exception { String seen; RootFault(){super("birth");seen=getClass().getName();} }
class MiddleFault extends RootFault { MiddleFault(){super();} }
class LeafFault extends MiddleFault { LeafFault(){super();} }
class OtherFault extends Exception { OtherFault(){super("other");} }
class P { static String run(){return new LeafFault().getClass().getName();} }
"#;
    fn declaration<'a>(ctx: LowerCtx<'a>, name: &str) -> &'a TypeDecl {
        ctx.program.types.iter().find(|ty| ty.name == name).unwrap()
    }
    fn frame<'a>(
        ctx: LowerCtx<'a>,
        final_owner: &'a TypeDecl,
        current: &'a TypeDecl,
    ) -> LowerCtx<'a> {
        let constructor = current
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        LowerCtx {
            current_type: Some(&current.name),
            current_constructor: Some(constructor.rust_name.as_deref().unwrap_or("new")),
            current_constructor_decl: Some(constructor),
            constructor_frame_owner: Some(final_owner),
            current_method: None,
            current_method_decl: None,
            current_method_contract: None,
            ..ctx
        }
    }
    #[test]
    fn inherited_throwable_birth_replays_most_derived_current_constructor_identity() {
        let ctx = source_throwable::contracts::prepared(SOURCE);
        let leaf = declaration(ctx, "LeafFault");
        let middle = declaration(ctx, "MiddleFault");
        let root = declaration(ctx, "RootFault");
        assert_eq!(
            owner(middle, frame(ctx, leaf, root)).map(|ty| ty.name.as_str()),
            Some("LeafFault")
        );
        assert_eq!(
            owner(root, frame(ctx, middle, root)).map(|ty| ty.name.as_str()),
            Some("MiddleFault")
        );
        assert_eq!(
            owner(root, frame(ctx, root, root)).map(|ty| ty.name.as_str()),
            Some("RootFault")
        );
        assert!(
            owner(root, ctx).is_none(),
            "a method is not a constructor identity lease"
        );
    }
    #[test]
    fn inherited_throwable_birth_refuses_unrelated_stale_or_replaced_constructor_authority() {
        let ctx = source_throwable::contracts::prepared(SOURCE);
        let leaf = declaration(ctx, "LeafFault");
        let root = declaration(ctx, "RootFault");
        let other = declaration(ctx, "OtherFault");
        assert!(owner(root, frame(ctx, other, root)).is_none());
        let mut stale = leaf.clone();
        let Member::Constructor(ctor) = stale
            .members
            .iter_mut()
            .find(|m| matches!(m, Member::Constructor(_)))
            .unwrap()
        else {
            unreachable!()
        };
        ctor.body.as_mut().unwrap().statements.clear();
        assert!(owner(root, frame(ctx, &stale, root)).is_none());
        let mut facts = ctx.facts.clone();
        facts.external_crate_constructor_mapping_facts.push(
            crate::facts::ExternalCrateConstructorMappingFact {
                pack_name: None,
                type_name: "RootFault".into(),
                arg_count: 0,
                rust_type_name: Some("RootFault".into()),
                rust_name: "replacement".into(),
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        assert!(
            owner(
                root,
                LowerCtx {
                    facts: &facts,
                    ..frame(ctx, leaf, root)
                }
            )
            .is_none()
        );
        let emission = crate::source_emission::SourceEmissionPlan::default();
        assert!(
            owner(
                root,
                LowerCtx {
                    source_emission: &std::sync::Arc::new(emission),
                    ..frame(ctx, leaf, root)
                }
            )
            .is_none()
        );
    }
    #[test]
    fn original_three_level_throwable_constructor_stamps_leaf_before_ancestor_observation() {
        let ctx = source_throwable::contracts::prepared(SOURCE);
        let leaf = declaration(ctx, "LeafFault");
        let constructor = leaf
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        let function = lower_constructor(ctx.program, leaf, constructor, ctx);
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(function)],
        });
        assert!(
            text.contains("with_runtime_class_info(\"LeafFault\", \"LeafFault\")"),
            "{text}"
        );
        assert!(
            !text.contains("with_runtime_class_info(\"MiddleFault\""),
            "{text}"
        );
        assert!(
            !text.contains("with_runtime_class_info(\"RootFault\""),
            "{text}"
        );
        assert!(
            text.contains("__java_self.__java_super.get_class().get_java_name()"),
            "ancestor getClass observes the final allocation: {text}"
        );
    }
}
