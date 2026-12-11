//! Reference operators consume retained physical headers, independently of Java T.
//! Every read completes and releases its field loan before the next Java read.
use super::*;

#[derive(Clone)]
enum Retain {
    Header {
        owned: RustSlotShape,
        header: RustType,
        text: bool,
        native_spliterator: bool,
        native_iterator: bool,
    },
    Producer {
        actual: RustSlotShape,
        method: String,
    },
    Legacy {
        loan: RustSlotShape,
    },
    NativeStreamOperation {
        actual: RustSlotShape,
    },
}

fn native_spliterator_identity_header(
    actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx,
) -> Option<RustType> {
    native_spliterator::retained_header(actual, env, ctx)
}

/// A checked primitive-array cast publishes an owning typed header. Its Java
/// class and the current packet policy must both agree with the physical ABI;
/// an arbitrary Vec/Arc spelling is not an allocation-identity capability.
fn canonical_primitive_array_identity_header(
    actual: &RustSlotShape, ctx: LowerCtx,
) -> Option<RustType> {
    if ctx.representations.world_plan().is_jvm()
        || actual.view != ViewShape::Native
        || actual.dispatch != DispatchShape::Concrete
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.paths().next().is_some()
    { return None; }
    let ty = crate::types::without_nullable(&actual.java_ty);
    let JavaType::Array(element) = ty else { return None; };
    if !matches!(element.as_ref(), JavaType::Primitive(_))
        || crate::types::without_nullable(actual.nominal_java_type()) != ty
    { return None; }
    let placement = ctx.representations.canonical_native_primitive_array_allocation(ty)?;
    if placement != crate::storage_strategy::StoragePlacement::new(true, true, true)
        || actual.native_allocation != placement
    { return None; }
    let expected = RustType::Generic {
        base: "std::sync::Arc".into(),
        args: vec![RustType::Generic {
            base: "std::sync::Mutex".into(),
            args: vec![RustType::Vec(Box::new(rust_type_for_java_type_with_facts(element, ctx.facts)))],
        }],
    };
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let physical = rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations);
    let physical = match (&physical, actual.optional_element_type().is_some()) {
        (RustType::Option(inner), true) => inner.as_ref(),
        (_, false) => &physical,
        _ => return None,
    };
    (physical == &expected).then_some(expected)
}

// A boxed SOURCE interface is an operation view over its original object.
// A trait spelling or Clone implementation alone cannot certify that object.
fn source_interface_identity_header(
    actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx,
) -> Option<RustType> {
    if ctx.representations.world_plan().is_jvm()
        || !matches!(actual.view, ViewShape::Native | ViewShape::DynTraitView)
        || !matches!(actual.dispatch, DispatchShape::Concrete | DispatchShape::BoxedDynTrait { .. }
            | DispatchShape::ReferenceDynTrait { .. })
    { return None; }
    let payload = crate::types::without_nullable(&actual.java_ty);
    let nominal = crate::types::without_nullable(actual.nominal_java_type());
    let JavaType::Named { name, args } = payload else { return None; };
    if !args.is_empty() || env.type_env().is_type_parameter_name(name)
        || java_type_is_in_scope_type_parameter(payload, ctx)
        || java_type_is_in_scope_type_parameter(nominal, ctx)
    { return None; }
    let interface = ctx.representations.current_source_declaration_in_program(
        name, ctx.facts, ctx.support_local_type_program)?;
    if interface.kind != TypeKind::Interface || !interface.type_params.is_empty()
        || !ctx.source_emission.contains_exact_named_declaration(interface)
    { return None; }
    let _lease = crate::source_interface_projection::acquire_catalog_lease_with_source_context(
        ctx.facts, ctx.representations, ctx.support_local_type_program,
        ctx.signatures, ctx.source_emission)?;
    let canonical = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations, JavaType::Named { name: interface.name.clone(), args: vec![] });
    let selected = crate::source_interface_projection::selected_capability_plan(&canonical, ctx.facts)?;
    if selected.canonical_copy_contract.is_none()
        || !selected.target_aliases.contains(payload)
        || !selected.target_aliases.contains(nominal)
        || !matches!(selected.owned_shape.dispatch,
            DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. })
    { return None; }
    // Facts-only array reads can retain Concrete/Native metadata while their
    // actual rendered child is the published owning interface. Normalize only
    // those proved axes in a comparison copy; preserve every domain/child axis.
    let mut owned = actual.clone();
    owned.java_ty = selected.owned_shape.java_ty.clone();
    owned.nominal_java_ty = selected.owned_shape.nominal_java_ty.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    owned.view = selected.owned_shape.view.clone();
    owned.dispatch = selected.owned_shape.dispatch.clone();
    if owned != selected.owned_shape { return None; }
    crate::source_interface_projection::current_header_copy_contract(
        &owned, Some(ctx.support_local_type_program), Some(ctx.signatures),
        ctx.facts, ctx.representations)?;
    let header = rust_type_for_slot_with_facts_and_representations(
        &owned, ctx.facts, ctx.representations);
    if emit::emit_type(&header) != selected.owned_rust_type { return None; }
    let mut physical = actual.clone();
    physical.java_ty = payload.clone();
    physical.ownership = OwnershipShape::Owned;
    physical.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if rust_type_for_slot_with_facts_and_representations(&physical,ctx.facts,ctx.representations)
        != header { return None; }
    // The deployed leaf adapters must retain canonical headers too. Keep
    // multiplicity so a duplicate physical header cannot borrow an arm's proof.
    let mut headers = std::collections::BTreeMap::new();
    for leaf in ctx.support_local_type_program.types.iter().flat_map(type_decl_and_nested_types) {
        if !ctx.source_emission.contains_exact_named_declaration(leaf) { continue; }
        if let Some(proof) = crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
            leaf, ctx.support_local_type_program, ctx.source_summary_type_program,
            ctx.facts, ctx.representations, ctx.signatures,
        ) { *headers.entry(proof.physical_header).or_insert(0usize) += 1; }
    }
    if selected.arms.iter().any(|arm| headers.get(&arm.carrier) != Some(&1)) { return None; }
    Some(header)
}

fn plan(actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<Retain> {
    if !matches!(
        actual.ownership,
        OwnershipShape::Owned | OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
    ) {
        return None;
    }
    // Class's represented T is only a phantom marker. Replay the complete
    // current lexical/backend/value receipt, then snapshot a unit-marker view
    // of the SAME original class object before either operand's next effect.
    // This explicit admission is separate from generic mapped/Clone policies.
    if class_reference::retained_capture(actual, env, ctx)
        && crate::native_class_header::physical_in_env(
            actual,
            env.type_env(),
            ctx.facts,
            ctx.representations,
        )
        .is_some()
    {
        let mut owned = actual.clone();
        owned.java_ty = JavaType::Named {
            name: "java.lang.Class".into(),
            args: vec![JavaType::Wildcard(None)],
        };
        if actual.optional_element_type().is_some() {
            owned.java_ty = crate::types::nullable_java_type(owned.java_ty);
        }
        owned.nominal_java_ty = None;
        owned.ownership = OwnershipShape::Owned;
        owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        return Some(Retain::Header {
            owned,
            header: RustType::Generic {
                base: "JavaClass".into(),
                args: vec![RustType::Unit],
            },
            text: false,
            native_spliterator: false,
            native_iterator: false,
        });
    }
    // A current complete native provider independently certifies that Clone
    // retains its original allocation. Its builtin type-map row must not
    // force identity comparisons back to borrowed operands across RHS effects.
    let native_provider = external_original_reference::native_builtin_header(actual, env.type_env(), ctx);
    // An access-only Charset view retains identity even though it deliberately
    // supplies no general Object-provider/factory permission. Snapshot its
    // actual Local/Sync header, rather than the nominal builtin leaf mapping.
    let charset_namespace = |ty: &JavaType| crate::external_original_reference_provider::selected(
        crate::types::without_nullable(ty), env.type_env(), ctx.facts,
    ).is_some_and(crate::external_original_reference_provider::Recipe::is_default_native_charset);
    let charset_reference = !ctx.representations.world_plan().is_jvm()
        && charset_namespace(&actual.java_ty)
        && actual.nominal_java_ty.as_ref().is_none_or(charset_namespace)
        && !java_type_is_in_scope_type_parameter(&actual.java_ty, ctx)
        && !concrete_java_type_name(crate::types::without_nullable(&actual.java_ty))
            .is_some_and(|name| {
                let prefix = name.split('.').next().unwrap_or(name);
                env.type_env().is_type_parameter_name(name)
                    || env.type_env().is_type_parameter_name(prefix)
                    || env.type_env().local_type_prefix_blocks(prefix)
            })
        && (crate::native_charset_coder_provider::charset_reference_slot_rust_type(actual, ctx.facts)
            .is_some_and(|ty| !emit::emit_type(&ty).contains("compile_error!"))
            || {
                let mut header = actual.clone();
                header.ownership = OwnershipShape::Owned;
                header.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
                let physical = crate::native_charset_builtin_producer::slot_rust_type(&header, ctx.facts);
                matches!(physical, Some(RustType::Named(ref name)) if name == "JavaNioCharsetCharset")
                    || matches!(physical, Some(RustType::Option(inner))
                        if matches!(*inner, RustType::Named(ref name) if name == "JavaNioCharsetCharset"))
            });
    // BitSet's owned clone copies the certified Rc header. Its Rust
    // PartialEq compares words and cannot implement the Java operator.
    let native_bit_set = !ctx.representations.world_plan().is_jvm()
        && crate::native_operation_backend::default_owner("java.util.BitSet", ctx.facts)
        && native_bit_set_calls::nominal(&actual.java_ty, env, ctx)
        && native_bit_set_calls::nominal(actual.nominal_java_type(), env, ctx)
        && actual.view == ViewShape::Native
        && actual.dispatch == DispatchShape::Concrete
        && !actual.native_allocation.shared();

    // Other external mappings own their reference protocol, even when their
    // selected Rust type happens to look like a built-in header or Arc.
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if concrete_java_type_name(
        &actual
            .optional_element_type()
            .unwrap_or_else(|| actual.java_ty.clone()),
    )
    .is_some_and(|name| {
        effective
            .external_rust_crate_mapping_pack_for_type(name)
            .is_some()
            || effective.external_crate_rust_type_name_for(name).is_some()
            || crate::native_jdk_string::replacement_backend_selected(name, &effective)
    }) && !native_provider && !charset_reference && !native_bit_set {
        return None;
    }
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let physical =
        rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations);
    let nullable = actual.optional_element_type().is_some();
    let header = match (&physical, nullable) {
        (RustType::Option(inner), true) => inner.as_ref().clone(),
        (_, false) => physical.clone(),
        _ => return None,
    };
    // An InputStream is an operation view, not a universally certified Java
    // owner. Retain that view only long enough for the selected runtime
    // registry to recognize and snapshot its genuine original FIS owner.
    // A wrapper whose origin was revoked must still decline at runtime.
    if crate::native_stream_reference_plan::selected_base(
        &actual.java_ty, env.type_env(), ctx.facts,
    ) && external_original_reference::cast_recipe(
        &crate::parser::parse_type("java.io.FileInputStream"), env.type_env(), ctx,
    ).is_some_and(|recipe| recipe.is_default_native_file_input_stream())
        && actual.view == ViewShape::Native
        && actual.dispatch == DispatchShape::Concrete
        && actual.nested_native_allocations.is_empty()
        && actual.nested_collection_views.is_empty()
        && actual.erased_reference_storage.paths().next().is_none()
        && header == RustType::Named("InputStream".into())
    {
        let reference = RustType::Ref {
            mutable: actual.ownership == OwnershipShape::MutableBorrow,
            lifetime: None,
            inner: Box::new(header.clone()),
        };
        let expected_loan = if nullable {
            RustType::Option(Box::new(reference))
        } else { reference };
        let actual_type = rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
        let matches = actual.ownership == OwnershipShape::Owned && actual_type == physical
            || actual.ownership != OwnershipShape::Owned
                && (actual_type == expected_loan
                    || nullable && actual_type == RustType::Ref {
                        mutable: actual.ownership == OwnershipShape::MutableBorrow,
                        lifetime: None,
                        inner: Box::new(physical.clone()),
                    });
        return matches.then_some(Retain::NativeStreamOperation { actual: actual.clone() });
    }
    if let Some(invocation) =
        crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
            actual,
            ctx.support_local_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
        )
    {
        // The certified vtable operation returns a LOCAL original-reference
        // view even for an owning synchronized producer. This comparison
        // never requests a synchronized destination or upgrades that view.
        if ctx
            .source_emission
            .contains_declaration(invocation.original.producer.declaration.declaration())
        {
            return Some(Retain::Producer {
                actual: actual.clone(),
                method: invocation.original.method_name,
            });
        }
        return None;
    }
    let canonical = crate::erased_reference_storage::canonical_header_slot(actual, ctx.facts)
        && native_object_erasure_uses_default_backend(&actual.java_ty, ctx)
        && matches!(&header, RustType::Named(name) if matches!(name.as_str(), "JavaErasedValue" | "JavaSyncErasedReference"));
    if !canonical
        && native_object_erasure_uses_default_backend(&actual.java_ty, ctx)
        && matches!(&header, RustType::Generic { base, args } if base == "Box" && args == &[RustType::DynTrait("std::any::Any".into())])
    {
        let mut loan = actual.clone();
        loan.ownership = OwnershipShape::SharedBorrow;
        loan.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let reference = RustType::Ref {
            mutable: false,
            lifetime: None,
            inner: Box::new(header.clone()),
        };
        let expected = if nullable {
            RustType::Option(Box::new(reference))
        } else {
            reference
        };
        if rust_type_for_slot_with_facts_and_representations(&loan, ctx.facts, ctx.representations)
            == expected
        {
            return Some(Retain::Legacy { loan });
        }
        return None;
    }
    // Native Throwable values are owning reference envelopes. Their runtime
    // clone retains the stable allocation identity and shared suppressed state.
    // A SOURCE Throwable still needs its separately proved original owner;
    // a nominal source type cannot obtain this permission from its base class.
    let native_throwable = matches!(&header, RustType::Named(name) if name == "JavaException")
        && effective.native_throwable_reference_carrier(&actual.java_ty);
    let native_file = native_provider;
    let native_spliterator = native_spliterator_identity_header(actual,env,ctx)
        .is_some_and(|selected|selected==header);
    let stock_iterator_type = |ty: &JavaType| {
        matches!(crate::types::without_nullable(ty), JavaType::Named { name, .. }
            if matches!(name.as_str(), "Iterator" | "java.util.Iterator")
                && !crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts))
            && effective.native_cursor_element_type(ty).is_some()
    };
    let native_iterator = !ctx.representations.world_plan().is_jvm()
        && crate::native_operation_backend::default_owner("java.util.Iterator", ctx.facts)
        && actual.view == ViewShape::Native
        && actual.dispatch == DispatchShape::Concrete
        && stock_iterator_type(&actual.java_ty)
        && stock_iterator_type(actual.nominal_java_type())
        && matches!(&header, RustType::Generic { base, .. } if base == "JavaIterator");
    let text = native_text_identity_header_name(actual, ctx).is_some();
    let boxed = boxed_identity_operand_plan(actual, ctx).is_some();
    let source_shared = concrete_java_type_name(
        &actual
            .optional_element_type()
            .unwrap_or_else(|| actual.java_ty.clone()),
    )
    .is_some_and(|name| {
        crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
    }) && rust_type_is_top_level_shared_handle(&header);
    // A SOURCE Throwable union retains one genuine original owning header in
    // each real variant. Compare that header through the same snapshot seam as
    // a concrete SOURCE Arc, after the complete recovery contract is ready.
    let source_interface = source_interface_identity_header(actual, env, ctx)
        .is_some_and(|selected| selected == header);
    let primitive_array = canonical_primitive_array_identity_header(actual, ctx)
        .is_some_and(|selected| selected == header);
    let source_throwable_union = matches!(actual.dispatch, DispatchShape::ClosedEnum { .. })
        && source_throwable::recovery_shape(
            &actual
                .optional_element_type()
                .unwrap_or_else(|| actual.java_ty.clone()),
            ctx,
        )
        .is_some_and(|shape| {
            rust_type_for_slot_with_facts_and_representations(
                &shape,
                ctx.facts,
                ctx.representations,
            ) == header
        });
    if !(canonical
        || native_file
        || (native_bit_set && matches!(&header, RustType::Named(name) if matches!(name.as_str(), "BitSet" | "JavaUtilBitSet")))
        || charset_reference
        || native_spliterator
        || native_iterator
        || source_throwable_union
        || native_throwable
        || text
        || boxed
        || source_shared
        || source_interface
        || primitive_array
        || source_class_views::identity_capability(actual, ctx)
        || owning_reference_array_identity_header(actual, ctx)
        || reference_identity_enum_carrier(actual, ctx))
    {
        return None;
    }
    // Owning projection is not sufficient: the actual slot must carry that
    // same header (or its loan), never a mutex payload or nominal T witness.
    let actual_type =
        rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
    let expected_loan = RustType::Ref {
        mutable: actual.ownership == OwnershipShape::MutableBorrow,
        lifetime: None,
        inner: Box::new(header.clone()),
    };
    let loan_type = if nullable {
        RustType::Option(Box::new(expected_loan.clone()))
    } else {
        expected_loan
    };
    let matches = match actual.ownership {
        OwnershipShape::Owned => actual_type == physical,
        _ => {
            actual_type == loan_type
                || nullable
                    && actual_type
                        == RustType::Ref {
                            mutable: actual.ownership == OwnershipShape::MutableBorrow,
                            lifetime: None,
                            inner: Box::new(physical.clone()),
                        }
        }
    };
    matches.then_some(Retain::Header {
        owned,
        header,
        text,
        native_spliterator,
        native_iterator,
    })
}

fn snapshot(
    expr: &Expr,
    retain: &Retain,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> RustExpr {
    if let Retain::NativeStreamOperation { actual } = retain {
        // Finish the read and release any source loan before evaluating the
        // peer. The returned snapshot owns the original FIS header itself.
        // Slot assignment may move a named reference even when its Java
        // binding is read again. Copy the actual carrier explicitly, using
        // the same physical loan proof as native receiver materialization.
        let Some((value, owned)) = native_file::materialize_receiver(
            expr, actual, env, ctx, refinements,
        ) else {
            return crate::unsupported::compile_error_expr(
                "native stream identity could not retain its physical operation view");
        };
        let retain_one = |reference| receiver_method_call_projection_exact(
            function_call_projection(
                RustExpr::path(["java_try_retain_reference_identity"]),
                vec![RustExpr::Cast { expr: Box::new(reference), ty: "&dyn std::any::Any".into() }],
            ),
            "expect",
            vec![RustExpr::Literal("\"unsupported Java reference identity: InputStream has no retained original reference\"".into())],
        );
        let view = RustExpr::Var("__java_stream_operation_view".into());
        let retained = if owned.optional_element_type().is_some() {
            receiver_method_call_projection_exact(
                receiver_method_call_projection_exact(view, "as_ref", vec![]), "map",
                vec![single_untyped_closure_expr("__java_stream_operation_header",
                    retain_one(RustExpr::Var("__java_stream_operation_header".into())))],
            )
        } else { option_some_projection(retain_one(force_shared_borrow_projection(view))) };
        return RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt("__java_stream_operation_view", value),
                ordered_assignment_let_stmt("__java_reference_snapshot", retained)],
            tail: Some(Box::new(RustExpr::Var("__java_reference_snapshot".into()))),
        };
    }
    if let Retain::Legacy { loan } = retain {
        let value = lower_expr_for_slot_with_refinements(
            expr,
            env,
            argument_slot(loan.clone()),
            ctx,
            refinements,
        );
        let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
        let copy = |value| {
            receiver_method_call_projection_exact(function_call_projection(
            RustExpr::path(["java_try_retain_reference_identity"]),
            vec![receiver_method_call_projection_exact(value, "as_ref", vec![])],
        ), "expect", vec![RustExpr::Literal("\"unsupported Java reference identity: Object has no retained original reference\"".into())])
        };
        let retained = if loan.optional_element_type().is_some() {
            receiver_method_call_projection_exact(
                value,
                "map",
                vec![single_untyped_closure_expr(
                    "__java_identity_object",
                    copy(RustExpr::Var("__java_identity_object".into())),
                )],
            )
        } else {
            option_some_projection(copy(value))
        };
        return RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt(
                "__java_reference_snapshot",
                retained,
            )],
            tail: Some(Box::new(RustExpr::Var("__java_reference_snapshot".into()))),
        };
    }
    let (actual, method) = match retain {
        Retain::Header { owned, .. } => (owned, None),
        Retain::Producer { actual, method } => (actual, Some(method)),
        Retain::Legacy { .. } | Retain::NativeStreamOperation { .. } => unreachable!(),
    };
    let value = if matches!(retain, Retain::Header { text: true, .. })
        && native_string_identity_header(actual, ctx)
    {
        lower_owned_native_string_reference_value(expr, actual, env, ctx, refinements).0
    } else {
        lower_expr_for_slot_with_refinements(
            expr,
            env,
            Slot::Assignment(actual.clone()),
            ctx,
            refinements,
        )
    };
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let retain_one = |reference: RustExpr| match retain {
        Retain::Header { header, .. } => function_call_projection(
            RustExpr::TraitAssociatedPath {
                ty: header.clone(),
                trait_name: "std::clone::Clone".into(),
                member: "clone".into(),
            },
            vec![reference],
        ),
        Retain::Producer { .. } => {
            receiver_method_call_projection_exact(reference, method.unwrap(), vec![])
        }
        Retain::Legacy { .. } | Retain::NativeStreamOperation { .. } => unreachable!(),
    };
    let nullable = actual.optional_element_type().is_some();
    let copied = if nullable {
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]),
            "map",
            vec![single_untyped_closure_expr(
                "__java_identity_header",
                retain_one(RustExpr::Var("__java_identity_header".into())),
            )],
        )
    } else {
        option_some_projection(retain_one(force_shared_borrow_projection(value)))
    };
    RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(
            "__java_reference_snapshot",
            copied,
        )],
        tail: Some(Box::new(RustExpr::Var("__java_reference_snapshot".into()))),
    }
}

pub(super) fn lower(
    op: BinaryOp,
    left: &Expr,
    right: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if !matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
        return None;
    }
    // A selected default Object upcast changes the Java view, not its
    // physical reference owner. Plan and snapshot the SAME actual operand;
    // otherwise a real Rc/Arc can enter the legacy Box<Any> consumer and its
    // as_ref projection discards precisely the owning header we must retain.
    let left = native_platform_object_upcast_operand(left, env, ctx);
    let right = native_platform_object_upcast_operand(right, env, ctx);
    let left_null = matches!(left, Expr::Literal(Literal::Null));
    let right_null = matches!(right, Expr::Literal(Literal::Null));
    // Null comparisons retain the peer too: its read can throw or reenter.
    let left_plan = (!left_null)
        .then(|| plan(&physical_call_value_shape(left, env, ctx), env, ctx))
        .flatten();
    let right_plan = (!right_null)
        .then(|| plan(&physical_call_value_shape(right, env, ctx), env, ctx))
        .flatten();
    if !left_null && left_plan.is_none() || !right_null && right_plan.is_none() {
        return None;
    }
    if left_null && right_null {
        return Some(RustExpr::Literal((op == BinaryOp::Eq).to_string()));
    }
    let null = || RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: "__java_null_reference".into(),
            ty: Some(RustType::Option(Box::new(RustType::Named(
                "JavaErasedValue".into(),
            )))),
            value: Some(RustExpr::Var("None".into())),
        }],
        tail: Some(Box::new(RustExpr::Var("__java_null_reference".into()))),
    };
    let left = left_plan
        .as_ref()
        .map(|p| snapshot(left, p, env, ctx, refinements))
        .unwrap_or_else(null);
    let right = right_plan
        .as_ref()
        .map(|p| snapshot(right, p, env, ctx, refinements))
        .unwrap_or_else(null);
    let is_native_iterator = |plan: Option<&Retain>| {
        matches!(plan, Some(Retain::Header { native_iterator: true, .. }))
    };
    let left_iterator = is_native_iterator(left_plan.as_ref());
    let right_iterator = is_native_iterator(right_plan.as_ref());
    let comparison =
        crate::coercion::staged_instance_call_projection(left, vec![right], |left, right| {
            let left = receiver_method_call_projection_exact(left, "as_ref", vec![]);
            let right = receiver_method_call_projection_exact(right[0].clone(), "as_ref", vec![]);
            let equal = if left_iterator || right_iterator {
                let identity = |reference, iterator| {
                    let method = if iterator {
                        RustExpr::path(["JavaIterator", "identity"])
                    } else {
                        RustExpr::path(["JavaReferenceIdentity", "java_reference_identity"])
                    };
                    receiver_method_call_projection_exact(reference, "map", vec![method])
                };
                RustExpr::Binary {
                    op: "==".into(),
                    left: Box::new(identity(left, left_iterator)),
                    right: Box::new(identity(right, right_iterator)),
                }
            } else {
                function_call_projection(RustExpr::path(["java_reference_equals"]), vec![left, right])
            };
            if op == BinaryOp::Ne {
                logical_not_projection(equal)
            } else {
                equal
            }
        });
    let comparison = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::ErasedObjectCore,
    )
    .preserve(comparison);
    let comparison = if [left_plan.as_ref(),right_plan.as_ref()].into_iter().flatten().any(|plan|
        matches!(plan,Retain::Header{native_spliterator:true,..})) {
        crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeStreams).preserve(comparison)
    }else{comparison};
    Some(RustExpr::shaped(RustExprShape::PlainValue, comparison))
}

#[cfg(test)]
#[path = "lower_reference_identity_tests.rs"]
mod contracts;

#[cfg(test)]
#[path = "lower_native_stream_identity_tests.rs"]
mod native_stream_contracts;

#[cfg(test)]
#[path = "lower_native_primitive_array_identity_tests.rs"]
mod primitive_array_contracts;

#[cfg(test)]
mod class_identity_contracts {
    use super::*;
    fn context() -> LowerCtx<'static> {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        tests::lower_test_ctx_with_facts(facts)
    }
    fn token(name: &str) -> RustSlotShape {
        RustSlotShape::for_storage(JavaType::Named {
            name: name.into(),
            args: vec![JavaType::Named {
                name: "NonCloneMarker".into(),
                args: vec![],
            }],
        })
    }
    #[test]
    fn class_identity_retains_original_unit_view_and_preserves_nullable_physical_loan() {
        let ctx = context();
        let env = ShapeEnv::new();
        for nullable in [false, true] {
            for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow] {
                let mut actual = token("java.lang.Class");
                if nullable {
                    actual.java_ty = crate::types::nullable_java_type(actual.java_ty);
                }
                actual.ownership = ownership;
                let Retain::Header { owned, header, .. } =
                    plan(&actual, &env, ctx).expect("actual current Class header")
                else {
                    panic!("header snapshot")
                };
                assert_eq!(owned.ownership, OwnershipShape::Owned);
                assert_eq!(owned.optional_element_type().is_some(), nullable);
                assert_eq!(
                    header,
                    RustType::Generic {
                        base: "JavaClass".into(),
                        args: vec![RustType::Unit]
                    }
                );
            }
        }
        let mut binder = ShapeEnv::new();
        binder.insert_type_param_declaration("Class", None);
        assert!(plan(&token("Class"), &binder, ctx).is_none());
        assert!(plan(&token("foreign.Class"), &env, ctx).is_none());
        let mut facts = ctx.facts.clone();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.lang.Class".into(),
                rust_type_name: "JavaClass".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(
            plan(
                &token("java.lang.Class"),
                &env,
                tests::lower_test_ctx_with_facts(facts)
            )
            .is_none()
        );
    }
    #[test]
    fn class_and_object_operands_use_ordered_snapshots_once_without_value_equality() {
        let ctx = super::super::generic_return_carrier_contracts::prepared_with_original_facts(
            "class P{static Class<?> saved;static Object next(){saved=null;return String.class;}static boolean run(){return saved==next();}}",
        );
        let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let method = ctx.current_method_decl.unwrap();
        let env = shape_env_for_method(
            owner,
            method,
            ctx.signatures.required_method_signature(owner, method),
            ctx.signatures,
        );
        let Stmt::Return(Some(Expr::Binary { left, right, .. })) =
            &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("binary return")
        };
        let result = lower(
            BinaryOp::Eq,
            left,
            right,
            &env,
            ctx,
            &ExprRefinements::default(),
        )
        .expect("mixed Class/Object physical identity");
        let text = emit::emit_expr(&result);
        assert!(text.contains("java_reference_equals"), "{text}");
        assert!(
            text.contains("JavaClass::<()>::from_token"),
            "unit view retains original markerful owner: {text}"
        );
        assert_eq!(
            text.matches("P::next(").count(),
            1,
            "RHS executes once: {text}"
        );
        let left_snapshot = text.find("__java_reference_snapshot").unwrap();
        assert!(
            left_snapshot < text.find("P::next(").unwrap(),
            "retain and release field read before RHS: {text}"
        );
        assert!(
            !text.contains("java_object_equals") && !text.contains("=="),
            "reference identity never invokes equals: {text}"
        );
        let null = lower(
            BinaryOp::Ne,
            left,
            &Expr::Literal(Literal::Null),
            &env,
            ctx,
            &ExprRefinements::default(),
        )
        .expect("Class/null identity");
        let null = emit::emit_expr(&null);
        assert!(
            null.contains("java_reference_equals") && null.contains("__java_null_reference"),
            "{null}"
        );
    }
}

#[cfg(test)]
mod native_file_identity_contracts {
    use super::*;
    #[test]
    fn file_identity_requires_actual_native_original_header_not_path_value_equality() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        let ctx = tests::lower_test_ctx_with_facts(facts);
        let env = ShapeEnv::new();
        for nullable in [false, true] {
            for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow] {
                let mut actual = RustSlotShape::for_storage(crate::parser::parse_type("java.io.File"));
                if nullable { actual.java_ty = crate::types::nullable_java_type(actual.java_ty); }
                actual.ownership = ownership;
                assert!(matches!(plan(&actual, &env, ctx), Some(Retain::Header { header: RustType::Named(ref name), text: false, .. }) if name == "File"), "actual={actual:?}, physical={:?}, native_header={}", rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, ctx.representations), external_original_reference::native_builtin_header(&actual, env.type_env(), ctx));
                actual.view = ViewShape::Str;
                assert!(plan(&actual, &env, ctx).is_none());
            }
        }
        let foreign = RustSlotShape::for_storage(crate::parser::parse_type("foreign.File"));
        assert!(plan(&foreign, &env, ctx).is_none());
    }
}

#[cfg(test)]
mod object_upcast_contracts {
    use super::*;
    const SOURCE: &str = r#"
interface Producer<T,E extends Throwable>{T apply(String text)throws E;}
class Owner implements Producer<Object,RuntimeException>{
 final String value=new String("retained");int calls;
 public Object apply(String text){calls++;return value;}
}
class P {
 static Owner current;
 static int reads;
 static Owner read(boolean fail){reads++;if(fail)throw new IllegalStateException();return current;}
 static boolean required(Producer<Object,RuntimeException> producer,Owner owner){return producer==(Object)owner;}
 static boolean nullable(Producer<Object,RuntimeException> producer,Owner owner){return producer==(Object)(Object)owner;}
 static boolean checked(Producer<Object,RuntimeException> producer){return producer==(Object)read(false);}
 static boolean absent(Producer<Object,RuntimeException> producer){return producer==(Object)null;}
 static int run(){Owner owner=new Owner();current=owner;Producer<Object,RuntimeException> p=owner;owner.calls++;return required(p,owner)?owner.calls:0;}
}
"#;
    fn prepared(
        source: &str,
        name: &str,
    ) -> (LowerCtx<'static>, ShapeEnv, &'static Expr, &'static Expr) {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", source)]);
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", name);
        let Stmt::Return(Some(Expr::Binary { left, right, .. })) =
            &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("original reference comparison")
        };
        (ctx, env, left, right)
    }
    #[test]
    fn original_object_upcast_identity_uses_actual_managed_header_before_legacy_planning() {
        for name in ["required", "nullable", "checked"] {
            let (ctx, env, left, right) = prepared(SOURCE, name);
            let normalized = native_platform_object_upcast_operand(right, &env, ctx);
            assert!(
                !std::ptr::eq(normalized, right),
                "genuine default Object cast normalizes: {name}"
            );
            let value = lower(
                BinaryOp::Eq,
                left,
                right,
                &env,
                ctx,
                &ExprRefinements::default(),
            )
            .expect("actual source header comparison");
            let text = emit::emit_expr(&value);
            assert!(
                text.contains("java_reference_equals") && text.contains("Clone>::clone"),
                "{name}: {text}"
            );
            assert!(
                !text.contains("java_try_retain_reference_identity")
                    && !text.contains("compile_error!"),
                "native managed owner cannot use legacy Any/payload identity: {name}: {text}"
            );
            if name == "checked" {
                assert_eq!(text.matches("::read(").count(), 1, "{text}");
            }
        }
        let (ctx, env, left, right) = prepared(SOURCE, "absent");
        let value = lower(
            BinaryOp::Eq,
            left,
            right,
            &env,
            ctx,
            &ExprRefinements::default(),
        )
        .expect("Object null remains Java null");
        let text = emit::emit_expr(&value);
        assert!(
            text.contains("__java_null_reference") && !text.contains("NullPointerException"),
            "{text}"
        );
    }
    #[test]
    fn original_object_upcast_normalization_refuses_source_binder_and_same_rust_backend() {
        let (ctx, env, _, right) = prepared(SOURCE, "required");
        for provenance in [
            crate::facts::FactProvenance::UserOverride,
            crate::facts::FactProvenance::ExternalLibraryPack,
        ] {
            let mut facts = ctx.facts.clone();
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: "java.lang.Object".into(),
                    rust_type_name: "Box<dyn std::any::Any>".into(),
                    reference_identity_method: None,
                    provenance,
                },
            );
            assert!(std::ptr::eq(
                native_platform_object_upcast_operand(
                    right,
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    }
                ),
                right
            ));
        }
        for source in [
            "class Object{}class Child extends Object{}class P{static boolean compare(Child a,Child b){return a==(Object)b;}}",
            "class P{static <Object>boolean compare(Object a,Object b){return a==(Object)b;}}",
        ] {
            let (ctx, env, _, right) = prepared(source, "compare");
            assert!(
                std::ptr::eq(
                    native_platform_object_upcast_operand(right, &env, ctx),
                    right
                ),
                "SOURCE or binder Object is not a native upcast"
            );
        }
    }
}

#[cfg(test)]
mod spliterator_identity_contracts {
    use super::*;
    fn context()->LowerCtx<'static>{tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts())}
    fn scalar(owner:&str)->RustSlotShape {
        let mut shape=RustSlotShape::for_storage(crate::parser::parse_hierarchy_type(owner));
        shape.native_allocation=crate::storage_strategy::StoragePlacement::new(true,false,false);
        shape.view=ViewShape::Native;shape.dispatch=DispatchShape::Concrete;
        shape.ownership=OwnershipShape::Owned;shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;shape
    }
    #[test]
    fn native_spliterator_identity_requires_complete_current_physical_header() {
        let ctx=context(); let env=ShapeEnv::new();
        for owner in ["java.util.Spliterator.OfInt","java.util.Spliterator.OfLong","java.util.Spliterator.OfDouble"] {
            for sync in [false,true] {for optional in [false,true]{for borrowed in [false,true]{
                let mut shape=scalar(owner);shape.native_allocation=crate::storage_strategy::StoragePlacement::new(true,false,sync);
                if optional{shape.java_ty=crate::types::nullable_java_type(shape.java_ty);}
                if borrowed{shape.ownership=OwnershipShape::SharedBorrow;}
                assert!(matches!(plan(&shape,&env,ctx),Some(Retain::Header{native_spliterator:true,..})),"{shape:?}");
            }}}
        }
        let actual=scalar("java.util.Spliterator.OfInt");
        for bad in ["foreign.Spliterator.OfInt","java.util.Spliterator.OfLong<Something>"] {
            let mut shape=actual.clone();shape.java_ty=crate::parser::parse_hierarchy_type(bad);
            assert!(native_spliterator_identity_header(&shape,&env,ctx).is_none());
        }
        let mut binder=ShapeEnv::new();binder.insert_type_param_declaration("Spliterator",None);
        assert!(plan(&scalar("Spliterator.OfInt"),&binder,ctx).is_none());
        for bad in [0,1,2,3] {
            let mut shape=actual.clone();match bad {
                0=>shape.native_allocation=Default::default(),
                1=>shape.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,false),
                2=>shape.dispatch=DispatchShape::ErasedObject,
                _=>shape.nominal_java_ty=Some(crate::parser::parse_hierarchy_type("java.util.Spliterator.OfLong")),
            }
            assert!(native_spliterator_identity_header(&shape,&env,ctx).is_none(),"{shape:?}");
        }
        for owner in ["java.util.Spliterator.OfInt","java.util.function.IntConsumer","java.util.Comparator"] {
            let mut facts=ctx.facts.clone();facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
                type_name:owner.into(),rust_type_name:"JavaLocalSpliterator".into(),reference_identity_method:None,
                provenance:crate::facts::FactProvenance::UserOverride});
            assert!(native_spliterator_identity_header(&actual,&env,tests::lower_test_ctx_with_facts(facts)).is_none());
        }
        for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack] {
            let mut facts=ctx.facts.clone();
            facts.external_crate_constructor_mapping_facts.push(crate::facts::ExternalCrateConstructorMappingFact{
                pack_name:None,type_name:"java.util.Spliterator.OfInt".into(),arg_count:0,
                rust_type_name:Some("JavaLocalSpliterator".into()),rust_name:"new".into(),provenance});
            assert!(native_spliterator_identity_header(&actual,&env,tests::lower_test_ctx_with_facts(facts)).is_none(),
                "constructor-only replacement is not the native reference backend");
        }
        let parsed=crate::parser::parse_java_source("interface Spliterator { interface OfInt {} }");
        let source=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let mut facts=ctx.facts.clone();facts.extend_from(source.facts);
        assert!(native_spliterator_identity_header(&scalar("Spliterator.OfInt"),&env,tests::lower_test_ctx_with_facts(facts)).is_none());
    }

    const SOURCE:&str=r#"
import java.util.Spliterator;
import java.util.function.IntConsumer;
class State {long remaining;State(long n){remaining=n;}}
class Cursor extends State implements Spliterator.OfInt {
 Cursor(long n){super(n);}
 public Spliterator.OfInt trySplit(){return null;}
 public boolean tryAdvance(IntConsumer action){java.util.Objects.requireNonNull(action);if(remaining==0)return false;remaining--;action.accept(7);return true;}
 public void forEachRemaining(IntConsumer action){java.util.Objects.requireNonNull(action);while(remaining>0){remaining--;action.accept(7);}}
 public long estimateSize(){return remaining;}
 public int characteristics(){return Spliterator.SIZED;}
}
class P {
 static Spliterator.OfInt born(boolean missing){return missing?null:new Cursor(2);}
 static boolean compare(){Spliterator.OfInt first=new Cursor(2);Spliterator.OfInt alias=first;Spliterator.OfInt child=first.trySplit();return child!=first&&alias==first;}
 static boolean ordering(){return born(true)==born(false);}
 static boolean nullOnly(){return born(true)==null;}
}
"#;
    #[test]
    fn original_native_spliterator_identity_stages_required_nullable_and_effects_once() {
        let batch=native_path_original_contracts::prepared_original_batch(vec![("P.java",SOURCE)]);
        for (name,comparisons,calls) in [("compare",2,0),("ordering",1,2),("null_only",0,1)] {
            let(ctx,_,method)=native_path_original_contracts::prepared_batch_method(batch,"P",name);
            let owner=find_context_type_decl_by_erased_name(ctx,"P").unwrap();
            let text=emit::emit_file(&RustFile{items:vec![RustItem::Function(lower_method(ctx.program,owner,method,ctx))]});
            assert_eq!(text.matches("java_reference_equals(").count(),comparisons,"{text}");
            assert_eq!(text.matches("P::born(").count(),calls,"{text}");
            assert!(!text.contains("Some(&first)")&&!text.contains("compile_error!")&&!text.contains("PartialEq"),"{text}");
            if name=="null_only" {
                assert!(text.contains(".is_none()"),"null optimization preserves the single completed read: {text}");
            }
            if name=="ordering" {
                let left=text.find("P::born(true)").unwrap_or_else(||panic!("{text}"));
                let right=text.find("P::born(false)").unwrap_or_else(||panic!("{text}"));
                assert!(left<right,"{text}");
            }
        }
    }
    #[test]
    fn original_source_managed_and_public_spliterator_views_compare_same_headers() {
        let source=include_str!("../tests/fixtures/native_source_spliterator_read/NativeSourceSpliteratorLocalReadProbe.java");
        let batch=native_path_original_contracts::prepared_original_batch(vec![("NativeSourceSpliteratorLocalReadProbe.java",source)]);
        let(ctx,mut env,run)=native_path_original_contracts::prepared_batch_method(batch,
            "NativeSourceSpliteratorLocalReadProbe","run");
        let root=find_context_type_decl_by_erased_name(ctx,"NativeSourceSpliteratorLocalReadProbe")
            .expect("actual SOURCE owner of run");
        assert_eq!(root.source_names.as_ref().map(|names|names.canonical.as_str()),Some("NativeSourceSpliteratorLocalReadProbe"));
        let provider=type_decl_and_nested_types(root).into_iter().find(|ty|
            ty.source_names.as_ref().is_some_and(|names|names.canonical=="NativeSourceSpliteratorLocalReadProbe.SourceCursor"))
            .expect("actual original SOURCE provider");
        let split=provider.members.iter().find_map(|member|match member {
            Member::Method(method) if crate::parser::to_snake_case(&method.name)=="try_split"=>Some(method),_=>None,
        }).expect("actual selected split declaration");
        let mut managed=ctx.signatures.required_method_signature(provider,split).return_shape().expect("actual solved split result").clone();
        assert!(matches!(managed.view,ViewShape::SourceSpliteratorWrite(_)),"must use an original-selected WRITE witness: {managed:?}");
        managed.ownership=OwnershipShape::Owned;
        managed.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        // Method-entry ShapeEnv contains parameters/fields; locals are seeded
        // as statements lower. Query this exact original local's final solved
        // signature rather than treating an unseeded entry environment as its ABI.
        let parent_binding=run.body.as_ref().unwrap().statements.iter().find_map(|stmt|match stmt {
            Stmt::VarDecl{source_name,binding:Some(binding),..} if source_name=="parent"=>Some(binding),_=>None,
        }).expect("original parent declaration binding");
        let signature=ctx.signatures.required_method_signature(root,run);
        let locals=signature.locals().iter().filter(|local|local.binding()==parent_binding).collect::<Vec<_>>();
        let [local]=locals.as_slice()else{panic!("unique final original parent slot");};
        let mut read=local.shape().clone();
        assert_eq!(read.view,ViewShape::Native,"actual independently solved public READ destination");
        read.ownership=OwnershipShape::Owned;read.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        let managed_header=native_spliterator_identity_header(&managed,&env,ctx).expect("actual WRITE header");
        let read_header=native_spliterator_identity_header(&read,&env,ctx).expect("same provider's public READ schema");
        assert!(matches!(managed_header,RustType::Generic{ref base,..}if base=="JavaLocalManagedSpliterator"));
        assert!(matches!(read_header,RustType::Generic{ref base,..}if base=="JavaLocalSpliterator"));
        assert_ne!(managed_header,read_header,"identity cannot require identical Rust generic carriers");
        env.insert_local_shape("read_view",read.clone());
        env.insert_local_shape("write_view",managed.clone());
        let left=Expr::Var("read_view".into(),Default::default());
        let right=Expr::Var("write_view".into(),Default::default());
        let text=emit::emit_expr(&lower(BinaryOp::Eq,&left,&right,&env,ctx,&ExprRefinements::default())
            .expect("heterogeneous nullable native view identity"));
        assert_eq!(text.matches("java_reference_equals(").count(),1,"{text}");
        assert!(text.contains("JavaLocalSpliterator")&&text.contains("JavaLocalManagedSpliterator"),"{text}");
        assert!(text.contains(".as_ref()")&&text.contains(".map("),"nullable headers retained before comparison: {text}");
        assert!(!text.contains("PartialEq")&&!text.contains(".expect(")&&!text.contains("NullPointerException"),"{text}");
        // A WRITE tag without its actual sealed provider witness is never an
        // owning-schema permission. Replacing it with an unproved shape must
        // fail independently of the unchanged Java nominal descriptor.
        let mut unproved=managed.clone();unproved.native_allocation=Default::default();
        assert!(native_spliterator_identity_header(&unproved,&env,ctx).is_none());
        let mut changed=managed.clone();changed.java_ty=crate::parser::parse_hierarchy_type("foreign.Spliterator<NativeSourceSpliteratorLocalReadProbe.SourceItem>");
        assert!(native_spliterator_identity_header(&changed,&env,ctx).is_none());
    }

}

#[cfg(test)]
mod source_interface_array_identity_contracts {
    use super::*;
    const SOURCE: &str = include_str!("../tests/fixtures/native_source_interface_array_identity/NativeSourceInterfaceArrayIdentityProbe.java");

    #[test]
    fn original_non_sam_interface_array_identity_stages_headers_and_effects() {
        let batch = native_path_original_contracts::prepared_original_batch(vec![("NativeSourceInterfaceArrayIdentityProbe.java", SOURCE)]);
        let (ctx, _, method) = native_path_original_contracts::prepared_batch_method(batch,
            "NativeSourceInterfaceArrayIdentityProbe", "run");
        let owner = find_context_type_decl_by_erased_name(ctx, "NativeSourceInterfaceArrayIdentityProbe").unwrap();
        let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(lower_method(ctx.program, owner, method, ctx))] });
        assert!(text.matches("java_reference_equals(").count() >= 7, "{text}");
        assert_eq!(text.matches("::array_once(").count(), 3, "{text}");
        assert_eq!(text.matches("::index_once(").count(), 2, "{text}");
        assert_eq!(text.matches("::replace_right(").count(), 3, "{text}");
        assert!(!text.contains("compile_error!") && !text.contains("PartialEq"), "{text}");
        assert!(!text.contains(".as_ref() !=") && !text.contains(".as_ref() =="), "{text}");
        let left = text.find("::array_once(").unwrap();
        let index = text[left..].find("::index_once(").unwrap() + left;
        let right = text[index..].find("::replace_right(").unwrap() + index;
        assert!(left < index && index < right, "{text}");
    }

    #[test]
    fn current_non_sam_interface_header_refuses_unproved_domains_and_authority() {
        let batch = native_path_original_contracts::prepared_original_batch(vec![("NativeSourceInterfaceArrayIdentityProbe.java", SOURCE)]);
        let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(batch,
            "NativeSourceInterfaceArrayIdentityProbe", "run");
        let owner = find_context_type_decl_by_erased_name(ctx, "NativeSourceInterfaceArrayIdentityProbe").unwrap();
        let binding = method.body.as_ref().unwrap().statements.iter().find_map(|stmt| match stmt {
            Stmt::VarDecl { source_name, binding: Some(binding), .. } if source_name == "array" => Some(binding), _ => None,
        }).unwrap();
        let signature = ctx.signatures.required_method_signature(owner, method);
        let local = signature.locals().iter().find(|local| local.binding() == binding).unwrap();
        env.insert_local_shape("array", local.shape().clone());
        let read = Expr::ArrayAccess(Box::new(Expr::Var("array".into(), Default::default())), Box::new(Expr::Literal(Literal::Int(0))));
        let actual = physical_call_value_shape(&read, &env, ctx);
        let header = source_interface_identity_header(&actual, &env, ctx).expect("actual non-SAM SOURCE array child");
        let declared = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations, crate::types::without_nullable(&actual.java_ty).clone());
        let published = crate::source_interface_projection::selected_capability_plan(&declared, ctx.facts)
            .expect("current SOURCE interface owning carrier");
        assert_eq!(emit::emit_type(&header), published.owned_rust_type);
        assert!(matches!(plan(&actual, &env, ctx), Some(Retain::Header { .. })));
        for change in 0..5 {
            let mut bad = actual.clone();
            match change {
                0 => bad.java_ty = crate::parser::parse_type("foreign.View"),
                1 => bad.nominal_java_ty = Some(crate::parser::parse_type("foreign.View")),
                2 => bad.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true),
                3 => bad.dispatch = DispatchShape::ErasedObject,
                _ => bad.erased_reference_storage.require_canonical_at(&[]),
            }
            assert!(source_interface_identity_header(&bad, &env, ctx).is_none(), "{bad:?}");
        }
        let JavaType::Named { name, .. } = crate::types::without_nullable(&actual.java_ty) else { panic!("SOURCE child"); };
        let mut shadow = env.clone(); shadow.insert_type_param_declaration(name, None);
        assert!(source_interface_identity_header(&actual, &shadow, ctx).is_none());
        let emission = std::sync::Arc::new(crate::source_emission::SourceEmissionPlan::default());
        assert!(source_interface_identity_header(&actual, &env, LowerCtx { source_emission: &emission, ..ctx }).is_none());
        for provenance in [crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
            let mut facts = ctx.facts.clone();
            facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: name.clone(), rust_type_name: emit::emit_type(&header), reference_identity_method: None, provenance,
            });
            assert!(source_interface_identity_header(&actual, &env, LowerCtx { facts: &facts, ..ctx }).is_none());
        }
    }
}

#[cfg(test)]
mod native_provider_snapshot_contracts {
    use super::*;

    #[test]
    fn charset_access_identity_snapshots_preserve_domain_without_object_provider_grants() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        let ctx = tests::lower_test_ctx_with_facts(facts);
        let env = ShapeEnv::new();
        for sync in [false, true] {
            for nullable in [false, true] {
                let mut actual = RustSlotShape::for_storage(crate::parser::parse_type("java.nio.charset.Charset"));
                actual.view = ViewShape::NativeCharsetReference(Box::new(
                    crate::native_charset_coder_provider::CharsetReferenceWitness::selected(ctx.facts).unwrap()));
                actual.native_allocation = crate::storage_strategy::StoragePlacement::new(false, false, sync);
                if nullable { actual.java_ty = crate::types::nullable_java_type(actual.java_ty); }
                assert!(external_original_reference::header(&actual, env.type_env(), ctx).is_none(),
                    "identity retention must not grant an original Object provider");
                for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
                    actual.ownership = ownership;
                    let Some(Retain::Header { header, .. }) = plan(&actual, &env, ctx) else {
                        panic!("access view must retain its actual header: {actual:?}");
                    };
                    assert_eq!(emit::emit_type(&header), if sync { "JavaSyncCharset" } else { "JavaLocalCharset" });
                }
                for name in ["java.nio.charset.Charset", "java"] {
                    let mut binder = env.clone();
                    binder.insert_type_param_declaration(name, None);
                    assert!(plan(&actual, &binder, ctx).is_none());
                }
                let mut short = actual.clone();
                short.java_ty = crate::parser::parse_type("Charset");
                if nullable { short.java_ty = crate::types::nullable_java_type(short.java_ty); }
                let mut foreign = env.clone();
                foreign.insert_static_type_alias("Charset", "foreign.Charset");
                assert!(plan(&short, &foreign, ctx).is_none());
                let mut nominal = actual.clone();
                nominal.nominal_java_ty = Some(crate::parser::parse_type("Charset"));
                assert!(plan(&nominal, &foreign, ctx).is_none());
                actual.dispatch = DispatchShape::ErasedObject;
                assert!(plan(&actual, &env, ctx).is_none());
            }
        }
    }

    #[test]
    fn current_native_provider_aliases_retain_owning_slots_and_refuse_replacements() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        let ctx = tests::lower_test_ctx_with_facts(facts);
        let env = ShapeEnv::new();
        for (short, full) in [("Charset", "java.nio.charset.Charset"), ("ByteBuffer", "java.nio.ByteBuffer")] {
            for name in [short, full] {
                for nullable in [false, true] {
                    let mut actual = RustSlotShape::for_storage(crate::parser::parse_type(name));
                    if nullable { actual.java_ty = crate::types::nullable_java_type(actual.java_ty); }
                    let recipe = external_original_reference::header(&actual, env.type_env(), ctx)
                        .expect("current native provider certifies the actual emitted alias");
                    let Some(Retain::Header { header, .. }) = plan(&actual, &env, ctx) else {
                        panic!("builtin mapping must not bypass owning snapshots: {actual:?}");
                    };
                    assert!(recipe.matches_emitted_owner(&emit::emit_type(&header)));
                    for ownership in [OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
                        let mut loan = actual.clone();
                        loan.ownership = ownership;
                        loan.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
                        assert!(matches!(plan(&loan, &env, ctx), Some(Retain::Header { .. })), "{loan:?}");
                    }
                    for axis in 0..4 {
                        let mut bad = actual.clone();
                        match axis {
                            0 => bad.view = ViewShape::Str,
                            1 => bad.dispatch = DispatchShape::ErasedObject,
                            2 => bad.nominal_java_ty = Some(crate::parser::parse_type("foreign.Charset")),
                            _ => bad.erased_reference_storage.require_canonical_at(&[]),
                        }
                        assert!(external_original_reference::header(&bad, env.type_env(), ctx).is_none(),
                            "invalid physical slot must not borrow a native provider receipt {axis}: {bad:?}");
                    }
                    let mut replaced = ctx.facts.clone();
                    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                        type_name: full.into(), rust_type_name: recipe.physical_owner(),
                        reference_identity_method: Some("java_identity_eq".into()),
                        provenance: crate::facts::FactProvenance::UserOverride,
                    });
                    assert!(plan(&actual, &env, LowerCtx { facts: &replaced, ..ctx }).is_none(), "same-path replacement {name}");
                }
            }
            let mut binder = env.clone();
            binder.insert_type_param_declaration(short, None);
            let actual = RustSlotShape::for_storage(crate::parser::parse_type(short));
            assert!(plan(&actual, &binder, ctx).is_none(), "lexical binder {short}");
        }
    }

    #[test]
    fn original_native_provider_identity_snapshots_precede_rhs_reference_mutation() {
        const SOURCE: &str = r#"
import java.nio.charset.Charset;
import java.nio.ByteBuffer;
class NativeProviderIdentityProbe {
    static boolean charsetQualified(Charset shortReference, java.nio.charset.Charset qualified, Charset replacement) {
        return qualified == (shortReference = (qualified = replacement));
    }
    static boolean charsetShort(Charset shortReference, java.nio.charset.Charset qualified, Charset replacement) {
        return shortReference == (qualified = (shortReference = replacement));
    }
    static boolean bufferQualified(ByteBuffer shortReference, java.nio.ByteBuffer qualified, ByteBuffer replacement) {
        return qualified == (shortReference = (qualified = replacement));
    }
    static boolean bufferShort(ByteBuffer shortReference, java.nio.ByteBuffer qualified, ByteBuffer replacement) {
        return shortReference == (qualified = (shortReference = replacement));
    }
}
"#;
        let batch = native_path_original_contracts::prepared_original_batch(vec![("NativeProviderIdentityProbe.java", SOURCE)]);
        // The helper selects the actual Java declaration by its emitted
        // snake-case method key; keep the original camel-case source intact.
        for name in ["charset_qualified", "charset_short", "buffer_qualified", "buffer_short"] {
            let (ctx, env, method) = native_path_original_contracts::prepared_batch_method(batch, "NativeProviderIdentityProbe", name);
            let Stmt::Return(Some(Expr::Binary { left, right, .. })) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual source identity operation"); };
            for operand in [left.as_ref(), right.as_ref()] {
                let actual = physical_call_value_shape(operand, &env, ctx);
                assert!(matches!(plan(&actual, &env, ctx), Some(Retain::Header { .. })), "{name}: {actual:?}");
            }
            let value = lower(BinaryOp::Eq, left, right, &env, ctx, &ExprRefinements::default())
                .expect("complete native owners use the ordered snapshot seam");
            let text = emit::emit_expr(&value);
            assert!(text.contains("java_reference_equals("), "{name}: {text}");
            assert!(!text.contains("compile_error!") && !text.contains(".as_ref() =="), "{name}: {text}");
            let first_snapshot = text.find("let __java_reference_snapshot").expect("retained lhs owner");
            let first_clone = text.find("::clone(").expect("reference-owning Clone, not a held operand borrow");
            let mutation = ["qualified =", "short_reference ="].iter().filter_map(|needle| text.find(needle)).min()
                .expect("actual nested rhs assignments remain emitted");
            assert!(first_snapshot < mutation && first_clone < mutation, "lhs owner must be retained before either rhs assignment: {name}: {text}");
            assert!(text.matches("let __java_reference_snapshot").count() >= 2, "both operands retain their original owners: {name}: {text}");
        }
    }
}
