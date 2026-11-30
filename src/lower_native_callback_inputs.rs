use super::*;

#[derive(Clone, Debug, PartialEq)]
enum InputOrigin<'source> {
    Retained,
    ReferenceStream {
        stage: &'source Expr,
        target: RustSlotShape,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SelectedCallbackInputs<'source> {
    parent: RustSlotShape,
    descriptor: crate::stdlib::FunctionalInterfaceShape,
    inputs: Vec<RustSlotShape>,
    origin: InputOrigin<'source>,
}

fn payload_owned(shape: &RustSlotShape) -> RustSlotShape {
    let mut shape = shape.clone();
    if let Some(payload) = shape.optional_element_type() {
        shape.java_ty = payload;
    }
    shape.ownership = OwnershipShape::Owned;
    shape
}
fn authoritative(p: crate::facts::FactProvenance) -> bool {
    p != crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(p)
            >= crate::effective_facts::fact_precedence_key(
                crate::facts::FactProvenance::BuiltinExternalModel,
            )
}

// Native shape detection alone does not veto same-spelling method/type/crate
// replacements. Preserve winner precedence, including typed facade/effect rows.
fn native_descriptor(
    parent: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<crate::stdlib::FunctionalInterfaceShape> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let JavaType::Named { name, args } = &parent.java_ty else {
        return None;
    };
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    let key = if canonical == "java.lang.Iterable" {
        "Iterable".to_string()
    } else {
        crate::stdlib::native_functional_owner(&canonical).to_string()
    };
    // A foreign package leaf is never a standard-owner permission.
    if key.contains('.')
        || env.type_env().is_type_parameter_name(name)
        || java_type_is_in_scope_type_parameter(&parent.java_ty, ctx)
        || ctx.source_symbols.has_source_type(name)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        || source_lambda_contract(parent, ctx).is_some()
    {
        return None;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    let descriptor = effective.native_functional_carrier(&parent.java_ty)?;
    let logical_inputs = descriptor.input_types(args)?;
    // Also require a complete result instantiation (void SAM has no result).
    if descriptor.returns().is_some() {
        descriptor.return_type(args)?;
    }
    // The fixed native SAM catalog represents every declared type parameter
    // in an input/result role; extra args must not be silently ignored.
    let generic_arity = descriptor
        .inputs()
        .iter()
        .copied()
        .chain(descriptor.returns())
        .filter_map(|role| role.type_argument_projection().map(|(index, _)| index + 1))
        .max()
        .unwrap_or(0);
    if args.len() != generic_arity {
        return None;
    }
    let arity = descriptor.inputs().len();
    if logical_inputs.len() != arity {
        return None;
    }
    let qualified = if key == "Comparator" {
        "java.util.Comparator".to_string()
    } else if matches!(key.as_str(), "Iterable" | "Runnable" | "Comparable") {
        format!("java.lang.{key}")
    } else {
        format!("java.util.function.{key}")
    };
    for owner in [name.as_str(), key.as_str(), qualified.as_str()] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || effective
                .external_rust_crate_mapping_pack_for_type(owner)
                .is_some()
            || effective.external_crate_rust_type_name_for(owner).is_some()
            || ctx
                .facts
                .external_crate_type_mapping_for(owner)
                .is_some_and(|r| authoritative(r.provenance))
            || ctx.facts.hierarchy_overrides.iter().any(|r| {
                authoritative(r.provenance)
                    && crate::stdlib::native_functional_owner(
                        &crate::stdlib::canonical_external_receiver_type_key(&r.type_name),
                    ) == key
            })
        {
            return None;
        }
        let method = descriptor.method();
        if ctx
            .facts
            .facade_abi_for_external_call(owner, method, arity, &logical_inputs)
            .is_some_and(|r| authoritative(r.provenance))
            || ctx
                .facts
                .external_crate_api_mapping_for_receiver(owner, method, Some(arity))
                .is_some_and(|r| authoritative(r.provenance))
            || ctx
                .facts
                .external_rust_result_for_receiver(Some(owner), method, Some(arity))
                .is_some_and(|r| authoritative(r.provenance))
            || ctx
                .facts
                .external_rust_return_type_for_receiver(Some(owner), method, Some(arity))
                .is_some_and(|r| authoritative(r.provenance))
            || (ctx.facts.external_api_effect_facts.iter().any(|r| {
                authoritative(r.provenance)
                    && r.method_name == method
                    && r.arg_count.is_none_or(|n| n == arity)
                    && r.receiver_type.as_deref().is_none_or(|candidate| {
                        crate::stdlib::native_functional_owner(
                            &crate::stdlib::canonical_external_receiver_type_key(candidate),
                        ) == key
                    })
            }) && ctx
                .facts
                .external_api_effect_for_call(Some(owner), method, &logical_inputs)
                .is_some_and(|r| authoritative(r.provenance)))
        {
            return None;
        }
    }
    Some(descriptor)
}

impl<'source> SelectedCallbackInputs<'source> {
    pub(super) fn retained(parent: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<Self> {
        let parent = payload_owned(parent);
        let descriptor = native_descriptor(&parent, env, ctx)?;
        // Current facade selection must agree; owning Sync is not child Sync.
        functional_interface_facade_rust_name(&parent.java_ty, env, ctx)?;
        crate::slot_render::functional_slot_carrier_name(
            &parent,
            &crate::effective_facts::EffectiveFacts::new(ctx.facts),
        )?;
        let inputs = crate::shape_projection::retained_native_functional_input_shapes(
            &parent,
            ctx.facts,
            ctx.representations,
        )?;
        if inputs.len() != descriptor.inputs().len() {
            return None;
        }
        Some(Self {
            parent,
            descriptor,
            inputs,
            origin: InputOrigin::Retained,
        })
    }

    pub(super) fn reference_stream(
        stage: &'source Expr,
        target: &RustSlotShape,
        env: &ShapeEnv,
        ctx: LowerCtx,
    ) -> Option<Self> {
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            resolved,
            ..
        } = stage
        else {
            return None;
        };
        if source_call_has_declared_implementation(stage, env, ctx) {
            return None;
        }
        if let Some(call) = resolved {
            if call.kind != crate::java_ir::CallKind::Instance
                || !call.invocation_is_consistent()
                || crate::stdlib::canonical_external_receiver_type_key(&call.declaring_type)
                    != "Stream"
                || ctx.source_symbols.has_source_type(&call.declaring_type)
                || crate::call_plan::java_type_owner_is_parsed_source(
                    &call.declaring_type,
                    env.type_env(),
                    ctx.facts,
                )
            {
                return None;
            }
        }
        if args.len() != 1 {
            return None;
        }
        let method = match name.as_str() {
            "map" => "map",
            "filter" => "filter",
            "mapToInt" | "map_to_int" => "mapToInt",
            "mapToLong" | "map_to_long" => "mapToLong",
            "mapToDouble" | "map_to_double" => "mapToDouble",
            _ => return None,
        };
        if let Some(call) = resolved {
            let selected_method = match call.rust_name.as_str() {
                "map" => "map",
                "filter" => "filter",
                "mapToInt" | "map_to_int" => "mapToInt",
                "mapToLong" | "map_to_long" => "mapToLong",
                "mapToDouble" | "map_to_double" => "mapToDouble",
                _ => return None,
            };
            if selected_method != method || call.arg_target_types.len() != 1 {
                return None;
            }
        }
        let source = infer_expr_shape_with_context(receiver, env, ctx.expr_shape_context());
        let JavaType::Named { name: owner, .. } = crate::types::without_nullable(&source.java_ty)
        else {
            return None;
        };
        if crate::stdlib::canonical_external_receiver_type_key(owner) != "Stream"
            || ctx.source_symbols.has_source_type(owner)
            || env.type_env().is_type_parameter_name(owner)
            || java_type_is_in_scope_type_parameter(&source.java_ty, ctx)
            || crate::call_plan::java_type_owner_is_parsed_source(owner, env.type_env(), ctx.facts)
        {
            return None;
        } // Primitive stream receivers remain on existing ABI.
        let target_ty = target
            .optional_element_type()
            .unwrap_or_else(|| target.java_ty.clone());
        let JavaType::Named {
            name: target_owner, ..
        } = crate::types::without_nullable(&target_ty)
        else {
            return None;
        };
        let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
        let target_key = crate::stdlib::canonical_external_receiver_type_key(target_owner);
        if !(target_key == "Stream"
            || crate::call_plan::PrimitiveStreamKind::for_owner(target_owner).is_some())
            || ctx.source_symbols.has_source_type(target_owner)
            || env.type_env().is_type_parameter_name(target_owner)
            || java_type_is_in_scope_type_parameter(&target_ty, ctx)
            || crate::call_plan::java_type_owner_is_parsed_source(
                target_owner,
                env.type_env(),
                ctx.facts,
            )
        {
            return None;
        }
        let target_qualified = if target_key.contains('.') {
            target_key.clone()
        } else {
            format!("java.util.stream.{target_key}")
        };
        for owner in [
            target_owner.as_str(),
            target_key.as_str(),
            target_qualified.as_str(),
        ] {
            if !effective.allows_platform_hierarchy_fallback(owner)
                || effective
                    .external_rust_crate_mapping_pack_for_type(owner)
                    .is_some()
                || effective.external_crate_rust_type_name_for(owner).is_some()
                || ctx
                    .facts
                    .external_crate_type_mapping_for(owner)
                    .is_some_and(|r| authoritative(r.provenance))
                || ctx.facts.hierarchy_overrides.iter().any(|r| {
                    authoritative(r.provenance)
                        && crate::stdlib::canonical_external_receiver_type_key(&r.type_name)
                            == target_key
                })
            {
                return None;
            }
        }
        let output = crate::types::stream_element_type(&target_ty)?;
        let callback_ty =
            crate::stream::owned_stream_stage_callback_type(method, &source.java_ty, &output)?;
        // Poly callback selection needs the actual contextual SAM. Existing
        // argument-types helper omits mapTo* poly forms; do not use Unknown.
        let argument_ty = if matches!(
            &args[0],
            Expr::Lambda { .. } | Expr::MethodReference { .. } | Expr::Literal(Literal::Null)
        ) {
            callback_ty.clone()
        } else {
            crate::types::infer_expr_type(&args[0], env.type_env())
        };
        for spelling in [name.as_str(), method] {
            if !crate::call_plan::native_reference_stream_operation_backend(
                spelling,
                &[argument_ty.clone()],
                ctx.facts,
            ) {
                return None;
            }
        }
        let mut parent = RustSlotShape::for_storage(callback_ty);
        for (path, placement) in &source.nested_native_allocations {
            if path.first() == Some(&0) {
                parent.require_native_allocation_at(path, *placement);
            }
        }
        parent.inherit_nested_collection_views(&source);
        if method != "filter" {
            for (path, placement) in &target.nested_native_allocations {
                if path.first() == Some(&0) {
                    let mut result = path.clone();
                    result[0] = 1;
                    parent.require_native_allocation_at(&result, *placement);
                }
            }
            parent.inherit_nested_collection_views(target);
        }
        let parent = payload_owned(&parent);
        let descriptor = native_descriptor(&parent, env, ctx)?;
        let mut input = crate::stream_shape::infer_stream_source_element_shape_with_context(
            receiver,
            env,
            ctx.expr_shape_context(),
            ctx.facts,
        )?;
        input.ownership = OwnershipShape::Owned;
        if matches!(input.view, ViewShape::Str | ViewShape::Slice) {
            input.view = ViewShape::Native;
        }
        if descriptor.inputs().len() != 1 {
            return None;
        }
        Some(Self {
            parent,
            descriptor,
            inputs: vec![input],
            origin: InputOrigin::ReferenceStream {
                stage,
                target: target.clone(),
            },
        })
    }

    /// Logical input authority comes from the selected native descriptor and
    /// its retained nominal parent, never from a lambda body destination.
    pub(super) fn void_logical_inputs(
        &self,
        callback: &RustSlotShape,
        env: &ShapeEnv,
        ctx: LowerCtx,
    ) -> Option<Vec<JavaType>> {
        self.inputs(callback, env, ctx)?;
        if self.descriptor.returns().is_some() {
            return None;
        }
        let nominal = self.parent.nominal_java_type();
        let JavaType::Named { name, args } = crate::types::without_nullable(nominal) else {
            return None;
        };
        let JavaType::Named {
            name: physical_name,
            ..
        } = &self.parent.java_ty
        else {
            return None;
        };
        if crate::stdlib::canonical_external_receiver_type_key(name)
            != crate::stdlib::canonical_external_receiver_type_key(physical_name)
        {
            return None;
        }
        self.descriptor.input_types(args)
    }

    // Replays current facts/providers/shape at each recursive callback entry;
    // does not silently fall back to nominal inline inputs on mismatch.
    pub(super) fn inputs<'a>(
        &'a self,
        callback: &RustSlotShape,
        env: &ShapeEnv,
        ctx: LowerCtx,
    ) -> Option<&'a [RustSlotShape]> {
        if payload_owned(callback) != self.parent {
            return None;
        }
        let replay = match &self.origin {
            InputOrigin::Retained => Self::retained(callback, env, ctx)?,
            InputOrigin::ReferenceStream { stage, target } => {
                Self::reference_stream(stage, target, env, ctx)?
            }
        };
        (replay == *self).then_some(self.inputs.as_slice())
    }
}
