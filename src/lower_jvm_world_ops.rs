//! Total JVM reference-operation backend for the shared body lowerer.
//! Root attaches this as a child module of lower.rs; no second statement grammar.
use super::*;
#[path = "lower_jvm_string_concat.rs"]
mod string_concat;
use crate::jvm_cast_helpers::HelperOperation;
use crate::jvm_class_metadata::{ConstantValue, ValueType};
use crate::jvm_operation_plan::{
    self as jvm, BoundBodyPlan, CallArgumentConversion, CallPlan, Codec, FieldKey, FieldPlan,
    Frontier, InvocationArgumentStep, Operation, Route,
};
use crate::original_java_authority::{
    ArgumentConversionKind, FieldReceiverRole, InvocationMode, ReceiverRole,
};

pub(super) enum Dispatch {
    Handled(RustExpr, RustSlotShape),
    DelegatePrimitive,
    Unsupported(Frontier),
}
fn vm(plan: &BoundBodyPlan<'_, '_>) -> RustExpr {
    field_projection(RustExpr::Var(plan.body().context_name().into()), "vm")
}
fn indexed(plan: &BoundBodyPlan<'_, '_>, field: &str, index: usize) -> RustExpr {
    RustExpr::Index(
        Box::new(field_projection(
            RustExpr::Var(plan.body().context_name().into()),
            field,
        )),
        Box::new(RustExpr::Literal(format!("{index}usize"))),
    )
}
fn call(receiver: RustExpr, name: &str, args: Vec<RustExpr>) -> RustExpr {
    receiver_method_call_projection_exact(receiver, name, args)
}
fn checked(receiver: RustExpr, name: &str, args: Vec<RustExpr>) -> RustExpr {
    RustExpr::Try(Box::new(call(receiver, name, args)))
}
fn reference(value: RustExpr) -> RustExpr {
    call(value, "as_ref", vec![])
}
fn copied(value: RustExpr) -> RustExpr {
    call(value, "clone", vec![])
}
fn borrowed(value: RustExpr) -> RustExpr {
    RustExpr::Unary {
        op: "&".into(),
        expr: Box::new(value),
    }
}
fn stage(name: String, value: RustExpr) -> RustStmt {
    RustStmt::Let {
        mutable: false,
        name,
        ty: None,
        value: Some(value),
    }
}
fn block(statements: Vec<RustStmt>, value: RustExpr) -> RustExpr {
    RustExpr::Block {
        stmts: statements,
        tail: Some(Box::new(value)),
    }
}
fn scalar_type(kind: &ValueType) -> Result<JavaType, Frontier> {
    Ok(match kind {
        ValueType::Void => JavaType::Void,
        ValueType::Primitive(primitive) => JavaType::Primitive(*primitive),
        ValueType::Reference(descriptor) => {
            if let Some(binary) = descriptor
                .strip_prefix('L')
                .and_then(|s| s.strip_suffix(';'))
            {
                JavaType::Named {
                    name: binary.replace('/', "."),
                    args: vec![],
                }
            } else {
                descriptor_java_type(descriptor)?
            }
        }
    })
}
fn descriptor_java_type(descriptor: &str) -> Result<JavaType, Frontier> {
    if let Some(child) = descriptor.strip_prefix('[') {
        return Ok(JavaType::Array(Box::new(descriptor_java_type(child)?)));
    }
    scalar_type(&crate::jvm_class_metadata::field_descriptor(descriptor).map_err(Frontier::from)?)
}
fn shape(kind: &ValueType, ctx: LowerCtx) -> Result<RustSlotShape, Frontier> {
    Ok(ctx
        .representations
        .project_world_slot(&RustSlotShape::conservative(scalar_type(kind)?)))
}
fn receiver(plan: &BoundBodyPlan<'_, '_>) -> RustExpr {
    RustExpr::Var(plan.body().receiver_name().into())
}
fn unwrap_value(value: RustExpr, kind: &ValueType) -> Result<RustExpr, Frontier> {
    let method = match kind {
        ValueType::Void => "into_void",
        ValueType::Primitive(PrimitiveType::Int) => "into_int",
        ValueType::Primitive(PrimitiveType::Double) => "into_double",
        ValueType::Primitive(PrimitiveType::Boolean) => "into_boolean",
        ValueType::Primitive(PrimitiveType::Char) => "into_char",
        ValueType::Reference(_) => "into_reference",
        _ => {
            return Err(Frontier::new(
                "jvm_value_lane",
                "unsupported JNI result lane",
            ));
        }
    };
    let value = checked(value, method, vec![]);
    Ok(if *kind == ValueType::Primitive(PrimitiveType::Char) {
        function_call_projection(RustExpr::path(["JavaCodeUnit"]), vec![value])
    } else {
        value
    })
}
fn argument(value: RustExpr, kind: &ValueType) -> Result<RustExpr, Frontier> {
    let (name, value) = match kind {
        ValueType::Primitive(PrimitiveType::Int) => ("Int", value),
        ValueType::Primitive(PrimitiveType::Double) => ("Double", value),
        ValueType::Primitive(PrimitiveType::Boolean) => ("Boolean", value),
        ValueType::Primitive(PrimitiveType::Char) => ("Char", call(value, "as_u16", vec![])),
        ValueType::Reference(_) => ("Reference", reference(value)),
        _ => {
            return Err(Frontier::new(
                "jvm_value_lane",
                "unsupported JNI argument lane",
            ));
        }
    };
    Ok(function_call_projection(
        RustExpr::path(["java2rust_jvm", "JavaArgument", name]),
        vec![value],
    ))
}
fn intern(
    plan: &BoundBodyPlan<'_, '_>,
    units: &[u16],
    env: &ShapeEnv,
) -> Result<RustExpr, Frontier> {
    let mut local = env.clone();
    let name = local.fresh_local_name("__jvm_literal");
    let metadata = plan
        .metadata()
        .method_index(&jvm::codec_member(Codec::StringIntern))?;
    let units = RustExpr::ArrayLiteral(
        units
            .iter()
            .map(|unit| RustExpr::Literal(format!("{unit}u16")))
            .collect(),
    );
    let created = checked(vm(plan), "new_string", vec![borrowed(units)]);
    let value = checked(
        indexed(plan, "methods", metadata),
        "invoke_virtual",
        vec![
            function_call_projection(
                RustExpr::path(["Some"]),
                vec![borrowed(RustExpr::Var(name.clone()))],
            ),
            borrowed(RustExpr::ArrayLiteral(vec![])),
        ],
    );
    let result = unwrap_value(value, &ValueType::Reference("Ljava/lang/String;".into()))?;
    Ok(block(vec![stage(name, created)], result))
}
fn field_read(
    plan: &BoundBodyPlan<'_, '_>,
    field: &FieldKey,
    ctx: LowerCtx,
    env: &ShapeEnv,
) -> Result<(RustExpr, RustSlotShape), Frontier> {
    field_read_at(plan, field, receiver(plan), None, false, ctx, env)
}
fn field_read_at(
    plan: &BoundBodyPlan<'_, '_>,
    field: &FieldKey,
    actual_receiver: RustExpr,
    logical_type: Option<&JavaType>,
    check_constant_receiver: bool,
    ctx: LowerCtx,
    env: &ShapeEnv,
) -> Result<(RustExpr, RustSlotShape), Frontier> {
    if field.is_volatile() {
        return Err(Frontier::new(
            "jvm_volatile_field",
            "JNI volatile ordering has not been established",
        ));
    }
    let kind = field.value_type()?;
    let result = if let Some(value) = field.constant() {
        match (value, &kind) {
            (ConstantValue::Integer(value), ValueType::Primitive(PrimitiveType::Boolean)) => {
                RustExpr::Literal(if *value == 0 { "false" } else { "true" }.into())
            }
            (ConstantValue::Integer(value), ValueType::Primitive(PrimitiveType::Char)) => {
                function_call_projection(
                    RustExpr::path(["JavaCodeUnit"]),
                    vec![RustExpr::Literal(format!("{}u16", *value as u16))],
                )
            }
            (ConstantValue::Integer(value), ValueType::Primitive(PrimitiveType::Int)) => {
                RustExpr::Literal(format!("{value}i32"))
            }
            (ConstantValue::String(units), ValueType::Reference(name))
                if name == "Ljava/lang/String;" =>
            {
                intern(plan, units, env)?
            }
            _ => {
                return Err(Frontier::new(
                    "jvm_constant_lane",
                    "unsupported source ConstantValue lane",
                ));
            }
        }
    } else {
        let index = plan.metadata().field_index(field)?;
        let field_expr = indexed(plan, "fields", index);
        if field.is_static() {
            unwrap_value(checked(field_expr, "get_static", vec![]), &kind)?
        } else {
            let getter = match kind {
                ValueType::Primitive(PrimitiveType::Int) => "get_int",
                ValueType::Primitive(PrimitiveType::Boolean) => "get_boolean",
                ValueType::Primitive(PrimitiveType::Char) => "get_char",
                ValueType::Reference(_) => "get_reference",
                _ => return Err(Frontier::new("jvm_field_lane", "unsupported field lane")),
            };
            let value = checked(field_expr, getter, vec![reference(actual_receiver.clone())]);
            if kind == ValueType::Primitive(PrimitiveType::Char) {
                function_call_projection(RustExpr::path(["JavaCodeUnit"]), vec![value])
            } else {
                value
            }
        }
    };
    let result = if check_constant_receiver && !field.is_static() && field.constant().is_some() {
        let owner = plan.metadata().class_index(field.owner())?;
        block(
            vec![RustStmt::Expr(checked(
                vm(plan),
                "check_receiver",
                vec![
                    borrowed(indexed(plan, "classes", owner)),
                    reference(actual_receiver),
                ],
            ))],
            result,
        )
    } else {
        result
    };
    let shape = if let Some(logical_type) = logical_type {
        ctx.representations
            .project_world_slot(&RustSlotShape::conservative(logical_type.clone()))
    } else {
        shape(&kind, ctx)?
    };
    Ok((result, shape))
}
/// Only VALUE qualifiers execute. TYPE/PACKAGE qualifiers are namespace
/// syntax; IMPLICIT uses this, including canonical Name -> This.field rewrites.
fn selected_receiver(
    plan: &BoundBodyPlan<'_, '_>,
    selected: &FieldPlan,
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Result<(Vec<RustStmt>, RustExpr), Frontier> {
    match selected.receiver_role() {
        FieldReceiverRole::Value => {
            let Expr::FieldAccess(value, _, _) = expr else {
                return Err(Frontier::new(
                    "jvm_field_receiver",
                    "selected VALUE qualifier missing",
                ));
            };
            let mut names = CallNames::new(env);
            let name = names.fresh("__jvm_field_receiver");
            Ok((
                vec![stage(
                    name.clone(),
                    lower_expr_with_refinements(value, env, ctx, refinements),
                )],
                RustExpr::Var(name),
            ))
        }
        FieldReceiverRole::Implicit => Ok((vec![], receiver(plan))),
        FieldReceiverRole::Type | FieldReceiverRole::Package if selected.key().is_static() => {
            Ok((vec![], RustExpr::path(["None"])))
        }
        _ => Err(Frontier::new(
            "jvm_field_receiver",
            "unsupported selected field qualifier",
        )),
    }
}
fn selected_field_read(
    plan: &BoundBodyPlan<'_, '_>,
    selected: &FieldPlan,
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Result<(RustExpr, RustSlotShape), Frontier> {
    let (prelude, receiver) = selected_receiver(plan, selected, expr, env, ctx, refinements)?;
    let (value, shape) = field_read_at(
        plan,
        selected.key(),
        receiver,
        Some(selected.logical_type()),
        true,
        ctx,
        env,
    )?;
    Ok((block(prelude, value), shape))
}
pub(super) fn converted_argument(
    plan: &BoundBodyPlan<'_, '_>,
    conversion: &CallArgumentConversion,
    value: RustExpr,
) -> Result<RustExpr, Frontier> {
    use ArgumentConversionKind as Kind;
    let value = match conversion.kind() {
        Kind::Identity | Kind::NullReference | Kind::ReferenceWiden | Kind::ReferenceReifiableView => value,
        Kind::PrimitiveWiden => RustExpr::Cast {
            expr: Box::new(call(value, "as_u16", vec![])),
            ty: "i32".into(),
        },
        Kind::Box | Kind::Unbox | Kind::UnboxWiden => {
            let bridge = conversion.bridge().ok_or_else(|| {
                Frontier::new("jvm_argument_conversion", "missing verified bridge")
            })?;
            let metadata = plan.metadata().method_index(bridge)?;
            let result = crate::jvm_class_metadata::method_descriptor(bridge.descriptor())?
                .result()
                .clone();
            let invocation = if conversion.kind() == Kind::Box {
                checked(
                    indexed(plan, "methods", metadata),
                    "invoke_static",
                    vec![borrowed(RustExpr::ArrayLiteral(vec![argument(
                        value,
                        conversion.source().ok_or_else(|| {
                            Frontier::new("jvm_argument_conversion", "boxing source absent")
                        })?,
                    )?]))],
                )
            } else {
                checked(
                    indexed(plan, "methods", metadata),
                    "invoke_virtual",
                    vec![reference(value), borrowed(RustExpr::ArrayLiteral(vec![]))],
                )
            };
            let value = unwrap_value(invocation, &result)?;
            if conversion.kind() == Kind::UnboxWiden {
                RustExpr::Cast {
                    expr: Box::new(call(value, "as_u16", vec![])),
                    ty: "i32".into(),
                }
            } else {
                value
            }
        }
    };
    Ok(value)
}
/// One monotonically growing reservation set for a call's staging block.
/// ShapeEnv's allocator only queries occupied names; it does not reserve the
/// returned name. Recheck the lexical allocator after every suffix adjustment,
/// so a generated disambiguation cannot land on a source-owned spelling.
struct CallNames<'a> {
    lexical: &'a ShapeEnv,
    allocated: std::collections::HashSet<String>,
}
impl<'a> CallNames<'a> {
    fn new(lexical: &'a ShapeEnv) -> Self {
        Self {
            lexical,
            allocated: Default::default(),
        }
    }
    fn fresh(&mut self, base: &str) -> String {
        let mut candidate = self.lexical.fresh_local_name(base);
        while self.allocated.contains(&candidate) {
            candidate.push('_');
            candidate = self.lexical.fresh_local_name(&candidate);
        }
        self.allocated.insert(candidate.clone());
        candidate
    }
}
/// Complete a reference call after its real invocation, before any consumer.
/// The helper expressions come only from sealed CallPlan keys and bound metadata;
/// this function emits transport and does not authorize a cast from a Java name.
fn complete_reference_value(
    mut value: RustExpr,
    helpers: impl IntoIterator<Item = RustExpr>,
    names: &mut CallNames<'_>,
    statements: &mut Vec<RustStmt>,
) -> Result<RustExpr, Frontier> {
    let object = ValueType::Reference("Ljava/lang/Object;".into());
    for helper in helpers {
        let saved = names.fresh("__jvm_completed_result");
        statements.push(stage(saved.clone(), value));
        // Borrow the actual owning nullable header; no nullcheck, copying of a
        // payload, or nominal String downcast is introduced at this boundary.
        let arguments = borrowed(RustExpr::ArrayLiteral(vec![argument(
            RustExpr::Var(saved),
            &object,
        )?]));
        value = unwrap_value(checked(helper, "invoke_static", vec![arguments]), &object)?;
    }
    Ok(value)
}
/// Evaluate an already authenticated reference operand once. The operation
/// chooses transport only; the sealed plan/catalog owns Java target authority.
fn explicit_reference_operation(
    value: RustExpr,
    helper: Option<(RustExpr, HelperOperation)>,
    env: &ShapeEnv,
) -> Result<RustExpr, Frontier> {
    let mut names = CallNames::new(env);
    let name = names.fresh("__jvm_type_operand");
    let statements = vec![stage(name.clone(), value)];
    let saved = RustExpr::Var(name);
    let result = match helper {
        None => saved,
        Some((method, operation)) => {
            let arguments = borrowed(RustExpr::ArrayLiteral(vec![argument(
                saved,
                &ValueType::Reference("Ljava/lang/Object;".into()),
            )?]));
            let result = match operation {
                HelperOperation::CheckCast => ValueType::Reference("Ljava/lang/Object;".into()),
                HelperOperation::InstanceOf => ValueType::Primitive(PrimitiveType::Boolean),
            };
            unwrap_value(checked(method, "invoke_static", vec![arguments]), &result)?
        }
    };
    Ok(block(statements, result))
}
fn explicit_helper(
    plan: &BoundBodyPlan<'_, '_>,
    member: &jvm::MemberKey,
    operation: HelperOperation,
) -> Result<RustExpr, Frontier> {
    if member.mode() != InvocationMode::Static || member.descriptor() != operation.descriptor() {
        return Err(Frontier::new(
            "jvm_operator_helper",
            "explicit operator helper ABI differs",
        ));
    }
    let owner = member.owner().compiler_helper().ok_or_else(|| {
        Frontier::new(
            "jvm_operator_helper",
            "operator helper has no authenticated compiler definition",
        )
    })?;
    if owner.method_operation(member.name(), member.descriptor())? != operation {
        return Err(Frontier::new(
            "jvm_operator_helper",
            "operator helper kind differs",
        ));
    }
    Ok(indexed(
        plan,
        "methods",
        plan.metadata().method_index(member)?,
    ))
}
fn method_call(
    plan: &BoundBodyPlan<'_, '_>,
    expression: &Expr,
    selected: &CallPlan,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
    is_new: bool,
) -> Result<(RustExpr, RustSlotShape), Frontier> {
    selected.member().validate_interface_receipt()?;
    let (receiver_expr, args) = match expression {
        Expr::Call { receiver, args, .. } => (receiver.as_deref(), args.as_slice()),
        Expr::New { args, .. } => (None, args.as_slice()),
        _ => {
            return Err(Frontier::new(
                "jvm_call_shape",
                "operation/source node mismatch",
            ));
        }
    };
    let mut names = CallNames::new(env);
    let mut statements = vec![];
    let mut receiver_arg = None;
    if !is_new
        && matches!(
            selected.receiver_role(),
            ReceiverRole::Expression | ReceiverRole::Super
        )
    {
        let name = names.fresh("__jvm_call_receiver");
        let value = if selected.receiver_role() == ReceiverRole::Super {
            if selected.member().mode() != InvocationMode::Special
                || !receiver_expr.is_some_and(|expr| matches!(plan.body().operation(expr), Route::Planned(Operation::SpecialReceiver))) {
                return Err(Frontier::new("jvm_super_value", "super call lacks its exact special receiver qualifier"));
            }
            copied(receiver(plan))
        } else {
            lower_expr_with_refinements(
                receiver_expr.ok_or_else(|| {
                    Frontier::new("jvm_call_receiver", "original value receiver missing")
                })?,
                env,
                ctx,
                refinements,
            )
        };
        statements.push(stage(name.clone(), value));
        receiver_arg = Some(RustExpr::Var(name));
    }
    let birth = if is_new {
        let index = plan.metadata().constructor_index(selected.member())?;
        let name = names.fresh("__jvm_birth");
        statements.push(stage(
            name.clone(),
            checked(indexed(plan, "constructors", index), "begin_birth", vec![]),
        ));
        Some(name)
    } else {
        None
    };
    let mut arguments = vec![];
    let mut expanded_array = None;
    for step in selected.argument_steps(args)? {
        match step {
            InvocationArgumentStep::Allocate { length, recipe } => {
                let name = names.fresh("__jvm_varargs");
                let length = i32::try_from(length).map_err(|_| {
                    Frontier::new("jvm_varargs", "expanded array length exceeds Java int")
                })?;
                let length = RustExpr::Literal(format!("{length}i32"));
                let value = if let Some(component) = recipe.component() {
                    checked(
                        vm(plan),
                        "new_object_array",
                        vec![
                            borrowed(indexed(
                                plan,
                                "classes",
                                plan.metadata().class_index(component)?,
                            )),
                            length,
                            RustExpr::path(["None"]),
                        ],
                    )
                } else {
                    checked(vm(plan), "new_char_array", vec![length])
                };
                statements.push(stage(name.clone(), value));
                // Array owner is a nonnullable JavaRef; JavaArgument needs an
                // Option<&JavaRef>. No allocation or conversion is deferred.
                arguments.push(function_call_projection(
                    RustExpr::path(["java2rust_jvm", "JavaArgument", "Reference"]),
                    vec![function_call_projection(
                        RustExpr::path(["Some"]),
                        vec![borrowed(RustExpr::Var(name.clone()))],
                    )],
                ));
                expanded_array = Some(name);
            }
            InvocationArgumentStep::Operand {
                expression,
                conversion,
                tail,
            } => {
                let raw = names.fresh("__jvm_operand");
                statements.push(stage(
                    raw.clone(),
                    lower_expr_with_refinements(expression, env, ctx, refinements),
                ));
                let name = names.fresh("__jvm_call_argument");
                statements.push(stage(
                    name.clone(),
                    converted_argument(plan, conversion, RustExpr::Var(raw))?,
                ));
                if let Some(index) = tail {
                    let array = expanded_array.as_ref().ok_or_else(|| {
                        Frontier::new("jvm_varargs", "tail operand before array allocation")
                    })?;
                    let value = if conversion.target().is_reference() {
                        reference(RustExpr::Var(name))
                    } else {
                        call(RustExpr::Var(name), "as_u16", vec![])
                    };
                    statements.push(RustStmt::Expr(checked(
                        vm(plan),
                        if conversion.target().is_reference() {
                            "object_array_set"
                        } else {
                            "char_array_set"
                        },
                        vec![
                            function_call_projection(
                                RustExpr::path(["Some"]),
                                vec![borrowed(RustExpr::Var(array.clone()))],
                            ),
                            RustExpr::Literal(format!("{index}i32")),
                            value,
                        ],
                    )));
                } else {
                    arguments.push(argument(RustExpr::Var(name), conversion.target())?);
                }
            }
        }
    }
    let arguments = borrowed(RustExpr::ArrayLiteral(arguments));
    let result = if let Some(birth) = birth {
        function_call_projection(
            RustExpr::path(["Some"]),
            vec![checked(RustExpr::Var(birth), "finish", vec![arguments])],
        )
    } else {
        let index = plan.metadata().method_index(selected.member())?;
        let member = indexed(plan, "methods", index);
        let (method, arguments) = match selected.member().mode() {
            InvocationMode::Static => ("invoke_static", vec![arguments]),
            InvocationMode::Interface => {
                let receiver = reference(receiver_arg.unwrap_or_else(|| receiver(plan)));
                ("invoke_interface", vec![receiver, arguments])
            }
            InvocationMode::Virtual | InvocationMode::Special => {
                let receiver = reference(receiver_arg.unwrap_or_else(|| receiver(plan)));
                (
                    if selected.member().mode() == InvocationMode::Special {
                        "invoke_nonvirtual"
                    } else {
                        "invoke_virtual"
                    },
                    vec![receiver, arguments],
                )
            }
            _ => {
                return Err(Frontier::new(
                    "jvm_call_mode",
                    "unsupported invocation mode cannot use JNI fallback",
                ));
            }
        };
        let raw = unwrap_value(checked(member, method, arguments), selected.raw_result())?;
        let helpers = selected
            .reference_helpers()
            .iter()
            .map(|helper| {
                if helper.mode() != InvocationMode::Static
                    || helper.descriptor() != "(Ljava/lang/Object;)Ljava/lang/Object;"
                    || helper.owner().compiler_helper().is_none()
                {
                    return Err(Frontier::new(
                        "jvm_result_helper",
                        "unverified cast helper cannot complete a reference result",
                    ));
                }
                let index = plan.metadata().method_index(helper)?;
                Ok(indexed(plan, "methods", index))
            })
            .collect::<Result<Vec<_>, Frontier>>()?;
        if !helpers.is_empty() && !matches!(selected.raw_result(), ValueType::Reference(_)) {
            return Err(Frontier::new(
                "jvm_result_helper",
                "reference completion cannot unbox or convert a primitive result",
            ));
        }
        complete_reference_value(raw, helpers, &mut names, &mut statements)?
    };
    Ok((block(statements, result), shape(selected.result(), ctx)?))
}
fn array_element(
    plan: &BoundBodyPlan<'_, '_>,
    array: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Result<JavaType, Frontier> {
    if let Route::Planned(Operation::SelectedField(selected)) = plan.body().operation(array) {
        return match crate::types::without_nullable(selected.logical_type()) {
            JavaType::Array(element) => Ok(element.as_ref().clone()),
            _ => Err(Frontier::new(
                "jvm_array_type",
                "selected field is not a Java array",
            )),
        };
    }
    let actual = infer_expr_shape_with_context(array, env, ctx.expr_shape_context());
    match crate::types::without_nullable(&actual.java_ty) {
        JavaType::Array(element) => Ok(element.as_ref().clone()),
        _ => Err(Frontier::new(
            "jvm_array_type",
            "current expression is not an authenticated Java array type",
        )),
    }
}
fn array_read(
    plan: &BoundBodyPlan<'_, '_>,
    array: &Expr,
    index: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Result<(RustExpr, RustSlotShape), Frontier> {
    let element = array_element(plan, array, env, ctx)?;
    let mut local = env.clone();
    let array_name = local.fresh_local_name("__jvm_array");
    let index_name = local.fresh_local_name("__jvm_index");
    let statements = vec![
        stage(
            array_name.clone(),
            lower_expr_with_refinements(array, env, ctx, refinements),
        ),
        stage(
            index_name.clone(),
            lower_expr_with_refinements(index, env, ctx, refinements),
        ),
    ];
    let getter = if element == JavaType::Primitive(PrimitiveType::Char) {
        "char_array_get"
    } else if crate::execution_world::is_java_reference(&element) {
        "object_array_get"
    } else {
        return Err(Frontier::new(
            "jvm_array_lane",
            "only char/reference array access is supported",
        ));
    };
    let result = checked(
        vm(plan),
        getter,
        vec![
            reference(RustExpr::Var(array_name)),
            RustExpr::Var(index_name),
        ],
    );
    let result = if element == JavaType::Primitive(PrimitiveType::Char) {
        function_call_projection(RustExpr::path(["JavaCodeUnit"]), vec![result])
    } else {
        result
    };
    Ok((
        block(statements, result),
        ctx.representations
            .project_world_slot(&RustSlotShape::conservative(element)),
    ))
}
fn array_initializer(
    plan: &BoundBodyPlan<'_, '_>,
    values: &[Expr],
    element: &ValueType,
    component: Option<&jvm::ClassKey>,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Result<(RustExpr, RustSlotShape), Frontier> {
    let mut local = env.clone();
    let array = local.fresh_local_name("__jvm_array_birth");
    let length = RustExpr::Literal(format!("{}i32", values.len()));
    let created = if *element == ValueType::Primitive(PrimitiveType::Char) {
        checked(vm(plan), "new_char_array", vec![length])
    } else {
        let key = component.ok_or_else(|| {
            Frontier::new(
                "jvm_array_component",
                "reference component Class is unproved",
            )
        })?;
        let index = plan.metadata().class_index(key)?;
        checked(
            vm(plan),
            "new_object_array",
            vec![
                borrowed(indexed(plan, "classes", index)),
                length,
                RustExpr::path(["None"]),
            ],
        )
    };
    let mut statements = vec![stage(array.clone(), created)];
    for (index, value) in values.iter().enumerate() {
        let actual = infer_expr_shape_with_context(value, env, ctx.expr_shape_context());
        let expected = scalar_type(element)?;
        if !(*element == ValueType::Primitive(PrimitiveType::Char) && actual.java_ty == expected
            || element.is_reference() && crate::execution_world::is_java_reference(&actual.java_ty))
        {
            return Err(Frontier::new(
                "jvm_array_conversion",
                "array initializer requires original conversion/boxing proof",
            ));
        }
        let value = lower_expr_with_refinements(value, env, ctx, refinements);
        let value = if *element == ValueType::Primitive(PrimitiveType::Char) {
            call(value, "as_u16", vec![])
        } else {
            reference(value)
        };
        statements.push(RustStmt::Expr(checked(
            vm(plan),
            if element.is_reference() {
                "object_array_set"
            } else {
                "char_array_set"
            },
            vec![
                function_call_projection(
                    RustExpr::path(["Some"]),
                    vec![borrowed(RustExpr::Var(array.clone()))],
                ),
                RustExpr::Literal(format!("{index}i32")),
                value,
            ],
        )));
    }
    let ty = JavaType::Array(Box::new(scalar_type(element)?));
    Ok((
        block(
            statements,
            function_call_projection(RustExpr::path(["Some"]), vec![RustExpr::Var(array)]),
        ),
        ctx.representations
            .project_world_slot(&RustSlotShape::conservative(ty)),
    ))
}

/// Primitive composition can inspect an array element only through a genuine
/// JVM producer descriptor or an actual lexical local's declaration. In
/// particular Native call inference must not turn a reference producer into a
/// primitive array; complex producers need a separate operation shape proof.
fn primitive_array_element(
    plan: &BoundBodyPlan<'_, '_>,
    array: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> bool {
    let descriptor_element = |kind: &ValueType| {
        let ValueType::Reference(descriptor) = kind else {
            return false;
        };
        descriptor
            .strip_prefix('[')
            .and_then(|element| crate::jvm_class_metadata::field_descriptor(element).ok())
            .is_some_and(|element| {
                matches!(element, ValueType::Primitive(_)) && element.supported()
            })
    };
    match plan.body().operation(array) {
        Route::Planned(Operation::Call(call)) => descriptor_element(call.result()),
        Route::Planned(Operation::Field(field)) => field
            .value_type()
            .is_ok_and(|kind| descriptor_element(&kind)),
        Route::Planned(Operation::SelectedField(field)) => {
            matches!(crate::types::without_nullable(field.logical_type()), JavaType::Array(element) if matches!(element.as_ref(), JavaType::Primitive(_)))
                && field
                    .key()
                    .value_type()
                    .is_ok_and(|kind| descriptor_element(&kind))
        }
        Route::Planned(Operation::Name) => {
            let Expr::Var(name, _) = array else {
                return false;
            };
            if captured_assignment_name_has_lexical_binding(name, env) {
                matches!(
                    array_element(plan, array, env, ctx),
                    Ok(JavaType::Primitive(_))
                )
            } else {
                matches!(plan.body().own_field(name),Ok(Some(field))if field.value_type().is_ok_and(|kind|descriptor_element(&kind)))
            }
        }
        _ => false,
    }
}
/// Read primitive producer shape from the exact operation receipt. Native
/// facade inference is not evidence for the result of a JVM call or field.
fn expression_primitive(
    plan: &BoundBodyPlan<'_, '_>,
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> bool {
    if plan.body().boolean_unbox(expr).is_some() {
        return true;
    }
    let declared_local = || {
        matches!(
            crate::types::without_nullable(
                &infer_expr_shape_with_context(expr, env, ctx.expr_shape_context()).java_ty
            ),
            JavaType::Primitive(_)
        )
    };
    match plan.body().operation(expr) {
        Route::Planned(Operation::Call(call)) => matches!(call.result(), ValueType::Primitive(_)),
        Route::Planned(Operation::Field(field)) => {
            matches!(field.value_type(), Ok(ValueType::Primitive(_)))
        }
        Route::Planned(Operation::SelectedField(field)) => {
            matches!(field.logical_type(), JavaType::Primitive(_))
                && matches!(field.key().value_type(), Ok(ValueType::Primitive(_)))
        }
        Route::Planned(Operation::Name) => {
            let Expr::Var(name, _) = expr else {
                return false;
            };
            if captured_assignment_name_has_lexical_binding(name, env) {
                declared_local()
            } else {
                matches!(plan.body().own_field(name),Ok(Some(field))if matches!(field.value_type(),Ok(ValueType::Primitive(_))))
            }
        }
        Route::Planned(Operation::ArrayRead) => {
            let Expr::ArrayAccess(array, _) = expr else {
                return false;
            };
            primitive_array_element(plan, array, env, ctx)
        }
        Route::Planned(
            Operation::ArrayLength | Operation::ReferenceIdentity | Operation::InstanceOf { .. },
        ) => true,
        Route::Planned(Operation::Conditional(_)) => true,
        Route::Planned(Operation::PrimitiveCast) | Route::DelegatePrimitive => {
            primitive_only(plan, expr, env, ctx)
        }
        Route::Unsupported(reason) if reason.code() == "jvm_foreign_expression" => {
            matches!(expr,Expr::Var(name, _)if captured_assignment_name_has_lexical_binding(name,env))
                && declared_local()
        }
        _ => false,
    }
}
fn primitive_only(
    plan: &BoundBodyPlan<'_, '_>,
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> bool {
    match expr {
        Expr::Literal(value) => !matches!(
            value,
            Literal::Null | Literal::String(_) | Literal::StringUtf16(_)
        ),
        Expr::Var(_, _) => expression_primitive(plan, expr, env, ctx),
        Expr::Binary { left, right, .. } => {
            expression_primitive(plan, left, env, ctx)
                && expression_primitive(plan, right, env, ctx)
        }
        Expr::Unary { expr, .. } => expression_primitive(plan, expr, env, ctx),
        Expr::Cast {
            ty: JavaType::Primitive(_),
            expr,
            ..
        } => expression_primitive(plan, expr, env, ctx),
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            expression_primitive(plan, condition, env, ctx)
                && expression_primitive(plan, then_expr, env, ctx)
                && expression_primitive(plan, else_expr, env, ctx)
        }
        _ => false,
    }
}
pub(super) fn lower(
    plan: &BoundBodyPlan<'_, '_>,
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Dispatch {
    if !ctx.representations.world_plan().is_jvm() {
        return Dispatch::Unsupported(Frontier::new(
            "jvm_world_mismatch",
            "JVM body cannot enter native representation world",
        ));
    }
    let route = plan.body().operation(expr);
    if let Route::Unsupported(reason) = &route {
        // Shared primitive lowering may name its own fresh checked scalar
        // temporaries. This exception grants no reference/member/site authority.
        if reason.code() == "jvm_foreign_expression"
            && matches!(expr, Expr::Var(_, _))
            && primitive_only(plan, expr, env, ctx)
        {
            return Dispatch::DelegatePrimitive;
        }
    }
    let result: Result<Option<(RustExpr, RustSlotShape)>, Frontier> = (|| {
        Ok(match route {
            Route::Unsupported(reason) => return Err(reason),
            Route::DelegatePrimitive => {
                if primitive_only(plan, expr, env, ctx) {
                    None
                } else {
                    return Err(Frontier::new(
                        "jvm_reference_fallback",
                        format!("a reference operation cannot delegate to native primitive lowering; expression={expr:?}"),
                    ));
                }
            }
            Route::Planned(Operation::PrimitiveCast) => {
                if primitive_only(plan, expr, env, ctx) {
                    None
                } else {
                    return Err(Frontier::new(
                        "jvm_unboxing_proof",
                        "reference unboxing needs selected conversion proof",
                    ));
                }
            }
            Route::Planned(Operation::Null) => Some((
                RustExpr::path(["None"]),
                ctx.representations
                    .project_world_slot(&RustSlotShape::conservative(JavaType::Unknown(
                        "null".into(),
                    ))),
            )),
            Route::Planned(Operation::This) => Some((
                copied(receiver(plan)),
                ctx.representations
                    .project_world_slot(&RustSlotShape::conservative(JavaType::Named {
                        name: plan.body().owner().name.clone(),
                        args: vec![],
                    })),
            )),
            Route::Planned(Operation::StringLiteral(units)) => Some((
                intern(plan, &units, env)?,
                ctx.representations
                    .project_world_slot(&RustSlotShape::conservative(JavaType::String)),
            )),
            Route::Planned(Operation::Name) => {
                let Expr::Var(name, _) = expr else {
                    return Err(Frontier::new("jvm_name_shape", "name/source node mismatch"));
                };
                if captured_assignment_name_has_lexical_binding(name, env) {
                    if expression_primitive(plan, expr, env, ctx) {
                        None
                    } else {
                        let logical =
                            infer_expr_shape_with_context(expr, env, ctx.expr_shape_context());
                        Some((
                            copied(RustExpr::Var(
                                env.binding_access_name(name)
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| crate::parser::to_snake_case(name)),
                            )),
                            ctx.representations.project_world_slot(&logical),
                        ))
                    }
                } else {
                    let field = plan.body().own_field(name)?.ok_or_else(|| {
                        Frontier::new(
                            "jvm_name_selection",
                            "name has no current local binding or exact own field",
                        )
                    })?;
                    Some(field_read(plan, field, ctx, env)?)
                }
            }
            Route::Planned(Operation::ReferenceCast { helper }) => {
                let Expr::Cast {
                    ty, expr: operand, ..
                } = expr
                else {
                    return Err(Frontier::new(
                        "jvm_cast_shape",
                        "reference cast/source node mismatch",
                    ));
                };
                let helper = helper
                    .as_ref()
                    .map(|member| {
                        explicit_helper(plan, member, HelperOperation::CheckCast)
                            .map(|method| (method, HelperOperation::CheckCast))
                    })
                    .transpose()?;
                Some((
                    explicit_reference_operation(
                        lower_expr_with_refinements(operand, env, ctx, refinements),
                        helper,
                        env,
                    )?,
                    ctx.representations
                        .project_world_slot(&RustSlotShape::conservative(ty.clone())),
                ))
            }
            Route::Planned(Operation::InstanceOf { helper }) => {
                let Expr::InstanceOf { expr: operand, .. } = expr else {
                    return Err(Frontier::new(
                        "jvm_instanceof_shape",
                        "instanceof/source node mismatch",
                    ));
                };
                let method = explicit_helper(plan, &helper, HelperOperation::InstanceOf)?;
                Some((
                    explicit_reference_operation(
                        lower_expr_with_refinements(operand, env, ctx, refinements),
                        Some((method, HelperOperation::InstanceOf)),
                        env,
                    )?,
                    RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Boolean)),
                ))
            }
            Route::Planned(Operation::ClassLiteral(class)) => {
                let index = plan.metadata().class_index(&class)?;
                Some((
                    function_call_projection(
                        RustExpr::path(["Some"]),
                        vec![copied(call(
                            indexed(plan, "classes", index),
                            "as_reference",
                            vec![],
                        ))],
                    ),
                    ctx.representations
                        .project_world_slot(&RustSlotShape::conservative(JavaType::Named {
                            name: "java.lang.Class".into(),
                            args: vec![],
                        })),
                ))
            }
            Route::Planned(Operation::Field(field)) => Some(field_read(plan, &field, ctx, env)?),
            Route::Planned(Operation::StringConcat(selected)) => Some(string_concat::lower(
                plan,
                &selected,
                expr,
                env,
                ctx,
                refinements,
            )?),
            Route::Planned(Operation::SelectedField(field)) => {
                let (value, original_shape) =
                    selected_field_read(plan, &field, expr, env, ctx, refinements)?;
                if let Some(demand) = plan.body().boolean_unbox(expr) {
                    if !field.is_bootstrap_boolean() || !demand.is_expression(expr) {
                        return Err(Frontier::new(
                            "jvm_boolean_demand",
                            "field read differs from certified boolean consumer",
                        ));
                    }
                    let index = plan.metadata().method_index(&demand.member())?;
                    let mut names = CallNames::new(env);
                    let name = names.fresh("__jvm_boolean_header");
                    let result = unwrap_value(
                        checked(
                            indexed(plan, "methods", index),
                            "invoke_virtual",
                            vec![
                                reference(RustExpr::Var(name.clone())),
                                borrowed(RustExpr::ArrayLiteral(vec![])),
                            ],
                        ),
                        &ValueType::Primitive(PrimitiveType::Boolean),
                    )?;
                    Some((
                        block(vec![stage(name, value)], result),
                        shape(&ValueType::Primitive(PrimitiveType::Boolean), ctx)?,
                    ))
                } else {
                    Some((value, original_shape))
                }
            }
            Route::Planned(Operation::SpecialReceiver) => {
                return Err(Frontier::new("jvm_super_value", "a special-call receiver cannot be evaluated as a Java value"));
            }
            Route::Planned(Operation::NamespaceQualifier) => {
                return Err(Frontier::new(
                    "jvm_namespace_value",
                    "namespace qualifier cannot be evaluated as a Java value",
                ));
            }
            Route::Planned(Operation::Call(selected)) => Some(method_call(
                plan,
                expr,
                &selected,
                env,
                ctx,
                refinements,
                false,
            )?),
            Route::Planned(Operation::FunctionalCreate { factory, target_type, .. }) => {
                let index = plan.metadata().method_index(&factory)?;
                let descriptor = crate::jvm_class_metadata::method_descriptor(factory.descriptor())?;
                if !descriptor.parameters().is_empty() || !descriptor.result().is_reference() {
                    return Err(Frontier::new("jvm_functional_factory", "factory ABI is not no-argument reference creation"));
                }
                let invocation = checked(indexed(plan, "methods", index), "invoke_static",
                    vec![borrowed(RustExpr::ArrayLiteral(vec![]))]);
                Some((
                    unwrap_value(invocation, descriptor.result())?,
                    ctx.representations.project_world_slot(&RustSlotShape::conservative(target_type)),
                ))
            }
            Route::Planned(Operation::ReferenceCreate {factory,target_type})=> {
                let index=plan.metadata().method_index(&factory)?;
                let descriptor=crate::jvm_class_metadata::method_descriptor(factory.descriptor())?;
                let mut names=CallNames::new(env);let mut statements=vec![];let mut arguments=vec![];
                if let [parameter]=descriptor.parameters() {
                    let Expr::MethodReference {receiver:Some(receiver),..}=expr else {
                        return Err(Frontier::new("jvm_reference_factory","bound reference lost actual receiver"));
                    };
                    let name=names.fresh("__jvm_reference_receiver");
                    statements.push(stage(name.clone(),lower_expr_with_refinements(receiver,env,ctx,refinements)));
                    arguments.push(argument(RustExpr::Var(name),parameter)?);
                } else if !descriptor.parameters().is_empty() {
                    return Err(Frontier::new("jvm_reference_factory","unsupported capture ABI"));
                }
                let invocation=checked(indexed(plan,"methods",index),"invoke_static",vec![borrowed(RustExpr::ArrayLiteral(arguments))]);
                Some((block(statements,unwrap_value(invocation,descriptor.result())?),
                    ctx.representations.project_world_slot(&RustSlotShape::conservative(target_type))))
            }
            Route::Planned(Operation::New(selected)) => Some(method_call(
                plan,
                expr,
                &selected,
                env,
                ctx,
                refinements,
                true,
            )?),
            Route::Planned(Operation::ArrayRead) => {
                let Expr::ArrayAccess(array, index) = expr else {
                    return Err(Frontier::new(
                        "jvm_array_shape",
                        "array read/source node mismatch",
                    ));
                };
                Some(array_read(plan, array, index, env, ctx, refinements)?)
            }
            Route::Planned(Operation::ArrayLength) => {
                let Expr::FieldAccess(array, name, _) = expr else {
                    return Err(Frontier::new(
                        "jvm_array_shape",
                        "array length/source node mismatch",
                    ));
                };
                if name != "length" {
                    return Err(Frontier::new("jvm_array_shape", "wrong array intrinsic"));
                }
                array_element(plan, array, env, ctx)?;
                let array = lower_expr_with_refinements(array, env, ctx, refinements);
                Some((
                    checked(vm(plan), "array_length", vec![reference(array)]),
                    RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Int)),
                ))
            }
            Route::Planned(Operation::ArrayInitializer { element, component }) => {
                let Expr::ArrayInitializer(values) = expr else {
                    return Err(Frontier::new(
                        "jvm_array_shape",
                        "array initializer/source node mismatch",
                    ));
                };
                Some(array_initializer(
                    plan,
                    values,
                    &element,
                    component.as_ref(),
                    env,
                    ctx,
                    refinements,
                )?)
            }
            Route::Planned(Operation::ReferenceIdentity) => {
                let Expr::Binary { op, left, right } = expr else {
                    return Err(Frontier::new(
                        "jvm_identity_shape",
                        "identity/source node mismatch",
                    ));
                };
                let left_primitive = expression_primitive(plan, left, env, ctx);
                let right_primitive = expression_primitive(plan, right, env, ctx);
                if left_primitive && right_primitive {
                    None
                } else {
                    if left_primitive || right_primitive {
                        return Err(Frontier::new(
                            "jvm_identity_conversion",
                            "mixed primitive/reference equality needs original unboxing proof",
                        ));
                    }
                    let mut local = env.clone();
                    let left_name = local.fresh_local_name("__jvm_identity_left");
                    let right_name = local.fresh_local_name("__jvm_identity_right");
                    let statements = vec![
                        stage(
                            left_name.clone(),
                            lower_expr_with_refinements(left, env, ctx, refinements),
                        ),
                        stage(
                            right_name.clone(),
                            lower_expr_with_refinements(right, env, ctx, refinements),
                        ),
                    ];
                    let equal = checked(
                        vm(plan),
                        "same",
                        vec![
                            reference(RustExpr::Var(left_name)),
                            reference(RustExpr::Var(right_name)),
                        ],
                    );
                    let value = if *op == BinaryOp::Ne {
                        RustExpr::Unary {
                            op: "!".into(),
                            expr: Box::new(equal),
                        }
                    } else {
                        equal
                    };
                    Some((
                        block(statements, value),
                        RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Boolean)),
                    ))
                }
            }
            Route::Planned(Operation::Conditional(selected)) => {
                let Expr::Ternary {
                    condition,
                    then_expr,
                    else_expr,
                    ..
                } = expr
                else {
                    return Err(Frontier::new(
                        "jvm_conditional_shape",
                        "scalar conditional/source mismatch",
                    ));
                };
                let arm = |source: &Expr, kind: PrimitiveType| -> Result<RustExpr, Frontier> {
                    let value = lower_expr_with_refinements(source, env, ctx, refinements);
                    Ok(match (kind, selected.result()) {
                        (from, to) if from == to => value,
                        (PrimitiveType::Char, PrimitiveType::Int) => RustExpr::Cast {
                            expr: Box::new(call(value, "as_u16", vec![])),
                            ty: "i32".into(),
                        },
                        (PrimitiveType::Int, PrimitiveType::Char) => function_call_projection(
                            RustExpr::path(["JavaCodeUnit"]),
                            vec![RustExpr::Cast {
                                expr: Box::new(value),
                                ty: "u16".into(),
                            }],
                        ),
                        _ => {
                            return Err(Frontier::new(
                                "jvm_conditional_conversion",
                                "unproved scalar arm conversion",
                            ));
                        }
                    })
                };
                Some((
                    RustExpr::If {
                        condition: Box::new(lower_expr_with_refinements(
                            condition,
                            env,
                            ctx,
                            refinements,
                        )),
                        then_expr: Box::new(arm(then_expr, selected.then_type())?),
                        else_expr: Box::new(arm(else_expr, selected.else_type())?),
                    },
                    RustSlotShape::conservative(JavaType::Primitive(selected.result())),
                ))
            }
            Route::Planned(Operation::ReferenceConditional(conditional)) => {
                let Expr::Ternary {
                    condition,
                    then_expr,
                    else_expr,
                    ..
                } = expr
                else {
                    return Err(Frontier::new(
                        "jvm_conditional_shape",
                        "conditional/source node mismatch",
                    ));
                };
                let certificate = plan.body().certified_current_body()?;
                let boundaries =
                    crate::jvm_assignment_boundary::AssignmentBoundaries::for_body(certificate)?;
                let target = ctx
                    .representations
                    .project_world_slot(&RustSlotShape::conservative(
                        conditional.result_type().clone(),
                    ));
                let arm = |source: &Expr| -> Result<RustExpr, Frontier> {
                    let witness = boundaries.conditional_arm(expr, source).ok_or_else(|| {
                        Frontier::new(
                            "jvm_conditional_boundary",
                            "missing exact attributed arm boundary",
                        )
                    })?;
                    let Dispatch::Handled(value, actual) =
                        lower(plan, source, env, ctx, refinements)
                    else {
                        return Err(Frontier::new(
                            "jvm_conditional_completion",
                            "reference arm did not publish a completed JVM producer",
                        ));
                    };
                    witness.transport(source, &actual, &target, value)
                };
                // Rust's If preserves the original lazy choice. Metadata may
                // cover both arms, but no arm evaluation escapes this branch.
                Some((
                    RustExpr::If {
                        condition: Box::new(lower_expr_with_refinements(
                            condition,
                            env,
                            ctx,
                            refinements,
                        )),
                        then_expr: Box::new(arm(then_expr)?),
                        else_expr: Box::new(arm(else_expr)?),
                    },
                    target,
                ))
            }
        })
    })();
    match result {
        Ok(Some((value, shape))) => Dispatch::Handled(
            RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(shape.clone()), value),
            shape,
        ),
        Ok(None) => Dispatch::DelegatePrimitive,
        Err(reason) => Dispatch::Unsupported(reason),
    }
}

#[derive(Clone)]
enum Store {
    Field {
        field: RustExpr,
        receiver: RustExpr,
        kind: ValueType,
        is_static: bool,
    },
    Array {
        vm: RustExpr,
        array: RustExpr,
        index: RustExpr,
        char_element: bool,
    },
}
pub(super) struct Place {
    prelude: Vec<RustStmt>,
    shape: RustSlotShape,
    read: RustExpr,
    store: Store,
}
impl Place {
    pub(super) fn prelude(&self) -> &[RustStmt] {
        &self.prelude
    }
    pub(super) fn shape(&self) -> &RustSlotShape {
        &self.shape
    }
    pub(super) fn read(&self) -> RustExpr {
        self.read.clone()
    }
    /// No getter/check is evaluated by capture. Root Plain mode must append
    /// this store after RHS; Compound reads self.read() before RHS instead.
    pub(super) fn write(&self, value: RustExpr) -> Result<RustExpr, Frontier> {
        match &self.store {
            Store::Field {
                field,
                receiver,
                kind,
                is_static,
            } => {
                if *is_static {
                    Ok(checked(
                        field.clone(),
                        "set_static",
                        vec![argument(value, kind)?],
                    ))
                } else {
                    let setter = match kind {
                        ValueType::Primitive(PrimitiveType::Int) => "set_int",
                        ValueType::Primitive(PrimitiveType::Boolean) => "set_boolean",
                        ValueType::Primitive(PrimitiveType::Char) => "set_char",
                        ValueType::Reference(_) => "set_reference",
                        _ => return Err(Frontier::new("jvm_field_lane", "unsupported store lane")),
                    };
                    let value = match kind {
                        ValueType::Primitive(PrimitiveType::Char) => call(value, "as_u16", vec![]),
                        ValueType::Reference(_) => reference(value),
                        _ => value,
                    };
                    Ok(checked(
                        field.clone(),
                        setter,
                        vec![reference(receiver.clone()), value],
                    ))
                }
            }
            Store::Array {
                vm,
                array,
                index,
                char_element,
            } => Ok(checked(
                vm.clone(),
                if *char_element {
                    "char_array_set"
                } else {
                    "object_array_set"
                },
                vec![
                    reference(array.clone()),
                    index.clone(),
                    if *char_element {
                        call(value, "as_u16", vec![])
                    } else {
                        reference(value)
                    },
                ],
            )),
        }
    }
}
pub(super) fn capture_target(
    plan: &BoundBodyPlan<'_, '_>,
    target: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Result<Option<Place>, Frontier> {
    let selected = match plan.body().operation(target) {
        Route::Planned(Operation::SelectedField(selected)) => Some(selected),
        _ => None,
    };
    let field = match plan.body().operation(target) {
        Route::Planned(Operation::SelectedField(selected)) => Some(selected.key().clone()),
        Route::Planned(Operation::Field(field)) => Some(field),
        Route::Planned(Operation::Name) => {
            let Expr::Var(name, _) = target else {
                return Err(Frontier::new("jvm_place_shape", "name/source mismatch"));
            };
            if captured_assignment_name_has_lexical_binding(name, env) {
                return Ok(None);
            }
            plan.body().own_field(name)?.cloned()
        }
        Route::Planned(Operation::ArrayRead) => None,
        Route::Unsupported(reason) => return Err(reason),
        _ => return Ok(None),
    };
    if let Some(field) = field {
        if field.is_final() {
            return Err(Frontier::new(
                "jvm_final_store",
                "final stores belong to declaring JVM constructor/class initializer scaffolds",
            ));
        }
        if field.is_volatile() {
            return Err(Frontier::new(
                "jvm_volatile_field",
                "JNI volatile ordering has not been established",
            ));
        }
        let index = plan.metadata().field_index(&field)?;
        let (prelude, captured_receiver) = if let Some(selected) = &selected {
            selected_receiver(plan, selected, target, env, ctx, refinements)?
        } else {
            (vec![], receiver(plan))
        };
        // Merely constructing read IR performs no access. Plain writes append
        // only the captured qualifier before RHS; compound mode evaluates read
        // (including null/init failure) before RHS through the common Place.
        let (read, shape) = field_read_at(
            plan,
            &field,
            captured_receiver.clone(),
            selected.as_ref().map(|p| p.logical_type()),
            true,
            ctx,
            env,
        )?;
        let kind = field.value_type()?;
        return Ok(Some(Place {
            prelude,
            shape,
            read,
            store: Store::Field {
                field: indexed(plan, "fields", index),
                receiver: captured_receiver,
                kind,
                is_static: field.is_static(),
            },
        }));
    }
    let Expr::ArrayAccess(array, index) = target else {
        return Ok(None);
    };
    let element = array_element(plan, array, env, ctx)?;
    let char_element = element == JavaType::Primitive(PrimitiveType::Char);
    if !char_element && !crate::execution_world::is_java_reference(&element) {
        return Err(Frontier::new(
            "jvm_array_lane",
            "unsupported assignment array lane",
        ));
    }
    let mut local = env.clone();
    let array_name = local.fresh_local_name("__jvm_array_place");
    let index_name = local.fresh_local_name("__jvm_array_position");
    let prelude = vec![
        stage(
            array_name.clone(),
            lower_expr_with_refinements(array, env, ctx, refinements),
        ),
        stage(
            index_name.clone(),
            lower_expr_with_refinements(index, env, ctx, refinements),
        ),
    ];
    let array = RustExpr::Var(array_name);
    let index = RustExpr::Var(index_name);
    let value = checked(
        vm(plan),
        if char_element {
            "char_array_get"
        } else {
            "object_array_get"
        },
        vec![reference(array.clone()), index.clone()],
    );
    let read = if char_element {
        function_call_projection(RustExpr::path(["JavaCodeUnit"]), vec![value])
    } else {
        value
    };
    Ok(Some(Place {
        prelude,
        shape: ctx
            .representations
            .project_world_slot(&RustSlotShape::conservative(element)),
        read,
        store: Store::Array {
            vm: vm(plan),
            array,
            index,
            char_element,
        },
    }))
}

#[cfg(test)]
#[path = "lower_jvm_world_ops_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "lower_jvm_result_completion_tests.rs"]
mod result_completion_tests;

#[cfg(test)]
#[path = "lower_jvm_type_operation_tests.rs"]
mod type_operation_tests;

/// Emit a bound language-derived protocol member; the iteration plan owns its authority.
pub(super) fn iteration_invoke(
    plan:&BoundBodyPlan<'_, '_>, member:&jvm::MemberKey, receiver:RustExpr,
) -> Result<RustExpr,Frontier> {
    member.validate_interface_receipt()?;
    let operation=match member.mode() {
        InvocationMode::Interface=>"invoke_interface",
        InvocationMode::Virtual=>"invoke_virtual",
        _=>return Err(Frontier::new("jvm_iteration","protocol member must use instance dispatch")),
    };
    let signature=crate::jvm_class_metadata::method_descriptor(member.descriptor()).map_err(Frontier::from)?;
    if !signature.parameters().is_empty() {return Err(Frontier::new("jvm_iteration","protocol member takes unexpected arguments"));}
    unwrap_value(checked(indexed(plan,"methods",plan.metadata().method_index(member)?),operation,
        vec![reference(receiver),borrowed(RustExpr::ArrayLiteral(vec![]))]), signature.result())
}
pub(super) fn iteration_complete(
    plan:&BoundBodyPlan<'_, '_>, helpers:&[jvm::MemberKey], mut value:RustExpr, env:&ShapeEnv,
) -> Result<RustExpr,Frontier> {
    for helper in helpers {
        let method=explicit_helper(plan,helper,HelperOperation::CheckCast)?;
        value=explicit_reference_operation(value,Some((method,HelperOperation::CheckCast)),env)?;
    }
    Ok(value)
}
