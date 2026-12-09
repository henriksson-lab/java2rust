//! Exact original builtin coder factories and root operations, including
//! retained SOURCE receivers. Export authority comes from the SOURCE adapter.
use super::*;
use crate::native_charset_coder_provider::{self as provider, Kind, Operation};
use crate::original_java_authority::{
    InvocationMode, OriginalExecutableContext, PreparedOriginalMethodSelection, ReceiverRole,
};
#[cfg(test)]
#[path = "lower_native_charset_coder_contracts.rs"]
mod contracts;
pub(super) fn context(expr: &Expr, owner: &TypeDecl, ctx: LowerCtx<'_>) -> Option<OriginalExecutableContext> {
    let same_body = |a: &Option<Block>, b: &Option<Block>| match (a, b) {
        (Some(a), Some(b)) => crate::original_java_authority::exact_block_image(a, b),
        (None, None) => true,
        _ => false,
    };
    let mut actual = false;
    crate::semantic_analysis::walk_type_exprs(owner, &mut |e| {
        actual |= std::ptr::eq(e, expr);
    });
    if !actual {
        return None;
    }
    if let Some((field_owner, field)) = ctx.current_field_initializer {
        if !std::ptr::eq(field_owner, owner)
            || !current_field_initializer_origin_is_valid(field_owner, field, ctx)
        {
            return None;
        }
        let selected = match expr {
            Expr::Call { origin, .. } => origin.original_site()?.executable_context(),
            Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => {
                origin.field_selection_site()?.executable_context()
            }
            _ => return None,
        };
        let OriginalExecutableContext::FieldInitializer {
            field: selected_field,
            ..
        } = selected
        else {
            return None;
        };
        return (field.original_type_use.as_ref()?.declaration() == selected_field)
            .then(|| selected.clone());
    }
    if let Some(init) = ctx.current_initializer_type_scope {
        if !std::ptr::eq(init.owner,owner)||!owner.members.iter().any(|m|matches!(m,Member::InstanceInitializer(i) if std::ptr::eq(i.analysis_frame(),init.frame)))
            ||ctx.current_method_decl.is_none_or(|m|m!=init.frame||!same_body(&m.body,&init.frame.body)){return None;}
        let proof = init.proof?;
        return match expr {
            Expr::Call { .. } => proof.method_call_context(expr),
            _ => proof.field_selection_context(expr),
        };
    }
    if let Some(m) = ctx.current_method_decl {
        if !owner.members.iter().any(
            |a| matches!(a,Member::Method(actual) if actual==m&&same_body(&actual.body,&m.body)),
        ) {
            return None;
        }
        return m
            .original_type_context
            .as_ref()?
            .named_declaration_at(m.span, "method_declaration")
            .cloned()
            .map(OriginalExecutableContext::NamedCallable);
    }
    let c = ctx.current_constructor_decl?;
    if !owner.members.iter().any(
        |a| matches!(a,Member::Constructor(actual) if actual==c&&same_body(&actual.body,&c.body)),
    ) {
        return None;
    }
    c.original_type_context
        .as_ref()?
        .named_declaration_at(c.span, "constructor_declaration")
        .cloned()
        .map(OriginalExecutableContext::NamedCallable)
}
struct Plan<'a> {
    kind: Kind,
    operation: Option<Operation>,
    receiver: Option<&'a Expr>,
    actual: RustSlotShape,
    source_receiver: bool,
    factory: Option<BuiltinFactory<'a>>,
}

struct BuiltinFactory<'a> {
    profile: &'static str,
    value_qualifier: Option<&'a Expr>,
}

fn factory_kind(name: &str) -> Option<Kind> {
    match name {
        "newEncoder" | "new_encoder" => Some(Kind::Encoder),
        "newDecoder" | "new_decoder" => Some(Kind::Decoder),
        _ => None,
    }
}
fn factory_current(kind: Kind, facts: &FactSet) -> bool {
    let name = if kind == Kind::Encoder {
        "newEncoder"
    } else {
        "newDecoder"
    };
    if !crate::native_operation_backend::default_member(
        "java.nio.charset.Charset",
        name,
        0,
        &[],
        facts,
    ) {
        return false;
    }
    let Some(abi) = facts.facade_abi_for_external_call("java.nio.charset.Charset", name, 0, &[])
    else {
        return false;
    };
    abi.provenance == crate::facts::FactProvenance::BuiltinExternalModel
        && abi.key.owner_type() == "java.nio.charset.Charset"
        && abi.key.kind() == crate::facts::CallableKind::Method
        && abi.key.staticness() == crate::facts::Staticness::Instance
        && abi.key.arity() == 0
        && abi.key.member_name() == name
        && abi.borrow_source.is_none()
        && abi.borrowed_return_recovery.is_none()
        && abi.receiver == crate::facts::ReceiverAbi::BorrowedSelf
        && abi.args.is_empty()
        && abi.return_slot == crate::facts::FacadeSlot::Owned
        && abi.result == crate::facts::ResultAbi::ResultWrapped
        && abi.rust_path
            == if kind == Kind::Encoder {
                "java_builtin_charset_new_encoder"
            } else {
                "java_builtin_charset_new_decoder"
            }
}
fn produced(plan: &Plan<'_>, facts: &FactSet, sync_factory: bool) -> Option<RustSlotShape> {
    let op = plan.operation;
    let mut shape = RustSlotShape::for_storage(
        op.map(|op| op.returned())
            .unwrap_or_else(|| plan.kind.java_type()),
    );
    if op.is_some_and(|op| op.nullable) {
        shape.java_ty = crate::types::nullable_java_type(shape.java_ty);
    }
    if let Some(op) = op {
        shape.native_allocation =
            provider::operation_result_allocation(plan.kind, op, plan.actual.native_allocation);
    }
    if op.is_none() {
        shape.native_allocation =
            crate::storage_strategy::StoragePlacement::new(false, false, sync_factory);
    }
    if op.is_some_and(|op| matches!(op.java, "charset" | "detectedCharset")) {
        shape.view = ViewShape::NativeCharsetReference(Box::new(
            provider::CharsetReferenceWitness::selected(facts)?,
        ));
    }
    if op.is_some_and(|op| op.java == "replacement" && plan.kind == Kind::Encoder) {
        shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
    }
    Some(shape)
}

fn original_class_instance(
    method: &PreparedOriginalMethodSelection,
    receiver_role: ReceiverRole,
) -> bool {
    method.target_origin() == "CLASS"
        && method.target_module() == "java.base"
        && method.target_source_owner().is_none()
        && method.target_source_declaration().is_none()
        && method.invocation_mode() == InvocationMode::Virtual
        && method.receiver_role() == receiver_role
        && !method.declared_varargs()
        && method
            .modifiers()
            .iter()
            .any(|modifier| modifier == "PUBLIC")
}

// Planning only. Exact emission-frame and physical-header checks run
// independently before the selected operation can execute.
pub(super) fn current_receiver_needs_owner(
    expr: &Expr,
    owner: &TypeDecl,
    ctx: LowerCtx<'_>,
) -> bool {
    let Expr::Call {
        receiver,
        origin,
        args,
        type_args,
        ..
    } = expr
    else {
        return false;
    };
    let receiver_role = match receiver.as_deref() {
        None => ReceiverRole::None,
        Some(Expr::This) => ReceiverRole::Expression,
        _ => return false,
    };
    let Some(names) = owner.source_names.as_ref() else {
        return false;
    };
    if !type_args.is_empty() || ctx.representations.world_plan().is_jvm() {
        return false;
    }
    let Some(kind) = ctx
        .facts
        .native_charset_base_layouts
        .lookup_coder(owner, ctx.facts)
        .and_then(|layout| layout.coder_kind())
    else {
        return false;
    };
    let original = ctx
        .prepared_original_types
        .and_then(|prepared| prepared.method_selections())
        .and_then(|selections| {
            let site = origin.original_site()?;
            selections.selection_for_call_snapshot(site).ok().flatten()
        });
    original.is_some_and(|method| {
        original_class_instance(method, receiver_role)
            && names.binary == method.caller_binary_owner()
            && method.target_binary_owner() == kind.owner()
            && kind
                .operation(method.java_name(), method.declared_erasure_descriptor())
                .is_some_and(|operation| args.len() == operation.params().len())
    })
}

fn selection<'a>(
    expr: &'a Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<Result<Plan<'a>, String>> {
    let Expr::Call {
        receiver,
        name,
        args,
        origin,
        type_args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let candidate = factory_kind(name).is_some()
        || Kind::ALL.into_iter().any(|kind| {
            kind.operations().iter().any(|op| {
                crate::parser::to_snake_case(op.java) == crate::parser::to_snake_case(name)
            })
        });
    if !candidate || ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let original = ctx
        .prepared_original_types
        .and_then(|p| p.method_selections())
        .and_then(|p| {
            origin
                .original_site()
                .and_then(|site| p.selection_for_call_snapshot(site).ok().flatten())
        });
    if original.is_some_and(|s| {
        s.target_origin() != "CLASS"
            || s.target_module() != "java.base"
            || s.target_source_owner().is_some()
            || s.target_source_declaration().is_some()
    }) {
        return None;
    }
    let receiver = receiver.as_deref();
    let selected_kind = original.and_then(|s| {
        if s.target_binary_owner() == "java.nio.charset.Charset" {
            factory_kind(s.java_name())
        } else {
            provider::kind(s.target_binary_owner())
        }
    });
    if receiver.is_none() && selected_kind.is_none() {
        return None;
    }
    let actual = match receiver {
        None | Some(Expr::This) => crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            current_self_java_type(ctx)?,
        ),
        Some(receiver) => physical_call_value_shape(receiver, env, ctx),
    };
    let kind = selected_kind
        .or_else(|| {
            provider::selected_in_env(&actual.java_ty, env.type_env(), ctx.facts).map(|p| p.kind())
        })
        .or_else(|| {
            let JavaType::Named { name: logical, .. } =
                crate::types::without_nullable(&actual.java_ty)
            else {
                return None;
            };
            (matches!(logical.as_str(), "Charset" | "java.nio.charset.Charset")
                && crate::native_charset_original_provider::selected(logical, ctx.facts).is_some())
            .then(|| factory_kind(name))
            .flatten()
        })?;
    if provider::selected(kind.owner(), ctx.facts).is_none() {
        return None;
    }
    if factory_kind(name).is_some() && !factory_current(kind, ctx.facts) {
        return None;
    }
    Some((|| {
        let prepared = ctx
            .prepared_original_types
            .ok_or("native coder operation requires owned original METHOD selection")?;
        let lexical = ctx
            .inherited_method_declaring_type
            .map(|t| t.name.as_str())
            .or(ctx.current_type)
            .ok_or("native coder operation lacks actual lexical owner")?;
        let owner = find_context_type_decl_by_erased_name(ctx, lexical)
            .ok_or("native coder operation lacks actual SOURCE owner")?;
        let emitting = context(expr, owner, ctx)
            .ok_or("native coder operation differs from current emitting frame")?;
        for program in [ctx.program, ctx.support_local_type_program] {
            let Some(scope) = prepared
                .constructor_body_scope(program)
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            let Some(current) = scope
                .method_selection(owner, expr)
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            let s = current.original_selection();
            let receiver_role = if receiver.is_some() {
                ReceiverRole::Expression
            } else {
                ReceiverRole::None
            };
            if origin
                .original_site()
                .is_none_or(|site| site.executable_context() != &emitting)
                || !type_args.is_empty()
                || !original_class_instance(s, receiver_role)
                || (receiver.is_none()
                    && owner
                        .source_names
                        .as_ref()
                        .is_none_or(|names| names.binary != s.caller_binary_owner()))
            {
                return Err(
                    "native coder operation differs from exact original instance METHOD".into(),
                );
            }
            if let Some(factory) = factory_kind(s.java_name()) {
                let receiver = receiver
                    .ok_or("builtin coder factory needs its exact explicit Charset receiver")?;
                let descriptor = if factory == Kind::Encoder {
                    "()Ljava/nio/charset/CharsetEncoder;"
                } else {
                    "()Ljava/nio/charset/CharsetDecoder;"
                };
                if s.target_binary_owner() != "java.nio.charset.Charset"
                    || s.declared_erasure_descriptor() != descriptor
                    || s.instantiated_descriptor() != descriptor
                    || s.invocation_result_descriptor() != &descriptor[2..]
                    || !args.is_empty()
                    || !factory_current(factory, ctx.facts)
                {
                    return Err(
                        "native coder factory differs from exact original Charset method".into(),
                    );
                }
                let ViewShape::NativeCharsetBuiltin(witness) = &actual.view else {
                    return Err("native incremental coder factory requires a certified standard or default Charset producer".into());
                };
                if actual.dispatch != DispatchShape::Concrete
                    || actual.optional_element_type().is_some()
                    || actual.native_allocation.shared()
                    || emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                        &actual,
                        ctx.facts,
                        ctx.representations,
                    )) != "JavaNioCharsetCharset"
                {
                    return Err(
                        "native coder factory lost its actual builtin descriptor carrier".into(),
                    );
                }
                if resolved.as_ref().is_some_and(|r| {
                    !r.invocation_is_consistent()
                        || r.kind != CallKind::Instance
                        || !r.arg_target_types.is_empty()
                        || r.rust_name != crate::parser::to_snake_case(s.java_name())
                        || provider::kind(match crate::types::without_nullable(&r.return_type) {
                            JavaType::Named { name, args } if args.is_empty() => name,
                            _ => "",
                        }) != Some(factory)
                        || !matches!(
                            r.declaring_type.as_str(),
                            "Charset" | "java.nio.charset.Charset"
                        )
                }) {
                    return Err(
                        "native coder factory has inconsistent resolved method metadata".into(),
                    );
                }
                let factory_plan = if let Some(standard) = witness.standard_constant_name(ctx.facts) {
                    let field = scope
                        .field_selection_in_context(owner, &emitting, receiver)
                        .map_err(|error| error.to_string())?
                        .ok_or("standard coder factory requires its actual direct FIELD producer")?;
                    let field_witness =
                        crate::native_charset_builtin_producer::BuiltinProducerWitness::from_field(
                            &field, ctx.facts,
                        )
                        .ok_or("standard coder factory FIELD producer changed")?;
                    if &field_witness != witness.as_ref() {
                        return Err("standard coder factory receipt differs from receiver".into());
                    }
                    let value_qualifier = if field.original_selection().receiver_role()
                        == crate::original_java_authority::FieldReceiverRole::Value
                    {
                        let Expr::FieldAccess(prefix, _, _) = receiver else {
                            return Err("standard coder VALUE field lacks its actual qualifier".into());
                        };
                        Some(prefix.as_ref())
                    } else {
                        None
                    };
                    let profile = match standard {
                        "US_ASCII" => "UsAscii",
                        "ISO_8859_1" => "Iso8859_1",
                        "UTF_8" => "Utf8",
                        "UTF_16" => "Utf16",
                        "UTF_16BE" => "Utf16Be",
                        "UTF_16LE" => "Utf16Le",
                        _ => unreachable!("sealed StandardCharsets producer"),
                    };
                    BuiltinFactory { profile, value_qualifier }
                } else if witness.is_default_charset_method(ctx.facts) {
                    let method = scope
                        .method_selection(owner, receiver)
                        .map_err(|error| error.to_string())?
                        .ok_or("default coder factory requires its actual direct METHOD producer")?;
                    let selected = method.original_selection();
                    let method_witness =
                        crate::native_charset_builtin_producer::BuiltinProducerWitness::from_method(
                            &method, ctx.facts,
                        )
                        .ok_or("default coder factory METHOD producer changed")?;
                    if selected.context() != &emitting || &method_witness != witness.as_ref() {
                        return Err("default coder factory receipt differs from receiver".into());
                    }
                    let value_qualifier = if selected.receiver_role() == ReceiverRole::Expression {
                        let Expr::Call { receiver: Some(prefix), .. } = receiver else {
                            return Err("defaultCharset VALUE call lacks its actual qualifier".into());
                        };
                        Some(prefix.as_ref())
                    } else {
                        None
                    };
                    // JavaNioCharsetCharset::default_charset is the UTF-8
                    // descriptor in the native process profile.
                    BuiltinFactory { profile: "Utf8", value_qualifier }
                } else {
                    return Err("native incremental coder factory has no selected profile for this Charset producer".into());
                };
                return Ok(Plan {
                    kind: factory,
                    operation: None,
                    receiver: Some(receiver),
                    actual: actual.clone(),
                    source_receiver: false,
                    factory: Some(factory_plan),
                });
            }
            if s.target_binary_owner() != kind.owner() {
                return Err("native coder accessor original owner changed".into());
            }
            let op = kind
                .operation(s.java_name(), s.declared_erasure_descriptor())
                .ok_or("native coder method has no implemented native operation")?;
            if s.instantiated_descriptor() != op.descriptor
                || s.invocation_result_descriptor() != op.descriptor.split(')').nth(1).unwrap()
                || args.len() != op.params().len()
                || resolved.as_ref().is_some_and(|r| {
                    !r.invocation_is_consistent()
                        || r.kind != CallKind::Instance
                        || provider::kind(&r.declaring_type) != Some(kind)
                        || r.rust_name != crate::parser::to_snake_case(op.java)
                        || r.arg_target_types != op.params()
                })
            {
                return Err("native coder method differs from exact typed operation schema".into());
            }
            let typed_root = receiver.is_some()
                && provider::selected_in_env(&actual.java_ty, env.type_env(), ctx.facts)
                    .is_some_and(|p| p.kind() == kind)
                && provider::slot_rust_type(&actual, ctx.facts)
                    .is_some_and(|ty| !emit::emit_type(&ty).contains("compile_error!"));
            let root = if typed_root {
                actual.clone()
            } else {
                native_charset_source_coder::root_receiver_shape(&actual, kind, ctx)
                    .ok_or("native coder receiver lacks its actual current owning header")?
            };
            return Ok(Plan {
                kind,
                operation: Some(op),
                receiver,
                actual: root,
                source_receiver: !typed_root,
                factory: None,
            });
        }
        Err("native coder operation has no actual current original METHOD frame".into())
    })())
}
pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let plan = selection(expr, env, ctx)?.ok()?;
    produced(&plan, ctx.facts, false)
}
pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    lower_impl(expr, env, ctx, refinements, false)
}
pub(super) fn lower_for_slot(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
    target: &RustSlotShape,
) -> Option<(RustExpr, RustSlotShape)> {
    lower_impl(expr, env, ctx, refinements, target.native_allocation.sync())
}
/// Retain a selected native buffer/array header before later argument effects.
/// This does not publish Object membership or admit a SOURCE Clone as identity.
fn retained_argument(
    arg: &Expr,
    formal: &JavaType,
    target: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let actual = refine_equality_operand_shape(
        arg,
        physical_call_value_shape(arg, env, ctx),
        env,
        ctx,
        refinements,
    );
    if actual.view != ViewShape::Native
        || actual.dispatch != DispatchShape::Concrete
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.paths().next().is_some()
    {
        return None;
    }
    let header = match formal {
        JavaType::Named { name, args }
            if args.is_empty()
                && matches!(name.as_str(), "java.nio.ByteBuffer" | "java.nio.CharBuffer") =>
        {
            let selected = |ty: &JavaType| -> Option<&'static str> {
                let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
                    return None;
                };
                let prefix = name.split('.').next()?;
                if !args.is_empty()
                    || env.type_env().is_type_parameter_name(name)
                    || env.type_env().is_type_parameter_name(prefix)
                    || env.type_env().local_type_prefix_blocks(prefix)
                    || crate::call_plan::java_type_owner_is_parsed_source(
                        name,
                        env.type_env(),
                        ctx.facts,
                    )
                {
                    return None;
                }
                let scope = env.type_env().scoped_type_prefix_bindings();
                if name.contains('.') && scope.is_some_and(|s| s.get(prefix).is_some()) {
                    return None;
                }
                let binding = scope.and_then(|s| s.get(name));
                if binding.is_some_and(|owner| owner.is_none()) {
                    return None;
                }
                let owner = env
                    .type_env()
                    .static_type_alias(name)
                    .or_else(|| binding.flatten())
                    .unwrap_or(name);
                if binding.is_some_and(|entry| entry.as_deref() != Some(owner)) {
                    return None;
                }
                let canonical = match owner {
                    "ByteBuffer" | "java.nio.ByteBuffer" => "java.nio.ByteBuffer",
                    "CharBuffer" | "java.nio.CharBuffer" => "java.nio.CharBuffer",
                    _ => return None,
                };
                crate::native_operation_backend::default_owner(canonical, ctx.facts)
                    .then_some(canonical)
            };
            if selected(&actual.java_ty) != Some(name.as_str())
                || selected(actual.nominal_java_type()) != Some(name.as_str())
            {
                return None;
            }
            RustType::Named(
                if name == "java.nio.ByteBuffer" {
                    "JavaNioByteBuffer"
                } else {
                    "CharBuffer"
                }
                .into(),
            )
        }
        JavaType::Array(element)
            if element.as_ref() == &JavaType::Primitive(PrimitiveType::Byte)
                && crate::types::without_nullable(&actual.java_ty) == formal
                && crate::types::without_nullable(actual.nominal_java_type()) == formal
                && actual.native_allocation
                    == crate::storage_strategy::StoragePlacement::new(true, true, true) =>
        {
            RustType::Generic {
                base: "std::sync::Arc".into(),
                args: vec![RustType::Generic {
                    base: "std::sync::Mutex".into(),
                    args: vec![RustType::Vec(Box::new(RustType::I8))],
                }],
            }
        }
        _ => return None,
    };
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let owned_type = if actual.optional_element_type().is_some() {
        RustType::Option(Box::new(header.clone()))
    } else {
        header.clone()
    };
    if rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations)
        != owned_type
    {
        return None;
    }
    let physical =
        rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, ctx.representations);
    let value = lower_expr_with_refinements(arg, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, arg, env, ctx);
    let completion = if crate::coercion::expr_is_result_propagated(&value) {
        Some(RustExprShape::ResultPropagated)
    } else if crate::coercion::rust_expr_is_result_panic_recovered(&value) {
        Some(RustExprShape::ResultPanicRecovered)
    } else {
        None
    };
    let copy = if physical == owned_type {
        function_call_projection(
            RustExpr::raw_leaf(format!(
                "<{} as std::clone::Clone>::clone",
                emit::emit_type(&owned_type)
            )),
            vec![force_shared_borrow_projection(value)],
        )
    } else if matches!(&physical,RustType::Ref{inner,..}if inner.as_ref()==&owned_type) {
        function_call_projection(
            RustExpr::raw_leaf(format!(
                "<{} as std::clone::Clone>::clone",
                emit::emit_type(&owned_type)
            )),
            vec![value],
        )
    } else if actual.optional_element_type().is_some()
        && matches!(&physical,RustType::Option(inner)if matches!(inner.as_ref(),RustType::Ref{inner,..}if inner.as_ref()==&header))
    {
        let name = env.fresh_local_name("__java_coder_header_loan");
        let loan = RustExpr::Unary {
            op: "&".into(),
            expr: Box::new(RustExpr::Unary {
                op: "*".into(),
                expr: Box::new(RustExpr::Unary {
                    op: "*".into(),
                    expr: Box::new(RustExpr::Var(name.clone())),
                }),
            }),
        };
        let copy = function_call_projection(
            RustExpr::raw_leaf(format!(
                "<{} as std::clone::Clone>::clone",
                emit::emit_type(&header)
            )),
            vec![loan],
        );
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]),
            "map",
            vec![RustExpr::Closure {
                is_move: false,
                params: vec![RustClosureParam {
                    pattern: name,
                    ty: None,
                }],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(copy)),
            }],
        )
    } else {
        return None;
    };
    let copy = if let Some(completion) = completion {
        RustExpr::shaped(completion, copy)
    } else {
        copy
    };
    let adapted = apply_expr_to_slot_via_plan(
        RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(owned.clone()), copy),
        owned,
        &Slot::Argument(target.clone()),
        ctx.facts,
    );
    // Optional wrapping is a completed header conversion, not a second Java
    // call result. Keep the actual checked producer's completion visible.
    Some(if let Some(completion) = completion {
        RustExpr::shaped_as(completion, Some(target.clone()), adapted)
    } else {
        adapted
    })
}
fn lower_impl(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
    sync: bool,
) -> Option<(RustExpr, RustSlotShape)> {
    let selected = selection(expr, env, ctx)?;
    let plan = match selected {
        Ok(plan) => plan,
        Err(error) => {
            return Some((
                crate::unsupported::compile_error_expr(&error),
                RustSlotShape::for_storage(crate::types::infer_expr_type(expr, env.type_env())),
            ));
        }
    };
    let result_shape = produced(&plan, ctx.facts, sync)?;
    let mut stmts = vec![];
    if let Some(factory) = &plan.factory {
        // Java evaluates a VALUE qualifier of a static member, without
        // dereferencing it. Preserve its effects before creating the coder.
        if let Some(prefix) = factory.value_qualifier {
            let value = lower_expr_with_refinements(prefix, env, ctx, refinements);
            let value = apply_result_propagation_policy_from_ctx(value, prefix, env, ctx);
            stmts.push(ordered_assignment_let_stmt(
                &env.fresh_local_name("__java_builtin_charset_qualifier"),
                value,
            ));
        }
        let function = match (plan.kind, sync) {
            (Kind::Encoder, false) => "java_builtin_charset_new_encoder",
            (Kind::Encoder, true) => "java_builtin_charset_new_sync_encoder",
            (Kind::Decoder, false) => "java_builtin_charset_new_decoder",
            (Kind::Decoder, true) => "java_builtin_charset_new_sync_decoder",
        };
        let value = function_call_projection(
            RustExpr::path([function]),
            vec![RustExpr::path(["JavaBuiltinCoderProfile", factory.profile])],
        );
        return Some((
            RustExpr::shaped_as(
                if ctx.result_propagation_mode == ResultPropagationMode::Propagate {
                    RustExprShape::ResultPropagated
                } else {
                    RustExprShape::ResultPanicRecovered
                },
                Some(result_shape.clone()),
                RustExpr::Block {
                    stmts,
                    tail: Some(Box::new(apply_result_value_policy_from_ctx(value, ctx))),
                },
            ),
            result_shape,
        ));
    }
    let op = plan.operation?;
    let implicit_receiver = Expr::This;
    let original_receiver = plan.receiver.unwrap_or(&implicit_receiver);
    let receiver = if plan.source_receiver {
        native_charset_source_coder::lower_for_slot(
            original_receiver,
            env,
            ctx,
            refinements,
            &plan.actual,
        )
    } else {
        native_file::materialize_receiver(original_receiver, &plan.actual, env, ctx, refinements)
    };
    let (receiver, receiver_shape) = receiver.unwrap_or_else(|| {
        (
            crate::unsupported::compile_error_expr(
                "native coder receiver could not materialize its complete original header",
            ),
            plan.actual.clone(),
        )
    });
    let mut naming = env.clone();
    let receiver_name = naming.fresh_local_name("__java_coder_receiver");
    naming.insert_local_shape(receiver_name.clone(), receiver_shape.clone());
    stmts.push(ordered_assignment_let_stmt(&receiver_name, receiver));
    let Expr::Call { args, .. } = expr else {
        unreachable!()
    };
    let mut arguments = vec![];
    for (index, (arg, ty)) in args.iter().zip(op.params()).enumerate() {
        let mut target = RustSlotShape::for_storage(if matches!(ty, JavaType::Primitive(_)) {
            ty.clone()
        } else {
            crate::types::nullable_java_type(ty.clone())
        });
        let borrow = match &ty {
            JavaType::Array(_) => true,
            JavaType::Named { name, .. } => matches!(
                name.as_str(),
                "java.nio.CharBuffer" | "java.nio.ByteBuffer" | "java.lang.CharSequence"
            ),
            _ => false,
        };
        if matches!(&ty, JavaType::Array(_)) {
            target.native_allocation =
                crate::storage_strategy::StoragePlacement::new(true, true, true);
        }
        let value =
            retained_argument(arg, &ty, &target, env, ctx, refinements).unwrap_or_else(|| {
                lower_expr_for_slot_with_refinements(
                    arg,
                    env,
                    Slot::Argument(target.clone()),
                    ctx,
                    refinements,
                )
            });
        let value = apply_result_propagation_policy_from_ctx(value, arg, env, ctx);
        let name = naming.fresh_local_name(&format!("__java_coder_argument_{index}"));
        // A generic sequence-input ABI cannot infer its concrete operation
        // view from None. Retain the selected slot even for a null value.
        let annotation = matches!(&ty, JavaType::Named { name, .. }
            if name == "java.lang.CharSequence")
        .then(|| {
            rust_type_for_slot_with_facts_and_representations(
                &target,
                ctx.facts,
                ctx.representations,
            )
        });
        naming.insert_local_shape(name.clone(), target);
        stmts.push(RustStmt::Let {
            mutable: false,
            name: name.clone(),
            ty: annotation,
            value: Some(value),
        });
        let mut value = RustExpr::Var(name);
        if borrow {
            value = receiver_method_call_projection_exact(value, "as_ref", vec![]);
        }
        arguments.push(value);
    }
    let receiver = RustExpr::Var(receiver_name);
    let receiver = if receiver_shape.optional_element_type().is_some() {
        let check = receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(receiver, "as_ref", vec![]),
            "ok_or_else",
            vec![RustExpr::Closure {
                is_move: false,
                params: vec![],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(
                    crate::exception_lowering::new_exception_expr(
                        "NullPointerException",
                        rust_string_literal_projection("Java null receiver"),
                    ),
                )),
            }],
        );
        apply_result_value_policy_from_ctx(check, ctx)
    } else {
        receiver
    };
    let value = receiver_method_call_projection_exact(receiver, op.rust, arguments);
    let value = if op.checked {
        apply_result_value_policy_from_ctx(value, ctx)
    } else {
        value
    };
    Some((
        RustExpr::shaped_as(
            if op.checked {
                if ctx.result_propagation_mode == ResultPropagationMode::Propagate {
                    RustExprShape::ResultPropagated
                } else {
                    RustExprShape::ResultPanicRecovered
                }
            } else {
                RustExprShape::PlainValue
            },
            Some(result_shape.clone()),
            RustExpr::Block {
                stmts,
                tail: Some(Box::new(value)),
            },
        ),
        result_shape,
    ))
}
