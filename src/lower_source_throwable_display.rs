//! Inherited native Throwable text is distinct from Object identity text.
//! SOURCE text callbacks execute through the original owning header. Semantic
//! admission is distinct from mandatory actual companion/dispatcher emission.
//! Explicit SOURCE toString dispatch takes precedence upstream.
use super::*;

enum InheritedText {
    Plain,
    OwningChecked,
    Repair(String),
}

fn repair(ty: &TypeDecl, reason: &str) -> InheritedText {
    InheritedText::Repair(format!(
        "native inherited Throwable.toString for {} requires implementation repair: {reason}",
        ty.name
    ))
}

fn classify(ty: &TypeDecl, ctx: LowerCtx) -> Option<InheritedText> {
    let target = JavaType::Named {
        name: ty.name.clone(),
        args: vec![],
    };
    let authenticated = source_throwable::authenticated(&target, ctx);
    if !authenticated && source_exception_embedded_base(&target, ctx).is_none() {
        return None;
    }
    if !authenticated {
        return Some(repair(
            ty,
            "current original SOURCE Throwable ancestry is not proven",
        ));
    }
    // Validate every possible concrete owner, not merely the lexical class.
    // Each preparation checks the complete original/current ancestor census.
    // Actual endpoint publication remains mandatory in lower_type::emit; this
    // semantic contract cannot donate a companion or infer an executable ABI.
    let mut found = false;
    let mut owning = false;
    for proof in &ctx
        .signatures
        .native_contract_inventory()
        .source_throwable_owners
    {
        if !proof.owners().any(|owner| owner == ty.name) {
            continue;
        }
        let Some(declaration) = find_context_type_decl_by_erased_name(ctx, proof.owner()) else {
            return Some(repair(
                ty,
                "a current SOURCE runtime owner declaration is missing",
            ));
        };
        // Abstract allocations are impossible; their declarations are still
        // audited by each concrete descendant's complete preparation.
        if declaration.modifiers.contains(&Modifier::Abstract) {
            continue;
        }
        match source_throwable_virtual_text::prepare_current_contract(declaration, ctx) {
            Ok(Some(_)) => {}
            Ok(None) => {
                return Some(repair(
                    ty,
                    "a SOURCE runtime owner lacks its current text contract",
                ));
            }
            Err(reason) => return Some(repair(ty, &reason)),
        }
        found = true;
        for ancestor in proof.owners() {
            let Some(declaration) = find_context_type_decl_by_erased_name(ctx, ancestor) else {
                return Some(repair(
                    ty,
                    "a current SOURCE ancestor declaration is missing",
                ));
            };
            // This is only callback classification after exact preparation,
            // never endpoint selection from a method spelling. Preparation
            // already checked signatures and original declaration/body joins.
            owning |= declaration.members.iter().any(|member| {
                let Member::Method(method) = member else { return false; };
                method.params.is_empty()
                    && !method.modifiers.contains(&Modifier::Static)
                    && matches!(method.name.as_str(), "toString" | "getLocalizedMessage" | "getMessage")
                    && (matches!(crate::types::without_nullable(&method.return_type), JavaType::String)
                        || matches!(crate::types::without_nullable(&method.return_type), JavaType::Named { name, args }
                            if name == "java.lang.String" && args.is_empty()))
            });
        }
    }
    if !found {
        return Some(repair(
            ty,
            "no concrete SOURCE runtime owner has a current text contract",
        ));
    }
    // Inspect the actual emitted payload, not a superclass spelling. Both the
    // owning protocol and borrowed inherent route below require this field.
    let RustItem::Struct(payload) =
        struct_item_for_type_with_facts_representations_and_support_context(
            ty,
            ctx.signatures,
            ctx.facts,
            ctx.representations,
            ctx.support_local_type_program,
        )
    else {
        return Some(repair(
            ty,
            "the selected SOURCE representation has no embedded native payload projection",
        ));
    };
    if !payload.fields.iter().any(|field| {
        field.name == "__java_super" && field.ty == RustType::Named("JavaException".into())
    }) || source_throwable::recovery_shape(&target, ctx).is_none()
    {
        return Some(repair(
            ty,
            "the selected SOURCE layout lacks a certified original owning header and embedded JavaException projection",
        ));
    }
    Some(if owning {
        InheritedText::OwningChecked
    } else {
        InheritedText::Plain
    })
}

pub(super) fn selected(ty: &TypeDecl, ctx: LowerCtx) -> bool {
    classify(ty, ctx).is_some()
}

/// True only for authenticated callback-bearing text. Callers must omit
/// borrowed payload Java-text fallbacks; failed contracts still diagnose via
/// protocol_body/inherent_expr rather than silently becoming ordinary Object.
pub(super) fn requires_owning_text(ty: &TypeDecl, ctx: LowerCtx) -> bool {
    matches!(classify(ty, ctx), Some(InheritedText::OwningChecked))
}

pub(super) fn protocol_body(ty: &TypeDecl, ctx: LowerCtx) -> Option<String> {
    Some(match classify(ty, ctx)? {
        InheritedText::Plain | InheritedText::OwningChecked => {
            // Export the existing original header, retaining most-derived class
            // identity. No payload loan survives into native formatting.
            let base = source_exception_into_runtime(apply_clone_projection(RustExpr::shaped(
                RustExprShape::Borrowed,
                RustExpr::Var("self".into()),
            )));
            let checked = receiver_method_call_projection_exact(base, "to_string_result", vec![]);
            // This is a display boundary, whose existing ABI consumes null.
            // Direct Java toString calls must retain their nullable result.
            emit::emit_expr(&receiver_method_call_projection_exact(
                checked,
                "into_java_erased_display_result",
                vec![],
            ))
        }
        InheritedText::Repair(message) => {
            emit::emit_expr(&crate::unsupported::compile_error_expr(&message))
        }
    })
}

pub(super) fn inherent_expr(ty: &TypeDecl, ctx: LowerCtx) -> Option<RustExpr> {
    Some(match classify(ty, ctx)? {
        InheritedText::Plain => receiver_method_call_projection_exact(
            field_projection(this_expr(), "__java_super"),
            "to_string",
            vec![],
        ),
        InheritedText::OwningChecked => crate::unsupported::compile_error_expr(
            "native SOURCE Throwable text callbacks require the canonical owning protocol; borrowed payload text is not executable Java dispatch",
        ),
        InheritedText::Repair(message) => crate::unsupported::compile_error_expr(&message),
    })
}

#[cfg(test)]
#[path = "lower_source_throwable_display_tests.rs"]
mod contracts;
