//! A direct retained Map key view can produce a fresh Object[] allocation
//! without converting its typed key storage to an erased Map payload.
use super::*;

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(RustExpr, RustSlotShape)> {
    let object = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    if !ctx.facts.java_string_identity_representation
        || ctx.facts.original_object_equals_context.is_none()
        || !native_object_erasure_uses_default_backend(&object, ctx)
    {
        return None;
    }
    let Expr::Call {
        receiver: Some(view),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if !args.is_empty() || !matches!(name.as_str(), "toArray" | "to_array") {
        return None;
    }
    let Expr::Call {
        receiver: Some(receiver),
        name: view_name,
        args: view_args,
        resolved: view_resolved,
        ..
    } = view.as_ref()
    else {
        return None;
    };
    if !view_args.is_empty() || !matches!(view_name.as_str(), "keySet" | "key_set") {
        return None;
    }
    let selected_operation = |receiver: &Expr, name, args, resolved| {
        if crate::call_plan::facade_abi_for_receiver_call(
            receiver,
            name,
            args,
            ctx.facts,
            ctx.external_index,
            env.type_env(),
        )
        .is_some_and(|abi| {
            matches!(
                abi.provenance,
                crate::facts::FactProvenance::UserOverride
                    | crate::facts::FactProvenance::ExternalLibraryPack
            )
        }) {
            return None;
        }
        match plan_call_expr_with_lower_context(Some(receiver), name, args, resolved, ctx, env) {
            CallExprPlan::Target(CallTargetPlan::NativeCollectionMethod { method, .. }) => {
                Some(method)
            }
            _ => None,
        }
    };
    if !matches!(
        selected_operation(view, name, args, resolved.as_ref()),
        Some(NativeCollectionMethod::ToArray {
            has_destination: false
        })
    ) || !matches!(
        selected_operation(receiver, view_name, view_args, view_resolved.as_ref()),
        Some(NativeCollectionMethod::MapKeys)
    ) {
        return None;
    }
    let parent = retained_semantic_map_shape(receiver, env, ctx)?;
    if parent.native_allocation.sync() {
        return None;
    }
    let source = capture_retained_map_reference(receiver, &parent, env, ctx);
    use crate::runtime_support::RuntimeNeed;
    let (keys, boxing, runtime) = if parent.view == ViewShape::CheckedHashMap {
        let keys = receiver_method_call_projection_exact(source, "key_array_headers_result", vec![]);
        (apply_result_value_policy_from_ctx(keys, ctx),
            "|header| header.map(|header| Box::new(header) as Box<dyn std::any::Any>)",
            RuntimeNeed::NativeCheckedHashMap)
    } else {
        let key = native_collection_child_result_shape(&parent, 0, ctx)?;
        let java = crate::types::without_nullable(&key.java_ty);
        let generic = matches!(java, JavaType::Named { name, args } if args.is_empty()
            && env.type_env().is_type_parameter_name(name)
            && ctx.current_method_decl.zip(ctx.current_type)
                .and_then(|(method, owner)| Some((find_preferred_emitted_context_type_by_key(ctx, owner)?, method)))
                .is_some_and(|(owner, method)| ctx.signatures.requires_generic_list_query(owner, method, name)));
        if !generic && !native_string_materialization_has_header(&key, ctx) {
            return None;
        }
        let keys = function_call_projection(
            RustExpr::path(["java_native_map_keys_snapshot"]),
            vec![force_shared_borrow_projection(source), retained_map_copy_callback(&key)],
        );
        (keys, "|key| JavaListQueryReference::into_list_query_header(key).map(|header| Box::new(header) as Box<dyn std::any::Any>)",
            RuntimeNeed::ErasedObjectCore)
    };
    Some(fresh_object_key_array(keys, boxing, object, runtime, ctx))
}

pub(super) fn lower_checked_tree_snapshot(
    view: RustExpr,
    ctx: LowerCtx,
) -> (RustExpr, RustSlotShape) {
    let keys = receiver_method_call_projection_exact(view, "key_array_headers", vec![]);
    fresh_object_key_array(
        keys,
        "|header| header.map(|header| Box::new(header) as Box<dyn std::any::Any>)",
        JavaType::Named { name: "java.lang.Object".into(), args: vec![] },
        crate::runtime_support::RuntimeNeed::NativeCheckedTreeMap,
        ctx,
    )
}

fn fresh_object_key_array(
    keys: RustExpr,
    boxing: &str,
    object: JavaType,
    runtime: crate::runtime_support::RuntimeNeed,
    ctx: LowerCtx,
) -> (RustExpr, RustSlotShape) {
    let boxed = receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(keys, "into_iter", vec![]),
        "map",
        vec![RustExpr::raw_leaf(boxing)],
    );
    let values = typed_collect_projection(boxed, "Vec<Option<Box<dyn std::any::Any>>>");
    let backing = RustSlotShape::for_storage(JavaType::Array(Box::new(
        crate::types::nullable_java_type(object),
    )));
    let mut result = backing.clone();
    result.view = ViewShape::ReferenceArray;
    let value = fresh_java_array_value_with_class_for_slot(
        values,
        backing,
        Some("[Ljava.lang.Object;".into()),
        &Slot::Assignment(result.clone()),
        ctx,
    );
    let need = crate::runtime_support::RuntimeNeeds::one(runtime);
    (need.preserve(value), result)
}
