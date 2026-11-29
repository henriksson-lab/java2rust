//! Join positive parent projections to the ordinary conversion emitter.
use super::*;

pub(super) fn confirmed(ctx: LowerCtx) -> Vec<source_parent_class_projection::EmittedParentClassProjection> {
    source_parent_class_projection::plan(
        ctx.support_local_type_program,
        ctx.source_summary_type_program,
        ctx.facts,
        ctx.representations,
        ctx.signatures,
        ctx.source_emission,
    )
    .into_iter()
    .filter_map(|candidate| {
        let source = find_context_type_decl_by_erased_name(ctx, candidate.source_owner())?;
        let parent = find_context_type_decl_by_erased_name(ctx, candidate.target_owner())?;
        if !source_supertype_conversion_target_is_emitted(parent, ctx) {
            return None;
        }
        // The SAME emitter supplies the ordinary From implementation. The
        // product confirms its typed AST, not a metadata ancestry guess.
        let items = source_supertype_conversion_impls_for_pair(
            source,
            parent,
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
            ctx.facts,
            ctx.representations,
        )?;
        candidate.confirm_emitted_conversion(&items)
    })
    .collect()
}

pub(super) fn augment_factory(
    source: &TypeDecl,
    ctx: LowerCtx,
    header: &crate::representation_lowering::CanonicalSourceHeaderImpl,
    create: String,
) -> (String, String) {
    let projections = confirmed(ctx)
        .into_iter()
        .filter(|projection| {
            projection.source_owner() == source.name
                && projection.synchronized() == header.placement.sync()
        })
        .collect::<Vec<_>>();
    if projections.is_empty() {
        return (create, String::new());
    }
    let suffix = if header.placement.sync() {
        ".local_view()"
    } else {
        ""
    };
    let Some(base) = create.strip_suffix(suffix) else {
        return (create, String::new());
    };
    let mut value = base.to_owned();
    let mut captures = String::new();
    for (index, projection) in projections.into_iter().enumerate() {
        let name = format!("__java_parent_original_{index}");
        captures.push_str(&format!(
            "let {name} = std::clone::Clone::clone(&original); "
        ));
        let target = projection.target_rust_type();
        let projected = projection.owned_projection(&name);
        value.push_str(&format!(
            ".with_source_interface_projection::<{target}, _>(move || {projected})"
        ));
    }
    value.push_str(suffix);
    (value, captures)
}

/// Positive recovery only. A missing projection retains the existing checked
/// recovery path; this catalogue establishes no negative class relation.
pub(super) fn recover(
    target: &JavaType,
    object: RustExpr,
    fallback: RustExpr,
    ctx: LowerCtx,
) -> RustExpr {
    let target = crate::types::without_nullable(target);
    let Some(projection) = confirmed(ctx)
        .into_iter()
        .find(|projection| projection.target_aliases().contains(target))
    else {
        return fallback;
    };
    let call = function_call_projection(
        RustExpr::Raw(format!(
            "java_source_interface_projection::<{}, _>",
            projection.target_rust_type()
        )),
        vec![object],
    );
    RustExpr::Match {
        expr: Box::new(call),
        arms: vec![
            RustMatchArm {
                pattern: "Some(__java_parent_projection)".into(),
                body: RustExpr::Var("__java_parent_projection".into()),
            },
            RustMatchArm {
                pattern: "None".into(),
                body: fallback,
            },
        ],
    }
}
