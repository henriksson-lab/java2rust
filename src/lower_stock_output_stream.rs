//! Lexical operations on the original stateless JDK OutputStream base.
use super::*;
use crate::original_java_authority::{
    ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, OriginalHierarchySelectedOwner,
    ReceiverRole,
};

const OWNER: &str = "java.io.OutputStream";

/// When the original hierarchy selects the stock base, authenticate its
/// terminal constructor before the source constructor elides base storage.
pub(super) fn terminal_constructor(
    owner: &TypeDecl,
    constructor: Option<&ConstructorDecl>,
    ctx: LowerCtx<'_>,
) -> Option<bool> {
    let prepared = ctx.prepared_original_types?;
    let names = owner.source_names.as_ref()?;
    let parent = prepared.original_selected_superclass_owner(names, 1 + owner.implements.len())?;
    if !matches!(parent, OriginalHierarchySelectedOwner::Class { canonical, binary, module }
        if canonical == OWNER && binary == OWNER && module == "java.base")
    {
        return None;
    }
    let kind = match constructor
        .and_then(|constructor| constructor.body.as_ref())
        .and_then(|body| body.statements.first())
    {
        Some(Stmt::ConstructorInvocation {
            kind: ConstructorInvocationKind::This,
            ..
        }) => {
            return None;
        }
        Some(Stmt::ConstructorInvocation {
            kind: ConstructorInvocationKind::Super,
            args,
            ..
        }) if args.is_empty() => ConstructorEdgeKind::Super,
        Some(Stmt::ConstructorInvocation { .. }) => return Some(false),
        _ => ConstructorEdgeKind::ImplicitSuper,
    };
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let original_base = |origin, module: &str, binary: &str, descriptor: &str| {
        origin == ConstructorTargetOrigin::Class
            && module == "java.base"
            && binary == OWNER
            && descriptor == "()V"
    };
    Some(
        crate::class_initialization::native_stock_output_stream_base(ctx.facts)
            && [ctx.support_local_type_program, ctx.program]
                .into_iter()
                .any(|program| {
                    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
                        return false;
                    };
                    if !scope.contains_current_type(owner) {
                        return false;
                    }
                    if let Some(constructor) = constructor {
                        let Some(id) =
                            constructor
                                .original_type_context
                                .as_ref()
                                .and_then(|syntax| {
                                    syntax.named_declaration_at(
                                        constructor.span,
                                        "constructor_declaration",
                                    )
                                })
                        else {
                            return false;
                        };
                        scope
                            .chain_selection(id, constructor, kind)
                            .ok()
                            .flatten()
                            .is_some_and(|selected| {
                                let row = selected.original_selection();
                                original_base(
                                    row.target_origin(),
                                    row.target_module(),
                                    row.target_binary_owner(),
                                    row.declared_erasure_descriptor(),
                                ) && row.target_source_declaration().is_none()
                                    && row.target_source_owner().is_none()
                            })
                    } else {
                        scope
                            .default_super_selection_for_type(owner)
                            .ok()
                            .flatten()
                            .is_some_and(|row| {
                                original_base(
                                    row.target_origin(),
                                    row.target_module(),
                                    row.target_binary_owner(),
                                    row.declared_erasure_descriptor(),
                                ) && row.target_source_declaration().is_none()
                                    && row.target_source_owner().is_none()
                            })
                    }
                }),
    )
}

pub(super) fn lower_super(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustExpr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        type_args,
        ..
    } = expr
    else {
        return None;
    };
    if !matches!(receiver.as_ref(), Expr::Super)
        || !matches!(name.as_str(), "close" | "flush")
        || !args.is_empty()
        || !type_args.is_empty()
        || ctx.representations.world_plan().is_jvm()
        || ctx.lowering_inherited_method_body
        || !crate::class_initialization::native_stock_output_stream_base(ctx.facts)
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    if ![ctx.support_local_type_program, ctx.program]
        .into_iter()
        .any(|program| {
            prepared
                .constructor_body_scope(program)
                .ok()
                .flatten()
                .and_then(|scope| scope.method_selection(owner, expr).ok().flatten())
                .is_some_and(|selected| {
                    let original = selected.original_selection();
                    original.context() == &context
                        && original.target_binary_owner() == OWNER
                        && original.target_module() == "java.base"
                        && original.target_origin() == "CLASS"
                        && original.java_name() == name
                        && original.declared_erasure_descriptor() == "()V"
                        && original.instantiated_descriptor() == "()V"
                        && original.invocation_result_descriptor() == "V"
                        && original.invocation_mode() == InvocationMode::Special
                        && original.receiver_role() == ReceiverRole::Super
                        && original.receiver_span().is_some()
                        && original.argument_descriptors().is_empty()
                        && !original.declared_varargs()
                })
        })
    {
        return None;
    }
    // The actual zero-argument bootstrap body returns immediately. The
    // lexically selected body does not enter the receiver's virtual facade.
    Some(RustExpr::shaped(
        RustExprShape::PlainValue,
        RustExpr::Tuple(Vec::new()),
    ))
}
