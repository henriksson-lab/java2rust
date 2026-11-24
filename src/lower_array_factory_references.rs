//! A generator terminal keeps the array actually returned by the callback.
//! No factory is replaced by a Vec allocation or discarded as a type token.
use super::*;

fn array_factory_nominal_type(ty: &JavaType) -> JavaType {
    if let Some(inner) = crate::types::optional_element_type(ty) {
        return array_factory_nominal_type(&inner);
    }
    match crate::types::without_nullable(ty) {
        JavaType::Array(inner) => JavaType::Array(Box::new(array_factory_nominal_type(inner))),
        JavaType::String => JavaType::Named {
            name: "String".into(),
            args: vec![],
        },
        JavaType::Named { name, args } => JavaType::Named {
            name: crate::stdlib::canonical_external_receiver_type_key(name),
            args: args.iter().map(array_factory_nominal_type).collect(),
        },
        other => other.clone(),
    }
}

fn reference_target(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::MethodReference {
            target,
            method,
            receiver: None,
         ..} if method == "new" => Some(target),
        Expr::Cast { expr, .. } => reference_target(expr),
        _ => None,
    }
}

fn annotate_callback_result(expr: &mut RustExpr, ty: &str) {
    match expr {
        RustExpr::Closure { return_type, .. } => *return_type = Some(RustType::Raw(ty.to_owned())),
        RustExpr::WithRuntime { expr, .. }
        | RustExpr::Shaped { expr, .. }
        | RustExpr::Grouped(expr) => annotate_callback_result(expr, ty),
        RustExpr::Block {
            tail: Some(expr), ..
        } => annotate_callback_result(expr, ty),
        _ => {}
    }
}

/// Build a local operation view over the actual returned typed owner. The
/// runtime component descriptor performs ASE checking before decoding/storing.
/// The codec's Clone is admitted only for a concrete Java header-copy recipe.
fn checked_store_body(
    array: &RustSlotShape,
    _item: &RustSlotShape,
    array_name: &str,
    item_name: &str,
    index_name: &str,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<String> {
    let mut child =
        indexed_read_shape_for_access_with_representations(array, ctx.facts, ctx.representations)?;
    let header = child.optional_element_type()?;
    child = optional_element_slot_shape_with_facts(&child, header, ctx.facts);
    child.ownership = OwnershipShape::Owned;
    if native_bulk_pure_header_copy(&child, env, ctx).is_none()
        && !native_string_identity_header(&child, ctx)
    {
        return None;
    }
    if !array.native_allocation.shared() || !array.native_allocation.interior_mutable() {
        return None;
    }
    let runtime = crate::runtime_support::FragmentBuilder::new(ctx.runtime_frame);
    let element = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &child,
        ctx.facts,
        ctx.representations,
    ));
    let mut erased = projected_storage_shape_for_java_type(
        ctx.representations,
        crate::types::optional_java_type(crate::parser::parse_type("java.lang.Object")),
    );
    erased.ownership = OwnershipShape::Owned;
    // This is a local operation parameter, not a new stored Object allocation.
    erased.dispatch = DispatchShape::ErasedObject;
    let value = lower_expr_for_slot(
        &Expr::Var(item_name.into(), Default::default()),
        env,
        Slot::Argument(erased),
        ctx,
    );
    let value = runtime.render_expr(&value);
    let method = if array.native_allocation.sync() {
        "from_shared_array"
    } else {
        "from_local_array"
    };
    Some(format!(
        "let __java_view=JavaReferenceArrayView::{method}(std::clone::Clone::clone(&*{array_name}),std::clone::Clone::clone,java_reference_array_encode_typed::<{element}>,java_reference_array_decode_typed::<{element}>)?.ok_or_else(||JavaException::new(\"IllegalStateException\",\"array generator result has no runtime component descriptor\".to_string()))?; __java_view.set_result({index_name},{value})?"
    ))
}

pub(super) fn lower_stream_generator(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    expected: Option<&RustSlotShape>,
) -> Option<crate::coercion::LoweredExpr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if !crate::call_plan::native_reference_stream_array_generator(expr, env.type_env(), ctx.facts)
        || !matches!(name.as_str(), "toArray" | "to_array")
        || args.len() != 1
        || resolved
            .as_ref()
            .is_some_and(|call| ctx.source_symbols.has_source_type(&call.declaring_type))
    {
        return None;
    }
    let mut parent = infer_expr_shape_with_context(receiver, env, ctx.expr_shape_context());
    let stream_ty = parent
        .optional_element_type()
        .unwrap_or_else(|| parent.java_ty.clone());
    let JavaType::Named { name: owner, .. } = &stream_ty else {
        return None;
    };
    if crate::stdlib::canonical_external_receiver_type_key(owner) != "Stream"
        || ctx.source_symbols.has_source_type(owner)
    {
        return None;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if !effective.allows_platform_hierarchy_fallback(owner)
        || [owner.as_str(), "java.util.stream.Stream"]
            .into_iter()
            .any(|name| {
                effective
                    .external_rust_crate_mapping_pack_for_type(name)
                    .is_some()
                    || ctx
                        .facts
                        .external_crate_type_mapping_for(name)
                        .is_some_and(|m| {
                            m.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                        })
            })
        || effective
            .object_representation_override_strategy_for(&stream_ty)
            .is_some_and(|selected| {
                ctx.facts.hierarchy_overrides.iter().any(|m| {
                    std::ptr::eq(selected, &m.strategy)
                        && m.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                })
            })
    {
        return None;
    }
    let callback = &args[0];
    let int = JavaType::Primitive(PrimitiveType::Int);
    // An explicit functional cast owns the callback result frame; raw array
    // discovery must not erase Comparator<File>[] to raw Comparator[].
    let explicit_result = if let Expr::Cast { ty, .. } = callback {
        if let JavaType::Named { args, .. } = ty {
            crate::effective_facts::EffectiveFacts::new(ctx.facts)
                .native_functional_carrier(ty)
                .and_then(|sam| sam.return_type(args))
        } else {
            None
        }
    } else {
        None
    };
    let array_type = if let Some(result) = explicit_result {
        result
    } else if let Some(target) = reference_target(callback) {
        let discovery = JavaType::Named {
            name: "java.util.function.IntFunction".into(),
            args: vec![JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            }],
        };
        match ctx
            .source_symbols
            .array_constructor_reference_for_functional_target(
                target,
                &discovery,
                &[int.clone()],
                ctx.current_type.unwrap_or_default(),
                env.type_env(),
                ctx.facts,
            ) {
            Ok(Some(selection)) => selection.array_type,
            _ => return None,
        }
    } else {
        let ty = crate::types::infer_expr_type(callback, env.type_env());
        let ty = crate::types::without_nullable(&ty);
        let known = if let JavaType::Named { args, .. } = ty {
            crate::effective_facts::EffectiveFacts::new(ctx.facts)
                .native_functional_carrier(ty)
                .and_then(|sam| sam.return_type(args))
        } else {
            None
        };
        let referenced = if let Expr::MethodReference {
            target,
            method,
            receiver,
         ..} = callback
        {
            crate::resolve::resolve_source_method_reference_with_receiver(
                target,
                receiver.as_deref(),
                method,
                &[int.clone()],
                ctx.current_type.unwrap_or_default(),
                ctx.source_symbols,
                env.type_env(),
                ctx.facts,
            )
            .map(|call| call.return_type)
        } else {
            None
        };
        let expected = expected.map(|s| {
            s.optional_element_type()
                .unwrap_or_else(|| s.java_ty.clone())
        });
        known.or(referenced).or(expected)?
    };
    if !matches!(
        crate::types::without_nullable(&array_type),
        JavaType::Array(_)
    ) {
        return None;
    }
    let array_type = crate::types::without_nullable(&array_type).clone();
    let JavaType::Array(component) = &array_type else {
        return None;
    };
    if matches!(component.as_ref(), JavaType::Primitive(_)) {
        return Some(crate::coercion::LoweredExpr::new(
            crate::unsupported::compile_error_expr(
                "reference Stream.toArray requires a reference array factory",
            ),
            crate::conversion_plan::LoweredType::from_java(array_type),
        ));
    }
    let functional = JavaType::Named {
        name: "java.util.function.IntFunction".into(),
        args: vec![array_type.clone()],
    };
    let actual_callback = infer_expr_shape_with_context(callback, env, ctx.expr_shape_context());
    let actual_ty = actual_callback
        .optional_element_type()
        .unwrap_or_else(|| actual_callback.java_ty.clone());
    let actual_native = crate::effective_facts::EffectiveFacts::new(ctx.facts)
        .native_functional_carrier(&actual_ty)
        .is_some();
    if actual_native
        && !matches!(crate::types::without_nullable(&actual_ty),JavaType::Named{name,..}
        if crate::stdlib::canonical_external_receiver_type_key(name)=="IntFunction")
    {
        return Some(crate::coercion::LoweredExpr::new(
            crate::unsupported::compile_error_expr(
                "Stream.toArray requires the actual IntFunction array descriptor",
            ),
            crate::conversion_plan::LoweredType::from_java(array_type),
        ));
    }
    let mut callback_shape = if actual_native {
        actual_callback.clone()
    } else {
        projected_storage_shape_for_java_type(ctx.representations, functional.clone())
    };
    callback_shape.ownership = OwnershipShape::Owned;
    callback_shape.java_ty = callback_shape
        .optional_element_type()
        .unwrap_or_else(|| callback_shape.java_ty.clone());
    if !actual_native {
        // A fresh invocation adapter adopts the actual selected producer's
        // result domain. No existing IntFunction object is retyped here.
        let input_shape = RustSlotShape::for_storage(int.clone());
        if let Some(produced) = crate::expr_shape::single_input_callback_produced_shape(
            callback,
            &input_shape,
            env,
            ctx.expr_shape_context(),
        ) && matches!(
            crate::types::without_nullable(&produced.java_ty),
            JavaType::Array(_)
        ) {
            callback_shape.require_native_allocation_at(&[0], produced.native_allocation);
            for (path, placement) in &produced.nested_native_allocations {
                let mut result = vec![0];
                result.extend_from_slice(path);
                callback_shape.require_native_allocation_at(&result, *placement);
            }
            // The selected producer owns its complete physical result schema:
            // nullable rows are not recoverable from allocation-domain flags.
            if array_factory_nominal_type(produced.nominal_java_type())
                != array_factory_nominal_type(&array_type)
            {
                return Some(crate::coercion::LoweredExpr::new(
                    crate::unsupported::compile_error_expr(
                        "array generator producer has no matching nominal result schema",
                    ),
                    crate::conversion_plan::LoweredType::from_java(array_type),
                ));
            }
            if let JavaType::Named { args, .. } = &mut callback_shape.java_ty {
                args[0] = produced.java_ty.clone();
            }
            callback_shape
                .erased_reference_storage
                .join(&produced.erased_reference_storage.prefix(&[0]));
            callback_shape.inherit_nested_collection_views(&produced);
            if produced.view != ViewShape::Native
                && !callback_shape
                    .nested_collection_views
                    .iter()
                    .any(|(ty, _)| ty == &produced.java_ty)
            {
                callback_shape
                    .nested_collection_views
                    .push((produced.java_ty.clone(), produced.view.clone()));
            }
        }
        if let Some(expected) = expected {
            // Immediate creation has no prior array header to convert. Its
            // callback result adopts the already solved destination domain
            // at the actual ArrayCreation birth, not after a hidden alias.
            {
                // This is the adapter's solved result ABI, not a conversion
                // of the actual producer's returned header. Existing-header
                // domains were joined upstream by checked-result alias edges.
                callback_shape.require_native_allocation_at(&[0], expected.native_allocation);
                for (path, placement) in &expected.nested_native_allocations {
                    let mut result = vec![0];
                    result.extend_from_slice(path);
                    callback_shape.require_native_allocation_at(&result, *placement);
                }
            }
        }
        // The intrinsic's freshly built invocation adapter requires an owning
        // result header. Existing producers obtain this requirement through
        // their actual result-storage roots; ArrayCreation is born with it.
        // No existing functional object or returned header is retyped.
        callback_shape.require_native_allocation_at(
            &[0],
            crate::storage_strategy::StoragePlacement::new(true, true, false),
        );
        callback_shape.retain_nominal_java_type(&functional);
    }
    let mut array_shape =
        crate::shape_projection::return_shape_for_java_type(ctx.representations, &array_type)?;
    let JavaType::Named {
        args: callback_args,
        ..
    } = &callback_shape.java_ty
    else {
        return None;
    };
    let sam = crate::effective_facts::EffectiveFacts::new(ctx.facts)
        .native_functional_carrier(&callback_shape.java_ty)?;
    if let Some(result) = sam.return_type(callback_args) {
        array_shape =
            crate::shape_projection::return_shape_for_java_type(ctx.representations, &result)?;
    }
    if let Some(result) = sam.returns() {
        crate::shape_projection::inherit_native_functional_value_domain(
            &mut array_shape,
            &callback_shape,
            result,
        );
    }
    let callback_result_rust_type =
        emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &array_shape,
            ctx.facts,
            ctx.representations,
        ));
    let nullable = array_shape.optional_element_type().is_some();
    array_shape.java_ty = array_shape
        .optional_element_type()
        .unwrap_or_else(|| array_shape.java_ty.clone());
    array_shape.ownership = OwnershipShape::Owned;
    let mut generator =
        lower_functional_callback_with_contract(callback, &callback_shape, true, env, ctx);
    let mut item = crate::stream_shape::infer_stream_source_element_shape_with_context(
        receiver,
        env,
        ctx.expr_shape_context(),
        ctx.facts,
    )?;
    item.ownership = OwnershipShape::Owned;
    let source_nullable = parent.optional_element_type().is_some();
    parent.ownership = OwnershipShape::Owned;
    // A retained stage, including map/filter, owns source linking, traversal
    // errors and single terminal consumption. Its references are moved here.
    let source = apply_clone_projection(lower_expr_for_slot(
        receiver,
        env,
        Slot::Assignment(parent.clone()),
        ctx,
    ));
    annotate_callback_result(
        &mut generator,
        &format!("Result<{callback_result_rust_type},JavaException>"),
    );
    let runtime = crate::runtime_support::FragmentBuilder::new(ctx.runtime_frame);
    let mut local = env.clone();
    // Reserve every emitted name before lowering either user expression.
    let mut fresh = |base: &str| {
        let name = local.fresh_local_name(base);
        local.insert_local_shape(name.clone(), RustSlotShape::for_storage(JavaType::Void));
        name
    };
    let source_name = fresh("__java_generated_source");
    let terminal_name = fresh("__java_array_terminal");
    let materializer_name = fresh("__java_array_allocate");
    let sized_name = fresh("__java_array_exact_size");
    let generator_name = fresh("__java_generator");
    let items_name = fresh("__java_generated_items");
    let count_name = fresh("__java_generated_count");
    let array_name = fresh("__java_generated_array");
    let item_name = fresh("__java_generated_item");
    let index_name = fresh("__java_generated_index");
    let position_name = fresh("__java_generated_position");
    let store_name = fresh("__java_array_checked_store");
    // The store closure receives a loan of the original carrier, never a
    // payload Vec and never a newly allocated array.
    let mut array_loan = array_shape.clone();
    array_loan.ownership = OwnershipShape::MutableBorrow;
    array_loan.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    local.insert_local_shape(array_name.clone(), array_loan);
    local.insert_local_shape(item_name.clone(), item.clone());
    local.insert_local_shape(index_name.clone(), RustSlotShape::for_storage(int));
    let propagate = LowerCtx {
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..ctx
    };
    let Some(write) = checked_store_body(
        &array_shape,
        &item,
        &array_name,
        &item_name,
        &index_name,
        &local,
        propagate,
    ) else {
        return Some(crate::coercion::LoweredExpr::new(
            crate::unsupported::compile_error_expr(
                "array generator result lacks a proved owning reference-element codec",
            ),
            crate::conversion_plan::LoweredType::from_java(array_type),
        ));
    };
    let mut allocator_env = local.clone();
    allocator_env.insert_local_shape(array_name.clone(), array_shape.clone());
    let length = lower_expr(
        &Expr::FieldAccess(Box::new(Expr::Var(array_name.clone(), Default::default())), "length".into(), Default::default()),
        &allocator_env,
        propagate,
    );
    let null_check = if nullable {
        format!(
            "let mut {array_name}={array_name}.ok_or_else(||JavaException::new(\"NullPointerException\",std::string::String::new()))?;"
        )
    } else {
        std::string::String::new()
    };
    let source_check = if source_nullable {
        format!(
            "let {source_name}={source_name}.ok_or_else(||JavaException::new(\"NullPointerException\",std::string::String::new()))?;"
        )
    } else {
        std::string::String::new()
    };
    let allocated_type = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &array_shape,
        ctx.facts,
        ctx.representations,
    ));
    let item_type = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &item,
        ctx.facts,
        ctx.representations,
    ));
    let store = format!(
        "move |mut {array_name}: &mut {allocated_type},{index_name}:i32,{item_name}:{item_type}| -> Result<(),JavaException> {{ {write}; Ok(()) }}"
    );
    let text = format!(
        "{{ let {source_name}={}; let mut {generator_name}={}; (|| -> Result<_,JavaException> {{ {source_check} let {terminal_name}={source_name}.begin_array_terminal_result()?; let mut {materializer_name}=|{count_name}:i32,{sized_name}:bool| -> Result<{allocated_type},JavaException> {{ let mut {array_name}={generator_name}({count_name})?; {null_check} let __java_array_length={}; if {sized_name} && __java_array_length!={count_name} {{return Err(JavaException::new(\"IllegalStateException\",\"array generator returned incorrect length\".to_string()));}} if !{sized_name} && __java_array_length<{count_name} {{return Err(JavaException::new(\"IndexOutOfBoundsException\",std::string::String::new()));}} Ok({array_name}) }}; let {store_name}={store}; if let Some({count_name})={terminal_name}.exact_size_if_known() {{if {count_name}>=2147483639_i64 {{return Err(JavaException::new(\"IllegalArgumentException\",\"Stream size exceeds max array size\".to_string()));}} let {array_name}={materializer_name}({count_name} as i32,true)?; {terminal_name}.fill_result({array_name},{store_name}) }}else{{let {items_name}={terminal_name}.collect_result()?; let {count_name}=i32::try_from({items_name}.len()).map_err(|_|JavaException::new(\"IllegalArgumentException\",\"Stream size exceeds max array size\".to_string()))?; let mut {array_name}={materializer_name}({count_name},false)?; for ({position_name},{item_name}) in {items_name}.into_iter().enumerate() {{ let {index_name}={position_name} as i32; {store_name}(&mut {array_name},{index_name},{item_name})?; }} Ok({array_name})}} }})() }}",
        runtime.render_expr(&source),
        runtime.render_expr(&generator),
        runtime.render_expr(&length),
    );
    let value = apply_result_value_policy_from_ctx(RustExpr::Raw(text), ctx);
    let value = RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(array_shape.clone()), value);
    let value = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeStreams,
    )
    .preserve(value);
    Some(crate::coercion::LoweredExpr::new(
        runtime.finish(Some(value))?,
        crate::conversion_plan::LoweredType::Slot(Box::new(array_shape)),
    ))
}

/// A void-compatible factory still allocates and checks its length. Give the
/// private intermediate its real type instead of leaving `None` unconstrained.
pub(super) fn lower_discarded_factory(
    params: &[LambdaParam],
    body: &LambdaBody,
    array_type: &JavaType,
    inputs: &[RustSlotShape],
    returns_result: bool,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> RustExpr {
    let storage = match array_type {
        JavaType::Array(component) if matches!(component.as_ref(), JavaType::Array(_)) => {
            JavaType::Array(Box::new(crate::types::optional_java_type(
                (**component).clone(),
            )))
        }
        _ => array_type.clone(),
    };
    let mut array = projected_storage_shape_for_java_type(ctx.representations, storage);
    array.retain_nominal_java_type(array_type);
    let mut allocation = lower_callback_lambda_expr_with_shapes(
        params,
        body,
        env,
        ctx,
        Some(&array),
        returns_result,
        Some(inputs),
    );
    let allocated = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &array,
        ctx.facts,
        ctx.representations,
    ));
    let result = if returns_result {
        format!("Result<{allocated},JavaException>")
    } else {
        allocated
    };
    fn annotate(expr: &mut RustExpr, ty: &str) {
        match expr {
            RustExpr::Closure { return_type, .. } => {
                *return_type = Some(RustType::Raw(ty.to_owned()))
            }
            RustExpr::WithRuntime { expr, .. }
            | RustExpr::Shaped { expr, .. }
            | RustExpr::Grouped(expr) => annotate(expr, ty),
            RustExpr::Block {
                tail: Some(expr), ..
            } => annotate(expr, ty),
            _ => {}
        }
    }
    annotate(&mut allocation, &result);
    let call = function_call_projection(
        allocation,
        params
            .iter()
            .map(|p| RustExpr::Var(p.name.clone()))
            .collect(),
    );
    let call = if returns_result {
        propagate_result_projection(call)
    } else {
        call
    };
    let tail = if returns_result {
        function_call_projection(RustExpr::path(["Ok"]), vec![RustExpr::Tuple(vec![])])
    } else {
        RustExpr::Tuple(vec![])
    };
    RustExpr::Closure {
        is_move: true,
        params: params
            .iter()
            .zip(inputs)
            .map(|(p, s)| RustClosureParam {
                pattern: p.name.clone(),
                ty: Some(render_callback_param_type(s, ctx)),
            })
            .collect(),
        return_type: None,
        body: RustClosureBody::Expr(Box::new(RustExpr::Block {
            stmts: vec![RustStmt::Expr(call)],
            tail: Some(Box::new(tail)),
        })),
    }
}
