//! Join selected current constructor bodies to the same state operation used
//! by effect planning. Checked completion is consumed before tags/conversions.
use super::*;
use crate::native_throwable_constructor_operation::{self as operation,
    NativeThrowableConstructorStateOperation, NativeThrowableConstructorStateSelection};
use crate::original_java_authority::{ConstructorEdgeKind, OriginalExecutableContext};

fn matches_emitting_frame(context:&OriginalExecutableContext,expr:&Expr,owner:&TypeDecl,ctx:LowerCtx<'_>)->bool {
    if let Some((emitting_owner,field))=ctx.current_field_initializer {
        let same_field=owner.members.iter().any(|member|matches!(member,Member::Field(actual)
            if actual==field && match (&actual.initializer,&field.initializer) {
                (Some(a),Some(b))=>crate::original_java_authority::exact_expr_image(a,b),
                (None,None)=>true,_=>false,
            }));
        return same_field && current_field_initializer_origin_is_valid(emitting_owner,field,ctx)
            && matches!(context,OriginalExecutableContext::FieldInitializer {field:selected,..}
                if field.original_type_use.as_ref().map(|origin|origin.declaration())==Some(selected));
    }
    if matches!(context, OriginalExecutableContext::InitializerBlock { is_static: true, .. }) {
        return native_static_initializer_expr_context(expr, ctx).as_ref() == Some(context);
    }
    if let Some(initializer)=ctx.current_initializer_type_scope {
        if initializer.proof.is_none(){return false;}
        let OriginalExecutableContext::InitializerBlock {owner,span,is_static:false,..}=context else{return false;};
        let actual=initializer.owner.members.iter().any(|member|matches!(member,
            Member::InstanceInitializer(current)
            if std::ptr::eq(current.analysis_frame(),initializer.frame)
                && current.original_initializer.as_ref().is_some_and(|id|
                    id.named_owner()==Some(owner) && id.original_byte_range().start==span.start()
                        && id.original_byte_range().end==span.end())));
        if !actual{return false;}
        let mut occurrences=0;
        if let Some(body)=&initializer.frame.body {
            crate::semantic_analysis::walk_block_exprs(body,&mut|candidate|
                if crate::original_java_authority::exact_expr_image(candidate,expr){occurrences+=1;});
        }
        return occurrences==1;
    }
    let method=ctx.current_method_decl.and_then(|method|method.original_type_context.as_ref()
        .and_then(|index|index.named_declaration_at(method.span,"method_declaration")));
    let constructor=ctx.current_constructor_decl.and_then(|constructor|constructor.original_type_context.as_ref()
        .and_then(|index|index.named_declaration_at(constructor.span,"constructor_declaration")));
    let body_matches=|left:&Option<Block>,right:&Option<Block>|match(left,right){
        (Some(left),Some(right))=>crate::original_java_authority::exact_block_image(left,right),
        (None,None)=>true,_=>false,
    };
    let direct_member=ctx.current_method_decl.is_some_and(|emitting|owner.members.iter().any(|member|
        matches!(member,Member::Method(actual) if actual==emitting && body_matches(&actual.body,&emitting.body))))
        ||ctx.current_constructor_decl.is_some_and(|emitting|owner.members.iter().any(|member|
            matches!(member,Member::Constructor(actual) if actual==emitting && body_matches(&actual.body,&emitting.body))));
    let inherited_member = ctx.lowering_inherited_method_body
        && ctx.current_inherited_method_decl.is_some_and(|declaration| {
            // Inherited emission specializes the callable's types. Join its
            // unchanged constructor site to the original declaring method
            // used to produce that frame.
            if !owner.members.iter().any(|member| matches!(member,
                Member::Method(actual) if actual == declaration
                    && body_matches(&actual.body, &declaration.body)))
            {
                return false;
            }
            let Some(body) = ctx.current_method_decl.and_then(|method| method.body.as_ref()) else {
                return false;
            };
            let mut occurrences = 0;
            crate::semantic_analysis::walk_block_exprs(body, &mut |candidate| {
                if crate::original_java_authority::exact_expr_image(candidate, expr) {
                    occurrences += 1;
                }
            });
            occurrences == 1
        });
    (direct_member || inherited_member) && matches!(context,OriginalExecutableContext::NamedCallable(actual)
        if method.or(constructor)==Some(actual))
}

fn with_new_operation<R>(
    expr: &Expr,
    ctx: LowerCtx<'_>,
    emit: impl FnOnce(&NativeThrowableConstructorStateOperation<'_>) -> R,
) -> Result<Option<R>, String> {
    with_new_operation_and_string_detail(expr, ctx, None, emit)
}

fn with_new_operation_and_string_detail<R>(expr: &Expr, ctx: LowerCtx<'_>,
    string_detail: Option<crate::native_jdk_string::NativeJdkStringOwner>,
    emit: impl FnOnce(&NativeThrowableConstructorStateOperation<'_>) -> R,
) -> Result<Option<R>, String> {
    let Some(prepared) = ctx.prepared_original_types else { return Ok(None); };
    if prepared.constructor_selections().is_none() { return Ok(None); }
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str()).or(ctx.current_type);
    let mut scoped=false;
    let mut owned=false;
    // The primary emitting program may have a genuine resolver publication
    // even when a support program adds compiler-derived local capture roots.
    // Each alternative independently proves the complete body and exact site;
    // catalogue/environment errors and selected backend refusals never retry.
    for program in [ctx.program,ctx.support_local_type_program] {
        let Some(scope)=prepared.constructor_body_scope(program)? else{continue;};
        scoped=true;
        let selected = if let Some((creation, method)) = ctx.current_anonymous_constructor_method {
            if !ctx.current_method_decl.is_some_and(|current| std::ptr::eq(current, method)) {
                return Err("native Throwable constructor site belongs to a different emitting executable".into());
            }
            owned = true;
            let Some(selected) = scope.new_selection_for_anonymous_method(creation, method, expr)? else { continue; };
            selected
        } else {
            let Some(owner)=lexical.and_then(|name|find_context_type_by_key(scope.current_program(),name)) else{continue;};
            owned=true;
            let Some(selected)=scope.new_selection_for_type(owner,expr)? else{continue;};
            if !matches_emitting_frame(selected.original_selection().context(),expr,owner,ctx){
                return Err("native Throwable constructor site belongs to a different emitting executable".into());
            }
            selected
        };
        let selected_operation = if let Some(owner) = string_detail {
            operation::select_string_assertion_detail(&selected, ctx.facts, ctx.representations.world_plan(), owner)
        } else { operation::select(&selected, ctx.facts, ctx.representations.world_plan()) };
        return match selected_operation {
            NativeThrowableConstructorStateSelection::Operation(plan) => Ok(Some(emit(&plan))),
            NativeThrowableConstructorStateSelection::NeedsRepair(reason) => Err(format!(
                "native Throwable constructor requires implementation repair: {reason:?}")),
            NativeThrowableConstructorStateSelection::NotSelected => {
                if operation::native_owner(selected.original_selection().target_binary_owner()).is_some()
                    || selected.original_selection().declared_erasure_descriptor() == "(Ljava/lang/Throwable;)V" {
                    Err("selected Throwable constructor has no current native backend state contract".into())
                } else { Ok(None) }
            }
        };
    }
    let reason=if !scoped {"native Throwable constructor requires the current owned program body"}
        else if !owned {"native Throwable constructor has no current lexical source owner"}
        else {"native Throwable constructor operands do not match their current owned body; replay requires a controlled substitution receipt"};
    Err(reason.into())
}

fn complete(value: RustExpr, plan: &NativeThrowableConstructorStateOperation<'_>) -> RustExpr {
    if plan.requires_virtual_cause_text() {
        RustExpr::shaped(RustExprShape::ResultPropagated, RustExpr::Try(Box::new(value)))
    } else { value }
}

fn assertion_string_operand(
    expr: &Expr,
    args: &[Expr],
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<crate::native_jdk_string::NativeJdkStringOwner> {
    let Expr::New { args: current, .. } = expr else {
        return None;
    };
    if args.len() != 1
        || current.len() != 1
        || !crate::original_java_authority::exact_expr_image(&args[0], &current[0])
    {
        return None;
    }
    // An Object upcast may retain a physical String header for other
    // purposes, but it does not supply this bounded static operand proof.
    let declared = crate::types::infer_expr_type(&args[0], env.type_env());
    crate::native_jdk_string::owner(crate::types::without_nullable(&declared),
        &crate::effective_facts::EffectiveFacts::new(ctx.facts))
        .or_else(|| native_string_value_of::aggregate(&args[0],env,ctx).and_then(|join|join.native_string_owner()))?;
    let actual = physical_call_value_shape(&args[0], env, ctx);
    // This checks the actual immutable header, its required/nullable/borrowed
    // shell, preserved nominal identity and current lexical/default provider.
    native_string_value_of::transport(&actual, env, ctx)?;
    crate::native_jdk_string::slot_owner(
        &actual,
        &crate::effective_facts::EffectiveFacts::new(ctx.facts),
    )
}

pub(super) fn lower_new(
    expr: &Expr,
    _class_name: &str,
    args: &[Expr],
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    const STOCK_REMOVE: &str = "java.lang.UnsupportedOperationException";
    if args.is_empty()
        && let Some(method) = ctx.current_method_decl
        && let Some(owner) = ctx.current_type.and_then(|owner| find_preferred_emitted_context_type_by_key(ctx, owner))
        && let Some(origin) = owner.compiler_anonymous_origin.as_ref()
        && ctx.prepared_original_types.is_some_and(|prepared| prepared.contains_current_anonymous_type(owner))
        && crate::native_operation_backend::default_owner(STOCK_REMOVE, ctx.facts)
        && crate::native_operation_backend::default_member(STOCK_REMOVE, "new", 0, &[], ctx.facts)
        && origin.stocks_retained_iterator_remove(method, expr)
    {
        return Some(lower_platform_exception_constructor_with_state(
            STOCK_REMOVE, args, env, ctx, refinements, None,
        ));
    }
    let string_detail = assertion_string_operand(expr, args, env, ctx);
    match with_new_operation_and_string_detail(expr, ctx, string_detail, |plan| {
        if plan.role() == operation::ConstructorStateRole::AssertionStringDetailOpenCause {
            // String.valueOf(Object) on a final String preserves its header;
            // a null String produces the interned literal, not a null message.
            let Some(message) = native_string_value_of::lower(&args[0], env, ctx, refinements)
            else {
                return crate::unsupported::compile_error_expr(
                    "selected AssertionError String detail lost its physical native String header",
                );
            };
            return function_call_projection(
                RustExpr::path(["JavaException", "from_open_cause_constructor"]),
                vec![
                    rust_string_literal_projection("java.lang.AssertionError"),
                    option_some_projection(message),
                ],
            );
        }
        complete(
            lower_platform_exception_constructor_with_state(
                plan.native_owner(),
                args,
                env,
                ctx,
                refinements,
                Some(plan.role()),
            ),
            plan,
        )
    }) {
        Ok(value) => value,
        Err(reason) => Some(crate::unsupported::compile_error_expr(&reason)),
    }
}

pub(super) fn new_requires_checked_text(expr: &Expr, ctx: LowerCtx<'_>) -> Option<bool> {
    with_new_operation(expr, ctx, |plan| plan.requires_virtual_cause_text()).ok().flatten()
}

pub(super) fn lower_super(_class_name: &str, args: &[Expr], env: &ShapeEnv,
    ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let prepared = ctx.prepared_original_types?;
    let ctor = ctx.current_constructor_decl?;
    let index = ctor.original_type_context.as_ref()?;
    let caller = index.named_declaration_at(ctor.span, "constructor_declaration")?;
    let query = || -> Result<Option<RustExpr>, String> {
        if prepared.constructor_selections().is_none() { return Ok(None); }
        let scope = prepared.constructor_body_scope(ctx.support_local_type_program)?
            .ok_or("native Throwable superclass construction requires the current owned program body")?;
        let kind = if matches!(ctor.body.as_ref().and_then(|body| body.statements.first()),
            Some(Stmt::ConstructorInvocation { kind: crate::java_ir::ConstructorInvocationKind::Super, .. })) {
            ConstructorEdgeKind::Super
        } else { ConstructorEdgeKind::ImplicitSuper };
        let Some(selected) = scope.chain_selection(caller, ctor, kind)? else {
            return Err("native Throwable constructor chain does not match its current original constructor declaration".into());
        };
        match operation::select(&selected, ctx.facts, ctx.representations.world_plan()) {
            NativeThrowableConstructorStateSelection::Operation(plan) => Ok(Some(complete(
                lower_platform_exception_constructor_with_state(plan.native_owner(), args, env, ctx, refinements, Some(plan.role())), &plan,
            ))),
            NativeThrowableConstructorStateSelection::NeedsRepair(reason) => Err(format!(
                "native Throwable superclass constructor requires implementation repair: {reason:?}")),
            NativeThrowableConstructorStateSelection::NotSelected => {
                if operation::native_owner(selected.original_selection().target_binary_owner()).is_some()
                    || selected.original_selection().declared_erasure_descriptor() == "(Ljava/lang/Throwable;)V" {
                    Err("selected Throwable superclass constructor has no current native backend state contract".into())
                } else { Ok(None) }
            }
        }
    };
    match query() {
        Ok(value) => value,
        Err(reason) => Some(crate::unsupported::compile_error_expr(&reason)),
    }
}

#[cfg(test)]
#[path = "lower_native_throwable_emitting_program_contracts.rs"]
mod emitting_program_contracts;

#[cfg(test)]
#[path = "lower_native_assertion_string_detail_contracts.rs"]
mod assertion_string_detail_contracts;
