//! Final native Charset text operations on an authenticated SOURCE payload.
//! This grants neither an owning Charset upcast nor encoder/decoder execution.
use super::*;
use crate::original_java_authority::{InvocationMode, OriginalExecutableContext, ReceiverRole};

const OWNER: &str = "java.nio.charset.Charset";

/// Keep a recognized but now invalid field on the diagnostic path. In
/// particular a changed backend must not turn inherited Charset text into the
/// unrelated Object identity-text fallback.
pub(super) fn selected(ty: &TypeDecl, ctx: LowerCtx<'_>) -> bool {
    ctx.facts.native_charset_base_layouts.lookup(ty, ctx.facts).is_some()
        || ctx.signatures.field_shape(&ty.name, "__java_super")
            .is_some_and(|shape| matches!(&shape.view, ViewShape::NativeCharsetBase(base)
                if base.coder_kind().is_none()))
}

pub(super) fn checked_projection(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Result<(), String> {
    if ctx.representations.world_plan().is_jvm() || !ctx.facts.java_string_identity_representation {
        return Err("native SOURCE Charset text requires the native lossless String header ABI".into());
    }
    // Platform-facade subclasses are deliberately concrete CorpusAnalysis
    // entries. That representation provenance is not Java SOURCE identity.
    // Validate the owned namespace/aliases/overrides instead of requiring a
    // ParsedSource representation label; keep exact emitted syntax separately.
    if !ctx.source_emission.contains_exact_named_declaration(ty)
        || ![ctx.support_local_type_program, ctx.program].into_iter().any(|program|
            ctx.representations.current_source_owner_in_program(&ty.name, ctx.facts, program)
                == Some(ty.name.as_str()))
        || ty.kind != TypeKind::Class
    {
        return Err("native SOURCE Charset text lacks its current emitted SOURCE declaration".into());
    }
    for member in ["name", "toString"] {
        if !crate::native_operation_backend::default_member(OWNER, member, 0, &[], ctx.facts) {
            return Err(format!("native SOURCE Charset text requires the current default {OWNER}.{member} operation"));
        }
    }
    if ctx.facts.native_charset_base_layouts.lookup(ty, ctx.facts).is_none() {
        return Err("native SOURCE Charset text lost its current certified base layout".into());
    }
    // The ancestry witness deliberately certifies only headers/layout. Raw
    // inherent and owning-protocol emission has no call site to revalidate,
    // so independently join this complete current declaration to the owned
    // resolved packet. An edited member body cannot borrow a header receipt.
    let prepared = ctx.prepared_original_types
        .ok_or("native SOURCE Charset text requires its owned current declaration scope")?;
    let mut current = false;
    for program in [ctx.support_local_type_program, ctx.program] {
        if let Some(scope) = prepared.constructor_body_scope(program)?
            && scope.contains_current_type(ty)
        { current = true; break; }
    }
    if !current {
        return Err("native SOURCE Charset text declaration differs from its authenticated current body".into());
    }
    let shape = ctx.signatures.field_shape(&ty.name, "__java_super")
        .ok_or("native SOURCE Charset text has no solved embedded base field")?;
    let ViewShape::NativeCharsetBase(witness) = &shape.view else {
        return Err("native SOURCE Charset text cannot project an ordinary Charset reference".into());
    };
    if !witness.current(ty, ctx.facts)
        || witness.sync() != source_shared_storage_placement(&ty.name, ctx).sync()
    {
        return Err("native SOURCE Charset text base field has a stale owner or allocation domain".into());
    }
    let expected = RustType::Named(witness.physical_name(witness.sync()).into());
    if crate::native_charset_base_layout::slot_rust_type(shape, ctx.facts).as_ref() != Some(&expected) {
        return Err("native SOURCE Charset text base field lost its certified physical schema".into());
    }
    let RustItem::Struct(payload) = struct_item_for_type_with_facts_representations_and_support_context(
        ty, ctx.signatures, ctx.facts, ctx.representations, ctx.support_local_type_program,
    ) else {
        return Err("native SOURCE Charset text requires an actual payload projection; hierarchy carriers need implementation repair".into());
    };
    let mut fields = payload.fields.iter().filter(|field| field.name == "__java_super");
    if fields.next().is_none_or(|field| field.ty != expected) || fields.next().is_some() {
        return Err("native SOURCE Charset text emitted payload lacks its unique certified base field".into());
    }
    Ok(())
}

/// The caller supplies a payload read, not a copied base or manufactured owner.
/// The native accessor only clones the retained String header while that read
/// is alive. It executes no Java callbacks and cannot retain the payload loan.
pub(super) fn inherited_on_payload(
    ty: &TypeDecl, receiver: RustExpr, ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    if !selected(ty, ctx) { return None; }
    Some(match checked_projection(ty, ctx) {
        Ok(()) => receiver_method_call_projection_exact(
            field_projection(receiver, "__java_super"), "name", vec![],
        ),
        Err(reason) => crate::unsupported::compile_error_expr(&reason),
    })
}

pub(super) fn inherited_expr(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<RustExpr> {
    inherited_on_payload(ty, this_expr(), ctx)
}

struct Plan<'a> {
    source: &'a TypeDecl,
    receiver: Option<&'a Expr>,
    actual: RustSlotShape,
}

fn source_receiver<'a>(
    expr: &'a Expr, env: &ShapeEnv, ctx: LowerCtx<'a>,
) -> Option<(&'a TypeDecl, Option<&'a Expr>, RustSlotShape)> {
    let Expr::Call { receiver, .. } = expr else { return None; };
    let actual = if matches!(receiver.as_deref(), None | Some(Expr::This | Expr::Super)) {
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, current_self_java_type(ctx)?)
    } else { physical_call_value_shape(receiver.as_deref()?, env, ctx) };
    let java = crate::types::without_nullable(&actual.java_ty);
    if java_type_is_in_scope_type_parameter(java, ctx) { return None; }
    let source = find_context_type_decl_by_erased_name(ctx, concrete_java_type_name(java)?)?;
    Some((source, receiver.as_deref(), actual))
}

fn current_call(expr: &Expr, ctx: LowerCtx<'_>) -> Result<(), String> {
    let Expr::Call { origin, .. } = expr else { unreachable!() };
    let site = origin.original_site().ok_or("native SOURCE Charset text has no original call site")?;
    let prepared = ctx.prepared_original_types.ok_or("native SOURCE Charset text requires owned original selection")?;
    let mut emitting_frame = false;
    if let Some((owner, field)) = ctx.current_field_initializer {
        emitting_frame = current_field_initializer_origin_is_valid(owner, field, ctx)
            && matches!(site.executable_context(), OriginalExecutableContext::FieldInitializer { field: selected, .. }
                if field.original_type_use.as_ref().map(|origin| origin.declaration()) == Some(selected));
    } else if let Some(initializer) = ctx.current_initializer_type_scope {
        emitting_frame = initializer.proof.and_then(|proof| proof.method_call_context(expr)).as_ref()
            == Some(site.executable_context());
    } else {
        let frame = ctx.current_method_decl.and_then(|method| method.original_type_context.as_ref()
            .and_then(|index| index.named_declaration_at(method.span, "method_declaration")))
            .or_else(|| ctx.current_constructor_decl.and_then(|constructor| constructor.original_type_context.as_ref()
                .and_then(|index| index.named_declaration_at(constructor.span, "constructor_declaration"))));
        if let Some(frame) = frame {
            emitting_frame = site.executable_context() == &OriginalExecutableContext::NamedCallable(frame.clone());
        }
    }
    if !emitting_frame {
        return Err("native SOURCE Charset text call belongs to a different emitting executable".into());
    }
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str())
        .or(ctx.current_type).ok_or("native SOURCE Charset text lacks its lexical SOURCE owner")?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)
        .ok_or("native SOURCE Charset text lacks its current lexical declaration")?;
    for program in [ctx.support_local_type_program, ctx.program] {
        if let Some(scope) = prepared.constructor_body_scope(program)?
            && scope.method_selection(owner, expr)?.is_some()
        { return Ok(()); }
    }
    Err("native SOURCE Charset text call differs from its authenticated current body".into())
}

fn selection<'a>(expr: &'a Expr, env: &ShapeEnv, ctx: LowerCtx<'a>)
    -> Option<Result<Plan<'a>, String>> {
    let Expr::Call { origin, name, args, type_args, .. } = expr else { return None; };
    let site = origin.original_site()?;
    let prepared = ctx.prepared_original_types?;
    let original = match prepared.method_selections()?.selection_for_call_snapshot(site) {
        Ok(Some(original)) => original,
        Ok(None) => return None,
        Err(reason) => return Some(Err(reason)),
    };
    if original.target_binary_owner() != OWNER || !matches!(original.java_name(), "name" | "toString") {
        return None;
    }
    // Builtin native Charset receivers keep their existing finite runtime.
    // Only actual SOURCE declarations can use this embedded-state projection.
    let (source, receiver, actual) = source_receiver(expr, env, ctx)?;
    Some((|| {
        if name != original.java_name() || site.original_name() != original.java_name()
            || !args.is_empty() || !type_args.is_empty()
            || original.target_origin() != "CLASS" || original.target_module() != "java.base"
            || original.target_source_declaration().is_some() || original.target_source_owner().is_some()
            || original.declared_erasure_descriptor() != "()Ljava/lang/String;"
            || original.instantiated_descriptor() != "()Ljava/lang/String;"
            || original.invocation_result_descriptor() != "Ljava/lang/String;"
            || !original.argument_descriptors().is_empty() || original.declared_varargs()
            || !["PUBLIC", "FINAL"].iter().all(|required| original.modifiers().iter().any(|flag| flag == required))
            || original.modifiers().iter().any(|flag| matches!(flag.as_str(), "STATIC" | "ABSTRACT" | "PRIVATE" | "PROTECTED"))
        {
            return Err("native SOURCE Charset text lacks its exact public final original method contract".into());
        }
        let receiver_matches = match (original.invocation_mode(), original.receiver_role()) {
            (InvocationMode::Virtual, ReceiverRole::None) => receiver.is_none() && original.receiver_span().is_none(),
            (InvocationMode::Virtual, ReceiverRole::Expression) => receiver.is_some_and(|receiver| !matches!(receiver, Expr::Super))
                && original.receiver_span().is_some(),
            (InvocationMode::Special, ReceiverRole::Super) => matches!(receiver, Some(Expr::Super)) && original.receiver_span().is_some(),
            _ => false,
        };
        if !receiver_matches { return Err("native SOURCE Charset text receiver differs from its original invocation role".into()); }
        current_call(expr, ctx)?;
        checked_projection(source, ctx)?;
        let nominal = crate::types::without_nullable(actual.nominal_java_type());
        if find_context_type_decl_by_erased_name(ctx, concrete_java_type_name(nominal).unwrap_or(""))
            .is_none_or(|nominal| nominal.source_names != source.source_names)
            || actual.dispatch != DispatchShape::Concrete || actual.view != ViewShape::Native
            || !actual.nested_native_allocations.is_empty() || !actual.nested_collection_views.is_empty()
            || actual.erased_reference_storage.paths().next().is_some()
        {
            return Err("native SOURCE Charset text requires its concrete original receiver payload; hierarchy reference projection needs implementation repair".into());
        }
        // A logical SOURCE name cannot donate a different local/sync or
        // nested reference carrier. Compare the complete normalized owning
        // schema against this representation plan, not a Rust leaf spelling.
        let mut owning = actual.clone();
        owning.java_ty = crate::types::without_nullable(&owning.java_ty).clone();
        owning.ownership = OwnershipShape::Owned;
        owning.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let mut expected = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations, owning.java_ty.clone(),
        );
        expected.ownership = OwnershipShape::Owned;
        expected.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let render = |shape: &RustSlotShape| rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations);
        if render(&owning) != render(&expected) {
            return Err("native SOURCE Charset text receiver lost its actual allocation/header schema".into());
        }
        Ok(Plan { source, receiver, actual })
    })())
}

pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    selection(expr, env, ctx).map(|_| value_shape(JavaType::String))
}

pub(super) fn lower(
    expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let selected = selection(expr, env, ctx)?;
    let produced = value_shape(JavaType::String);
    let plan = match selected {
        Ok(plan) => plan,
        Err(reason) => return Some((crate::unsupported::compile_error_expr(&reason), produced)),
    };
    let payload = if matches!(plan.receiver, None | Some(Expr::This | Expr::Super)) {
        if let Some(handle) = ctx.current_self_handle {
            shared_storage_receiver_projection(RustExpr::Var(handle.into()), source_shared_storage_placement(&plan.source.name, ctx), false)
        } else { this_expr() }
    } else {
        let receiver = plan.receiver.expect("explicit SOURCE receiver");
        // Nullability belongs to the actual storage read. Suppress local
        // refinement here so the checked projection starts with that intact
        // Option; it reads the operand once and returns a cloned String before
        // a temporary owner or any containing field guard is released.
        let value = lower_expr_with_refinements(receiver, env, ctx, &ExprRefinements::default());
        let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
        let value = if plan.actual.optional_element_type().is_some() {
            let diagnostic = source_parameter_null_diagnostic(expr, env, ctx);
            let message = diagnostic.as_ref().map(|diagnostic| diagnostic.message.as_str()).unwrap_or("Java null receiver");
            let checked = receiver_method_call_projection_exact(
                receiver_method_call_projection_exact(value, "as_ref", vec![]),
                "ok_or_else", vec![RustExpr::Closure { is_move: false, params: vec![], return_type: None,
                    body: RustClosureBody::Expr(Box::new(crate::exception_lowering::new_exception_expr(
                        "NullPointerException", rust_string_literal_projection(message),
                    ))),
                }],
            );
            apply_result_value_policy_from_ctx(checked, ctx)
        } else { value };
        let placement = source_shared_storage_placement(&plan.source.name, ctx);
        if placement.shared() { shared_storage_receiver_projection(value, placement, false) } else { value }
    };
    let value = inherited_on_payload(plan.source, payload, ctx)
        .expect("checked SOURCE projection remains selected in one immutable lowering frame");
    let _ = refinements;
    Some((RustExpr::shaped_as(RustExprShape::PlainValue, Some(produced.clone()), value), produced))
}

#[cfg(test)]
#[path = "lower_native_charset_text_contracts.rs"]
mod contracts;
