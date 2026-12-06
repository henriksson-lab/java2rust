//! Join a producer's original declaration to its actual emitting body before
//! publishing the builtin leaf shape. This grants no SOURCE/root conversion.
use super::*;
use crate::original_java_authority::OriginalExecutableContext;
use crate::native_charset_builtin_producer::BuiltinProducerWitness;

fn emitting_context(expr: &Expr, ctx: LowerCtx<'_>) -> Option<OriginalExecutableContext> {
    if let Some((owner, field)) = ctx.current_field_initializer {
        if !current_field_initializer_origin_is_valid(owner, field, ctx) { return None; }
        let context = match expr {
            Expr::Call { origin, .. } => origin.original_site()?.executable_context(),
            Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => origin.field_selection_site()?.executable_context(),
            _ => return None,
        };
        let OriginalExecutableContext::FieldInitializer { field: selected, .. } = context else { return None; };
        return (field.original_type_use.as_ref()?.declaration() == selected).then(|| context.clone());
    }
    let method = ctx.current_method_decl.and_then(|method| method.original_type_context.as_ref()
        .and_then(|index| index.named_declaration_at(method.span, "method_declaration")));
    let constructor = ctx.current_constructor_decl.and_then(|method| method.original_type_context.as_ref()
        .and_then(|index| index.named_declaration_at(method.span, "constructor_declaration")));
    method.or(constructor).cloned().map(OriginalExecutableContext::NamedCallable)
}

pub(super) fn shape(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    // Cheap negative filter only. The exact current declaration and backend
    // below remain the sole positive authority; ordinary expressions must not
    // pay for an original-environment scope/freshness check.
    let candidate = match expr {
        Expr::Call { name, args, .. } =>
            (matches!(name.as_str(), "forName" | "for_name") && args.len() == 1)
                || (matches!(name.as_str(), "defaultCharset" | "default_charset") && args.is_empty()),
        Expr::Var(name, _) | Expr::FieldAccess(_, name, _) => matches!(name.as_str(),
            "US_ASCII" | "ISO_8859_1" | "UTF_8" | "UTF_16BE" | "UTF_16LE" | "UTF_16"),
        _ => false,
    };
    if !candidate { return None; }
    if ctx.representations.world_plan().is_jvm() { return None; }
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str()).or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let prepared = ctx.prepared_original_types?;
    // Initializer blocks have their own exact call context witness. No guessed
    // field/method frame may borrow another executable's genuine original site.
    let context = emitting_context(expr, ctx).or_else(|| {
        let proof = ctx.current_initializer_type_scope?.proof?;
        match expr {
            Expr::Call { .. } => proof.method_call_context(expr),
            Expr::Var(_, _) | Expr::FieldAccess(_, _, _) => proof.field_selection_context(expr),
            _ => None,
        }
    })?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else { continue; };
        let witness = match expr {
            Expr::Call { origin, .. } if origin.original_site()?.executable_context() == &context =>
                scope.method_selection(owner, expr).ok().flatten().as_ref()
                    .and_then(|selected| BuiltinProducerWitness::from_method(selected, ctx.facts)),
            Expr::Var(_, _) | Expr::FieldAccess(_, _, _) =>
                scope.field_selection_in_context(owner, &context, expr).ok().flatten().as_ref()
                    .and_then(|selected| BuiltinProducerWitness::from_field(selected, ctx.facts)),
            _ => None,
        };
        if let Some(witness) = witness { return Some(witness.shape()); }
    }
    None
}

#[cfg(test)]
#[path = "lower_native_charset_builtin_contracts.rs"]
mod tests;
