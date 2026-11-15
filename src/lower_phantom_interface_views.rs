//! Whole interface-header forwarding for logically admitted wildcard axes that
//! are absent from every callable ABI. Dependent axes are never erased here.
use super::*;

fn trait_arguments(path: &str, arity: usize, emitted_trait: &str) -> Option<Vec<String>> {
    let RustType::Generic { base, args } = crate::rust_ir::rust_type_arg_projection_or_raw(path)
    else {
        return None;
    };
    (base == emitted_trait && args.len() == arity).then(|| args.iter().map(crate::emit::emit_type).collect())
}

pub(super) fn lower(
    expression: &RustExpr,
    actual_java: &JavaType,
    target: &RustSlotShape,
    ctx: LowerCtx,
) -> Option<RustExpr> {
    let runtime_builder = crate::runtime_support::FragmentBuilder::new(ctx.runtime_frame);
    let runtime_fragments = &runtime_builder;
    let result = (|| {
        let JavaType::Named {
            name: actual_name,
            args: actual_args,
        } = actual_java
        else {
            return None;
        };
        let JavaType::Named {
            name: target_name,
            args: target_args,
        } = &target.java_ty
        else {
            return None;
        };
        let DispatchShape::BoxedDynTrait { trait_name } = &target.dispatch else {
            return None;
        };
        if target.ownership != OwnershipShape::Owned
            || !source_subtype_conversion_available(actual_name, target_name, ctx)
        {
            return None;
        }
        let actual_decl = find_context_type_decl_by_erased_name(ctx, actual_name)?;
        let interface = find_context_type_decl_by_erased_name(ctx, target_name)?;
        if !ctx.source_emission.contains_declaration(actual_decl)
            || !ctx.source_emission.contains_declaration(interface) {return None;}
        if actual_decl.kind == TypeKind::Interface
            || actual_args.len() != actual_decl.type_params.len()
        {
            return None;
        }
        let plan = crate::representation_lowering::phantom_interface_view_plan(
            ctx.support_local_type_program,
            interface,
            ctx.signatures,
        )?;
        if !crate::representation_lowering::phantom_interface_view_is_emittable(
            ctx.support_local_type_program,
            interface,
            ctx.signatures,
            ctx.facts,
            ctx.exceptions,
            ctx.representations,
        ) {
            return None;
        }
        let declared = crate::representation_lowering::interface_type_arguments_in_target(
            ctx.support_local_type_program,
            actual_decl,
            interface,
        )?;
        let bindings = actual_decl
            .type_params
            .iter()
            .cloned()
            .zip(actual_args.iter().cloned())
            .collect();
        let from_args = declared
            .iter()
            .map(|arg| crate::resolve::substitute_method_type_variables(arg, &bindings))
            .collect::<Vec<_>>();
        if from_args.len() != plan.arity || target_args.len() != plan.arity {
            return None;
        }
        let mut changes = false;
        for (index, (from, to)) in from_args.iter().zip(target_args).enumerate() {
            if from == to || crate::native_jdk_string::same_default_backend_owner(
                from, to, &crate::effective_facts::EffectiveFacts::new(ctx.facts),
            ) {
                continue;
            }
            // A phantom physical axis is NOT Java covariance. Only the real
            // wildcard assignment context may hide a differing argument.
            if !plan.phantom_indices.contains(&index) || !matches!(to, JavaType::Wildcard(None)) {
                return None;
            }
            changes = true;
        }
        if !changes {
            return None;
        }
        let source_java = JavaType::Named {
            name: target_name.clone(),
            args: from_args,
        };
        let source_shape = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            source_java.clone(),
        );
        let DispatchShape::BoxedDynTrait {
            trait_name: source_trait,
        } = &source_shape.dispatch
        else {
            return None;
        };
        let facts = crate::effective_facts::EffectiveFacts::new(ctx.facts);
        let source_path = crate::slot_render::parameterized_dyn_trait_path(
            source_trait,
            &source_java,
            &facts,
            ctx.representations,
        );
        let target_path = crate::slot_render::parameterized_dyn_trait_path(
            trait_name,
            &target.java_ty,
            &facts,
            ctx.representations,
        );
        // Render both whole trait frames through the normal slot machinery;
        // per-interface wildcard carriers must not be guessed from `Any`.
        let from = trait_arguments(&source_path, plan.arity, &plan.trait_name)?;
        let to = trait_arguments(&target_path, plan.arity, &plan.trait_name)?;
        let args = plan.adapter_type_arguments(&from, &to)?;
        let rendered_target = crate::emit::emit_type(
            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                target,
                ctx.facts,
                ctx.representations,
            ),
        );
        if rendered_target != format!("Box<dyn {target_path}>")
            && rendered_target != format!("std::boxed::Box<dyn {target_path}>")
        {
            return None;
        }
        let placement = crate::storage_strategy::effective_storage_placement(
            ctx.facts.storage_placement_for(actual_name),
            ctx.representations.storage_placement_for(actual_name),
        );
        if !placement.is_implemented() {
            return None;
        }
        let value = if placement.shared()
            && source_constructor_result_needs_storage(expression, actual_name, ctx)
        {
            crate::slot_render::storage_placement_construction_expr(placement, expression.clone())
        } else {
            expression.clone()
        };
        let source = if placement.shared() {
            target_typed_source_into_projection(value, &source_shape, ctx)
        } else {
            box_source_implementor_for_trait_object_projection(value, &source_shape, ctx)
        };
        let adapted = RustExpr::Raw(format!(
            "std::boxed::Box::new({}::<{}>::new({})) as std::boxed::Box<dyn {target_path}>",
            plan.adapter_name,
            args.join(", "),
            runtime_fragments.render_expr(&source),
        ));
        let adapted = if crate::coercion::expr_is_result_propagated(expression) {
            RustExpr::shaped(RustExprShape::ResultPropagated, adapted)
        } else if crate::coercion::rust_expr_is_result_panic_recovered(expression) {
            RustExpr::shaped(RustExprShape::ResultPanicRecovered, adapted)
        } else {
            adapted
        };
        Some(RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),adapted))
    })();
    runtime_builder.finish(result)
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phantom_interface_view_does_not_drop_selected_trait_identity() {
        assert!(trait_arguments("Frame<i32, i32>",2,"Frame").is_some());
        assert!(trait_arguments("Frame<Box<dyn std::any::Any>, Item, JavaString>",3,"Frame").is_some());
        assert!(trait_arguments("MappedFrame<i32, i32>",2,"Frame").is_none());
        assert!(trait_arguments("mapped::Frame<i32, i32>",2,"Frame").is_none());
    }
}
