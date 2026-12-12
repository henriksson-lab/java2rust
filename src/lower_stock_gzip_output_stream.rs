use super::*;
use crate::native_gzip_base::{DEFLATER, DEFLATER_OUTPUT, OWNER};
use crate::original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, ReceiverRole};

pub(super) fn lower_super(
    owner: &TypeDecl,
    ctor: &ConstructorDecl,
    body: &Block,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    if !ctx.facts.native_gzip_bases.contains(owner, ctx.facts)
        || !ctx.source_emission.contains_exact_named_declaration(owner)
    {
        return None;
    }
    let Some(Stmt::ConstructorInvocation { kind: ConstructorInvocationKind::Super, args, .. }) =
        body.statements.first() else { return None; };
    let descriptor = match args.as_slice() {
        [_] => "(Ljava/io/OutputStream;)V",
        [_, _] => "(Ljava/io/OutputStream;I)V",
        _ => return None,
    };
    let admissible = (|| {
        let prepared = ctx.prepared_original_types?;
        let original = ctor.original_type_context.as_ref()?
            .named_declaration_at(ctor.span, "constructor_declaration")?;
        Some([ctx.program, ctx.support_local_type_program].into_iter().any(|program| {
            let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return false; };
            if !scope.contains_current_type(owner) { return false; }
            let Ok(Some(selected)) = scope.chain_selection(original, ctor, ConstructorEdgeKind::Super)
                else { return false; };
            let row = selected.original_selection();
            row.target_origin() == ConstructorTargetOrigin::Class
                && row.target_module() == "java.base"
                && row.target_binary_owner() == OWNER
                && row.declared_erasure_descriptor() == descriptor
                && row.target_source_declaration().is_none()
                && row.target_source_owner().is_none()
        }))
    })().unwrap_or(false);
    if !admissible {
        return Some(crate::unsupported::compile_error_expr(
            "stock GZIPOutputStream requires its authenticated Java superclass constructor",
        ));
    }
    let output_slot = RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::Named {
        name: "OutputStream".into(), args: vec![],
    }));
    let output = stock_output_stream::lower_nullable_constructor_argument(&args[0], &output_slot, env, ctx)
        .unwrap_or_else(|| lower_expr_for_slot(&args[0], env, Slot::Argument(output_slot), ctx));
    let size = args.get(1).map_or_else(
        || RustExpr::Literal("512".into()),
        |size| lower_expr_for_slot(size, env, Slot::Argument(
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
        ), ctx),
    );
    Some(propagate_result_projection(function_call_projection(
        RustExpr::path(["JavaGzipOutputStream", "new"]), vec![output, size],
    )))
}

pub(super) fn lower_level(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Call { receiver: Some(receiver), name, args, type_args, .. } = expression else {
        return None;
    };
    let [level] = args.as_slice() else { return None; };
    if name != "setLevel" || !type_args.is_empty()
        || !matches!(receiver.as_ref(), Expr::FieldAccess(base, name, _) if matches!(base.as_ref(), Expr::This) && name == "def")
    {
        return None;
    }
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    if !ctx.facts.native_gzip_bases.contains(owner, ctx.facts)
        || !ctx.source_emission.contains_exact_named_declaration(owner)
        || !crate::native_operation_backend::default_member(DEFLATER, "setLevel", 1,
            &[JavaType::Primitive(PrimitiveType::Int)], ctx.facts)
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let selected = [ctx.program, ctx.support_local_type_program].into_iter().any(|program| {
        let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return false; };
        let Ok(Some(call)) = scope.method_selection(owner, expression) else { return false; };
        let Ok(Some(field)) = scope.field_selection(owner, receiver) else { return false; };
        let call = call.original_selection();
        let field = field.original_selection();
        call.target_binary_owner() == DEFLATER
            && call.target_module() == "java.base" && call.target_origin() == "CLASS"
            && call.java_name() == "setLevel" && call.declared_erasure_descriptor() == "(I)V"
            && call.instantiated_descriptor() == "(I)V"
            && call.invocation_mode() == InvocationMode::Virtual && call.receiver_role() == ReceiverRole::Expression
            && field.context() == call.context() && field.name() == "def"
            && field.target_binary_owner() == DEFLATER_OUTPUT
            && field.target_module() == "java.base" && field.target_origin() == "CLASS"
            && field.declared_erasure_descriptor() == "Ljava/util/zip/Deflater;"
    });
    if !selected { return None; }
    let level = lower_expr_for_slot_with_refinements(level, env,
        Slot::Argument(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int))),
        ctx, refinements);
    let deflater = receiver_method_call_projection_exact(field_projection(this_expr(), "__java_super"), "deflater", vec![]);
    let call = receiver_method_call_projection_exact(deflater, "set_level", vec![level]);
    Some(apply_result_value_policy_from_ctx(call, ctx))
}

pub(super) fn source_items(owner: &str) -> Vec<String> {
    let mut items = vec![format!(r#"
impl {owner} {{
    pub fn write_int(&self, value: i32) -> Result<(), JavaException> {{ self.__java_super.write_int(value) }}
    pub fn write_byte_array(&self, bytes: Option<JavaOutputByteArray>) -> Result<(), JavaException> {{
        self.__java_super.write_java_array(bytes)
    }}
    pub fn write_byte_array_int_int(&self, bytes: Option<JavaOutputByteArray>, offset: i32, length: i32) -> Result<(), JavaException> {{
        self.__java_super.write_java_range(bytes, offset, length)
    }}
    pub fn flush(&self) -> Result<(), JavaException> {{ self.__java_super.flush() }}
    pub fn finish(&self) -> Result<(), JavaException> {{ self.__java_super.finish() }}
    pub fn close(&self) -> Result<(), JavaException> {{ self.__java_super.close() }}
}}
impl From<{owner}> for JavaGzipOutputStream {{
    fn from(value: {owner}) -> Self {{ value.__java_super }}
}}
impl From<{owner}> for OutputStream {{
    fn from(value: {owner}) -> Self {{ value.__java_super.into() }}
}}
"#)];
    for (handle, get) in [
        (format!("std::sync::Arc<std::sync::Mutex<{owner}>>"), "value.lock().unwrap()"),
        (format!("std::rc::Rc<std::cell::RefCell<{owner}>>"), "value.borrow()"),
    ] {
        items.push(format!(r#"
impl From<{handle}> for JavaGzipOutputStream {{
    fn from(value: {handle}) -> Self {{ {get}.__java_super.clone() }}
}}
impl From<{handle}> for OutputStream {{
    fn from(value: {handle}) -> Self {{ JavaGzipOutputStream::from(value).into() }}
}}
"#));
    }
    items
}
