//! The checked native Throwable.initCause producer retains its owning receiver.
//! Runtime initialization is shared by aliases; no SOURCE payload is rebuilt.
use super::*;

struct Plan {
    receiver: Expr,
    receiver_shape: RustSlotShape,
    cause_shape: RustSlotShape,
    produced: RustSlotShape,
}

fn native_owner(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return false;
    };
    args.is_empty()
        && !java_type_is_in_scope_type_parameter(ty, ctx)
        && !env.type_env().is_type_parameter_name(name)
        && !env
            .type_env()
            .local_type_prefix_blocks(name.split('.').next().unwrap_or(name))
        && !crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        && crate::effective_facts::EffectiveFacts::new(ctx.facts)
            .native_throwable_reference_carrier(ty)
}

fn is_override(method: &MethodDecl) -> bool {
    matches!(method.name.as_str(), "initCause" | "init_cause")
        && method.params.len() == 1
        && !method.modifiers.contains(&Modifier::Static)
}

/// A source-spelled selected owner may only stand for the native operation
/// when its actual superclass chain contains no overriding SOURCE body.
/// `super` suppresses dispatch below its starting class, not that class's body.
fn inherits_native_declaration(owner: &str, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let mut current = owner;
    let mut visited = std::collections::BTreeSet::new();
    loop {
        if !visited.insert(current.to_string()) {
            return false;
        }
        let java_ty = JavaType::Named {
            name: current.into(),
            args: vec![],
        };
        if native_owner(&java_ty, env, ctx) {
            return true;
        }
        if !source_throwable::authenticated(&java_ty, ctx) {
            return false;
        }
        let Some(declaration) = find_context_type_decl_by_erased_name(ctx, current) else {
            return false;
        };
        if declaration
            .members
            .iter()
            .any(|member| matches!(member, Member::Method(method) if is_override(method)))
        {
            return false;
        }
        let Some(parent) = declaration.extends.as_deref() else {
            return false;
        };
        current = parent;
    }
}

fn throwable_formal(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    native_owner(ty, env, ctx)
        && concrete_java_type_name(crate::types::without_nullable(ty))
            .and_then(crate::stdlib::jdk_exception_binary_name)
            == Some("java.lang.Throwable")
}

fn capture_supported(expr: &Expr, actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    if matches!(expr, Expr::Literal(Literal::Null)) {
        return true;
    }
    let source =
        source_throwable::authenticated(crate::types::without_nullable(&actual.java_ty), ctx);
    let payload = if source {
        let Some(shape) =
            source_throwable::recovery_shape(crate::types::without_nullable(&actual.java_ty), ctx)
        else {
            return false;
        };
        if matches!(expr, Expr::This | Expr::Super) {
            return ctx.current_self_handle.is_some();
        }
        rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations)
    } else {
        if !native_owner(&actual.java_ty, env, ctx)
            || !native_owner(actual.nominal_java_type(), env, ctx)
        {
            return false;
        }
        RustType::Named("JavaException".into())
    };
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let full = if actual.optional_element_type().is_some() {
        RustType::Option(Box::new(payload.clone()))
    } else {
        payload.clone()
    };
    if rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations)
        != full
    {
        return false;
    }
    let physical =
        rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
    let loan = |ty: &RustType, value: &RustType| {
        matches!(ty, RustType::Ref { mutable, inner, .. }
        if *mutable == (actual.ownership == OwnershipShape::MutableBorrow) && inner.as_ref() == value)
    };
    match actual.ownership {
        OwnershipShape::Owned => physical == full,
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => {
            loan(&physical, &full)
                || (actual.optional_element_type().is_some()
                    && matches!(&physical, RustType::Option(inner) if loan(inner, &payload)))
        }
        OwnershipShape::CopyValue => false,
    }
}

fn plan(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<Plan> {
    let Expr::Call {
        receiver,
        name,
        args,
        type_args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if ctx.representations.world_plan().is_jvm()
        || ctx.facts.disable_builtin_external_packs
        || !matches!(name.as_str(), "initCause" | "init_cause")
        || args.len() != 1
        || !type_args.is_empty()
    {
        return None;
    }
    let receiver = receiver.as_deref().cloned().unwrap_or(Expr::This);
    let receiver_shape = if matches!(receiver, Expr::This | Expr::Super) {
        let ty = current_self_java_type(ctx)?;
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, ty)
    } else {
        physical_call_value_shape(&receiver, env, ctx)
    };
    let receiver_ty = crate::types::without_nullable(&receiver_shape.java_ty);
    let receiver_owner = concrete_java_type_name(receiver_ty)?;
    let source = source_throwable::authenticated(receiver_ty, ctx);
    if !source && !native_owner(receiver_ty, env, ctx) {
        return None;
    }
    if source && source_throwable::recovery_shape(receiver_ty, ctx).is_none() {
        // A valid SOURCE ancestry is not yet an owning export contract.
        // Returned `this` must be recoverable as its original allocation.
        return None;
    }
    let explicit_super = matches!(receiver, Expr::Super);
    if explicit_super {
        let current = find_context_type_decl_by_erased_name(ctx, receiver_owner)?;
        if !inherits_native_declaration(current.extends.as_deref()?, env, ctx) {
            return None;
        }
    }
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance
            || !call.invocation_is_consistent()
            || !call.type_args.is_empty()
            || call.arg_target_types.len() != 1
            || !throwable_formal(&call.arg_target_types[0], env, ctx)
            || !throwable_formal(&call.return_type, env, ctx)
        {
            return None;
        }
        let owner = JavaType::Named {
            name: call.declaring_type.clone(),
            args: vec![],
        };
        if !native_owner(&owner, env, ctx)
            && !inherits_native_declaration(&call.declaring_type, env, ctx)
        {
            return None;
        }
        if let Some(invocation) = &call.invocation {
            let declaration = &invocation.declaration;
            if !invocation.structurally_valid()
                || !invocation.pending_poly_arguments.is_empty()
                || !declaration.owner_type_params.is_empty()
                || !declaration.type_params.is_empty()
                || declaration.declared_params.len() != 1
                || !throwable_formal(&declaration.declared_params[0].ty, env, ctx)
                || invocation.instantiated_params.len() != 1
                || !throwable_formal(&invocation.instantiated_params[0].ty, env, ctx)
                || !matches!(declaration.java_name.as_str(), "initCause" | "init_cause")
            {
                return None;
            }
        }
    }
    // Native ownership of the selected declaration alone cannot bypass a
    // known compiled virtual override. SOURCE calls retain ordinary dispatch.
    if !explicit_super
        && ctx
            .support_local_type_program
            .types
            .iter()
            .flat_map(type_decl_and_nested_types)
            .any(|ty| {
                source_or_jdk_subtype_reaches_in_lower_ctx(&ty.name, receiver_owner, ctx)
                    && ty.members.iter().any(
                        |member| matches!(member, Member::Method(method) if is_override(method)),
                    )
            })
    {
        return None;
    }
    for owner in [receiver_owner, "java.lang.Throwable"] {
        for member in [name.as_str(), "init_cause"] {
            let overridden = |provenance| {
                provenance != crate::facts::FactProvenance::BuiltinExternalModel
                    && crate::effective_facts::fact_precedence_key(provenance)
                        >= crate::effective_facts::fact_precedence_key(
                            crate::facts::FactProvenance::BuiltinExternalModel,
                        )
            };
            if ctx
                .facts
                .facade_abi_for_external_call(owner, member, 1, &[])
                .is_some_and(|fact| overridden(fact.provenance))
                || ctx
                    .facts
                    .external_crate_api_mapping_for_receiver(owner, member, Some(1))
                    .is_some_and(|fact| overridden(fact.provenance))
                || ctx
                    .facts
                    .external_rust_return_type_for_receiver(Some(owner), member, Some(1))
                    .is_some_and(|fact| overridden(fact.provenance))
                || ctx
                    .facts
                    .external_rust_result_for_receiver(Some(owner), member, Some(1))
                    .is_some_and(|fact| overridden(fact.provenance))
                || ctx
                    .facts
                    .external_api_effect_for_receiver_with_arity(Some(owner), member, Some(1))
                    .is_some_and(|fact| overridden(fact.provenance))
            {
                return None;
            }
        }
    }
    let mut produced = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations,
        crate::parser::parse_hierarchy_type("java.lang.Throwable"),
    );
    produced.ownership = OwnershipShape::Owned;
    produced.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if rust_type_for_slot_with_facts_and_representations(&produced, ctx.facts, ctx.representations)
        != RustType::Named("JavaException".into())
    {
        return None;
    }
    let cause_shape = if matches!(args[0], Expr::This | Expr::Super) {
        crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            current_self_java_type(ctx)?,
        )
    } else {
        physical_call_value_shape(&args[0], env, ctx)
    };
    if !capture_supported(&receiver, &receiver_shape, env, ctx)
        || !capture_supported(&args[0], &cause_shape, env, ctx)
    {
        return None;
    }
    Some(Plan {
        receiver,
        receiver_shape,
        cause_shape,
        produced,
    })
}

/// Positive disjointness, not absence from the SOURCE Throwable inventory.
/// A checked original class with no written superclass has Object as its
/// superclass. Other SOURCE chains must replay original parent identities;
/// an unclassified external superclass is not evidence of non-Throwable.
fn positive_non_throwable_source_ancestry<'a>(
    mut current: &'a TypeDecl,
    ctx: LowerCtx<'a>,
) -> bool {
    use crate::original_java_authority::OriginalHierarchySelectedOwner;
    let Some(prepared) = ctx.prepared_original_types else {
        return false;
    };
    let mut visited = std::collections::BTreeSet::new();
    loop {
        if !visited.insert(current.name.clone())
            || !ctx.source_emission.contains_declaration(current)
            || (!ctx.representations.matches_current_source_identity(current, ctx.facts)
                && !ctx.representations.current_source_declaration_in_program(
                    &current.name, ctx.facts, ctx.support_local_type_program,
                ).is_some_and(|candidate| std::ptr::eq(candidate, current)))
        {
            return false;
        }
        let Some(names) = current.source_names.as_ref() else {
            return false;
        };
        let Some(id) = names
            .original_declaration
            .as_ref()
            .filter(|id| id.matches_type_declaration(current))
        else {
            return false;
        };
        let mut saved = prepared
            .units()
            .iter()
            .flat_map(|unit| unit.types.iter())
            .flat_map(type_decl_and_nested_types)
            .filter(|candidate| candidate.source_names.as_ref() == Some(names));
        let Some(original) = saved.next() else {
            return false;
        };
        if saved.next().is_some()
            || !id.matches_type_declaration(original)
            || original.kind != current.kind
            || original.modifiers != current.modifiers
            || original.type_params != current.type_params
            || original.type_param_bounds != current.type_param_bounds
        {
            return false;
        }
        if original.extends.is_none() {
            // These are language-defined implicit superclasses, independently
            // of any lexical class named Object/Enum/Record in the packet.
            return current.extends.is_none()
                && matches!(
                    current.kind,
                    TypeKind::Class | TypeKind::Enum | TypeKind::Record
                );
        }
        let Some(written) = current.extends.as_deref() else {
            return false;
        };
        match prepared.original_selected_superclass_owner(names, 1 + current.implements.len()) {
            Some(OriginalHierarchySelectedOwner::Class {
                canonical,
                binary,
                module,
            }) if module == "java.base"
                && canonical == binary
                && matches!(
                    canonical.as_str(),
                    "java.lang.Object"
                        | "java.lang.Enum"
                        | "java.lang.Record"
                        | "java.nio.charset.Charset"
                        | "java.nio.charset.CharsetEncoder"
                        | "java.nio.charset.CharsetDecoder"
                ) =>
            {
                let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(written)
                else {
                    return false;
                };
                // Original raw syntax and its bound current spelling must
                // identify the same selected class; no leaf-name inference.
                return name == *canonical
                    || name == *binary
                    || original.extends.as_deref() == Some(written);
            }
            Some(OriginalHierarchySelectedOwner::Source {
                canonical,
                binary,
                declaration,
            }) => {
                let mut parents = ctx
                    .support_local_type_program
                    .types
                    .iter()
                    .flat_map(type_decl_and_nested_types)
                    .filter(|candidate| {
                        candidate.source_names.as_ref().is_some_and(|identity| {
                            identity.original_declaration.as_ref() == Some(declaration)
                                && identity.canonical == *canonical
                                && identity.binary == *binary
                        })
                    });
                let Some(parent) = parents.next() else {
                    return false;
                };
                if parents.next().is_some() {
                    return false;
                }
                let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(written)
                else {
                    return false;
                };
                if name != parent.name
                    && name != *canonical
                    && name != *binary
                    && original.extends.as_deref() != Some(written)
                {
                    return false;
                }
                current = parent;
            }
            _ => return false,
        }
    }
}

/// Early semantic admission for the closed cause domain. The later mandatory
/// SOURCE emitter must additionally certify and publish every selected owning
/// text endpoint; this check does not infer that proof from a method spelling,
/// nominal signature or a runtime fn-pointer field. A failed endpoint gate makes
/// the complete generated packet fail compilation rather than fake Java text.
fn cause_virtual_text_gap(
    plan: &Plan,
    cause: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<String> {
    if reference_cast_null_literal(cause).is_some() {
        return None;
    }
    let cause_ty = crate::types::without_nullable(&plan.cause_shape.java_ty);
    let Some(owner) = concrete_java_type_name(cause_ty) else {
        return Some("native Throwable.initCause requires a proven cause-domain type; implementation repair required before selecting virtual text projection".into());
    };
    let source_domain = if source_throwable::authenticated(cause_ty, ctx) {
        let Some(declaration) = find_context_type_decl_by_erased_name(ctx, owner) else {
            return Some(format!(
                "native Throwable.initCause requires current SOURCE cause declaration {owner}; implementation repair required before selecting virtual text projection"
            ));
        };
        Some(declaration.name.as_str())
    } else {
        None
    };
    let Some(_prepared) = ctx.prepared_original_types.filter(|prepared| {
        prepared.matches_current_declaration_census(ctx.support_local_type_program)
    }) else {
        return Some("native Throwable.initCause requires the complete current SOURCE cause-domain TYPE census; implementation repair required before selecting virtual text projection".into());
    };
    for declaration in ctx
        .support_local_type_program
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
    {
        if !matches!(
            declaration.kind,
            TypeKind::Class | TypeKind::Enum | TypeKind::Record
        ) {
            continue;
        }
        let ty = JavaType::Named {
            name: declaration.name.clone(),
            args: vec![],
        };
        if !source_throwable::authenticated(&ty, ctx)
            && !positive_non_throwable_source_ancestry(declaration, ctx)
        {
            return Some(format!(
                "native Throwable.initCause cannot classify current SOURCE cause-domain ancestry for {}; implementation repair required before selecting virtual text projection",
                declaration.name
            ));
        }
    }
    let native_domain = if source_domain.is_none() && native_owner(cause_ty, env, ctx) {
        let Some(binary) = crate::stdlib::jdk_exception_binary_name(owner) else {
            return Some(format!(
                "native Throwable.initCause requires an exact native cause-domain type for {owner}; implementation repair required before selecting virtual text projection"
            ));
        };
        Some(binary)
    } else {
        None
    };
    for proof in &ctx
        .signatures
        .native_contract_inventory()
        .source_throwable_owners
    {
        let source_ty = JavaType::Named {
            name: proof.owner().into(),
            args: vec![],
        };
        // Replay the original TYPE/current emission lease rather than trusting
        // an old inventory entry or a class name ending in Exception.
        if !source_throwable::authenticated(&source_ty, ctx) {
            return Some(format!(
                "native Throwable.initCause requires a current SOURCE cause-domain ancestry proof for {}; implementation repair required before selecting virtual text projection",
                proof.owner()
            ));
        }
        let relevant = match (source_domain, native_domain) {
            (Some(source), _) => proof.owners().any(|candidate| candidate == source),
            (_, Some(native)) => {
                crate::stdlib::is_known_java_subtype(proof.native_binary_name(), native)
            }
            _ => {
                return Some(format!(
                    "native Throwable.initCause requires a proven cause-domain type for {owner}; implementation repair required before selecting virtual text projection"
                ));
            }
        };
        if !relevant {
            continue;
        }
        let Some(declaration) = find_context_type_decl_by_erased_name(ctx, proof.owner()) else {
            return Some(format!(
                "native Throwable.initCause requires current SOURCE cause declaration {}; implementation repair required before selecting virtual text projection",
                proof.owner()
            ));
        };
        // An abstract Java class cannot itself be the runtime allocation. Its
        // original getter declarations are still checked while preparing each
        // relevant concrete descendant's complete ancestor chain.
        if declaration.modifiers.contains(&Modifier::Abstract) {
            continue;
        }
        match source_throwable_virtual_text::prepare_current_contract(declaration, ctx) {
            Ok(Some(_contract)) => {
                // Current-contract dependency: lower_type must finalize the
                // actual companion inventory and emit this owner's dispatcher
                // before publishing its checked original-owner From export.
            }
            Ok(None) => {
                return Some(format!(
                    "native Throwable.initCause has no authenticated SOURCE virtual text contract for {}; implementation repair required",
                    proof.owner()
                ));
            }
            Err(reason) => {
                return Some(format!(
                    "native Throwable.initCause requires a current SOURCE virtual text contract for {}: {reason}; implementation repair required",
                    proof.owner()
                ));
            }
        }
    }
    None
}

pub(super) fn produced_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let plan = plan(expr, env, ctx)?;
    let Expr::Call { args, .. } = expr else {
        return None;
    };
    if cause_virtual_text_gap(&plan, &args[0], env, ctx).is_some() {
        return None;
    }
    Some(plan.produced)
}

/// Capture the Java reference into an optional owning native envelope. SOURCE
/// conversions export the existing Rc/Arc owner, never the embedded base alone.
pub(super) fn capture(
    expr: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if !capture_supported(expr, actual, env, ctx) {
        return None;
    }
    if matches!(expr, Expr::Literal(Literal::Null)) {
        return Some(RustExpr::Var("None".into()));
    }
    let source =
        source_throwable::authenticated(crate::types::without_nullable(&actual.java_ty), ctx);
    if !source && !native_owner(&actual.java_ty, env, ctx) {
        return None;
    }
    if source
        && source_throwable::recovery_shape(crate::types::without_nullable(&actual.java_ty), ctx)
            .is_none()
    {
        return None;
    }
    if matches!(expr, Expr::This | Expr::Super) && source {
        let handle = ctx.current_self_handle?;
        return Some(option_some_projection(source_exception_into_runtime(
            force_shared_borrow_projection(RustExpr::Var(handle.into())),
        )));
    }
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    // SOURCE capture owns the canonical reference, including when its producer
    // is a fresh constructor whose successful Rust payload is still bare.
    // The ordinary storage boundary completes Constructor()? before creating
    // its Rc/Arc; it also leaves an existing header (or an already owning
    // constructor) intact. An argument slot alone does not materialize that
    // storage and cannot justify exporting a borrowed SOURCE payload.
    let slot = if source {
        Slot::Assignment(owned)
    } else {
        argument_slot(owned)
    };
    let value = lower_expr_for_slot_with_refinements(expr, env, slot, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let convert = |value| source_exception_into_runtime(value);
    Some(if actual.optional_element_type().is_some() {
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]),
            "map",
            vec![single_untyped_closure_expr(
                "__java_init_cause_item",
                convert(RustExpr::Var("__java_init_cause_item".into())),
            )],
        )
    } else {
        option_some_projection(convert(force_shared_borrow_projection(value)))
    })
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let plan = plan(expr, env, ctx)?;
    let Expr::Call { args, .. } = expr else {
        return None;
    };
    if let Some(message) = cause_virtual_text_gap(&plan, &args[0], env, ctx) {
        // A selected implementation gap must not fall through to a generic
        // method call or become an invented original Java exception. This
        // uninhabited macro carries no successful physical producer value.
        return Some((
            crate::unsupported::compile_error_expr(&message),
            plan.produced,
        ));
    }
    // Keep diagnostics tied to the original operation, before either capture
    // replaces the receiver with an owning synthetic temporary.
    let diagnostic = source_parameter_null_diagnostic(expr, env, ctx).or_else(|| {
        let Expr::Var(name, _) = &plan.receiver else {
            return None;
        };
        ctx.null_diagnostic
            .filter(|diagnostic| {
                env.binding_access_name(name).unwrap_or(name) == diagnostic.rust_name
            })
            .cloned()
    });
    let message = diagnostic
        .as_ref()
        .map(|diagnostic| diagnostic.message.as_str())
        .unwrap_or("Java null receiver");
    let receiver_value = capture(&plan.receiver, &plan.receiver_shape, env, ctx, refinements)?;
    let cause = capture(&args[0], &plan.cause_shape, env, ctx, refinements)?;
    let receiver_name = env.fresh_local_name("__java_init_cause_receiver");
    let cause_name = env.fresh_local_name("__java_init_cause_argument");
    let receiver = apply_result_value_policy_from_ctx(
        receiver_method_call_projection_exact(
            RustExpr::Var(receiver_name.clone()),
            "ok_or_else",
            vec![RustExpr::Closure {
                is_move: false,
                params: vec![],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(
                    crate::exception_lowering::new_exception_expr(
                        "NullPointerException",
                        rust_string_literal_projection(message),
                    ),
                )),
            }],
        ),
        ctx,
    );
    // Capture receiver, then argument, THEN dereference receiver. In particular
    // null.initCause(throwingArgument()) must complete the argument first.
    let checked = receiver_method_call_projection_exact(
        receiver,
        "init_cause_result",
        vec![RustExpr::Var(cause_name.clone())],
    );
    let value = RustExpr::Block {
        stmts: vec![
            ordered_assignment_let_stmt(&receiver_name, receiver_value),
            ordered_assignment_let_stmt(&cause_name, cause),
        ],
        tail: Some(Box::new(apply_result_value_policy_from_ctx(checked, ctx))),
    };
    Some((
        RustExpr::shaped_as(
            RustExprShape::ResultPropagated,
            Some(plan.produced.clone()),
            value,
        ),
        plan.produced,
    ))
}

#[cfg(test)]
#[path = "lower_native_throwable_init_cause_tests.rs"]
mod contracts;
