//! Recognize a selected emitted SOURCE payload constructor independently of
//! the Java owner's spelling. This is a storage boundary, not TYPE discovery.
use super::*;

fn payload_declaration<'a>(owner: &str, ctx: LowerCtx<'a>) -> Option<&'a TypeDecl> {
    if let Some(canonical) = ctx
        .representations
        .current_parsed_source_owner_with_facts(owner, ctx.facts)
    {
        return find_exact_context_type_by_name_in_lower_ctx(ctx, canonical);
    }
    // Local classes deliberately have no canonical SOURCE name and do not
    // belong to the named representation alias catalogue. Their executable
    // constructor inventory comes from the actual sealed capture publication.
    // Neither the internal wire spelling nor nominal emission membership can
    // replace that complete current-program derivation.
    if crate::representation::source_owner_spelling_has_selected_override(owner, owner, ctx.facts) {
        return None;
    }
    for program in [ctx.support_local_type_program, ctx.program] {
        let mut roots = program
            .types
            .iter()
            .filter(|ty| ty.name == owner && ty.source_names.is_none());
        let Some(candidate) = roots.next() else {
            continue;
        };
        if roots.next().is_some() {
            return None;
        }
        let Ok(Some(current)) =
            crate::original_java_authority::captured_local_emission_type(program, candidate)
        else {
            continue;
        };
        let Some(identity) = ctx
            .source_symbols
            .emitted_local_declaration_identity(current)
        else {
            continue;
        };
        if current.original_declaration.as_ref() == Some(&identity)
            && identity.matches_type_declaration(current)
            && std::ptr::eq(current, candidate)
        {
            return Some(current);
        }
    }
    None
}

pub(super) fn is_payload_call(expr: &RustExpr, owner: &str, ctx: LowerCtx<'_>) -> bool {
    let Some(declaration) = payload_declaration(owner, ctx) else {
        return false;
    };
    if declaration.kind != TypeKind::Class
        || declaration.compiler_anonymous_origin.is_some()
        || !ctx.source_emission.contains_declaration(declaration)
        || source_constructor_owns_canonical_header(declaration, ctx)
    {
        return false;
    }
    let Some(rust_owner) = ctx.source_emission.rust_owner(&declaration.name) else {
        return false;
    };
    fn matches(expr: &RustExpr, declaration: &TypeDecl, rust_owner: &str) -> bool {
        match expr.unshaped() {
            RustExpr::Try(inner) => matches(inner, declaration, rust_owner),
            RustExpr::MethodCall {
                receiver, method, ..
            } if method == "unwrap_or_else" => matches(receiver, declaration, rust_owner),
            RustExpr::Call { function, args } => {
                let (owners, method) = match function.unshaped() {
                    RustExpr::Path(segments) => {
                        let segments = if segments
                            .last()
                            .is_some_and(|s| rust_path_segment_is_balanced_turbofish(s))
                        {
                            &segments[..segments.len().saturating_sub(1)]
                        } else {
                            segments.as_slice()
                        };
                        let Some((method, owners)) = segments.split_last() else {
                            return false;
                        };
                        (owners, method.as_str())
                    }
                    RustExpr::GenericPath {
                        base,
                        member: Some(member),
                        ..
                    } => (base.as_slice(), member.as_str()),
                    RustExpr::GenericPath {
                        base, member: None, ..
                    } => {
                        let Some((member, owners)) = base.split_last() else {
                            return false;
                        };
                        (owners, member.as_str())
                    }
                    _ => return false,
                };
                if owners.len() != 1 || owners[0] != rust_owner {
                    return false;
                }
                let constructors = declaration
                    .members
                    .iter()
                    .filter_map(|member| match member {
                        Member::Constructor(ctor) => Some(ctor),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                if constructors.is_empty() {
                    // A real emitted SOURCE class without a declared ctor
                    // receives Java's implicit zero-argument constructor.
                    return method == "new" && args.is_empty();
                }
                constructors
                    .iter()
                    .filter(|ctor| {
                        ctor.body.is_some()
                            && ctor.rust_name.as_deref().unwrap_or("new") == method
                            && ctor.params.len() == args.len()
                    })
                    .count()
                    == 1
            }
            _ => false,
        }
    }
    matches(expr, declaration, rust_owner)
}

pub(super) fn wrap(
    value: RustExpr,
    placement: crate::storage_strategy::StoragePlacement,
    owner: &str,
    ctx: LowerCtx<'_>,
) -> RustExpr {
    if emitted_source_type_for_fallibility_lookup(owner, ctx)
        .is_some_and(|ty| source_constructor_owns_canonical_header(ty, ctx))
    {
        return value;
    }
    wrap_constructor_for_storage_placement(value, placement, &|expr| {
        is_payload_call(expr, owner, ctx) || rust_expr_is_bare_constructor_call(expr)
    })
}

#[cfg(test)]
#[path = "lower_source_constructor_storage_contracts.rs"]
mod tests;
