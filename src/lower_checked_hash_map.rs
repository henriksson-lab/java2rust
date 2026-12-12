//! Calls on a published checked HashMap keep its own reference header.
use super::*;
use crate::original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, ReceiverRole};

pub(super) fn direct_parent_conversion(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<String> {
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(ty, ctx.facts)?;
    if layout.is_linked() || layout.has_erased_key() { return None; }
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

pub(super) fn display_body(ty: &TypeDecl, payload: &str, ctx: LowerCtx<'_>) -> Option<(String, String)> {
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(ty, ctx.facts)?;
    let value = layout.checked_display_value()?;
    if !crate::native_operation_backend::default_member("java.util.AbstractMap", "toString", 0, &[], ctx.facts)
        || source_object_to_string_contract(ty, ctx.support_local_type_program).is_some()
    {
        return None;
    }
    let display = if layout.has_collection_bucket() {
        r#"|value| match value {
            Some(bucket) => bucket.to_string_result_with(|item| java_generic_optional_to_string_result(&item)),
            None => Ok("null".to_string().into()),
        }"#
    } else {
        "|value| java_generic_optional_to_string_result(&value)"
    };
    Some((
        format!("{{ let map = ({payload}).__java_super.clone(); map.to_string_result_with({display}) }}"),
        format!("{value}: Clone + std::any::Any"),
    ))
}

pub(super) fn erased_key_stock_members(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<RustItem> {
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(ty, ctx.facts)?;
    let value = layout.erased_map_value_binder()?;
    let target = crate::item_assembly::rust_impl_target_for_source_type(
        ty, ctx.support_local_type_program, Some(ctx.representations),
    );
    let declared = |name, count| ty.members.iter().any(|member| {
        matches!(member, Member::Method(method) if method.name == name && method.params.len() == count)
    });
    let mut methods = Vec::new();
    if !declared("containsKey", 1) {
        methods.push(format!(r#"pub fn contains_key(&self, key: Option<JavaErasedValue>) -> Result<bool, JavaException>
where {value}: Clone {{
    self.__java_super.contains_key_result(&key)
}}"#));
    }
    if !declared("put", 2) {
        methods.push(format!(r#"pub fn put(&self, key: Option<JavaErasedValue>, value: Option<{value}>)
    -> Result<Option<{value}>, JavaException> where {value}: Clone {{
    self.__java_super.put_result(key, value).map(Option::flatten)
}}"#));
    }
    Some(RustItem::Raw(format!("impl{target} {{\n{}\n}}", methods.join("\n"))))
}

pub(super) fn source_alias_shape<'a>(
    binding: &crate::binding_id::BindingId, ctx: LowerCtx<'a>,
) -> Option<&'a RustSlotShape> {
    let method = ctx.current_method_decl?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    ctx.signatures.checked_source_map_alias_shape(owner, method, binding)
}

pub(super) fn lower_source_map_return(
    expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Var(name, _) = expr else { return None; };
    let method = ctx.current_method_decl?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let (binding, target) = ctx.signatures.checked_source_map_return(owner, method)?;
    if env.binding_id(name) != Some(binding) { return None; }
    let value = lower_expr_with_refinements(expr, env, ctx, refinements);
    let reference = env.fresh_local_name("__java_returned_source_map");
    let table = env.fresh_local_name("__java_returned_map_table");
    let field = field_projection(RustExpr::Var(reference.clone()), "__java_super");
    let value = RustExpr::Block {
        stmts: vec![
            ordered_assignment_let_stmt(&reference, value),
            ordered_assignment_let_stmt(&table, apply_clone_projection(field)),
        ],
        tail: Some(Box::new(receiver_method_call_projection_exact(
            RustExpr::Var(table), "with_source", vec![RustExpr::Var(reference)],
        ))),
    };
    Some(RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), value))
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

pub(super) fn linked_field_plan<'a>(owner: &'a TypeDecl, ctx: LowerCtx<'a>) -> Option<crate::native_linked_map_field::Plan<'a>> {
    if !crate::native_linked_map_field::candidate(owner) {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    [ctx.support_local_type_program, ctx.program].into_iter().find_map(|program| {
        let scope = prepared.constructor_body_scope(program).ok().flatten()?;
        crate::native_linked_map_field::select(owner, prepared, &scope, ctx.facts)
    })
}

pub(super) fn lower_anonymous_linked_field_birth(
    expr: &Expr, env: &ShapeEnv, slot: &Slot, ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let target = slot_target_shape(slot)?;
    if target.view != ViewShape::CheckedHashMap || target.native_allocation.sync() {
        return None;
    }
    let Expr::New { args, body: Some(_), .. } = expr else { return None; };
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let plan = linked_field_plan(owner, ctx)?;
    if !plan.birth(expr) {
        return None;
    }
    let mut statements = Vec::new();
    let mut operands = Vec::new();
    for (index, (argument, primitive)) in args.iter().zip([PrimitiveType::Int, PrimitiveType::Float, PrimitiveType::Boolean]).enumerate() {
        let slot = Slot::Argument(RustSlotShape::for_storage(JavaType::Primitive(primitive)));
        let value = lower_expr_for_slot_with_refinements(argument, env, slot, ctx, refinements);
        let name = env.fresh_local_name(&format!("__java_linked_map_argument_{index}"));
        statements.push(ordered_assignment_let_stmt(&name, value));
        operands.push(RustExpr::Var(name));
    }
    let allocation = env.fresh_local_name("__java_linked_map");
    let new = function_call_projection(RustExpr::path(["JavaCheckedHashMap", "with_linked_order_result"]), operands);
    statements.push(ordered_assignment_let_stmt(&allocation, apply_result_value_policy_from_ctx(new, ctx)));
    let limit = env.fresh_local_name("__java_eviction_limit");
    let callback = env.fresh_local_name("__java_eviction_callback");
    let read = |field: &FieldDecl| field_projection(
        RustExpr::Var("self".into()), &crate::java_naming::source_instance_field_rust_name(owner, &field.name),
    );
    statements.push(ordered_assignment_let_stmt(&limit, read(plan.limit)));
    statements.push(ordered_assignment_let_stmt(&callback, apply_clone_projection(force_shared_borrow_projection(read(plan.callback)))));

    let map = env.fresh_local_name("__java_eviction_map");
    let entry = env.fresh_local_name("__java_eviction_entry");
    let key = env.fresh_local_name("__java_eviction_key");
    let value = env.fresh_local_name("__java_eviction_value");
    let call_name = context_method_effective_rust_name(&plan.callback_owner.name, plan.callback_method, ctx);
    let checked_ctx = LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate, ..ctx };
    let receiver = unwrap_required_java_value(
        apply_clone_projection(force_shared_borrow_projection(RustExpr::Var(callback))),
        checked_ctx,
    );
    let invoke = receiver_method_call_projection_exact(receiver, &call_name,
        vec![RustExpr::Var(key.clone()), RustExpr::Var(value.clone())]);
    let branch = RustExpr::Block {
        stmts: vec![
            ordered_assignment_let_stmt(&key, receiver_method_call_projection_exact(RustExpr::Var(entry.clone()), "key", vec![])),
            ordered_assignment_let_stmt(&value, receiver_method_call_projection_exact(RustExpr::Var(entry.clone()), "value", vec![])),
            RustStmt::Expr(propagate_result_projection(invoke)),
        ],
        tail: Some(Box::new(RustExpr::Literal("true".into()))),
    };
    let op = match plan.comparison {
        BinaryOp::Lt => "<", BinaryOp::Le => "<=", BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=", BinaryOp::Eq => "==", BinaryOp::Ne => "!=",
        _ => unreachable!("authenticated eviction comparison"),
    };
    let condition = RustExpr::Binary {
        op: op.into(),
        left: Box::new(RustExpr::Cast {
            expr: Box::new(receiver_method_call_projection_exact(RustExpr::Var(map.clone()), "len", vec![])),
            ty: "i32".into(),
        }),
        right: Box::new(RustExpr::Var(limit)),
    };
    let test = RustExpr::If {
        condition: Box::new(condition),
        then_expr: Box::new(branch),
        else_expr: Box::new(RustExpr::Block { stmts: vec![], tail: Some(Box::new(RustExpr::Literal("false".into()))) }),
    };
    let hook = RustExpr::Closure {
        is_move: true,
        params: [map, entry].into_iter().map(|pattern| RustClosureParam { pattern, ty: None }).collect(),
        return_type: None,
        body: RustClosureBody::Expr(Box::new(function_call_projection(RustExpr::path(["Ok"]), vec![test]))),
    };
    let value = receiver_method_call_projection_exact(RustExpr::Var(allocation), "with_linked_eviction", vec![hook]);
    let value = if target.optional_element_type().is_some() { option_some_projection(value) } else { value };
    let needs = crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeCheckedHashMap);
    Some(needs.preserve(RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), RustExpr::Block {
        stmts: statements, tail: Some(Box::new(value)),
    })))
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
    let value = if target.optional_element_type().is_some() {
        option_some_projection(value)
    } else {
        value
    };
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
            let comparator = function_call_projection(
                RustExpr::path(["java_tree_admit_stock_comparator"]),
                vec![comparator, copy_key()],
            );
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
            ("java.util.Collection" | "java.util.Set" | "java.util.NavigableSet", "iterator", "()Ljava/util/Iterator;") => return Some("iterator"),
            ("java.util.Collection" | "java.util.Set", "size", "()I") => return Some("size"),
            ("java.util.Iterator", "remove", "()V") => return Some("remove_result"),
            ("java.util.Iterator", "next", "()Ljava/lang/Object;") => return Some("next_result"),
            _ => {}
        }
    }
    None
}

pub(super) fn tree_iterator_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else { return None; };
    if name != "iterator" || !args.is_empty() {
        return None;
    }
    let parent = physical_call_value_shape(receiver, env, ctx);
    if parent.view != ViewShape::CheckedTreeCollection || selected_tree_collection_operation(expr, ctx) != Some("iterator") {
        return None;
    }
    crate::shape_projection::retained_native_collection_cursor_shape(
        &parent, NativeCollectionMethod::Iterator, ctx.facts, ctx.representations,
    )
}

pub(super) fn tree_cursor_next_shape(
    expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else {
        return None;
    };
    if name != "next" || !args.is_empty() {
        return None;
    }
    let parent = physical_call_value_shape(receiver, env, ctx);
    if parent.view != ViewShape::CheckedTreeIterator
        || selected_tree_collection_operation(expr, ctx) != Some("next_result")
    {
        return None;
    }
    tree_cursor_child(&parent, ctx)
}

fn tree_cursor_child(parent: &RustSlotShape, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let mut child = native_collection_child_result_shape(parent, 0, ctx)?;
    child.ownership = OwnershipShape::Owned;
    child.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    Some(child)
}

pub(super) fn tree_object_value_codec(shape: &RustSlotShape, ctx: LowerCtx<'_>) -> Option<String> {
    let value = crate::native_checked_tree_map_field::tree_source_value_codec_slot(
        shape, ctx.facts, ctx.representations,
    )?;
    let JavaType::Named { name, args } = value.optional_element_type()? else { return None; };
    let owner = find_context_type_decl_by_erased_name(ctx, &name)?;
    if args.is_empty() || owner.type_params.len() != args.len()
        || !ctx.source_emission.contains_exact_named_declaration(owner)
    {
        return None;
    }
    let physical = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &value, ctx.facts, ctx.representations,
    ));
    let source = rust_use_name_for_source_type(owner);
    let source = source.split('<').next()?;
    let factory = generic_source_object::factory_name(owner, ctx.support_local_type_program);
    Some(format!("|slot: &{physical}| slot.as_ref().map(|value| {source}::{factory}(std::clone::Clone::clone(value)))"))
}

fn owned_tree_object_receiver(
    expr: &Expr,
    shape: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> RustExpr {
    let value = lower_expr_with_refinements(expr, env, ctx, refinements);
    let value = materialize_current_self_handle_shared_field_receiver(expr, value, env, ctx);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let value = if shape.optional_element_type().is_some() {
        unwrap_required_java_value(value, ctx)
    } else {
        value
    };
    let name = env.fresh_local_name("__java_checked_object_map");
    RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&name, apply_clone_projection(force_shared_borrow_projection(value)))],
        tail: Some(Box::new(RustExpr::Var(name))),
    }
}

pub(super) fn lower_tree_hash_argument(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let shape = physical_call_value_shape(expr, env, ctx);
    let codec = tree_object_value_codec(&shape, ctx)?;
    let receiver = owned_tree_object_receiver(expr, &shape, env, ctx, refinements);
    let header = receiver_method_call_projection_exact(receiver, "erased_object_hash_header", vec![RustExpr::raw_leaf(codec)]);
    Some(option_some_projection(header))
}

pub(super) fn lower_tree_object_call(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    use crate::original_java_authority::{InvocationMode, ReceiverRole};
    let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else { return None; };
    if !matches!(name.as_str(), "equals" | "toString" | "to_string") || ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let selection = original_platform_call::selected(expr, ctx)?;
    if selection.target_binary_owner() != "java.lang.Object"
        || selection.target_module() != "java.base" || selection.target_origin() != "CLASS"
        || selection.invocation_mode() != InvocationMode::Virtual || selection.receiver_role() != ReceiverRole::Expression
        || selection.declared_varargs()
    {
        return None;
    }
    let (result, shape) = match (name.as_str(), args.as_slice(), selection.declared_erasure_descriptor()) {
        ("equals", [other], "(Ljava/lang/Object;)Z") => {
            let shape = physical_call_value_shape(other, env, ctx);
            let codec = tree_object_value_codec(&shape, ctx)?;
            let receiver = raw_source_fields::lower_checked_map_view(receiver, env, ctx, refinements)?;
            let other = owned_tree_object_receiver(other, &shape, env, ctx, refinements);
            let other = receiver_method_call_projection_exact(other, "retained_object_view", vec![RustExpr::raw_leaf(codec)]);
            let result = crate::coercion::staged_instance_call_projection(receiver, vec![other], |receiver, mut args| {
                let other = receiver_method_call_projection_exact(args.remove(0), "as_ref", vec![]);
                receiver_method_call_projection_exact(receiver, "equals_result", vec![other])
            });
            (result, value_shape(JavaType::Primitive(PrimitiveType::Boolean)))
        }
        ("toString" | "to_string", [], "()Ljava/lang/String;") => {
            let prepared = ctx.prepared_original_types?;
            let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
            let applies = [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
                prepared.constructor_body_scope(program).ok().flatten().is_some_and(|scope| {
                    ctx.facts.native_checked_tree_map_fields.object_to_string_site(owner, expr, &scope, ctx.facts)
                })
            });
            if !applies { return None; }
            let shape = physical_call_value_shape(receiver, env, ctx);
            let codec = tree_object_value_codec(&shape, ctx)?;
            let receiver = owned_tree_object_receiver(receiver, &shape, env, ctx, refinements);
            let result = receiver_method_call_projection_exact(receiver, "object_map_to_string_result", vec![RustExpr::raw_leaf(codec)]);
            (result, value_shape(JavaType::String))
        }
        _ => return None,
    };
    let result = apply_result_value_policy_from_ctx(result, ctx);
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(shape.clone()), result), shape))
}

pub(super) fn lower_key_set_equals(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else { return None; };
    if name != "equals" || ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let [argument] = args.as_slice() else { return None; };
    let left = physical_call_value_shape(receiver, env, ctx);
    let right = physical_call_value_shape(argument, env, ctx);
    if !crate::native_checked_tree_map_field::checked_key_set_slots_match(
        &left, &right, ctx.facts, ctx.representations,
    ) || !crate::native_checked_tree_map_field::selects_checked_set_equals(
        original_platform_call::selected(expr, ctx)?, ctx.facts,
    ) {
        return None;
    }
    let (left, left_shape) = lower_native_comparison_operand(receiver, &left, env, ctx, refinements)?;
    let (right, right_shape) = lower_native_comparison_operand(argument, &right, env, ctx, refinements)?;
    if rust_type_for_slot_with_facts_and_representations(&left_shape, ctx.facts, ctx.representations)
        != rust_type_for_slot_with_facts_and_representations(&right_shape, ctx.facts, ctx.representations)
    {
        return None;
    }
    let value = crate::coercion::staged_instance_call_projection(left, vec![right], |left, args| {
        let right = receiver_method_call_projection_exact(args.into_iter().next().unwrap(), "as_ref", vec![]);
        RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt("__java_checked_set", unwrap_required_java_value(left, ctx))],
            tail: Some(Box::new(RustExpr::Match {
                expr: Box::new(right),
                arms: vec![
                    crate::rust_ir::RustMatchArm {
                        pattern: "Some(__java_other_set)".into(),
                        body: apply_result_value_policy_from_ctx(receiver_method_call_projection_exact(
                            RustExpr::Var("__java_checked_set".into()), "key_set_equals_result",
                            vec![RustExpr::Var("__java_other_set".into())],
                        ), ctx),
                    },
                    crate::rust_ir::RustMatchArm { pattern: "None".into(), body: RustExpr::Literal("false".into()) },
                ],
            })),
        }
    });
    let bool_shape = value_shape(JavaType::Primitive(PrimitiveType::Boolean));
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(bool_shape.clone()), value), bool_shape))
}

pub(super) fn lower_values_find_first(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if !matches!(expr, Expr::Call { name, args, .. } if name == "findFirst" && args.is_empty()) {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str()).or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let selected = [ctx.support_local_type_program, ctx.program].into_iter().find_map(|program| {
        let scope = prepared.constructor_body_scope(program).ok().flatten()?;
        ctx.facts.native_checked_tree_map_fields.values_find_first(owner, expr, &scope, ctx.facts)
    })?;
    let Expr::Lambda { params, body, .. } = selected.predicate else { return None; };
    let parent = physical_call_value_shape(selected.view, env, ctx);
    if parent.view != ViewShape::CheckedTreeCollection || parent.native_allocation.sync() {
        return None;
    }
    let mut child = native_collection_child_result_shape(&parent, 0, ctx)?;
    child.ownership = OwnershipShape::Owned;
    child.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let view = lower_expr_with_refinements(selected.view, env, ctx, refinements);
    let view = apply_result_propagation_policy_from_ctx(view, selected.view, env, ctx);
    let view = if parent.optional_element_type().is_some() {
        unwrap_required_java_value(view, ctx)
    } else {
        view
    };
    let cursor = receiver_method_call_projection_exact(view, "sequential_values_spliterator", vec![]);
    let predicate = lower_callback_lambda_expr_with_shapes(params, body, env, ctx,
        Some(&RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Boolean))),
        true, Some(std::slice::from_ref(&child)));
    let select = if child.optional_element_type().is_some() {
        RustExpr::raw_leaf("|item| item.ok_or_else(|| JavaException::from_constructor(\"NullPointerException\", None, None))")
    } else {
        RustExpr::path(["Ok"])
    };
    let find = receiver_method_call_projection_exact(cursor, "find_first_filter_result", vec![predicate, select]);
    let result = crate::stream::stream_find_first_result_shape(child);
    let value = apply_result_value_policy_from_ctx(find, ctx);
    let need = crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeCheckedTreeMap);
    Some((need.preserve(value), result))
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if let Some(value) = lower_tree_object_call(expr, env, ctx, refinements) {
        return Some(value);
    }
    if let Some(value) = lower_key_set_equals(expr, env, ctx, refinements) {
        return Some(value);
    }
    if let Some(value) = lower_values_find_first(expr, env, ctx, refinements) {
        return Some(value);
    }
    if let Some(tree) = lower_sorted_keys(expr, env, ctx, refinements) {
        return Some(tree);
    }
    if let Some(consumed) = lower_tree_endpoint_value_consumer(expr, env, ctx, refinements) {
        return Some(consumed);
    }
    if let Some(entry_value) = lower_tree_endpoint_entry_value(expr, env, ctx, refinements) {
        return Some(entry_value);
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
        if ctx.current_type.and_then(|name| find_context_type_decl_by_erased_name(ctx, name))
            .is_some_and(|owner| ctx.facts.native_checked_tree_map_fields.key_snapshot(owner, expr, ctx.facts))
            && !parent.native_allocation.sync()
        {
            let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
            let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
            let value = if parent.optional_element_type().is_some() {
                unwrap_required_java_value(value, ctx)
            } else {
                value
            };
            return Some(retained_map_key_array::lower_checked_tree_snapshot(value, ctx));
        }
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
    if parent.view == ViewShape::CheckedTreeIterator && matches!(name.as_str(), "next" | "remove") {
        let endpoint = if name == "next" { "next_result" } else { "remove_result" };
        if selected_tree_collection_operation(expr, ctx) != Some(endpoint) {
            return Some((crate::unsupported::compile_error_expr(
                "checked TreeMap cursor lacks a selected native operation",
            ), parent));
        }
        let shape = if endpoint == "next_result" {
            tree_cursor_child(&parent, ctx)?
        } else {
            RustSlotShape::for_storage(JavaType::Void)
        };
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
        let result = receiver_method_call_projection_exact(cursor, endpoint, vec![]);
        let result = apply_result_value_policy_from_ctx(result, ctx);
        return Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(shape.clone()), result), shape));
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
            Some(operation @ (Operation::KeySet | Operation::DescendingKeySet | Operation::Values)) => {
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
                    Operation::DescendingKeySet => "descending_keys_collection",
                    Operation::Values => "values_collection",
                    _ => unreachable!(),
                };
                return Some((receiver_method_call_projection_exact(value, endpoint, vec![]), shape));
            }
            Some(Operation::FirstEntry | Operation::LastEntry) | None => {
                return refuse("checked TreeMap lacks a selected native operation");
            }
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

fn tree_endpoint_entry_value_plan<'a>(
    expr: &'a Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<(&'a Expr, RustSlotShape, RustSlotShape, crate::native_checked_tree_map_field::Operation)> {
    let Expr::Call { name, args, .. } = expr else { return None; };
    if !args.is_empty() || !matches!(name.as_str(), "getValue" | "get_value") {
        return None;
    }
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str()).or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let selected = original_platform_call::selected(expr, ctx)?;
    let (map, operation) = ctx.facts.native_checked_tree_map_fields
        .endpoint_value_call(owner, expr, selected, ctx.facts)?;
    let parent = physical_call_value_shape(map, env, ctx);
    if parent.view != ViewShape::CheckedTreeMap {
        return None;
    }
    let mut value = native_collection_child_result_shape(&parent, 1, ctx)?;
    value.ownership = OwnershipShape::Owned;
    value.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    Some((map, parent, value, operation))
}

pub(super) fn tree_endpoint_entry_value_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustSlotShape> {
    tree_endpoint_entry_value_plan(expr, env, ctx).map(|(_, _, shape, _)| shape)
}

fn lower_tree_endpoint_entry_value(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    use crate::native_checked_tree_map_field::Operation;
    let (map, parent, shape, operation) = tree_endpoint_entry_value_plan(expr, env, ctx)?;
    let (endpoint, java_endpoint) = match operation {
        Operation::FirstEntry => ("first_entry_snapshot", "firstEntry"),
        Operation::LastEntry => ("last_entry_snapshot", "lastEntry"),
        _ => return None,
    };
    let map_value = lower_expr_with_refinements(map, env, ctx, refinements);
    let map_value = materialize_current_self_handle_shared_field_receiver(map, map_value, env, ctx);
    let map_value = apply_result_propagation_policy_from_ctx(map_value, map, env, ctx);
    let map_value = if parent.optional_element_type().is_some() {
        unwrap_required_java_value(map_value, ctx)
    } else {
        map_value
    };
    let snapshot = receiver_method_call_projection_exact(map_value, endpoint, vec![]);
    let message = format!(
        "Cannot invoke \"java.util.Map$Entry.getValue()\" because the return value of \"java.util.NavigableMap.{java_endpoint}()\" is null",
    );
    let checked = receiver_method_call_projection_exact(snapshot, "ok_or_else", vec![RustExpr::Closure {
        is_move: false, params: Vec::new(), return_type: None,
        body: RustClosureBody::Expr(Box::new(crate::exception_lowering::new_exception_expr(
            "NullPointerException", rust_string_literal_projection(&message),
        ))),
    }]);
    let value = field_projection(apply_result_value_policy_from_ctx(checked, ctx), "1");
    let need = crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeCheckedTreeMap);
    Some((need.preserve(value), shape))
}

/// The lightweight resolver can erase Map.Entry.getValue to Object while
/// javac selected a virtual source method. Stage the actual value slot and
/// send the authenticated consumer through ordinary source call lowering.
fn lower_tree_endpoint_value_consumer(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call { receiver: Some(value), name, args, type_args, origin, .. } = expr else { return None; };
    if !args.is_empty() || !type_args.is_empty() { return None; }
    let (_, _, mut receiver, _) = tree_endpoint_entry_value_plan(value, env, ctx)?;
    let selected = original_platform_call::selected(expr, ctx)?;
    if selected.target_origin() != "SOURCE_DECLARED" || selected.java_name() != name
        || selected.invocation_mode() != InvocationMode::Virtual
        || selected.receiver_role() != ReceiverRole::Expression
        || selected.declared_erasure_descriptor() != "()D" || selected.declared_varargs()
        || !selected.argument_descriptors().is_empty()
    {
        return None;
    }
    let required = crate::types::without_nullable(&receiver.java_ty).clone();
    let JavaType::Named { name: receiver_name, .. } = &required else { return None; };
    let owner = find_context_type_decl_by_erased_name(ctx, receiver_name)?;
    let names = owner.source_names.as_ref()?;
    if names.original_declaration.as_ref() != selected.target_source_owner()
        || names.binary != selected.target_binary_owner()
        || !ctx.source_emission.contains_declaration(owner)
    {
        return None;
    }
    let target = selected.target_source_declaration()?;
    let mut methods = owner.members.iter().filter_map(|member| {
        let Member::Method(method) = member else { return None; };
        (method.original_type_context.as_ref()?.named_declaration_at(method.span, "method_declaration")? == target)
            .then_some(method)
    });
    let method = methods.next()?;
    if methods.next().is_some() || !method.params.is_empty()
        || method.return_type != JavaType::Primitive(PrimitiveType::Double)
        || ctx.signatures.method_signature(owner, method).is_none()
    {
        return None;
    }
    let (mut value, _) = lower_tree_endpoint_entry_value(value, env, ctx, refinements)?;
    if receiver.optional_element_type().is_some() {
        let message = format!(
            "Cannot invoke \"{}.{}()\" because the return value of \"java.util.Map$Entry.getValue()\" is null",
            names.binary, name,
        );
        let checked = receiver_method_call_projection_exact(value, "ok_or_else", vec![RustExpr::Closure {
            is_move: false, params: Vec::new(), return_type: None,
            body: RustClosureBody::Expr(Box::new(crate::exception_lowering::new_exception_expr(
                "NullPointerException", rust_string_literal_projection(&message),
            ))),
        }]);
        value = apply_result_value_policy_from_ctx(checked, ctx);
        receiver.java_ty = required;
    }
    let mut staged = env.clone();
    let local = staged.fresh_local_name("__java_checked_tree_entry_value");
    staged.insert_local_shape(local.clone(), receiver);
    let source_call = Expr::Call {
        receiver: Some(Box::new(Expr::Var(local.clone(), Default::default()))),
        name: name.clone(), args: Vec::new(), type_args: Vec::new(), origin: origin.clone(),
        resolved: Some(ResolvedCall {
            invocation: None,
            declaring_type: owner.name.clone(),
            rust_name: crate::java_signature::source_method_rust_name(method),
            kind: CallKind::Instance,
            type_args: Vec::new(),
            return_type: method.return_type.clone(),
            arg_target_types: Vec::new(),
            arg_coercions: Vec::new(),
        }),
    };
    let result = value_shape(method.return_type.clone());
    let body = lower_expr_for_slot_with_refinements(&source_call, &staged, Slot::Return(result.clone()), ctx, refinements);
    Some((RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&local, value)],
        tail: Some(Box::new(body)),
    }, result))
}

pub(super) fn inherited_stock_result_shape(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let (parent, method, _) = inherited_stock_receiver(expr, ctx)?;
    if !matches!(method, NativeCollectionMethod::MapGet | NativeCollectionMethod::MapInsert) {
        return None;
    }
    let mut shape = native_collection_child_result_shape(&parent, 1, ctx)?;
    shape.ownership = OwnershipShape::Owned;
    shape.java_ty = crate::types::nullable_java_type(shape.java_ty);
    Some(shape)
}

fn erased_map_key_operand<'a>(
    expr: &'a Expr,
    ctx: LowerCtx<'_>,
) -> Option<&'a Expr> {
    let Expr::Cast { origin, .. } = expr else { return None; };
    let method = ctx.current_method_decl?;
    let site = origin.original_site()?;
    let id = method.original_type_context.as_ref()?.named_declaration_at(method.span, "method_declaration")?;
    let crate::original_java_authority::OriginalExecutableContext::NamedCallable(site_method) =
        site.executable_context() else { return None; };
    if site_method != id { return None; }
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(owner, ctx.facts)?;
    let prepared = ctx.prepared_original_types?;
    [ctx.support_local_type_program, ctx.program].into_iter().find_map(|program| {
        let scope = prepared.constructor_body_scope(program).ok().flatten()?;
        layout.erased_key_cast(owner, expr, &scope)
    })
}

pub(super) fn lower_erased_factory(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call { receiver: Some(receiver), args, .. } = expr else { return None; };
    let [argument] = args.as_slice() else { return None; };
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let layout = ctx.facts.native_hash_map_parent_layouts.lookup(owner, ctx.facts)?;
    let factory = layout.erased_factory_call(expr)?;
    let prepared = ctx.prepared_original_types?;
    let admitted = [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        prepared.constructor_body_scope(program).ok().flatten()
            .and_then(|scope| scope.method_selection(owner, expr).ok().flatten())
            .is_some_and(|selected| selected.original_selection().target_source_declaration() == Some(&factory.method))
    });
    if !admitted { return None; }
    let key = erased_map_key_operand(argument, ctx)?;
    let key = object_query_header(key, &physical_call_value_shape(key, env, ctx), env, ctx)?;
    let receiver_shape = physical_call_value_shape(receiver, env, ctx);
    let receiver = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let receiver = if receiver_shape.optional_element_type().is_some() {
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(receiver, "as_ref", vec![]), "cloned", vec![],
        )
    } else {
        option_some_projection(apply_clone_projection(receiver))
    };
    let value = crate::coercion::staged_instance_call_projection(receiver, vec![key], |receiver, arguments| {
        let receiver = unwrap_required_java_value(receiver, ctx);
        apply_result_value_policy_from_ctx(
            receiver_method_call_projection_exact(receiver, "__java_invoke_erased_key", arguments), ctx,
        )
    });
    Some((value, value_shape(crate::types::nullable_java_type(layout.value_type()))))
}

/// A lexically unbounded key erases to Object in this constructor lambda.
/// A concrete instantiation of the same interface still performs its bridge
/// check, even for an unused formal.
pub(super) fn ignored_erased_factory_key(
    expr: &Expr, interface: &TypeDecl, target: &RustSlotShape, ctx: LowerCtx<'_>,
) -> bool {
    let Some(owner) = ctx.current_type.and_then(|name| find_context_type_decl_by_erased_name(ctx, name))
    else { return false; };
    let Some(layout) = ctx.facts.native_hash_map_parent_layouts.lookup(owner, ctx.facts) else { return false; };
    if !layout.accepts_erased_factory(interface) { return false; }
    let Some(factory) = ctx.facts.native_hash_map_parent_layouts.erased_factory_interface(interface, ctx.facts)
    else { return false; };
    let Some(index) = interface.type_params.iter().position(|name| name == &factory.input)
    else { return false; };
    let JavaType::Named { args: types, .. } = &target.java_ty else { return false; };
    if !matches!(types.get(index), Some(JavaType::Named { name, args })
        if args.is_empty() && Some(name.as_str()) == layout.original_key_binder())
    {
        return false;
    }
    let Some(ctor) = ctx.current_constructor_decl else { return false; };
    let Some(Stmt::ConstructorInvocation { kind: ConstructorInvocationKind::This, args, .. }) =
        ctor.body.as_ref().and_then(|body| body.statements.first()) else { return false; };
    if !args.iter().any(|argument| crate::original_java_authority::exact_expr_image(argument, expr)) {
        return false;
    }
    let Expr::Lambda { params, body, .. } = expr else { return false; };
    let [param] = params.as_slice() else { return false; };
    let mut used = false;
    let mut visit = |expr: &Expr| { used |= matches!(expr, Expr::Var(name, _) if name == &param.name); };
    match body {
        LambdaBody::Expr(value) => crate::semantic_analysis::walk_expr(value, &mut visit),
        LambdaBody::Block(block) => crate::semantic_analysis::walk_block_exprs(block, &mut visit),
    }
    !used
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
        StockVirtualOperation::ContainsKey => NativeCollectionMethod::MapContainsKey,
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
        NativeCollectionMethod::Clear if parent.view == ViewShape::CheckedHashMap => ("clear", false),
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
            if parent.view == ViewShape::CheckedHashMap
                && stored.optional_element_type().is_some()
                && !stored.native_allocation.sync()
                && crate::erased_reference_storage::canonical_header_slot(&stored, ctx.facts)
            {
                let argument = erased_map_key_operand(argument, ctx).unwrap_or(argument);
                let actual = physical_call_value_shape(argument, env, ctx);
                let value = object_query_header(argument, &actual, env, ctx).unwrap_or_else(|| {
                    lower_argument_for_explicit_slot(argument, env, Slot::Argument(stored), ctx)
                });
                statements.push(ordered_assignment_let_stmt(&argument_name, value));
                let argument = RustExpr::Var(argument_name);
                lowered.push(if method == NativeCollectionMethod::MapInsert {
                    argument
                } else {
                    force_shared_borrow_projection(argument)
                });
                continue;
            }
            let snapshot_removal = parent.view == ViewShape::CheckedTreeMap
                && method == NativeCollectionMethod::MapRemove
                && ctx.current_type.and_then(|name| find_context_type_decl_by_erased_name(ctx, name))
                    .is_some_and(|owner| ctx.facts.native_checked_tree_map_fields.removes_snapshot_key(owner, expr, ctx.facts));
            if snapshot_removal {
                let Some(value) = object_query_header(argument, &actual, env, ctx) else {
                    return refuse("checked TreeMap snapshot-key removal requires its original Object header");
                };
                endpoint = "remove_snapshot_key_result";
                statements.push(ordered_assignment_let_stmt(&argument_name, value));
                lowered.push(force_shared_borrow_projection(RustExpr::Var(argument_name)));
                continue;
            }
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
                if parent.view == ViewShape::CheckedTreeMap && matches!(
                    method,
                    NativeCollectionMethod::MapGet | NativeCollectionMethod::MapContainsKey
                        | NativeCollectionMethod::MapRemove
                ) && let Some(value) = object_query_header(argument, &actual, env, ctx)
                {
                    endpoint = match method {
                        NativeCollectionMethod::MapGet => "get_original_key_result",
                        NativeCollectionMethod::MapRemove => "remove_original_key_result",
                        _ => "contains_original_key_result",
                    };
                    statements.push(ordered_assignment_let_stmt(&argument_name, value));
                    lowered.push(receiver_method_call_projection_exact(
                        RustExpr::Var(argument_name), "as_ref", vec![],
                    ));
                    continue;
                }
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
        let value = if stored.view == ViewShape::CollectionInterface
            && let Some(view) = super::collection_view::lower_birth(argument, env, &stored, ctx, refinements)
        {
            view
        } else if retain_list {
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
        NativeCollectionMethod::Clear => (call, RustSlotShape::for_storage(JavaType::Void)),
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
        // A legacy Object ABI can transport either the complete header or a
        // typed original reference. Recover the same allocation for lookup.
        let value = lower_argument_for_explicit_slot(
            argument,
            env,
            Slot::BorrowedCarrier(actual.java_ty.clone()),
            ctx,
        );
        let value = emit::emit_expr(&value);
        let borrow = "java_original_reference_header_from_object(JavaErasedObjectBorrow::java_erased_object_borrow";
        let missing =
            ".expect(\"unsupported checked Java map query: missing original Object header\")";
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
