use super::*;
use crate::native_filter_stream::{FilterStreamKind, read_array_arity};
use crate::original_java_authority::{InvocationMode, ReceiverRole};

pub(super) fn method<'a>(
    owner: &'a TypeDecl,
    name: &str,
    arity: usize,
    ctx: LowerCtx<'a>,
) -> Option<(&'a TypeDecl, &'a MethodDecl)> {
    let mut current = owner;
    let mut visited = BTreeSet::new();
    loop {
        if !visited.insert(&current.name)
            || !ctx.representations.has_native_source_filter_input_stream(&current.name)
        {
            return None;
        }
        if let Some(selected) = current.members.iter().find_map(|member| {
            let Member::Method(method) = member else { return None; };
            if method.name != name || method.params.len() != arity
                || !method.modifiers.contains(&Modifier::Public)
                || method.modifiers.contains(&Modifier::Static)
            {
                return None;
            }
            if name == "read" && arity != 0 && read_array_arity(method) != Some(arity) {
                return None;
            }
            Some(method)
        }) {
            return Some((current, selected));
        }
        let parent = current.extends.as_deref()?;
        current = find_context_type_decl_by_erased_name(ctx, parent)?;
    }
}

pub(super) fn inherited_methods(owner: &TypeDecl, ctx: LowerCtx<'_>) -> Option<String> {
    if !ctx.representations.has_native_source_filter_input_stream(&owner.name) {
        return None;
    }
    let mut methods = vec![r#"fn __java_filter_input_delegate(&self) -> Result<InputStream, JavaException> {
    self.r#in.as_ref().map(|delegate| delegate.clone().into())
        .ok_or_else(|| JavaException::from_open_cause_constructor("NullPointerException", None))
}"#.to_owned()];
    if method(owner, "read", 0, ctx).is_none() {
        methods.push(r#"pub fn read_0(&self) -> Result<i32, JavaException> {
    self.__java_filter_input_delegate()?.read_0()
}"#.into());
    }
    if method(owner, "read", 3, ctx).is_none() {
        methods.push(r#"pub fn read_3(&self, buffer: Option<JavaInputByteArray>, offset: i32, length: i32) -> Result<i32, JavaException> {
    self.__java_filter_input_delegate()?.read_java_range(buffer, offset, length)
}"#.into());
    }
    if method(owner, "read", 1, ctx).is_none() {
        let (range, buffer) = method(owner, "read", 3, ctx).map_or_else(
            || ("read_3".into(), "buffer"),
            |(declaring, method)| {
                let signature = ctx.signatures.required_method_signature(declaring, method);
                let shape = signature.params()[0].shape();
                let buffer = if matches!(shape.ownership, OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow) {
                    "buffer.as_ref()"
                } else {
                    "buffer"
                };
                (crate::java_signature::source_method_rust_name(method), buffer)
            },
        );
        methods.push(format!(r#"pub fn read_byte_array(&mut self, buffer: Option<JavaInputByteArray>) -> Result<i32, JavaException> {{
    let length = java_input_array_length(&buffer)?;
    self.{range}({buffer}, 0, length)
}}"#));
    }
    if method(owner, "close", 0, ctx).is_none() {
        methods.push(r#"pub fn close(&self) -> Result<(), JavaException> {
    self.__java_filter_input_delegate()?.close()
}"#.into());
    }
    let rust_owner = rust_use_name_for_source_type(owner);
    Some(format!("impl {rust_owner} {{\n{}\n}}", methods.join("\n")))
}

pub(super) fn inherited_adapter_method(
    placement: crate::storage_strategy::StoragePlacement,
    operation: &str,
) -> String {
    let owner = if placement.sync() && placement.interior_mutable() {
        "self.lock().expect(\"Java shared object mutex poisoned\")"
    } else if placement.interior_mutable() {
        "self.borrow()"
    } else {
        "self.as_ref()"
    };
    let (parameters, return_type, arguments) = match operation {
        "read_0" => ("", "i32", ""),
        "close" => ("", "()", ""),
        "read_java_range" => (", buffer: Option<JavaInputByteArray>, offset: i32, length: i32",
            "i32", "buffer, offset, length"),
        _ => unreachable!("non-filter input operation"),
    };
    format!(
        "    fn {operation}(&self{parameters}) -> Result<{return_type}, JavaException> {{\n        let delegate = {owner}.__java_filter_input_delegate()?;\n        delegate.{operation}({arguments})\n    }}"
    )
}

pub(super) fn lower(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Call { receiver, name, args, type_args, .. } = expression else { return None; };
    if name != "read" || args.len() != 3 || !type_args.is_empty() || ctx.self_is_anonymous_adapter {
        return None;
    }
    let (invocation, receiver_role) = match receiver.as_deref() {
        None => (InvocationMode::Virtual, ReceiverRole::None),
        Some(Expr::Super) => (InvocationMode::Special, ReceiverRole::Super),
        _ => return None,
    };
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    if !ctx.representations.has_native_source_filter_input_stream(&owner.name) {
        return None;
    }
    let lexical = ctx.inherited_method_declaring_type.unwrap_or(owner);
    let prepared = ctx.prepared_original_types?;
    let selected = [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return false; };
        let Ok(Some(selection)) = scope.method_selection(lexical, expression) else { return false; };
        let row = selection.original_selection();
        row.target_binary_owner() == FilterStreamKind::Input.owner()
            && row.target_module() == "java.base" && row.target_origin() == "CLASS"
            && row.java_name() == "read" && row.declared_erasure_descriptor() == "([BII)I"
            && row.instantiated_descriptor() == "([BII)I"
            && row.invocation_mode() == invocation && row.receiver_role() == receiver_role
    });
    if !selected {
        return None;
    }
    let owning_receiver = (receiver_role == ReceiverRole::None).then_some(ctx.current_self_handle).flatten();
    let selected_method = if receiver_role == ReceiverRole::None && owning_receiver.is_none() {
        method(owner, "read", 3, ctx)
    } else {
        None
    };
    let (rust_method, shapes, fallible) = if let Some((declaring, method)) = selected_method {
        let signature = ctx.signatures.required_method_signature(declaring, method);
        (crate::java_signature::source_method_rust_name(method),
            signature.params().iter().map(|param| param.shape().clone()).collect::<Vec<_>>(),
            ctx.callable_analysis.method_exception_plan(declaring, method).wrap_returns_in_result())
    } else {
        let mut array = RustSlotShape::for_storage(crate::types::optional_java_type(
            crate::native_output_stream_call::byte_array(),
        ));
        let placement = ctx.representations.canonical_native_primitive_array_allocation(&array.java_ty)?;
        array.require_native_allocation_at(&[], placement);
        let integer = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
        let method = if receiver_role == ReceiverRole::Super || owning_receiver.is_some() {
            "read_java_range"
        } else {
            "read_3"
        };
        (method.into(), vec![array, integer.clone(), integer], true)
    };
    let values = args.iter().zip(shapes).map(|(argument, shape)| {
        lower_expr_for_slot_with_refinements(argument, env, Slot::Argument(shape), ctx, refinements)
    }).collect::<Vec<_>>();
    if receiver_role == ReceiverRole::Super {
        let names = ["__java_read_buffer", "__java_read_offset", "__java_read_length"];
        let mut statements = names.into_iter().zip(values).map(|(name, value)|
            ordered_assignment_let_stmt(name, value)).collect::<Vec<_>>();
        let delegate = propagate_result_projection(receiver_method_call_projection_exact(
            this_expr(), "__java_filter_input_delegate", vec![],
        ));
        statements.push(ordered_assignment_let_stmt("__java_read_delegate", delegate));
        let call = receiver_method_call_projection_exact(
            RustExpr::Var("__java_read_delegate".into()), "read_java_range",
            names.into_iter().map(|name| RustExpr::Var(name.into())).collect(),
        );
        let closure = RustExpr::Closure {
            is_move: false, params: vec![],
            return_type: Some(exception_result_type(RustType::I32)),
            body: RustClosureBody::Expr(Box::new(RustExpr::Block {
                stmts: statements, tail: Some(Box::new(call)),
            })),
        };
        let call = function_call_projection(closure, vec![]);
        return Some(apply_result_value_policy_from_ctx(call, ctx));
    }
    let target = owning_receiver.map_or_else(this_expr, |handle| {
        function_call_projection(RustExpr::path(["InputStream", "from"]),
            vec![apply_clone_projection(RustExpr::Var(handle.into()))])
    });
    let call = receiver_method_call_projection_exact(target, &rust_method, values);
    Some(if fallible { apply_result_value_policy_from_ctx(call, ctx) } else { call })
}
