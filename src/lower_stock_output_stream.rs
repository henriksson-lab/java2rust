//! Lexical operations on the original stateless JDK OutputStream base.
use super::*;
use crate::native_output_stream_call::{FILTER_OWNER, OutputOperation, OWNER, byte_array};
use crate::original_java_authority::{
    ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, OriginalHierarchySelectedOwner,
    ReceiverRole,
};

pub(super) fn compiled_source(owner: &TypeDecl, ctx: LowerCtx<'_>) -> bool {
    ctx.representations.has_native_source_output_stream(&owner.name)
        && ctx.source_emission.contains_exact_named_declaration(owner)
}

pub(super) fn owns_operation(owner: &TypeDecl, method: &MethodDecl, ctx: LowerCtx<'_>) -> bool {
    compiled_source(owner, ctx) && OutputOperation::for_method(method).is_some()
}

pub(super) fn lower_nullable_constructor_argument(
    argument: &Expr,
    target: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    let JavaType::Named { name, .. } = target.optional_element_type()? else { return None; };
    if target.ownership != OwnershipShape::Owned
        || !crate::facts::external_type_name_matches(&name, OWNER)
        || !crate::class_initialization::native_stock_output_stream_base(ctx.facts)
        || ctx.representations.world_plan().is_jvm()
    {
        return None;
    }
    if matches!(argument, Expr::Literal(Literal::Null)) {
        return Some(RustExpr::path(["None"]));
    }
    let actual = physical_call_value_shape(argument, env, ctx);
    let name = concrete_java_type_name(crate::types::without_nullable(&actual.java_ty))?;
    if !find_context_type_decl_by_erased_name(ctx, name).is_some_and(|owner| compiled_source(owner, ctx))
        && !crate::facts::external_type_name_matches(name, OWNER)
    {
        return None;
    }
    let value = lower_expr(argument, env, ctx);
    let value = apply_result_propagation_policy_from_ctx(value, argument, env, ctx);
    let value = ctx.render_runtime_expr(&value);
    Some(value.map_text(|text| {
        if actual.optional_element_type().is_some() {
            format!("({text}).as_ref().cloned().map(std::convert::Into::into)")
        } else {
            format!("Some(std::convert::Into::into(({text}).clone()))")
        }
    }).into_expr())
}

pub(super) fn source_adapter_items(
    owner: &TypeDecl,
    inventory: Option<&crate::source_emission::SourceCallableEmissionInventory>,
    ctx: LowerCtx<'_>,
) -> Result<Vec<String>, String> {
    if !compiled_source(owner, ctx) {
        return Ok(Vec::new());
    }
    let missing_abi = || format!("Native OutputStream requires original owning methods for {}", owner.name);
    let inventory = inventory.ok_or_else(missing_abi)?;
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if placement != crate::storage_strategy::StoragePlacement::new(true, true, true) {
        return Err(missing_abi());
    }
    let rust_owner = rust_use_name_for_source_type(owner);
    let handle = placement.wrap(rust_owner.clone());
    let mut methods = vec!["fn identity(&self) -> *const () { std::sync::Arc::as_ptr(self).cast() }".into()];
    let mut array_slot = RustSlotShape::for_storage(crate::types::optional_java_type(byte_array()));
    array_slot.require_native_allocation_at(&[], placement);
    array_slot.ownership = OwnershipShape::Owned;
    array_slot.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let array_rust_type = rust_type_for_slot_with_facts_and_representations(&array_slot, ctx.facts, ctx.representations);
    let mut declared_operations = Vec::new();
    for member in &owner.members {
        let Member::Method(method) = member else { continue; };
        let Some(operation) = OutputOperation::for_method(method) else { continue; };
        declared_operations.push((operation, crate::java_signature::source_method_rust_name(method)));
        let (header, names, expected_types): (&str, &[&str], Vec<RustType>) = match operation {
            OutputOperation::Scalar => ("write_int(&self, value: i32)", &["value"], vec![RustType::I32]),
            OutputOperation::Whole => ("write_array(&self, bytes: Option<JavaOutputByteArray>)",
                &["bytes"], vec![array_rust_type.clone()]),
            OutputOperation::Range => ("write_range(&self, bytes: Option<JavaOutputByteArray>, offset: i32, length: i32)",
                &["bytes", "offset", "length"], vec![array_rust_type.clone(), RustType::I32, RustType::I32]),
            OutputOperation::Flush => ("flush(&self)", &[], Vec::new()),
            OutputOperation::Close => ("close(&self)", &[], Vec::new()),
        };
        let arguments: Vec<_> = names.iter().map(|name| RustExpr::Var((*name).into())).collect();
        let selected = source_protocol_method_call_from_emission(owner, owner, method,
            arguments.clone(), &expected_types, inventory, ctx).or_else(|| {
                // A method can borrow the retained header. The adapter owns
                // that header for the call, and no byte payload loan crosses it.
                let mut expected = expected_types;
                let RustType::Option(array) = expected.first_mut()? else { return None; };
                *array = Box::new(RustType::Ref { mutable: false, lifetime: None, inner: array.clone() });
                let mut arguments = arguments;
                arguments[0] = RustExpr::raw_leaf("bytes.as_ref()");
                source_protocol_method_call_from_emission(owner, owner, method,
                    arguments, &expected, inventory, ctx)
            }).ok_or_else(|| format!("{} for {}", missing_abi(), method.name))?;
        if selected.source_ok_type != RustType::Unit || !selected.where_bounds.is_empty() {
            return Err(missing_abi());
        }
        let checked = emit::emit_expr(&selected.checked_call);
        methods.push(format!("fn {header} -> Result<(), JavaException> {{ {checked} }}"));
    }
    let filter = ctx.representations.has_native_source_filter_output_stream(&owner.name)
        .then(|| add_filter_parent_operations(&rust_owner, &handle, &declared_operations, &mut methods));
    let mut source = vec![format!("impl JavaOutputStreamDispatch for {handle} {{\n{}\n}}", methods.join("\n"))];
    source.extend(filter);
    for (from, value) in [(&rust_owner, "std::sync::Arc::new(std::sync::Mutex::new(value))"), (&handle, "value")] {
        source.push(format!("impl From<{from}> for OutputStream {{\n    fn from(value: {from}) -> Self {{ OutputStream::from_source({value}) }}\n}}"));
        source.push(format!("impl From<{from}> for JavaIoOutputStream {{\n    fn from(value: {from}) -> Self {{ OutputStream::from(value).into() }}\n}}"));
    }
    Ok(source)
}

fn add_filter_parent_operations(
    owner: &str,
    handle: &str,
    declared: &[(OutputOperation, String)],
    dispatch: &mut Vec<String>,
) -> String {
    let declared_name = |operation| declared.iter()
        .find_map(|(candidate, name)| (*candidate == operation).then_some(name.as_str()));
    let mut methods = vec![r#"fn __java_filter_output_delegate(&self) -> Result<OutputStream, JavaException> {
    self.out.as_ref().map(|delegate| delegate.clone().into())
        .ok_or_else(|| JavaException::from_open_cause_constructor("NullPointerException", None))
}"#.to_owned()];
    if declared_name(OutputOperation::Scalar).is_none() {
        methods.push(r#"pub fn write_int(&self, value: i32) -> Result<(), JavaException> {
    self.__java_filter_output_delegate()?.write_int(value)
}"#.into());
        dispatch.push(r#"fn write_int(&self, value: i32) -> Result<(), JavaException> {
    let delegate = self.lock().expect("Java shared object mutex poisoned").__java_filter_output_delegate()?;
    delegate.write_int(value)
}"#.into());
    }
    if declared_name(OutputOperation::Whole).is_none() {
        methods.push(format!(r#"pub fn write_byte_array_with_outer(__java_self: {handle}, data: Option<JavaOutputByteArray>) -> Result<(), JavaException> {{
    JavaOutputStreamDispatch::write_array(&__java_self, data)
}}"#));
    }
    let flush = declared_name(OutputOperation::Flush).unwrap_or("flush");
    if declared_name(OutputOperation::Flush).is_none() {
        methods.push(r#"pub fn flush(&self) -> Result<(), JavaException> {
    self.__java_filter_output_delegate()?.flush()
}"#.into());
        dispatch.push(r#"fn flush(&self) -> Result<(), JavaException> {
    let delegate = self.lock().expect("Java shared object mutex poisoned").__java_filter_output_delegate()?;
    delegate.flush()
}"#.into());
    }
    if declared_name(OutputOperation::Close).is_none() {
        methods.push(format!(r#"pub fn close(&mut self) -> Result<(), JavaException> {{
    if !self.__java_filter_output_close.begin() {{ return Ok(()); }}
    let flushed = self.{flush}();
    let closed = self.__java_filter_output_delegate().and_then(|delegate| delegate.close());
    JavaFilterOutputCloseState::finish(flushed, closed)
}}"#));
        dispatch.push(r#"fn close(&self) -> Result<(), JavaException> {
    let state = self.lock().expect("Java shared object mutex poisoned").__java_filter_output_close.clone();
    state.close(
        || JavaOutputStreamDispatch::flush(self),
        || {
            let delegate = self.lock().expect("Java shared object mutex poisoned").__java_filter_output_delegate()?;
            delegate.close()
        },
    )
}"#.into());
    }
    format!("impl {owner} {{\n{}\n}}", methods.join("\n"))
}

/// Stage receiver and operands in Java order, releasing any loan of a field
/// before entering the delegate's original, potentially reentrant body.
pub(super) fn lower_virtual(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Call { receiver: Some(receiver), name, args, type_args, .. } = expression else {
        return None;
    };
    if !matches!(name.as_str(), "write" | "close" | "flush") || !type_args.is_empty()
        || matches!(receiver.as_ref(), Expr::Super)
        || ctx.representations.canonical_native_primitive_array_allocation(&byte_array()).is_none()
        || !crate::class_initialization::native_stock_output_stream_base(ctx.facts)
    {
        return None;
    }
    let receiver_shape = physical_call_value_shape(receiver, env, ctx);
    let JavaType::Named { name: receiver_name, .. } = crate::types::without_nullable(&receiver_shape.java_ty) else {
        return None;
    };
    let compiled_receiver = find_context_type_decl_by_erased_name(ctx, receiver_name)
        .is_some_and(|owner| compiled_source(owner, ctx));
    if !compiled_receiver && !crate::facts::external_type_name_matches(receiver_name, OWNER) {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let context = native_charset_coders::context(expression, owner, ctx)?;
    let operation = [ctx.support_local_type_program, ctx.program].into_iter().find_map(|program| {
        let scope = prepared.constructor_body_scope(program).ok().flatten()?;
        let current = scope.method_selection(owner, expression).ok().flatten()?;
        let selection = current.original_selection();
        let descriptor = selection.declared_erasure_descriptor();
        let selected_owner = selection.target_binary_owner();
        let stock_owner = selected_owner == OWNER || (compiled_receiver && selected_owner == FILTER_OWNER);
        if selection.context() != &context || !stock_owner
            || selection.target_module() != "java.base" || selection.target_origin() != "CLASS"
            || selection.java_name() != name || selection.instantiated_descriptor() != descriptor
            || selection.invocation_mode() != InvocationMode::Virtual
            || selection.receiver_role() != ReceiverRole::Expression || selection.declared_varargs()
        {
            return None;
        }
        OutputOperation::from_signature(name, descriptor)
    })?;

    let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let receiver_value = if receiver_shape.optional_element_type().is_some() {
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]),
            "cloned", vec![],
        )
    } else {
        function_call_projection(RustExpr::path(["Some"]), vec![apply_clone_projection(value)])
    };
    let lexical = source_parameter_null_diagnostic(expression, env, ctx);
    let failure = source_invocation_null_failure(expression, env, ctx, lexical.as_ref())
        .unwrap_or_else(|| RustExpr::raw_leaf("JavaException::from_constructor(\"NullPointerException\", None, None)"));
    let mut bindings = vec![ordered_assignment_let_stmt("__java_output_receiver", receiver_value)];
    let mut call_args = Vec::new();
    for (index, argument) in args.iter().enumerate() {
        let input = if index == 0 && operation.takes_array() {
            let mut array = RustSlotShape::for_storage(crate::types::optional_java_type(byte_array()));
            let placement = ctx.representations.canonical_native_primitive_array_allocation(&array.java_ty)?;
            array.require_native_allocation_at(&[], placement);
            array.ownership = OwnershipShape::Owned;
            array
        } else {
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int))
        };
        let value = lower_expr_for_slot_with_refinements(argument, env, Slot::Argument(input), ctx, refinements);
        let binding = format!("__java_output_arg_{index}");
        bindings.push(ordered_assignment_let_stmt(&binding, value));
        call_args.push(RustExpr::Var(binding));
    }
    let rust_method = match operation {
        OutputOperation::Scalar => "write_int",
        OutputOperation::Whole => "write_java_array",
        OutputOperation::Range => "write_java_range",
        OutputOperation::Flush => "flush",
        OutputOperation::Close => "close",
    };
    let failure = RustExpr::Closure {
        is_move: false, params: vec![], return_type: None,
        body: RustClosureBody::Expr(Box::new(failure)),
    };
    let checked_receiver = propagate_result_projection(receiver_method_call_projection_exact(
        RustExpr::Var("__java_output_receiver".into()), "ok_or_else", vec![failure],
    ));
    let output = function_call_projection(
        RustExpr::GenericPath {
            base: ["std", "convert", "Into"].into_iter().map(str::to_owned).collect(),
            args: vec![RustType::Named("OutputStream".into())],
            member: Some("into".into()),
        },
        vec![checked_receiver],
    );
    let block = RustExpr::Block {
        stmts: bindings,
        tail: Some(Box::new(receiver_method_call_projection_exact(output, rust_method, call_args))),
    };
    let checked = function_call_projection(RustExpr::Closure {
        is_move: false, params: vec![],
        return_type: Some(exception_result_type(RustType::Unit)),
        body: RustClosureBody::Expr(Box::new(block)),
    }, vec![]);
    Some(apply_result_value_policy_from_ctx(checked, ctx))
}

pub(super) fn fresh_byte_array_snapshot(expression: &Expr, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    const BYTE_STREAM: &str = "java.io.ByteArrayOutputStream";
    let Expr::Call { receiver: Some(_), name, args, type_args, .. } = expression else {
        return None;
    };
    if name != "toByteArray" || !args.is_empty() || !type_args.is_empty()
        || !crate::native_operation_backend::default_owner(BYTE_STREAM, ctx.facts)
        || !crate::native_operation_backend::default_member(BYTE_STREAM, name, 0, &[], ctx.facts)
    {
        return None;
    }
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let prepared = ctx.prepared_original_types?;
    let context = native_charset_coders::context(expression, owner, ctx)?;
    [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        prepared.constructor_body_scope(program).ok().flatten()
            .and_then(|scope| scope.method_selection(owner, expression).ok().flatten())
            .is_some_and(|current| {
                let selection = current.original_selection();
                selection.context() == &context && selection.target_binary_owner() == BYTE_STREAM
                    && selection.target_module() == "java.base" && selection.target_origin() == "CLASS"
                    && selection.declared_erasure_descriptor() == "()[B"
                    && selection.instantiated_descriptor() == "()[B"
                    && selection.invocation_mode() == InvocationMode::Virtual
                    && selection.receiver_role() == ReceiverRole::Expression
            })
    }).then(|| RustSlotShape::for_storage(byte_array()))
}

/// When the original hierarchy selects the stock base, authenticate its
/// terminal constructor before the source constructor elides base storage.
pub(super) fn terminal_constructor(
    owner: &TypeDecl,
    constructor: Option<&ConstructorDecl>,
    ctx: LowerCtx<'_>,
) -> Option<bool> {
    let prepared = ctx.prepared_original_types?;
    let names = owner.source_names.as_ref()?;
    let parent = prepared.original_selected_superclass_owner(names, 1 + owner.implements.len())?;
    if !matches!(parent, OriginalHierarchySelectedOwner::Class { canonical, binary, module }
        if canonical == OWNER && binary == OWNER && module == "java.base")
    {
        return None;
    }
    let kind = match constructor
        .and_then(|constructor| constructor.body.as_ref())
        .and_then(|body| body.statements.first())
    {
        Some(Stmt::ConstructorInvocation {
            kind: ConstructorInvocationKind::This,
            ..
        }) => {
            return None;
        }
        Some(Stmt::ConstructorInvocation {
            kind: ConstructorInvocationKind::Super,
            args,
            ..
        }) if args.is_empty() => ConstructorEdgeKind::Super,
        Some(Stmt::ConstructorInvocation { .. }) => return Some(false),
        _ => ConstructorEdgeKind::ImplicitSuper,
    };
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let original_base = |origin, module: &str, binary: &str, descriptor: &str| {
        origin == ConstructorTargetOrigin::Class
            && module == "java.base"
            && binary == OWNER
            && descriptor == "()V"
    };
    Some(
        crate::class_initialization::native_stock_output_stream_base(ctx.facts)
            && [ctx.support_local_type_program, ctx.program]
                .into_iter()
                .any(|program| {
                    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
                        return false;
                    };
                    if !scope.contains_current_type(owner) {
                        return false;
                    }
                    if let Some(constructor) = constructor {
                        let Some(id) =
                            constructor
                                .original_type_context
                                .as_ref()
                                .and_then(|syntax| {
                                    syntax.named_declaration_at(
                                        constructor.span,
                                        "constructor_declaration",
                                    )
                                })
                        else {
                            return false;
                        };
                        scope
                            .chain_selection(id, constructor, kind)
                            .ok()
                            .flatten()
                            .is_some_and(|selected| {
                                let row = selected.original_selection();
                                original_base(
                                    row.target_origin(),
                                    row.target_module(),
                                    row.target_binary_owner(),
                                    row.declared_erasure_descriptor(),
                                ) && row.target_source_declaration().is_none()
                                    && row.target_source_owner().is_none()
                            })
                    } else {
                        scope
                            .default_super_selection_for_type(owner)
                            .ok()
                            .flatten()
                            .is_some_and(|row| {
                                original_base(
                                    row.target_origin(),
                                    row.target_module(),
                                    row.target_binary_owner(),
                                    row.declared_erasure_descriptor(),
                                ) && row.target_source_declaration().is_none()
                                    && row.target_source_owner().is_none()
                            })
                    }
                }),
    )
}

pub(super) fn lower_super(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustExpr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        type_args,
        ..
    } = expr
    else {
        return None;
    };
    if !matches!(receiver.as_ref(), Expr::Super)
        || !matches!(name.as_str(), "close" | "flush")
        || !args.is_empty()
        || !type_args.is_empty()
        || ctx.representations.world_plan().is_jvm()
        || ctx.lowering_inherited_method_body
        || !crate::class_initialization::native_stock_output_stream_base(ctx.facts)
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    if ![ctx.support_local_type_program, ctx.program]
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
                        && original.target_binary_owner() == OWNER
                        && original.target_module() == "java.base"
                        && original.target_origin() == "CLASS"
                        && original.java_name() == name
                        && original.declared_erasure_descriptor() == "()V"
                        && original.instantiated_descriptor() == "()V"
                        && original.invocation_result_descriptor() == "V"
                        && original.invocation_mode() == InvocationMode::Special
                        && original.receiver_role() == ReceiverRole::Super
                        && original.receiver_span().is_some()
                        && original.argument_descriptors().is_empty()
                        && !original.declared_varargs()
                })
        })
    {
        return None;
    }
    // The actual zero-argument bootstrap body returns immediately. The
    // lexically selected body does not enter the receiver's virtual facade.
    Some(RustExpr::shaped(
        RustExprShape::PlainValue,
        RustExpr::Tuple(Vec::new()),
    ))
}
