//! Checked calls and allocation projections for a retained Collection.
use super::*;
use crate::original_java_authority::{InvocationMode, ReceiverRole};

const COLLECTION: &str = "java.util.Collection";

pub(super) fn abstract_callback_item(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<RustItem> {
    let callback = ctx.signatures.abstract_collection_callback(ty)?;
    let name = crate::java_naming::rust_name_for_java_named_type(&ty.name);
    let generics = callback.type_parameters.join(", ");
    let input = &callback.input;
    let output = &callback.output;
    let method = &callback.rust_method;
    Some(RustItem::Raw(format!(
        r#"
pub struct {name}<{generics}> {{
    operation: std::rc::Rc<dyn Fn(Option<{input}>) -> Result<Option<{output}>, JavaException>>,
    class: JavaClass<()>,
    identity: *const (),
}}

impl<{generics}> Clone for {name}<{generics}> {{
    fn clone(&self) -> Self {{
        Self {{ operation: self.operation.clone(), class: self.class.clone(), identity: self.identity }}
    }}
}}

impl<{generics}> JavaReferenceIdentity for {name}<{generics}> {{
    fn java_reference_identity(&self) -> *const () {{ self.identity }}
}}

impl<{generics}> {name}<{generics}> {{
    pub fn from_native_implementation<S: 'static>(
        source: std::rc::Rc<S>, class: JavaClass<()>,
        operation: impl Fn(&S, Option<{input}>) -> Result<Option<{output}>, JavaException> + 'static,
    ) -> Self {{
        let identity = std::rc::Rc::as_ptr(&source).cast();
        Self {{ operation: std::rc::Rc::new(move |value| operation(&source, value)), class, identity }}
    }}

    pub fn {method}(&self, value: Option<{input}>) -> Result<Option<{output}>, JavaException> {{
        (self.operation)(value)
    }}

    pub fn get_class(&self) -> JavaClass<Self> {{ JavaClass::from_token(&self.class) }}

    pub fn to_string(&self) -> String {{
        format!("{{}}@{{:x}}", self.class.get_name(), self.identity as usize as u32)
    }}
}}
"#
    )))
}

pub(super) fn lower_abstract_callback(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call {
        receiver: Some(receiver),
        args,
        ..
    } = expr
    else {
        return None;
    };
    let [argument] = args.as_slice() else {
        return None;
    };
    let Expr::Var(_, _) = receiver.as_ref() else {
        return None;
    };
    let parent = physical_call_value_shape(receiver, env, ctx);
    let JavaType::Named { name, args } = crate::types::without_nullable(&parent.java_ty) else {
        return None;
    };
    if args.len() != 2 {
        return None;
    }
    let ty = find_context_type_decl_by_erased_name(ctx, name)?;
    let callback = ctx.signatures.abstract_collection_callback(ty)?;
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    if ![ctx.support_local_type_program, ctx.program]
        .into_iter()
        .any(|program| {
            prepared
                .constructor_body_scope(program)
                .ok()
                .flatten()
                .is_some_and(|scope| {
                    scope
                        .method_selection(owner, expr)
                        .ok()
                        .flatten()
                        .is_some_and(|selected| {
                            let selected = selected.original_selection();
                            selected.target_source_owner() == Some(&callback.owner)
                                && selected.target_source_declaration() == Some(&callback.method)
                                && selected.invocation_mode() == InvocationMode::Virtual
                        })
                })
        })
    {
        return None;
    }
    let input_index = callback
        .type_parameters
        .iter()
        .position(|name| name == &callback.input)?;
    let output_index = callback
        .type_parameters
        .iter()
        .position(|name| name == &callback.output)?;
    let mut input = value_shape(crate::types::nullable_java_type(args[input_index].clone()));
    input.ownership = OwnershipShape::Owned;
    let output = value_shape(crate::types::nullable_java_type(args[output_index].clone()));
    let argument = lower_argument_for_explicit_slot(argument, env, Slot::Argument(input), ctx);
    let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let snapshot = apply_clone_projection(value);
    let value = crate::coercion::staged_instance_call_projection(
        snapshot,
        vec![argument],
        |value, arguments| {
            let value = if parent.optional_element_type().is_some() {
                unwrap_required_java_value(value, ctx)
            } else {
                value
            };
            apply_result_value_policy_from_ctx(
                receiver_method_call_projection_exact(value, &callback.rust_method, arguments),
                ctx,
            )
        },
    );
    Some((value, output))
}

fn selected_call(expr: &Expr, binary: &str, descriptor: &str, ctx: LowerCtx<'_>) -> bool {
    let Expr::Call { args, name, .. } = expr else {
        return false;
    };
    if !crate::native_operation_backend::default_owner(binary, ctx.facts)
        || !crate::native_operation_backend::default_member(
            binary,
            name,
            args.len(),
            &[],
            ctx.facts,
        )
    {
        return false;
    }
    let Some(prepared) = ctx.prepared_original_types else {
        return false;
    };
    let Some(owner) = ctx
        .current_type
        .and_then(|name| find_context_type_decl_by_erased_name(ctx, name))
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
                    original.target_binary_owner() == binary
                        && original.target_module() == "java.base"
                        && original.target_origin() == "CLASS"
                        && original.java_name() == name
                        && original.declared_erasure_descriptor() == descriptor
                        && original.invocation_mode() == InvocationMode::Interface
                        && original.receiver_role() == ReceiverRole::Expression
                })
        })
}

pub(super) fn lower_birth(
    expr: &Expr,
    env: &ShapeEnv,
    target: &RustSlotShape,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::New { ty, .. } = expr else {
        return None;
    };
    if target.view != ViewShape::CollectionInterface || target.native_allocation.sync() {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let list = ["java.util.LinkedList", "java.util.ArrayList"]
        .into_iter()
        .find(|list| {
            [ctx.support_local_type_program, ctx.program]
                .into_iter()
                .any(|program| {
                    prepared
                        .constructor_body_scope(program)
                        .ok()
                        .flatten()
                        .is_some_and(|scope| {
                            crate::native_hash_map_parent_layout::selected_empty_list_birth(
                                owner, expr, &scope, ctx.facts, list,
                            )
                        })
                })
        })?;
    let child = native_collection_child_result_shape(target, 0, ctx)?;
    let mut backing = crate::shape_projection::native_cursor_shape_with_element(list, child);
    backing.retain_nominal_java_type(ty);
    backing.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    let value = lower_retained_collection_construction(
        expr,
        env,
        &Slot::Assignment(backing),
        ctx,
        refinements,
    )?;
    let call = function_call_projection(
        RustExpr::path(["JavaCollectionView", "from_native_list"]),
        vec![value],
    );
    let value = apply_result_value_policy_from_ctx(call, ctx);
    let value = if target.optional_element_type().is_some() {
        option_some_projection(value)
    } else {
        value
    };
    let needs = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCollectionView,
    );
    Some(needs.preserve(RustExpr::shaped_as(
        RustExprShape::SlotAdapted,
        Some(target.clone()),
        value,
    )))
}

pub(super) fn lower(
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
    if matches!((name.as_str(), args.len()), ("next", 0))
        && matches!(receiver.as_ref(), Expr::Call { name, args, .. } if name == "iterator" && args.is_empty())
        && let Some((cursor, shape)) = lower(receiver, env, ctx, refinements)
        && selected_call(expr, "java.util.Iterator", "()Ljava/lang/Object;", ctx)
    {
        let child = native_collection_child_result_shape(&shape, 0, ctx)?;
        return Some((
            apply_result_value_policy_from_ctx(
                receiver_method_call_projection_exact(cursor, "next_result", vec![]),
                ctx,
            ),
            child,
        ));
    }
    let (endpoint, descriptor) = match (name.as_str(), args.len()) {
        ("add", 1) => ("add_result", "(Ljava/lang/Object;)Z"),
        ("addAll", 1) => ("add_all_result", "(Ljava/util/Collection;)Z"),
        ("size", 0) => ("size_result", "()I"),
        ("isEmpty", 0) => ("is_empty_result", "()Z"),
        ("iterator", 0) => ("iterator_result", "()Ljava/util/Iterator;"),
        _ => return None,
    };
    let parent = physical_call_value_shape(receiver, env, ctx);
    if parent.view != ViewShape::CollectionInterface
        || !selected_call(expr, COLLECTION, descriptor, ctx)
    {
        return None;
    }
    let mut child = native_collection_child_result_shape(&parent, 0, ctx)?;
    child.ownership = OwnershipShape::Owned;
    let result = match endpoint {
        "size_result" => value_shape(JavaType::Primitive(PrimitiveType::Int)),
        "iterator_result" => crate::shape_projection::native_cursor_shape_with_element(
            "java.util.Iterator",
            child.clone(),
        ),
        _ => value_shape(JavaType::Primitive(PrimitiveType::Boolean)),
    };
    let receiver_value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let receiver_value =
        crate::coercion::clone_native_allocation_reference_for_evaluation(receiver_value, &parent);
    let arguments = match endpoint {
        "add_result" => vec![lower_argument_for_explicit_slot(
            &args[0],
            env,
            Slot::Argument(child),
            ctx,
        )],
        "add_all_result" => {
            let actual = physical_call_value_shape(&args[0], env, ctx);
            let mut input = parent.clone();
            input.java_ty = crate::types::nullable_java_type(input.java_ty);
            let value = if actual.view == ViewShape::CollectionInterface {
                let value = lower_expr_with_refinements(&args[0], env, ctx, refinements);
                let value = crate::coercion::clone_native_allocation_reference_for_evaluation(
                    value, &actual,
                );
                if actual.optional_element_type().is_some() {
                    value
                } else {
                    option_some_projection(value)
                }
            } else {
                lower_argument_for_explicit_slot(&args[0], env, Slot::Argument(input), ctx)
            };
            vec![value]
        }
        _ => Vec::new(),
    };
    let value = crate::coercion::staged_instance_call_projection(
        receiver_value,
        arguments,
        |receiver, arguments| {
            let receiver = if parent.optional_element_type().is_some() {
                unwrap_required_java_value(receiver, ctx)
            } else {
                receiver
            };
            apply_result_value_policy_from_ctx(
                receiver_method_call_projection_exact(receiver, endpoint, arguments),
                ctx,
            )
        },
    );
    let needs = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCollectionView,
    );
    Some((needs.preserve(value), result))
}
