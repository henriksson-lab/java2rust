//! Original overload selection and lowering for the retained UTC Calendar.
use super::*;
use crate::effective_facts::EffectiveFacts;
use crate::original_java_authority::{ConstructorTargetOrigin, InvocationMode, ReceiverRole};

const CALENDAR: &str = "java.util.Calendar";
const GREGORIAN: &str = "java.util.GregorianCalendar";
const TIME_ZONE: &str = "java.util.TimeZone";

fn selected_type(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<&'static str> {
    let JavaType::Named { name, .. } = crate::types::without_nullable(ty) else {
        return None;
    };
    let owner = EffectiveFacts::new(ctx.facts).native_utc_calendar_owner(ty)?;
    let types = env.type_env();
    if java_type_is_in_scope_type_parameter(ty, ctx)
        || crate::call_plan::java_type_owner_is_parsed_source(name, types, ctx.facts)
        || crate::stdlib::programs_declare_java_platform_facade_support_type(&[
            ctx.program,
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
        ])
    {
        return None;
    }
    let scoped = types
        .scoped_type_prefix_bindings()
        .and_then(|scope| scope.get(name));
    match scoped {
        Some(Some(selected)) => (selected == owner).then_some(owner),
        Some(None) => None,
        None => (types.static_type_alias(name).unwrap_or(name) == owner).then_some(owner),
    }
}

fn current_owner(ctx: LowerCtx<'_>) -> Option<&TypeDecl> {
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    find_context_type_decl_by_erased_name(ctx, lexical)
}

pub(super) fn lower_constructor(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    let Expr::New {
        ty,
        args,
        body: None,
        ..
    } = expr
    else {
        return None;
    };
    if selected_type(ty, env, ctx)? != GREGORIAN {
        return None;
    }
    let admitted = |zone: &Expr| {
        let Expr::Call { args, .. } = zone else {
            return None;
        };
        let [Expr::Literal(Literal::String(id))] = args.as_slice() else {
            return None;
        };
        if id != "UTC"
            || !crate::native_operation_backend::default_owner(TIME_ZONE, ctx.facts)
            || !crate::native_operation_backend::default_member(
                TIME_ZONE,
                "getTimeZone",
                1,
                &[JavaType::String],
                ctx.facts,
            )
        {
            return None;
        }
        let prepared = ctx.prepared_original_types?;
        let owner = current_owner(ctx)?;
        let emitting = native_charset_coders::context(expr, owner, ctx)?;
        [ctx.support_local_type_program, ctx.program]
            .into_iter()
            .find_map(|program| {
                let scope = prepared.constructor_body_scope(program).ok().flatten()?;
                let constructor = scope.new_selection_for_type(owner, expr).ok().flatten()?;
                let constructor = constructor.original_selection();
                let factory = scope.method_selection(owner, zone).ok().flatten()?;
                let factory = factory.original_selection();
                (constructor.context() == &emitting
                    && constructor.target_binary_owner() == GREGORIAN
                    && constructor.target_module() == "java.base"
                    && constructor.target_origin() == ConstructorTargetOrigin::Class
                    && constructor.declared_erasure_descriptor() == "(Ljava/util/TimeZone;)V"
                    && constructor.modifiers().iter().any(|m| m == "PUBLIC")
                    && factory.original_site().executable_context() == &emitting
                    && factory.target_binary_owner() == TIME_ZONE
                    && factory.target_module() == "java.base"
                    && factory.target_origin() == "CLASS"
                    && factory.java_name() == "getTimeZone"
                    && factory.invocation_mode() == InvocationMode::Static
                    && factory.receiver_role() == ReceiverRole::Type
                    && factory.declared_erasure_descriptor()
                        == "(Ljava/lang/String;)Ljava/util/TimeZone;")
                    .then_some(())
            })
    };
    if !matches!(args.as_slice(), [zone] if admitted(zone).is_some()) {
        return Some(crate::unsupported::compile_error_expr(
            "unsupported Native GregorianCalendar constructor: requires the selected TimeZone.getTimeZone(\"UTC\") argument",
        ));
    }
    let shape = crate::shape_projection::value_shape_for_java_type(ctx.representations, ty.clone());
    Some(RustExpr::shaped_as(
        RustExprShape::ResultPropagated,
        Some(shape),
        function_call_projection(RustExpr::path(["JavaUtcCalendar", "new_current"]), vec![]),
    ))
}

#[derive(Clone, Copy)]
enum Operation {
    Clear,
    Set,
    Add,
    Get,
    GetTime,
    SetTime,
}

impl Operation {
    fn for_call(name: &str, arity: usize) -> Option<Self> {
        Some(match (name, arity) {
            ("clear", 0) => Self::Clear,
            ("set", 2) => Self::Set,
            ("add", 2) => Self::Add,
            ("get", 1) => Self::Get,
            ("getTime" | "get_time", 0) => Self::GetTime,
            ("setTime" | "set_time", 1) => Self::SetTime,
            _ => return None,
        })
    }

    fn java_name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Set => "set",
            Self::Add => "add",
            Self::Get => "get",
            Self::GetTime => "getTime",
            Self::SetTime => "setTime",
        }
    }

    fn descriptor(self) -> &'static str {
        match self {
            Self::Clear => "()V",
            Self::Set | Self::Add => "(II)V",
            Self::Get => "(I)I",
            Self::GetTime => "()Ljava/util/Date;",
            Self::SetTime => "(Ljava/util/Date;)V",
        }
    }

    fn rust_name(self) -> &'static str {
        match self {
            Self::GetTime => "get_time",
            Self::SetTime => "set_time",
            _ => self.java_name(),
        }
    }

    fn original_is_current(self, expr: &Expr, ctx: LowerCtx<'_>) -> Option<()> {
        let prepared = ctx.prepared_original_types?;
        let owner = current_owner(ctx)?;
        let emitting = native_charset_coders::context(expr, owner, ctx)?;
        [ctx.support_local_type_program, ctx.program]
            .into_iter()
            .find_map(|program| {
                let scope = prepared.constructor_body_scope(program).ok().flatten()?;
                let method = scope.method_selection(owner, expr).ok().flatten()?;
                let method = method.original_selection();
                (method.original_site().executable_context() == &emitting
                    && matches!(method.target_binary_owner(), CALENDAR | GREGORIAN)
                    && method.target_module() == "java.base"
                    && method.target_origin() == "CLASS"
                    && method.invocation_mode() == InvocationMode::Virtual
                    && method.java_name() == self.java_name()
                    && method.declared_erasure_descriptor() == self.descriptor()
                    && method.modifiers().iter().any(|m| m == "PUBLIC"))
                .then_some(())
            })
    }

    fn constant(self, expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustExpr> {
        let field = match expr {
            Expr::Literal(Literal::Int(field)) => *field,
            Expr::FieldAccess(receiver, name, _) => {
                if ctx.facts.external_field_for(CALENDAR, name).is_some()
                    || ctx.facts.external_field_value_for(CALENDAR, name).is_some()
                {
                    return None;
                }
                crate::call_plan::selected_calendar_field_constant(
                    receiver,
                    name,
                    env.type_env(),
                    ctx.facts,
                )?
                .strip_suffix("i32")?
                .parse()
                .ok()?
            }
            _ => return None,
        };
        let (owner, variant) = if matches!(self, Self::Add) {
            (
                "JavaUtcCalendarAdjustment",
                match field {
                    10 => "Hour",
                    12 => "Minute",
                    _ => return None,
                },
            )
        } else {
            (
                "JavaUtcCalendarField",
                match field {
                    1 => "Year",
                    2 => "Month",
                    5 => "DayOfMonth",
                    11 => "HourOfDay",
                    12 => "Minute",
                    13 => "Second",
                    14 => "Millisecond",
                    _ => return None,
                },
            )
        };
        Some(RustExpr::path([owner, variant]))
    }
}

pub(super) fn lower_call(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    let operation = Operation::for_call(name, args.len())?;
    let receiver_shape = physical_call_value_shape(receiver, env, ctx);
    let owner = selected_type(&receiver_shape.java_ty, env, ctx)?;
    let date = crate::parser::parse_hierarchy_type("java.util.Date");
    let int = JavaType::Primitive(PrimitiveType::Int);
    let result_ty = match operation {
        Operation::Get => int.clone(),
        Operation::GetTime => date.clone(),
        _ => JavaType::Void,
    };
    let result = crate::shape_projection::value_shape_for_java_type(ctx.representations, result_ty);
    let refuse = |reason| {
        Some((
            crate::unsupported::compile_error_expr(reason),
            result.clone(),
        ))
    };
    let formals = match operation {
        Operation::Clear | Operation::GetTime => vec![],
        Operation::SetTime => vec![date.clone()],
        Operation::Get => vec![int.clone()],
        Operation::Set | Operation::Add => vec![int.clone(), int.clone()],
    };
    if ![CALENDAR, owner].into_iter().all(|owner| {
        crate::native_operation_backend::default_member(
            owner,
            operation.java_name(),
            args.len(),
            &formals,
            ctx.facts,
        )
    }) {
        return None;
    }
    if operation.original_is_current(expr, ctx).is_none() {
        return refuse(
            "unsupported Native Calendar invocation: requires the original platform overload",
        );
    }
    if matches!(operation, Operation::GetTime | Operation::SetTime)
        && !EffectiveFacts::new(ctx.facts).native_date_reference_carrier(&date)
    {
        return refuse(
            "unsupported Native Calendar Date boundary: requires the retained Date carrier",
        );
    }
    if matches!(operation, Operation::SetTime)
        && !matches!(&args[0], Expr::Literal(Literal::Null))
        && !EffectiveFacts::new(ctx.facts)
            .native_date_reference_carrier(&physical_call_value_shape(&args[0], env, ctx).java_ty)
    {
        return refuse(
            "unsupported Native Calendar.setTime input: requires native Date.getTime dispatch",
        );
    }

    let receiver_shape =
        refine_equality_operand_shape(receiver, receiver_shape, env, ctx, refinements);
    if receiver_shape.view != ViewShape::Native
        || receiver_shape.dispatch != DispatchShape::Concrete
    {
        return refuse("unsupported Native Calendar receiver: requires its retained allocation");
    }
    let Some((receiver_value, owned_receiver)) = native_file::materialize_retained_receiver(
        receiver,
        &receiver_shape,
        env,
        ctx,
        refinements,
    ) else {
        return refuse("unsupported Native Calendar receiver: requires its retained allocation");
    };
    let mut names = env.clone();
    let receiver_name = names.fresh_local_name("__java_calendar_receiver");
    names.insert_local_shape(receiver_name.clone(), owned_receiver.clone());
    let mut stmts = vec![ordered_assignment_let_stmt(&receiver_name, receiver_value)];
    let mut arguments = vec![];
    if matches!(operation, Operation::Get | Operation::Set | Operation::Add) {
        let Some(field) = operation.constant(&args[0], env, ctx) else {
            return refuse(
                "unsupported Native Calendar field: requires one of the modeled constant selectors",
            );
        };
        arguments.push(field);
    }
    let value_arg = match operation {
        Operation::Set | Operation::Add => Some((&args[1], int)),
        Operation::SetTime => Some((&args[0], crate::types::nullable_java_type(date))),
        _ => None,
    };
    if let Some((arg, ty)) = value_arg {
        let shape = crate::shape_projection::storage_shape_for_java_type(ctx.representations, ty);
        let value = lower_expr_for_slot_with_refinements(
            arg,
            env,
            Slot::Assignment(shape.clone()),
            ctx,
            refinements,
        );
        let value = apply_result_propagation_policy_from_ctx(value, arg, env, ctx);
        let name = names.fresh_local_name("__java_calendar_argument");
        stmts.push(RustStmt::Let {
            mutable: false,
            name: name.clone(),
            ty: Some(rust_type_for_slot_with_facts_and_representations(
                &shape,
                ctx.facts,
                ctx.representations,
            )),
            value: Some(value),
        });
        let value = RustExpr::Var(name);
        arguments.push(if matches!(operation, Operation::SetTime) {
            receiver_method_call_projection_exact(value, "as_ref", vec![])
        } else {
            value
        });
    }

    let mut receiver = RustExpr::Var(receiver_name);
    if owned_receiver.optional_element_type().is_some() {
        receiver = unwrap_required_java_value(receiver, ctx);
    }
    let call = receiver_method_call_projection_exact(receiver, operation.rust_name(), arguments);
    let value = if matches!(operation, Operation::SetTime) {
        apply_result_value_policy_from_ctx(call, ctx)
    } else {
        call
    };
    let completion = match ctx.result_propagation_mode {
        ResultPropagationMode::Propagate => RustExprShape::ResultPropagated,
        ResultPropagationMode::UncaughtPanic => RustExprShape::ResultPanicRecovered,
    };
    Some((
        RustExpr::shaped_as(
            completion,
            Some(result.clone()),
            RustExpr::Block {
                stmts,
                tail: Some(Box::new(value)),
            },
        ),
        result,
    ))
}
