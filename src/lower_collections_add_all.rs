//! Lowering for the authenticated stock fixed-array Collection helper.
use super::*;
use crate::native_collections_add_all::{FactoryStorage, FreshCollection, factory_storage};

fn factory<'a>(expr: &Expr, ctx: LowerCtx<'a>, allocation: bool) -> Option<FactoryStorage<'a>> {
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let method = ctx.current_method_decl?;
    [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .find_map(|program| {
            let scope = prepared.constructor_body_scope(program).ok().flatten()?;
            let factory = factory_storage(owner, method, &scope, ctx.facts)?;
            let original = if allocation {
                factory.birth
            } else {
                factory.call
            };
            crate::original_java_authority::exact_expr_image(original, expr).then_some(factory)
        })
}

pub(super) fn lower_set_birth(expr: &Expr, slot: &Slot, ctx: LowerCtx<'_>) -> Option<RustExpr> {
    let target = slot_target_shape(slot)?;
    if target.view != ViewShape::CheckedHashSet || !matches!(expr, Expr::New { .. }) {
        return None;
    }
    if factory(expr, ctx, true)?.kind != FreshCollection::Set {
        return None;
    }
    let value = function_call_projection(RustExpr::path(["JavaCheckedHashSet", "new"]), Vec::new());
    let value = if target.optional_element_type().is_some() {
        option_some_projection(value)
    } else {
        value
    };
    let needs = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCheckedHashMap,
    );
    Some(RustExpr::shaped_as(
        RustExprShape::SlotAdapted,
        Some(target.clone()),
        needs.preserve(value),
    ))
}

pub(super) fn lower(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustExpr> {
    let Expr::Call { name, args, .. } = expr else {
        return None;
    };
    if name != "addAll" {
        return None;
    }
    let [destination, array] = args.as_slice() else {
        return None;
    };
    let factory = factory(expr, ctx, false)?;
    let destination_shape = physical_call_value_shape(destination, env, ctx);
    let array_shape = physical_call_value_shape(array, env, ctx);
    let destination_ok = match factory.kind {
        FreshCollection::List => {
            destination_shape.native_allocation.interior_mutable()
                && !destination_shape.native_allocation.sync()
        }
        FreshCollection::Set => destination_shape.view == ViewShape::CheckedHashSet,
    };
    if !destination_ok
        || !array_shape.native_allocation.interior_mutable()
        || array_shape.native_allocation.sync()
    {
        return Some(crate::unsupported::compile_error_expr(
            "stock Collections.addAll needs the retained destination and original reference array",
        ));
    }
    let borrow = |expression, shape: &RustSlotShape| {
        let value = lower_expr(expression, env, ctx);
        if shape.optional_element_type().is_some() {
            receiver_method_call_projection_exact(value, "as_ref", vec![])
        } else {
            let value = if shape.ownership == OwnershipShape::Owned {
                force_shared_borrow_projection(value)
            } else {
                value
            };
            option_some_projection(value)
        }
    };
    let add = match factory.kind {
        FreshCollection::List => {
            "|destination, item| destination.borrow_mut().list_add_result(item)"
        }
        FreshCollection::Set => "|destination, item| destination.add_result(item)",
    };
    let call = function_call_projection(
        RustExpr::path(["java_collections_add_all_array_result"]),
        vec![
            borrow(destination, &destination_shape),
            borrow(array, &array_shape),
            RustExpr::raw_leaf(add),
        ],
    );
    let needs = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCollectionsArrayAdd,
    );
    Some(needs.preserve(apply_result_value_policy_from_ctx(call, ctx)))
}
