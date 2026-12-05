//! Inherited native Throwable text is distinct from Object identity text.
//! This bounded bridge admits ordinary native Throwable getters only. Known
//! SOURCE virtual getters require an owning callback bridge, not a stored-base
//! approximation. Explicit SOURCE toString dispatch takes precedence upstream.
use super::*;

enum InheritedText {
    Plain,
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
    let Some(proof) = ctx
        .signatures
        .native_contract_inventory()
        .source_throwable_owners
        .iter()
        .find(|proof| proof.owner() == ty.name)
    else {
        return Some(repair(
            ty,
            "current SOURCE Throwable ancestry receipt is missing",
        ));
    };
    // Constructor transparency alone does not certify virtual text behavior.
    // Additional native superclass getters must be audited before admission.
    if !matches!(
        proof.native_binary_name(),
        "java.lang.Throwable"
            | "java.lang.Exception"
            | "java.lang.RuntimeException"
            | "java.lang.IllegalStateException"
            | "java.lang.Error"
    ) {
        return Some(repair(
            ty,
            "the selected native superclass has no certified ordinary Throwable text contract",
        ));
    }
    let native_chain: &[&str] = match proof.native_binary_name() {
        "java.lang.Throwable" => &["java.lang.Throwable"],
        "java.lang.Exception" => &["java.lang.Exception", "java.lang.Throwable"],
        "java.lang.RuntimeException" => &[
            "java.lang.RuntimeException",
            "java.lang.Exception",
            "java.lang.Throwable",
        ],
        // Pinned JDK19 leaf declares only forwarding constructors and UID;
        // all virtual message/text methods are inherited from this chain.
        "java.lang.IllegalStateException" => &[
            "java.lang.IllegalStateException", "java.lang.RuntimeException",
            "java.lang.Exception", "java.lang.Throwable",
        ],
        "java.lang.Error" => &["java.lang.Error", "java.lang.Throwable"],
        _ => unreachable!("audited terminal above"),
    };
    if native_chain.iter().any(|owner| {
        !crate::native_operation_backend::default_owner(owner, ctx.facts)
            || ["toString", "getLocalizedMessage", "getMessage"]
                .iter()
                .any(|method| {
                    !crate::native_operation_backend::default_member(
                        owner,
                        method,
                        0,
                        &[],
                        ctx.facts,
                    )
                })
    }) {
        return Some(repair(
            ty,
            "the selected native superclass text or getter backend is replaced",
        ));
    }
    // A SOURCE hierarchy header may retain a known descendant allocation.
    // Absence of getters on the lexical base is not a virtual-dispatch proof.
    let mut ancestors = std::collections::BTreeSet::new();
    for candidate in &ctx
        .signatures
        .native_contract_inventory()
        .source_throwable_owners
    {
        if !candidate.owners().any(|owner| owner == ty.name) {
            continue;
        }
        if !source_throwable::authenticated(
            &JavaType::Named {
                name: candidate.owner().into(),
                args: vec![],
            },
            ctx,
        ) {
            return Some(repair(
                ty,
                "a known SOURCE descendant has stale original ancestry",
            ));
        }
        ancestors.extend(candidate.owners());
    }
    for ancestor in ancestors {
        let Some(declaration) = find_context_type_decl_by_erased_name(ctx, ancestor) else {
            return Some(repair(
                ty,
                "a current SOURCE ancestor declaration is missing",
            ));
        };
        // An original getter cannot disappear merely because a later current
        // AST mutation removed or changed its signature. Ancestry receipts
        // certify type headers, not method-body or method-census identity.
        let Some(prepared) = ctx.prepared_original_types else {
            return Some(repair(ty, "original SOURCE getter census is missing"));
        };
        let mut originals = prepared
            .units()
            .iter()
            .flat_map(|unit| &unit.types)
            .flat_map(type_decl_and_nested_types)
            .filter(|candidate| candidate.source_names == declaration.source_names);
        let Some(original) = originals.next() else {
            return Some(repair(
                ty,
                "original SOURCE ancestor getter census is missing",
            ));
        };
        if originals.next().is_some() {
            return Some(repair(
                ty,
                "original SOURCE ancestor getter census is ambiguous",
            ));
        }
        for member in declaration.members.iter().chain(original.members.iter()) {
            let Member::Method(method) = member else {
                continue;
            };
            if method.params.is_empty()
                && !method.modifiers.contains(&Modifier::Static)
                && matches!(method.name.as_str(), "getLocalizedMessage" | "getMessage")
                && (matches!(
                    crate::types::without_nullable(&method.return_type),
                    JavaType::String
                ) || matches!(crate::types::without_nullable(&method.return_type),
                        JavaType::Named { name, args }
                        if name == "java.lang.String" && args.is_empty()))
            {
                return Some(repair(ty, &format!(
                    "known SOURCE {}.{}() needs an owning fallible virtual text callback bridge to preserve callback effects and nullable UTF16 results",
                    declaration.name, method.name
                )));
            }
        }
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
        return Some(repair(ty, "the selected SOURCE layout lacks a certified original owning header and embedded JavaException projection"));
    }
    Some(InheritedText::Plain)
}

pub(super) fn selected(ty: &TypeDecl, ctx: LowerCtx) -> bool {
    classify(ty, ctx).is_some()
}

pub(super) fn protocol_body(ty: &TypeDecl, ctx: LowerCtx) -> Option<String> {
    Some(match classify(ty, ctx)? {
        InheritedText::Plain => {
            // Export the existing original header, retaining most-derived class
            // identity. No payload loan survives into native formatting.
            let base = source_exception_into_runtime(apply_clone_projection(RustExpr::shaped(
                RustExprShape::Borrowed,
                RustExpr::Var("self".into()),
            )));
            let call = receiver_method_call_projection_exact(base, "to_string", vec![]);
            format!("Ok(({}).into())", emit::emit_expr(&call))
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
        InheritedText::Repair(message) => crate::unsupported::compile_error_expr(&message),
    })
}

#[cfg(test)]
#[path = "lower_source_throwable_display_tests.rs"]
mod contracts;
