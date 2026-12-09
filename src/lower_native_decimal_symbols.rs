//! Lower only current, originally selected standard DecimalFormatSymbols calls.
use super::*;
use crate::original_java_authority::{InvocationMode, ReceiverRole};
use crate::runtime_support::{RuntimeNeed, RuntimeNeeds};
use crate::stdlib::native_decimal_symbols_facts as symbols;

fn selected<'a>(expr: &'a Expr, env: &ShapeEnv, ctx: LowerCtx<'a>) -> Option<(&'a Expr, symbols::Operation)> {
    let Expr::Call { receiver: Some(receiver), name, args, origin, type_args, .. } = expr else { return None; };
    if !symbols::member_candidate(name, args.len()) || ctx.representations.world_plan().is_jvm()
        || !type_args.is_empty()
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let site = origin.original_site()?;
    let original = prepared.method_selections()?.selection_for_call_snapshot(site).ok().flatten()?;
    if original.target_binary_owner() != symbols::OWNER || original.target_module() != "java.base"
        || original.target_origin() != "CLASS" || original.invocation_mode() != InvocationMode::Virtual
        || original.receiver_role() != ReceiverRole::Expression || original.declared_varargs()
        || original.instantiated_descriptor() != original.declared_erasure_descriptor()
        || original.argument_descriptors().len() != args.len()
        || !original.modifiers().iter().any(|flag| flag == "PUBLIC")
        || original.modifiers().iter().any(|flag| flag == "STATIC")
    {
        return None;
    }
    let op = symbols::operation(original.java_name(), original.declared_erasure_descriptor())?;
    let formals = op.input.map(symbols::Value::ty).into_iter().collect::<Vec<_>>();
    if !symbols::selected(symbols::OWNER, ctx.facts)
        || !crate::native_operation_backend::default_member(symbols::OWNER, op.java, args.len(), &formals, ctx.facts)
    {
        return None;
    }
    let receiver_type = crate::types::infer_expr_type(receiver, env.type_env());
    let JavaType::Named { name, args } = crate::types::without_nullable(&receiver_type) else { return None; };
    if !args.is_empty() || env.type_env().is_type_parameter_name(name)
        || env.type_env().static_type_alias(name).unwrap_or(name) != symbols::OWNER
        || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
    {
        return None;
    }
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str()).or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    if site.executable_context() != &context {
        return None;
    }
    let current = [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        prepared.constructor_body_scope(program).ok().flatten()
            .and_then(|scope| scope.method_selection(owner, expr).ok().flatten())
            .is_some_and(|selected| selected.original_selection().original_site() == site)
    });
    current.then_some((receiver, op))
}

fn root_constructor(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    use crate::original_java_authority::{ConstructorTargetOrigin, FieldReceiverRole};
    const LOCALE: &str = "java.util.Locale";
    let Expr::New { ty: JavaType::Named { name, args: parameters }, qualifier: None,
        args, body: None, infer_type_arguments: false, .. } = expr else { return None; };
    let [locale] = args.as_slice() else { return None; };
    if ctx.representations.world_plan().is_jvm() || !parameters.is_empty()
        || env.type_env().static_type_alias(name).unwrap_or(name) != symbols::OWNER
        || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        || !symbols::selected(symbols::OWNER, ctx.facts)
        || !crate::native_operation_backend::default_owner(LOCALE, ctx.facts)
    {
        return None;
    }
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str()).or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let prepared = ctx.prepared_original_types?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else { continue; };
        let Some(ctor) = scope.new_selection_for_type(owner, expr).ok().flatten() else { continue; };
        let ctor = ctor.original_selection();
        if ctor.target_binary_owner() != symbols::OWNER || ctor.target_module() != "java.base"
            || ctor.target_origin() != ConstructorTargetOrigin::Class
            || ctor.declared_erasure_descriptor() != "(Ljava/util/Locale;)V"
            || !ctor.modifiers().iter().any(|flag| flag == "PUBLIC")
        {
            return None;
        }
        let field = scope.field_selection_in_context(owner, ctor.context(), locale).ok().flatten()?;
        let root = field.original_selection();
        if root.target_binary_owner() == LOCALE && root.target_module() == "java.base"
            && root.target_origin() == "CLASS" && root.name() == "ROOT"
            && matches!(root.receiver_role(), FieldReceiverRole::Type | FieldReceiverRole::Implicit)
            && root.is_static() && root.is_final() && !root.is_volatile()
            && root.declared_erasure_descriptor() == "Ljava/util/Locale;"
        {
            return Some(RustSlotShape::for_storage(crate::parser::parse_type(symbols::OWNER)));
        }
        return None;
    }
    None
}

pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    if let Some(shape) = root_constructor(expr, env, ctx) {
        return Some(shape);
    }
    let (_, op) = selected(expr, env, ctx)?;
    Some(RustSlotShape::for_storage(op.output.map_or(JavaType::Void, symbols::Value::ty)))
}

pub(super) fn lower(
    expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if let Some(shape) = root_constructor(expr, env, ctx) {
        let value = function_call_projection(RustExpr::path([symbols::PHYSICAL, "new_root"]), vec![]);
        return Some((RuntimeNeeds::one(RuntimeNeed::NativeDecimalSymbols).preserve(value), shape));
    }
    let (receiver, op) = selected(expr, env, ctx)?;
    let shape = RustSlotShape::for_storage(op.output.map_or(JavaType::Void, symbols::Value::ty));
    let receiver_ty = crate::types::nullable_java_type(crate::parser::parse_type(symbols::OWNER));
    let target = RustSlotShape::for_storage(receiver_ty);
    let receiver_shape = physical_call_value_shape(receiver, env, ctx);
    let receiver_value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let receiver_value = apply_result_propagation_policy_from_ctx(receiver_value, receiver, env, ctx);
    let provider_clone = format!("<{} as Clone>", symbols::PHYSICAL);
    let receiver_value = crate::coercion::clone_reference_carrier_for_evaluation(
        receiver_value, &receiver_shape, RustExpr::path([provider_clone.as_str(), "clone"]),
    );
    let receiver_value = if receiver_shape.optional_element_type().is_some() {
        receiver_value
    } else {
        option_some_projection(receiver_value)
    };
    let receiver_name = env.fresh_local_name("__java_symbols_receiver");
    let mut statements = vec![RustStmt::Let {
        mutable: false, name: receiver_name.clone(),
        ty: Some(rust_type_for_slot_with_facts_and_representations(&target, ctx.facts, ctx.representations)),
        value: Some(receiver_value),
    }];
    let mut arguments = vec![];
    if let Some(input) = op.input {
        let Expr::Call { args, .. } = expr else { unreachable!() };
        let [arg] = args.as_slice() else { return None; };
        let target = RustSlotShape::for_storage(input.ty());
        let lowered = lower_expr_for_slot_with_refinements(arg, env, Slot::Argument(target.clone()), ctx, refinements);
        let lowered = apply_result_propagation_policy_from_ctx(lowered, arg, env, ctx);
        let name = env.fresh_local_name("__java_symbols_argument");
        statements.push(RustStmt::Let {
            mutable:false, name:name.clone(),
            ty: Some(rust_type_for_slot_with_facts_and_representations(&target, ctx.facts, ctx.representations)),
            value: Some(lowered),
        });
        arguments.push(RustExpr::Var(name));
    }
    let receiver = make_java_null_expect_catchable_in_propagating_ctx(
        unwrap_java_null_receiver_projection(RustExpr::Var(receiver_name)), ctx,
    );
    let call = receiver_method_call_projection_exact(receiver, op.rust, arguments);
    let value = if op.checked { apply_result_value_policy_from_ctx(call, ctx) } else { call };
    let block = RustExpr::Block { stmts: statements, tail: Some(Box::new(value)) };
    Some((RuntimeNeeds::one(RuntimeNeed::NativeDecimalSymbols).preserve(block), shape))
}
