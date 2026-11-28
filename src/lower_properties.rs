//! Selected Properties operations use fixed owning reference ABIs. Logical
//! Java Object parameters do not become invented generic Properties children.
use super::*;
use crate::native_properties_plan::{NativePropertiesOperation as Op, NativePropertiesPlan};
use crate::native_properties_storage as storage;

fn own(mut shape: RustSlotShape) -> RustSlotShape {
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    shape
}
fn required(mut shape: RustSlotShape) -> RustSlotShape {
    if let Some(inner) = shape.optional_element_type() { shape.java_ty = inner; }
    own(shape)
}
fn header_name(sync: bool) -> &'static str {
    if sync { "JavaSyncErasedReference" } else { "JavaErasedValue" }
}
fn owner_name(sync: bool) -> &'static str {
    if sync { "JavaSyncProperties" } else { "JavaProperties" }
}
fn plan<'a>(expr: &'a Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<NativePropertiesPlan<'a>> {
    crate::native_properties_plan::select(expr, env.type_env(), ctx.facts)
}
fn parent_shape(plan: &NativePropertiesPlan<'_>, env: &ShapeEnv, ctx: LowerCtx, destination: Option<&Slot>) -> RustSlotShape {
    if let Some(receiver) = plan.receiver { return physical_call_value_shape(receiver, env, ctx); }
    let mut parent = own(value_shape(plan.owner_type()));
    if let Some(target) = destination.and_then(slot_target_shape) {
        // This is a before-birth requirement, including inline nested defaults.
        // No existing local Properties allocation is converted to Sync here.
        parent.native_allocation = target.native_allocation;
    }
    parent
}
fn result(plan: &NativePropertiesPlan<'_>, parent: &RustSlotShape, ctx: LowerCtx) -> Option<RustSlotShape> {
    match plan.operation {
        Op::Constructor | Op::ConstructorDefaults => Some(required(parent.clone())),
        Op::Put | Op::Get | Op::SetProperty => storage::result_object_slot(parent, ctx.facts, ctx.representations),
        Op::PropertyNames => storage::property_names_result_shape(parent, ctx.facts, ctx.representations),
        _ => Some(own(value_shape(plan.return_type()))),
    }
}
/// Pure result publication: this never lowers or evaluates Java operands.
pub(super) fn result_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let plan = plan(expr, env, ctx)?;
    let parent = parent_shape(&plan, env, ctx, None);
    storage::object_storage_domain(&parent, ctx.facts, ctx.representations)?;
    result(&plan, &parent, ctx)
}
fn lowered_owned(expr: &Expr, actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements) -> RustExpr {
    let value = apply_result_propagation_policy_from_ctx(lower_expr_with_refinements(expr, env, ctx, refinements), expr, env, ctx);
    if actual.optional_element_type().is_some()
        && matches!(actual.ownership, OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow)
        && actual.borrow_target == crate::slot_shape::BorrowTarget::Payload
    {
        let rust = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&required(actual.clone()), ctx.facts, ctx.representations));
        let payload = function_call_projection(RustExpr::Raw(format!("<{rust} as std::clone::Clone>::clone")), vec![RustExpr::Var("__java_properties_loan".into())]);
        return RustExpr::shaped(RustExprShape::PlainValue, receiver_method_call_projection_exact(receiver_method_call_projection_exact(value, "as_ref", vec![]), "map", vec![single_untyped_closure_expr("__java_properties_loan", payload)]));
    }
    let rust = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&own(actual.clone()), ctx.facts, ctx.representations));
    RustExpr::shaped(RustExprShape::PlainValue, function_call_projection(RustExpr::Raw(format!("<{rust} as std::clone::Clone>::clone")), vec![force_shared_borrow_projection(value)]))
}
fn string_arg(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> RustExpr {
    let mut slot = own(value_shape(crate::types::nullable_java_type(JavaType::String)));
    slot.retain_nominal_java_type(&crate::types::nullable_java_type(JavaType::String));
    lower_argument_for_explicit_slot(expr, env, Slot::Argument(slot), ctx)
}

/// Produces a proven operation pair directly from a typed original. Unknown
/// erased headers are not converted to null, Java exceptions, or hash fallbacks.
fn key_arg(expr: &Expr, sync: bool, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements) -> Option<RustExpr> {
    let key_type = format!("JavaPropertiesObjectKey<{}>", header_name(sync));
    let key_path = format!("JavaPropertiesObjectKey::<{}>", header_name(sync));
    if crate::types::is_null_reference_expression(expr) {
        return Some(RustExpr::Raw(format!("None::<{key_type}>")));
    }
    let actual = physical_call_value_shape(expr, env, ctx);
    let base = required(actual.clone());
    let original = env.fresh_local_name("__java_properties_key_original");
    let build = if native_string_materialization_has_header(&base, ctx) {
        format!("{key_path}::from_native_string({original})")
    } else if captured_assignment_numeric_header(&base, ctx) == Some(PrimitiveType::Int) {
        format!("{{ let __java_hash_original = std::clone::Clone::clone(&{original}); let __java_equals_original = std::clone::Clone::clone(&{original}); {key_path}::from_original_operations({}::from_java_boxed_integer_with_object_equals({original}), JavaObjectHashQuery::from_original_operation(Box::new(JavaCanonicalObjectHashOperation::from_fn(move || JavaHashCode::java_hash_code_result(&__java_hash_original)))), JavaObjectEqualsQuery::from_original_operation(Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move |other: Option<&JavaErasedValue>| java_erased_any_equals_result(&__java_equals_original, other.map(|value| value as &dyn std::any::Any)))))) }}", header_name(sync))
    } else {
        let JavaType::Named { name, args } = &base.java_ty else { return None; };
        if !args.is_empty() { return None; }
        let source = find_context_type_decl_by_erased_name(ctx, name)?;
        if !source_java_canonical_equals_factory_eligible(source, ctx)
            || source_java_canonical_hash_selected(source, ctx).is_none() { return None; }
        let header = crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
            source, ctx.support_local_type_program, ctx.source_summary_type_program, ctx.facts, ctx.representations, ctx.signatures)?;
        if sync && !header.placement.sync() { return None; }
        if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&base, ctx.facts, ctx.representations)) != header.physical_header { return None; }
        // Typed trait obligations are supplied only by the exact post-emission
        // original-operation/companion join. No dynamic projection is unwrapped.
        let erased = if header.placement.sync() { "JavaSyncErasedReference" } else { "JavaErasedValue" };
        let local_view = if header.placement.sync() && !sync { ".local_view()" } else { "" };
        format!("{{ let __java_header_hash = std::clone::Clone::clone(&{original}); let __java_header_equals = std::clone::Clone::clone(&{original}); let __java_key_header = {erased}::from_unprojected_source_reference(std::clone::Clone::clone(&{original})).with_java_canonical_object_hash_projection(move || Box::new(std::clone::Clone::clone(&__java_header_hash)) as Box<dyn JavaCanonicalObjectHash>).with_java_canonical_object_equals_projection(move || Box::new(std::clone::Clone::clone(&__java_header_equals)) as Box<dyn JavaCanonicalObjectEquals>){local_view}; {key_path}::from_original_operations(__java_key_header, JavaObjectHashQuery::from_original_operation(Box::new(std::clone::Clone::clone(&{original})) as Box<dyn JavaCanonicalObjectHash>), JavaObjectEqualsQuery::from_original_operation(Box::new({original}) as Box<dyn JavaCanonicalObjectEquals>)) }}")
    };
    let value = lowered_owned(expr, &actual, env, ctx, refinements);
    Some(RustExpr::shaped(RustExprShape::PlainValue, RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&original, value)],
        tail: Some(Box::new(RustExpr::Raw(if actual.optional_element_type().is_some() {
            format!("{original}.map(|{original}| {build})")
        } else { format!("Some({build})") }))),
    }))
}

pub(super) fn lower(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements, destination: Option<&Slot>) -> Option<(RustExpr, RustSlotShape)> {
    let selected = plan(expr, env, ctx)?;
    let parent = parent_shape(&selected, env, ctx, destination);
    let fail = |reason| Some((crate::unsupported::compile_error_expr(reason), own(value_shape(selected.return_type()))));
    let Some(domain) = storage::object_storage_domain(&parent, ctx.facts, ctx.representations) else {
        return fail("selected native Properties requires its proven owning runtime header and native String ABI");
    };
    let Some(produced) = result(&selected, &parent, ctx) else {
        return fail("selected Properties result lacks its fixed native operation ABI");
    };
    let mut statements = Vec::new();
    let receiver_name = env.fresh_local_name("__java_properties_receiver");
    if let Some(receiver) = selected.receiver {
        statements.push(ordered_assignment_let_stmt(&receiver_name, lowered_owned(receiver, &parent, env, ctx, refinements)));
    }
    let mut arguments = Vec::new();
    for (index, argument) in selected.args.iter().enumerate() {
        let value = match selected.operation {
            Op::ConstructorDefaults => {
                let mut defaults_target = required(parent.clone());
                defaults_target.java_ty = crate::types::nullable_java_type(defaults_target.java_ty);
                if domain.sync() {
                    if !crate::types::is_null_reference_expression(argument)
                        && !matches!(plan(argument, env, ctx).map(|plan| plan.operation), Some(Op::Constructor | Op::ConstructorDefaults))
                    {
                        let actual = physical_call_value_shape(argument, env, ctx);
                        if !storage::object_storage_domain(&actual, ctx.facts, ctx.representations).is_some_and(|domain| domain.sync()) {
                            return fail("retained Properties defaults require an original Sync header before allocation");
                        }
                    }
                    // Recursive fresh defaults receive this same required
                    // birth domain; named defaults must already solve Sync.
                    lower_argument_for_explicit_slot(argument, env, Slot::Argument(defaults_target), ctx)
                } else if crate::types::is_null_reference_expression(argument) {
                    RustExpr::Raw("None::<JavaPropertiesReadView>".into())
                } else {
                    let actual = physical_call_value_shape(argument, env, ctx);
                    let value = lowered_owned(argument, &actual, env, ctx, refinements);
                    let code = if actual.optional_element_type().is_some() {
                        receiver_method_call_projection_exact(value, "map", vec![single_untyped_closure_expr("__java_defaults", receiver_method_call_projection_exact(RustExpr::Var("__java_defaults".into()), "read_view", vec![]))])
                    } else { option_some_projection(receiver_method_call_projection_exact(value, "read_view", vec![])) };
                    code
                }
            }
            Op::GetProperty | Op::SetProperty => string_arg(argument, env, ctx),
            Op::Put | Op::Get | Op::ContainsKey if index == 0 => {
                let Some(value) = key_arg(argument, selected.operation == Op::Put && domain.sync(), env, ctx, refinements) else {
                    return fail("Properties key lacks proven original typed hash and equals operations");
                }; value
            }
            Op::Put => {
                let slot = storage::argument_object_slot(&parent, ctx.facts, ctx.representations, true)?;
                lower_argument_for_explicit_slot(argument, env, Slot::Argument(slot), ctx)
            }
            _ => return fail("selected Properties argument has no native operation schema"),
        };
        let name = env.fresh_local_name(&format!("__java_properties_arg_{index}"));
        statements.push(ordered_assignment_let_stmt(&name, apply_result_propagation_policy_from_ctx(value, argument, env, ctx)));
        arguments.push(RustExpr::Var(name));
    }
    let call = if selected.receiver.is_none() {
        function_call_projection(RustExpr::path([owner_name(domain.sync()), if selected.operation == Op::Constructor { "new_0" } else { "new_1" }]), arguments)
    } else {
        let mut receiver = RustExpr::Var(receiver_name);
        if parent.optional_element_type().is_some() { receiver = unwrap_required_java_value(receiver, ctx); }
        let checked = env.fresh_local_name("__java_properties_checked_owner");
        statements.push(ordered_assignment_let_stmt(&checked, receiver));
        let method = match selected.operation {
            Op::GetProperty => if arguments.len() == 1 { "get_property_1" } else { "get_property_2" },
            Op::Put => "put_2", Op::SetProperty => "set_property_2", Op::Get => "get_1",
            Op::PropertyNames => "property_names_0", Op::ContainsKey => "contains_key_1", Op::Size => "size_0", Op::Clear => "clear_0",
            _ => return fail("invalid Properties receiver operation"),
        };
        let call = receiver_method_call_projection_exact(RustExpr::Var(checked), method, arguments);
        if matches!(selected.operation, Op::Size | Op::Clear) { call } else { apply_result_value_policy_from_ctx(call, ctx) }
    };
    // Publish the completed value boundary together with its actual slot.
    // Consumers may project/borrow this block; they must not reinterpret its
    // nullable value as another unchecked Result after that projection.
    let completion = if crate::coercion::expr_is_result_propagated(&call) {
        RustExprShape::ResultPropagated
    } else if crate::coercion::rust_expr_is_result_panic_recovered(&call) {
        RustExprShape::ResultPanicRecovered
    } else {
        RustExprShape::PlainValue
    };
    let expression = RustExpr::shaped_as(completion, Some(produced.clone()), RustExpr::Block { stmts: statements, tail: Some(Box::new(call)) });
    Some((crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeProperties).preserve(expression), produced))
}

/// A field/parameter can require its owning runtime type without executing a
/// constructor. Only qualified, original-selected native descriptors enter
/// this support recipe; a short Java binder cannot request it by spelling.
pub(super) fn signature_requires_runtime(ctx: LowerCtx) -> bool {
    fn contains(ty: &JavaType, facts: &FactSet) -> bool {
        match ty {
            JavaType::Named { name, args } =>
                (name == "java.util.Properties" && args.is_empty() && storage::default_owner(ty, facts).is_some())
                || args.iter().any(|child| contains(child, facts)),
            JavaType::Array(inner) | JavaType::Nullable(inner) => contains(inner, facts),
            JavaType::Wildcard(Some(WildcardBound::Extends(inner) | WildcardBound::Super(inner))) => contains(inner, facts),
            JavaType::Intersection(bounds) => bounds.iter().any(|bound| contains(bound, facts)),
            _ => false,
        }
    }
    ctx.signatures.native_contract_inventory().source_storage_instances.iter().any(|(_, ty)| contains(ty, ctx.facts))
}

#[cfg(test)]
mod completion_contracts {
    use super::*;

    #[test]
    fn checked_nullable_getter_completes_before_identity_header_snapshot() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        for mode in [ResultPropagationMode::Propagate, ResultPropagationMode::UncaughtPanic] {
            let mut ctx = super::super::tests::lower_test_ctx_with_facts(facts.clone());
            ctx.result_propagation_mode = mode;
            let mut env = ShapeEnv::new();
            env.insert_local_shape("props", RustSlotShape::for_storage(JavaType::Named {
                name: "java.util.Properties".into(), args: vec![],
            }));
            let getter = crate::parser::parse_expr("props.getProperty(\"key\")");
            let (value, shape) = lower(&getter, &env, ctx, &ExprRefinements::default(), None)
                .expect("selected native Properties getter");
            assert!(shape.optional_element_type().is_some());
            assert_eq!(crate::emit::emit_expr(&value), crate::emit::emit_expr(
                &apply_result_propagation_policy_from_ctx(value.clone(), &getter, &env, ctx)
            ), "completed nullable producer is not another unchecked Result");
            env.insert_local_shape("peer", shape.clone());
            let identity = lower_native_text_reference_identity(
                BinaryOp::Eq, &getter, &shape, &Expr::Var("peer".into(), Default::default()), &shape,
                &env, ctx, &ExprRefinements::default(),
            ).expect("actual native String headers retain identity");
            let text = crate::emit::emit_expr(&identity);
            assert_eq!(text.matches("get_property_1(").count(), 1, "{text}");
            assert!(!text.contains(".as_ref()?"), "nullable header loans are not Results: {text}");
            assert!(text.contains("java_reference_equals"), "{text}");
            if mode == ResultPropagationMode::UncaughtPanic {
                assert!(!identity.has_unbound_try(), "{text}");
            }
        }
    }
}
