//! Calls on a published checked HashMap keep its own reference header.
use super::*;
use crate::original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, ReceiverRole};

pub(super) fn direct_parent_conversion(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<String> {
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(ty, ctx.facts)?;
    if layout.is_linked() { return None; }
    let parent = ctx.signatures.field_shape(&ty.name, "__java_super")?;
    if parent.view != ViewShape::CheckedHashMap || parent.native_allocation.sync() {
        return None;
    }
    let parent = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(parent, ctx.facts, ctx.representations));
    let name = crate::java_naming::rust_name_for_java_named_type(&ty.name);
    let binders = ty.type_params.join(", ");
    let mut conversion = format!(
        "impl<{binders}> From<&{name}<{binders}>> for {parent} {{\n    \
         fn from(source: &{name}<{binders}>) -> Self {{ source.__java_super.clone() }}\n}}"
    );
    let placement = source_shared_storage_placement(&ty.name, ctx);
    if placement.shared() && placement.is_implemented() && !placement.sync() {
        let parameters = crate::item_assembly::rust_impl_params_for_source_type(
            ty, ctx.support_local_type_program, Some(ctx.representations),
        ).join(", ");
        let owner = placement.wrap(format!("{name}<{binders}>"));
        let payload = if placement.interior_mutable() { "source.borrow()" } else { "source" };
        conversion.push_str(&format!(r#"
impl<{parameters}> From<{owner}> for {parent} {{
    fn from(source: {owner}) -> Self {{
        let table = {{ {payload}.__java_super.clone() }};
        table.with_source(source)
    }}
}}
"#));
    }
    Some(conversion)
}

pub(super) fn source_alias_shape<'a>(
    binding: &crate::binding_id::BindingId, ctx: LowerCtx<'a>,
) -> Option<&'a RustSlotShape> {
    let method = ctx.current_method_decl?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    ctx.signatures.checked_source_map_alias_shape(owner, method, binding)
}

pub(super) fn lower_source_alias_initializer(
    expr: &Expr,
    target: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> RustExpr {
    let fail = || crate::unsupported::compile_error_expr(
        "proved checked map alias requires the original shared SOURCE owner",
    );
    let Expr::Var(_, _) = expr else { return fail(); };
    let actual = physical_call_value_shape(expr, env, ctx);
    let Some(name) = concrete_java_type_name(crate::types::without_nullable(&actual.java_ty)) else { return fail(); };
    let Some(owner) = find_context_type_decl_by_erased_name(ctx, name) else { return fail(); };
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !placement.shared() || !placement.is_implemented() || placement.sync()
        || target.view != ViewShape::CheckedHashMap || actual.optional_element_type().is_some()
        || ctx.facts.native_hash_map_parent_layouts.lookup(owner, ctx.facts).is_none_or(|layout| layout.is_linked())
    {
        return fail();
    }
    let value = lower_expr_with_refinements(expr, env, ctx, refinements);
    let owned = apply_clone_projection(value);
    let carrier = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        target, ctx.facts, ctx.representations,
    ));
    let projection = function_call_projection(RustExpr::raw_leaf(format!("<{carrier}>::from")), vec![owned]);
    RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), projection)
}

pub(super) fn lower_linked_super(
    ty: &TypeDecl,
    ctor: &ConstructorDecl,
    body: &Block,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    use crate::native_hash_map_parent_layout::LINKED_HASH_MAP;
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(ty, ctx.facts)?;
    let caller = layout.linked_constructor(ctor)?;
    let verified = (|| {
        let prepared = ctx.prepared_original_types?;
        let scope = prepared.constructor_body_scope(ctx.support_local_type_program).ok().flatten()?;
        let selected = scope.chain_selection(caller, ctor, ConstructorEdgeKind::Super).ok().flatten()?;
        let original = selected.original_selection();
        let shape = ctx.signatures.field_shape(&ty.name, "__java_super")?;
        (original.target_binary_owner() == LINKED_HASH_MAP && original.target_module() == "java.base"
            && original.target_origin() == ConstructorTargetOrigin::Class
            && original.declared_erasure_descriptor() == "(IFZ)V" && shape.view == ViewShape::CheckedHashMap
            && source_constructor_returns_result(ty, ctor, ctx)).then_some(())
    })();
    let Some(Stmt::ConstructorInvocation { kind: ConstructorInvocationKind::Super, args, .. }) = body.statements.first() else {
        return None;
    };
    if verified.is_none() || args.len() != 3 {
        return Some(crate::unsupported::compile_error_expr(
            "native LinkedHashMap construction requires its authenticated checked superclass initializer",
        ));
    }
    let mut operands = Vec::new();
    let mut statements = Vec::new();
    for (index, (argument, primitive)) in args.iter().zip([PrimitiveType::Int, PrimitiveType::Float, PrimitiveType::Boolean]).enumerate() {
        let slot = Slot::Argument(RustSlotShape::for_storage(JavaType::Primitive(primitive)));
        let value = lower_expr_for_slot_with_refinements(argument, env, slot, ctx, &ExprRefinements::default());
        let name = env.fresh_local_name(&format!("__java_linked_map_argument_{index}"));
        statements.push(ordered_assignment_let_stmt(&name, value));
        operands.push(RustExpr::Var(name));
    }
    let call = function_call_projection(RustExpr::path(["JavaCheckedHashMap", "with_linked_order_result"]), operands);
    let needs = crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeCheckedHashMap);
    Some(needs.preserve(RustExpr::Block {
        stmts: statements,
        tail: Some(Box::new(propagate_result_projection(call))),
    }))
}

pub(super) fn linked_source_adapter(
    owner: &TypeDecl,
    inventory: Option<&crate::source_emission::SourceCallableEmissionInventory>,
    ctx: LowerCtx<'_>,
) -> Result<Option<String>, String> {
    let Some(layout) = ctx.facts.native_hash_map_parent_layouts.lookup(owner, ctx.facts) else { return Ok(None); };
    let Some(method) = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if layout.linked_hook(method) => Some(method),
        _ => None,
    }) else { return Ok(None); };
    let missing = || format!("native LinkedHashMap requires a checked owning eviction callback for {}", owner.name);
    let inventory = inventory.ok_or_else(missing)?;
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !placement.shared() || !placement.is_implemented() || placement.sync() {
        return Err(missing());
    }
    let signature = ctx.signatures.method_signature(owner, method).ok_or_else(missing)?;
    let [entry] = signature.params() else { return Err(missing()); };
    let entry = entry.shape();
    if entry.view != ViewShape::CheckedLinkedMapEntry || entry.optional_element_type().is_none() {
        return Err(missing());
    }
    let entry_type = rust_type_for_slot_with_facts_and_representations(entry, ctx.facts, ctx.representations);
    let checked = source_protocol_method_call_on_receiver(owner, owner, method,
        RustExpr::Var("source".into()),
        vec![option_some_projection(RustExpr::Var("entry".into()))], &[entry_type], inventory, ctx)
        .ok_or_else(missing)?;
    if checked.source_ok_type != RustType::Bool || !checked.where_bounds.is_empty() {
        return Err(missing());
    }
    let map = ctx.signatures.field_shape(&owner.name, "__java_super").ok_or_else(missing)?;
    if map.view != ViewShape::CheckedHashMap { return Err(missing()); }
    let map = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(map, ctx.facts, ctx.representations));
    let owner_type = rust_use_name_for_source_type(owner);
    let handle = placement.wrap(owner_type.clone());
    let payload = if placement.interior_mutable() { "original.borrow()" } else { "original" };
    let parameters = crate::item_assembly::rust_impl_params_for_source_type(owner, ctx.support_local_type_program, Some(ctx.representations)).join(", ");
    let callback = emit::emit_expr(&checked.checked_call);
    Ok(Some(format!(r#"
impl<{parameters}> From<{handle}> for {map} {{
    fn from(original: {handle}) -> Self {{
        let map = {{ {payload}.__java_super.clone() }};
        map.with_linked_source(original, |source, entry| {callback})
    }}
}}
"#)))
}

pub(super) fn lower_sorted_keys(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let tree = crate::native_checked_map_key_tree::operands(expr)?;
    let parent = physical_call_value_shape(tree.map, env, ctx);
    if parent.view != ViewShape::CheckedHashMap || parent.native_allocation.sync() {
        return None;
    }
    let key = native_collection_child_result_shape(&parent, 0, ctx)?.optional_element_type()?;
    let stock_tree_set = crate::native_operation_backend::default_owner("java.util.TreeSet", ctx.facts)
        && crate::native_operation_backend::default_member(
            "java.util.TreeSet", "new", 1,
            &[JavaType::Named { name: "java.util.Collection".into(), args: vec![] }], ctx.facts,
        );
    if !stock_tree_set { return None; }
    let anonymous = ctx.current_field_initializer.is_some_and(|(owner, field)| {
        current_field_initializer_origin_is_valid(owner, field, ctx)
            && ctx.source_emission.contains_declaration(owner)
            && owner.compiler_anonymous_origin.as_ref().is_some_and(|origin| {
                origin.stocks_retained_sorted_key_initializer(field, expr)
            })
            && crate::native_operation_backend::default_owner("java.util.Map", ctx.facts)
            && crate::native_operation_backend::default_member("java.util.Map", "keySet", 0, &[], ctx.facts)
            && crate::native_operation_backend::default_member("java.util.TreeSet", "iterator", 0, &[], ctx.facts)
    });
    if !anonymous && !selected_named_sorted_keys(expr, &tree, ctx).unwrap_or(false) {
        return None;
    }

    let map = lower_expr_with_refinements(tree.map, env, ctx, refinements);
    let map = materialize_current_self_handle_shared_field_receiver(tree.map, map, env, ctx);
    let map = apply_result_propagation_policy_from_ctx(map, tree.map, env, ctx);
    let map = clone_native_allocation_reference_for_evaluation(map, &parent);
    let retained = env.fresh_local_name("__java_tree_set_source");
    let source = if parent.optional_element_type().is_some() {
        unwrap_required_java_value(RustExpr::Var(retained.clone()), ctx)
    } else {
        RustExpr::Var(retained.clone())
    };
    let value = function_call_projection(
        RustExpr::path(["java_checked_map_sorted_key_iterator"]),
        vec![force_shared_borrow_projection(source)],
    );
    let value = apply_result_value_policy_from_ctx(value, ctx);
    let result = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.Iterator".into(),
        args: vec![key],
    });
    let need = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCheckedMapKeyTree,
    );
    Some((need.preserve(RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&retained, map)],
        tail: Some(Box::new(value)),
    }), result))
}

fn selected_named_sorted_keys(
    expr: &Expr,
    tree: &crate::native_checked_map_key_tree::KeyTree<'_>,
    ctx: LowerCtx<'_>,
) -> Option<bool> {
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    Some([ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return false; };
        let Ok(Some(ctor)) = scope.new_selection_for_type(owner, tree.allocation) else {
            return false;
        };
        let ctor = ctor.original_selection();
        let constructor_is_stock = ctor.kind() == ConstructorEdgeKind::New
            && ctor.context() == &context
            && ctor.target_origin() == ConstructorTargetOrigin::Class
            && ctor.target_binary_owner() == "java.util.TreeSet"
            && ctor.target_module() == "java.base"
            && ctor.declared_erasure_descriptor() == "(Ljava/util/Collection;)V";
        let method_is_stock = |call, name, descriptor, allowed: &[&str]| {
            scope.method_selection(owner, call).ok().flatten().is_some_and(|selected| {
                let original = selected.original_selection();
                let binary = original.target_binary_owner();
                original.context() == &context
                    && allowed.contains(&binary)
                    && original.target_module() == "java.base"
                    && original.target_origin() == "CLASS"
                    && original.receiver_role() == ReceiverRole::Expression
                    && matches!(original.invocation_mode(), InvocationMode::Virtual | InvocationMode::Interface)
                    && original.java_name() == name
                    && original.declared_erasure_descriptor() == descriptor
                    && original.argument_descriptors().is_empty()
                    && !original.declared_varargs()
                    && crate::native_operation_backend::default_owner(binary, ctx.facts)
                    && crate::native_operation_backend::default_member(binary, name, 0, &[], ctx.facts)
            })
        };
        constructor_is_stock
            && method_is_stock(tree.key_view, "keySet", "()Ljava/util/Set;",
                &["java.util.Map", "java.util.HashMap"])
            && method_is_stock(expr, "iterator", "()Ljava/util/Iterator;", &["java.util.TreeSet"])
    }))
}

pub(super) fn lower_field_birth(expr: &Expr, slot: &Slot, ctx: LowerCtx<'_>) -> Option<RustExpr> {
    let target = slot_target_shape(slot)?;
    if target.view != ViewShape::CheckedHashMap || !matches!(expr, Expr::New { .. }) {
        return None;
    }
    let (owner, field) = ctx.current_field_initializer?;
    let proved = !target.native_allocation.sync()
        && ctx.source_emission.contains_declaration(owner)
        && current_field_initializer_origin_is_valid(owner, field, ctx)
        && field.initializer.as_ref().is_some_and(|root| {
            crate::original_java_authority::exact_expr_image(root, expr)
        })
        && ctx.prepared_original_types.is_some_and(|prepared| {
            [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
                prepared.constructor_body_scope(program).ok().flatten().is_some_and(|scope| {
                    crate::native_checked_hash_map_field::selected(owner, field, prepared, &scope, ctx.facts)
                        .is_some()
                })
            })
        });
    if !proved {
        return Some(crate::unsupported::compile_error_expr(
            "checked HashMap field requires its authenticated current allocation",
        ));
    }
    let value = function_call_projection(RustExpr::path(["JavaCheckedHashMap", "new"]), Vec::new());
    let need = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCheckedHashMap,
    );
    Some(RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), need.preserve(value)))
}

pub(super) fn lower_list_birth(
    expr: &Expr,
    env: &ShapeEnv,
    slot: &Slot,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let target = slot_target_shape(slot)?;
    if target.view != ViewShape::ListInterface || target.native_allocation.sync() {
        return None;
    }
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let Expr::New { ty, .. } = expr else { return None; };
    let inherited_birth = ctx.facts.native_hash_map_parent_layouts.lookup(owner, ctx.facts)
        .is_some_and(|layout| layout.array_list_birth(expr));
    let selected_local_birth = || {
        target.native_allocation.interior_mutable() && ctx.prepared_original_types.is_some_and(|prepared| {
            [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
                prepared.constructor_body_scope(program).ok().flatten().is_some_and(|scope| {
                    crate::native_hash_map_parent_layout::selected_empty_array_list_birth(owner, expr, &scope, ctx.facts)
                })
            })
        })
    };
    if !inherited_birth && !selected_local_birth() {
        return None;
    }
    let child = native_collection_child_result_shape(target, 0, ctx)?;
    let mut backing = crate::shape_projection::native_cursor_shape_with_element("java.util.ArrayList", child.clone());
    backing.retain_nominal_java_type(ty);
    backing.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    let value = lower_retained_collection_construction(expr, env, &Slot::Assignment(backing), ctx, refinements)?;
    let copy = erased_collection_reference_copy_operation(&child, ctx)
        .unwrap_or_else(|| RustExpr::path(["std", "clone", "Clone", "clone"]));
    let view = function_call_projection(RustExpr::path(["JavaListView", "from_native_allocation_with_copy"]), vec![value, copy]);
    let view = apply_result_value_policy_from_ctx(view, ctx);
    let mut actual = target.clone();
    actual.java_ty = crate::types::without_nullable(&target.java_ty).clone();
    actual.ownership = OwnershipShape::Owned;
    let adapted = apply_expr_to_slot_via_plan(view, actual, slot, ctx.facts);
    Some(crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeListView)
        .preserve(RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), adapted)))
}

pub(super) fn lower_tree_birth(
    expr: &Expr,
    env: &ShapeEnv,
    slot: &Slot,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    use crate::native_checked_tree_map_field::Birth;
    let target = slot_target_shape(slot)?;
    if target.view != ViewShape::CheckedTreeMap || target.native_allocation.sync() { return None; }
    let Expr::New { args, .. } = expr else { return None; };
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let birth = ctx.facts.native_checked_tree_map_fields.birth(owner, expr, ctx.facts)?;
    let copy_key = || RustExpr::raw_leaf("|key| java_retain_source_capture_field(key)");
    let value = match (birth, args.as_slice()) {
        (Birth::Empty, []) => function_call_projection(RustExpr::path(["JavaCheckedTreeMap", "new"]), vec![copy_key()]),
        (Birth::Comparator, [comparator]) => {
            let shape = tree_comparator_shape(target, ctx)?;
            let comparator = lower_expr_for_slot_with_refinements(comparator, env, Slot::Argument(shape), ctx, refinements);
            function_call_projection(RustExpr::path(["JavaCheckedTreeMap", "with_comparator"]), vec![comparator, copy_key()])
        }
        (Birth::SortedCopy, [source]) => {
            let actual = physical_call_value_shape(source, env, ctx);
            if actual.view != ViewShape::CheckedTreeMap { return None; }
            let source_value = lower_expr_with_refinements(source, env, ctx, refinements);
            let source_value = apply_result_propagation_policy_from_ctx(source_value, source, env, ctx);
            let source_value = if actual.optional_element_type().is_some() {
                unwrap_required_java_value(source_value, ctx)
            } else {
                source_value
            };
            receiver_method_call_projection_exact(source_value, "sorted_copy", vec![])
        }
        _ => return None,
    };
    let needs = crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeCheckedTreeMap);
    Some(needs.preserve(RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), value)))
}

fn tree_comparator_shape(map: &RustSlotShape, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let key = native_collection_child_result_shape(map, 0, ctx)?;
    let comparator = JavaType::Named { name: "java.util.Comparator".into(), args: vec![key.java_ty] };
    Some(RustSlotShape::for_storage(crate::types::nullable_java_type(comparator)))
}

pub(super) fn tree_collection_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), .. } = expr else { return None; };
    let operation = ctx.facts.native_checked_tree_map_fields.selected_view(ctx.current_type?, expr, ctx.facts)?;
    let parent = physical_call_value_shape(receiver, env, ctx);
    crate::shape_projection::checked_tree_collection_shape(&parent, operation, ctx.facts, ctx.representations)
}

pub(super) fn lower_tree_collection_receiver(
    receiver: &Expr,
    shape: &RustSlotShape,
    endpoint: &str,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> RustExpr {
    let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let value = materialize_current_self_handle_shared_field_receiver(receiver, value, env, ctx);
    let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
    let value = if shape.optional_element_type().is_some() {
        unwrap_required_java_value(value, ctx)
    } else {
        value
    };
    receiver_method_call_projection_exact(value, endpoint, Vec::new())
}

fn selected_tree_collection_operation(expr: &Expr, ctx: LowerCtx<'_>) -> Option<&'static str> {
    use crate::original_java_authority::{InvocationMode, ReceiverRole};
    let Expr::Call { args, type_args, .. } = expr else { return None; };
    if !args.is_empty() || !type_args.is_empty() {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else { continue; };
        let Some(selected) = scope.method_selection(owner, expr).ok().flatten() else { continue; };
        let original = selected.original_selection();
        let class = original.target_binary_owner();
        if original.context() != &context || original.target_module() != "java.base"
            || original.target_origin() != "CLASS" || original.receiver_role() != ReceiverRole::Expression
            || original.invocation_mode() != InvocationMode::Interface
            || original.target_source_declaration().is_some() || original.target_source_owner().is_some()
            || original.declared_varargs()
            || !crate::native_operation_backend::default_member(class, original.java_name(), 0, &[], ctx.facts)
        {
            continue;
        }
        match (class, original.java_name(), original.declared_erasure_descriptor()) {
            ("java.util.Collection" | "java.util.Set", "iterator", "()Ljava/util/Iterator;") => return Some("iterator"),
            ("java.util.Collection" | "java.util.Set", "size", "()I") => return Some("size"),
            ("java.util.Iterator", "remove", "()V") => return Some("remove_result"),
            _ => {}
        }
    }
    None
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if let Some(tree) = lower_sorted_keys(expr, env, ctx, refinements) {
        return Some(tree);
    }
    if let Some((parent, method, handle)) = inherited_stock_receiver(expr, ctx) {
        let Expr::Call { args, .. } = expr else { return None; };
        return lower_operation(expr, args, parent, method, handle, env, ctx, refinements);
    }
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
    let parent = physical_call_value_shape(receiver, env, ctx);
    if parent.view == ViewShape::CheckedTreeCollection {
        let Some(endpoint) = selected_tree_collection_operation(expr, ctx) else {
            return Some((crate::unsupported::compile_error_expr(
                "checked TreeMap collection lacks a selected native operation",
            ), parent));
        };
        if endpoint == "remove_result" {
            return Some((crate::unsupported::compile_error_expr(
                "iterator removal requires a checked cursor receiver",
            ), parent));
        }
        let shape = if endpoint == "iterator" {
            crate::shape_projection::retained_native_collection_cursor_shape(
                &parent, NativeCollectionMethod::Iterator, ctx.facts, ctx.representations,
            )?
        } else {
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int))
        };
        return Some((lower_tree_collection_receiver(receiver, &parent, endpoint, env, ctx, refinements), shape));
    }
    if parent.view == ViewShape::CheckedTreeIterator
        && matches!(name.as_str(), "remove")
    {
        if selected_tree_collection_operation(expr, ctx) != Some("remove_result") {
            return Some((crate::unsupported::compile_error_expr(
                "checked TreeMap cursor lacks a selected native removal",
            ), parent));
        }
        let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
        let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
        let value = if parent.optional_element_type().is_some() {
            unwrap_required_java_value(value, ctx)
        } else {
            value
        };
        // Clone the cursor header. The JavaIterator state and its removal
        // position are shared, so the mutable Rust receiver is a short loan.
        let cursor = apply_clone_projection(force_shared_borrow_projection(value));
        let result = receiver_method_call_projection_exact(cursor, "remove_result", vec![]);
        return Some((apply_result_value_policy_from_ctx(result, ctx),
            RustSlotShape::for_storage(JavaType::Void)));
    }
    if !matches!(parent.view, ViewShape::CheckedHashMap | ViewShape::CheckedTreeMap) {
        return None;
    }
    let refuse = |reason| {
        Some((
            crate::unsupported::compile_error_expr(reason),
            parent.clone(),
        ))
    };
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
        return refuse("selected Map facade cannot consume the checked HashMap carrier");
    }
    let method = if parent.view == ViewShape::CheckedTreeMap {
        use crate::native_checked_tree_map_field::Operation;
        let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
        match ctx.facts.native_checked_tree_map_fields.stock_call(owner, expr, ctx.facts) {
            Some(Operation::Put) => NativeCollectionMethod::MapInsert,
            Some(Operation::Get) => NativeCollectionMethod::MapGet,
            Some(Operation::Remove) => NativeCollectionMethod::MapRemove,
            Some(Operation::ContainsKey) => NativeCollectionMethod::MapContainsKey,
            Some(Operation::Size) => NativeCollectionMethod::Len,
            Some(Operation::IsEmpty) => NativeCollectionMethod::IsEmpty,
            Some(Operation::Comparator) => {
                let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
                let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
                let value = if parent.optional_element_type().is_some() {
                    unwrap_required_java_value(value, ctx)
                } else {
                    value
                };
                return Some((receiver_method_call_projection_exact(value, "comparator", vec![]),
                    tree_comparator_shape(&parent, ctx)?));
            }
            Some(operation @ (Operation::KeySet | Operation::Values)) => {
                let shape = crate::shape_projection::checked_tree_collection_shape(
                    &parent, operation, ctx.facts, ctx.representations,
                )?;
                let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
                let value = materialize_current_self_handle_shared_field_receiver(receiver, value, env, ctx);
                let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
                let value = if parent.optional_element_type().is_some() {
                    unwrap_required_java_value(value, ctx)
                } else {
                    value
                };
                let endpoint = match operation {
                    Operation::KeySet => "keys_collection",
                    Operation::Values => "values_collection",
                    _ => unreachable!(),
                };
                return Some((receiver_method_call_projection_exact(value, endpoint, vec![]), shape));
            }
            None => return refuse("checked TreeMap lacks a selected native operation"),
        }
    } else {
        let CallExprPlan::Target(CallTargetPlan::NativeCollectionMethod { method, .. }) =
            plan_call_expr_with_lower_context(Some(receiver), name, args, resolved.as_ref(), ctx, env)
        else {
            return refuse("checked HashMap lacks a selected native Map operation");
        };
        method
    };
    let receiver_value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let receiver_value =
        materialize_current_self_handle_shared_field_receiver(receiver, receiver_value, env, ctx);
    let receiver_value =
        apply_result_propagation_policy_from_ctx(receiver_value, receiver, env, ctx);
    let mut owned_parent = parent.clone();
    owned_parent.ownership = OwnershipShape::Owned;
    let carrier = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &owned_parent,
        ctx.facts,
        ctx.representations,
    ));
    let receiver_value = if parent.optional_element_type().is_some()
        && matches!(
            parent.ownership,
            OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
        ) {
        let borrowed = receiver_method_call_projection_exact(receiver_value, "as_deref", vec![]);
        receiver_method_call_projection_exact(borrowed, "cloned", vec![])
    } else {
        function_call_projection(
            RustExpr::raw_leaf(format!("<{carrier} as std::clone::Clone>::clone")),
            vec![force_shared_borrow_projection(receiver_value)],
        )
    };
    lower_operation(expr, args, parent, method, receiver_value, env, ctx, refinements)
}

fn inherited_stock_receiver(
    expr: &Expr,
    ctx: LowerCtx<'_>,
) -> Option<(RustSlotShape, NativeCollectionMethod, RustExpr)> {
    use crate::native_hash_map_parent_layout::StockVirtualOperation;
    let current_type = ctx.current_type?;
    let owner = find_context_type_decl_by_erased_name(ctx, current_type)?;
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(owner, ctx.facts)?;
    let method = match layout.stock_virtual_operation(expr)? {
        StockVirtualOperation::Get => NativeCollectionMethod::MapGet,
        StockVirtualOperation::Put => NativeCollectionMethod::MapInsert,
        StockVirtualOperation::Size => NativeCollectionMethod::Len,
    };
    let shape = ctx.signatures.field_shape(&owner.name, "__java_super")?.clone();
    if shape.view != ViewShape::CheckedHashMap || shape.native_allocation.sync() {
        return None;
    }
    let receiver = match ctx.current_self_handle {
        Some(handle) if source_type_uses_implemented_shared_storage(current_type, ctx) => {
            let placement = source_shared_storage_placement(current_type, ctx);
            if placement.sync() {
                return None;
            }
            if placement.interior_mutable() {
                receiver_method_call_projection_exact(RustExpr::Var(handle.into()), "borrow", vec![])
            } else {
                RustExpr::Var(handle.into())
            }
        }
        Some(handle) => RustExpr::Var(handle.into()),
        None => this_expr(),
    };
    let handle = apply_clone_projection(field_projection(receiver, "__java_super"));
    Some((shape, method, handle))
}

fn lower_operation(
    expr: &Expr,
    args: &[Expr],
    parent: RustSlotShape,
    method: NativeCollectionMethod,
    receiver: RustExpr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let refuse = |reason| Some((crate::unsupported::compile_error_expr(reason), parent.clone()));
    let (mut endpoint, checked) = match method {
        NativeCollectionMethod::MapGet => ("get_result", true),
        NativeCollectionMethod::MapGetOrDefault => ("get_or_default_result", true),
        NativeCollectionMethod::MapContainsKey => ("contains_key_result", true),
        NativeCollectionMethod::MapInsert => ("put_result", true),
        NativeCollectionMethod::MapRemove
            if parent.view == ViewShape::CheckedTreeMap || default_object_query_selected(expr, method, ctx) => {
            ("remove_result", true)
        }
        NativeCollectionMethod::Len => ("len", false),
        NativeCollectionMethod::IsEmpty => ("is_empty", false),
        _ => return refuse("selected native Map operation lacks a checked HashMap adapter"),
    };
    let handle = env.fresh_local_name("__java_checked_map");
    let mut statements = vec![ordered_assignment_let_stmt(&handle, receiver)];
    let mut lowered = Vec::new();
    for (index, argument) in args.iter().enumerate() {
        let mut stored = native_collection_child_result_shape(&parent, index, ctx)?;
        stored.ownership = OwnershipShape::Owned;
        let argument_name = env.fresh_local_name(&format!("__java_checked_map_arg_{index}"));
        if index == 0 {
            let actual = physical_call_value_shape(argument, env, ctx);
            let null_literal = crate::types::is_null_reference_expression(argument);
            let same_domain = crate::types::without_nullable(&actual.java_ty)
                == crate::types::without_nullable(&stored.java_ty)
                || (native_string_materialization_has_header(&actual, ctx)
                    && native_string_materialization_has_header(&stored, ctx));
            let actual_may_be_null = null_literal || actual.optional_element_type().is_some();
            let stored_may_be_null = stored.optional_element_type().is_some();
            if !(same_domain && (!actual_may_be_null || stored_may_be_null)
                || null_literal && stored_may_be_null)
            {
                if parent.view == ViewShape::CheckedHashMap && matches!(
                    method,
                    NativeCollectionMethod::MapGet | NativeCollectionMethod::MapContainsKey
                        | NativeCollectionMethod::MapRemove
                ) && default_object_query_selected(expr, method, ctx)
                    && let Some(value) = object_query_header(argument, &actual, env, ctx)
                {
                    endpoint = match method {
                        NativeCollectionMethod::MapGet => "get_object_result",
                        NativeCollectionMethod::MapRemove => "remove_object_result",
                        _ => "contains_key_object_result",
                    };
                    statements.push(ordered_assignment_let_stmt(&argument_name, value));
                    lowered.push(receiver_method_call_projection_exact(
                        RustExpr::Var(argument_name),
                        "as_ref",
                        vec![],
                    ));
                    continue;
                }
                return refuse(
                    "checked HashMap requires an original key in its typed reference domain",
                );
            }
        }
        let retain_list = index == 1 && method == NativeCollectionMethod::MapInsert
            && stored.view == ViewShape::ListInterface && matches!(argument, Expr::Var(_, _));
        let value = if retain_list {
            let value = lower_argument_for_explicit_slot(argument, env, Slot::Argument(stored), ctx);
            apply_clone_projection(value)
        } else if current_instance_field_shape_with_env(argument, env, ctx).is_some_and(|field| {
            field.java_ty == stored.java_ty && field.view == stored.view
                && field.ownership == OwnershipShape::Owned
        }) {
            // A Java field read copies its reference. Finish that read before
            // a key callback can reenter code using the original object.
            let field = lower_expr_with_refinements(argument, env, ctx, refinements);
            apply_clone_projection(field)
        } else {
            lower_argument_for_explicit_slot(argument, env, Slot::Argument(stored), ctx)
        };
        statements.push(ordered_assignment_let_stmt(&argument_name, value));
        let argument = RustExpr::Var(argument_name);
        lowered.push(if method == NativeCollectionMethod::MapInsert
            || method == NativeCollectionMethod::MapGetOrDefault && index == 1
        {
            argument
        } else {
            force_shared_borrow_projection(argument)
        });
    }
    let mut receiver = RustExpr::Var(handle);
    if parent.optional_element_type().is_some() {
        receiver = unwrap_required_java_value(receiver, ctx);
    }
    let call = receiver_method_call_projection_exact(receiver, endpoint, lowered);
    let call = if checked {
        if ctx.result_propagation_mode == ResultPropagationMode::Propagate {
            propagate_result_projection(call)
        } else {
            unwrap_result_or_panic_uncaught_java_exception(call)
        }
    } else {
        call
    };
    let (call, result) = match method {
        NativeCollectionMethod::MapGetOrDefault => {
            let mut value = native_collection_child_result_shape(&parent, 1, ctx)?;
            value.ownership = OwnershipShape::Owned;
            (call, value)
        }
        NativeCollectionMethod::MapGet | NativeCollectionMethod::MapInsert | NativeCollectionMethod::MapRemove => {
            let mut value = native_collection_child_result_shape(&parent, 1, ctx)?;
            value.ownership = OwnershipShape::Owned;
            let call = if value.optional_element_type().is_some() {
                receiver_method_call_projection_exact(call, "flatten", Vec::new())
            } else {
                value.java_ty = crate::types::nullable_java_type(value.java_ty);
                call
            };
            (call, value)
        }
        NativeCollectionMethod::Len => (
            RustExpr::Cast {
                expr: Box::new(call),
                ty: "i32".into(),
            },
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
        ),
        _ => (
            call,
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Boolean)),
        ),
    };
    let value = RustExpr::Block {
        stmts: statements,
        tail: Some(Box::new(call)),
    };
    use crate::runtime_support::{RuntimeNeed, RuntimeNeeds};
    let need = if parent.view == ViewShape::CheckedTreeMap {
        RuntimeNeed::NativeCheckedTreeMap
    } else {
        RuntimeNeed::NativeCheckedHashMap
    };
    Some((RuntimeNeeds::one(need).preserve(value), result))
}

fn default_object_query_selected(
    expr: &Expr,
    operation: NativeCollectionMethod,
    ctx: LowerCtx,
) -> bool {
    let Some(prepared) = ctx.prepared_original_types else {
        return false;
    };
    let Some(lexical) = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)
    else {
        return false;
    };
    let Some(owner) = find_context_type_decl_by_erased_name(ctx, lexical) else {
        return false;
    };
    let actual_method_context = || {
        let current = ctx.current_method_decl?;
        let id = current.original_type_context.as_ref()?.named_declaration_at(
            current.span, "method_declaration",
        )?;
        let matching = owner.members.iter().filter(|member| {
            matches!(member, Member::Method(method) if method == current
                && method.body.as_ref().zip(current.body.as_ref()).is_some_and(|(left, right)| {
                    crate::original_java_authority::exact_block_image(left, right)
                }))
        }).count();
        (matching == 1).then(|| crate::original_java_authority::OriginalExecutableContext::NamedCallable(id.clone()))
    };
    // Concatenation can stage an exact cloned operand. Scope replay still
    // requires one unchanged image of that operand in this original body.
    let Some(context) = native_charset_coders::context(expr, owner, ctx)
        .or_else(actual_method_context)
    else {
        return false;
    };
    [ctx.support_local_type_program, ctx.program]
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
                        && crate::native_map_object_query::selected(original, ctx.facts)
                            == Some(operation)
                })
        })
}

fn object_type() -> JavaType {
    JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    }
}

fn object_query_header(
    argument: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<RustExpr> {
    if crate::types::is_null_reference_expression(argument) {
        return Some(RustExpr::raw_leaf("None::<JavaErasedValue>"));
    }
    let object = object_type();
    if !native_object_erasure_uses_default_backend(&object, ctx) {
        return None;
    }
    let canonical = crate::erased_reference_storage::canonical_header_slot(actual, ctx.facts);
    if native_object_erasure_uses_default_backend(&actual.java_ty, ctx) && !canonical {
        // A legacy Object ABI can retain a complete header inside its
        // transport. Borrow only that header, with no reinterpretation
        // as a stored key and no new allocation identity.
        let value = lower_argument_for_explicit_slot(
            argument,
            env,
            Slot::BorrowedCarrier(actual.java_ty.clone()),
            ctx,
        );
        let value = emit::emit_expr(&value);
        let borrow = "java_erased_reference_header_from_transport(JavaErasedObjectBorrow::java_erased_object_borrow";
        let missing =
            ".expect(\"unsupported checked Java HashMap query: missing original Object header\")";
        return Some(RustExpr::raw_leaf(
            if actual.optional_element_type().is_some() {
                format!("({value}).as_ref().map(|value| {borrow}(value)){missing})")
            } else {
                format!("Some({borrow}(&({value}))){missing})")
            },
        ));
    }
    if canonical
        || native_string_materialization_has_header(actual, ctx)
        || captured_assignment_numeric_header(actual, ctx) == Some(PrimitiveType::Int)
    {
        let mut target = RustSlotShape::for_storage(crate::types::nullable_java_type(object));
        target.erased_reference_storage.require_canonical_at(&[]);
        return Some(lower_argument_for_explicit_slot(
            argument,
            env,
            Slot::Argument(target),
            ctx,
        ));
    }
    None
}
