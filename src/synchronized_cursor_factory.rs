use crate::{
    facts::FactSet,
    java_ir::{CallKind, Expr, JavaType, LambdaBody, Member, MethodDecl, Modifier, Program, Stmt, TypeDecl},
    original_java_authority::{ConstructorTargetOrigin, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin},
    original_string_type_binding::{MemberTypePosition, PreparedConstructorBodyScope, PreparedOriginalTypeReplay},
};

pub(crate) enum CursorFactory<'a> {
    Iterator { lambda: &'a Expr },
    Iterable { cursor_factory: &'a MethodDecl },
}

const ITERATOR: &str = "java.util.Iterator";
const ITERABLE: &str = "java.lang.Iterable";
const OPTIONAL: &str = "java.util.Optional";

pub(crate) fn select<'a>(
    program: &'a Program,
    owner: &TypeDecl,
    method: &'a MethodDecl,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> Option<CursorFactory<'a>> {
    let prepared = prepared?;
    let scope = prepared.constructor_body_scope(program).ok()??;
    match formal_owner(prepared, owner, method)? {
        ITERATOR => {
            let lambda = checked_iterator_factory(owner, method, facts, &scope)?;
            Some(CursorFactory::Iterator { lambda })
        }
        ITERABLE => {
            let [Stmt::Return(Some(call @ Expr::Call {
                args, resolved: Some(resolved), ..
            }))] = method.body.as_ref()?.statements.as_slice() else { return None };
            let [iterator] = args.as_slice() else { return None };
            if resolved.kind != CallKind::Static || !resolved.invocation_is_consistent()
                || !is_param_call(iterator, method)
            {
                return None;
            }
            stock_method(&scope, owner, iterator, ITERABLE, "iterator", "()Ljava/util/Iterator;", facts)?;
            let (target_owner, target) =
                crate::java_signature::resolved_source_method_decl(program, &owner.name, resolved)?;
            if target_owner != owner || formal_owner(prepared, target_owner, target)? != ITERATOR {
                return None;
            }
            let target_declaration = target.original_type_context.as_ref()?
                .named_declaration_at(target.span, "method_declaration")?;
            let selected = scope.method_selection(owner, call).ok()??;
            if selected.original_selection().target_source_declaration() != Some(target_declaration) {
                return None;
            }
            checked_iterator_factory(target_owner, target, facts, &scope)?;
            Some(CursorFactory::Iterable { cursor_factory: target })
        }
        _ => None,
    }
}

fn formal_owner(
    prepared: &PreparedOriginalTypeReplay,
    owner: &TypeDecl,
    method: &MethodDecl,
) -> Option<&'static str> {
    let [param] = method.params.as_slice() else { return None };
    if !method.modifiers.contains(&Modifier::Static) || !method.modifiers.contains(&Modifier::Public) {
        return None;
    }
    let JavaType::Named { args: formal_args, .. } = &param.ty else { return None };
    let JavaType::Named { args: result_args, .. } = &method.return_type else { return None };
    if formal_args.len() != 1 || formal_args != result_args {
        return None;
    }
    let namespace = prepared.namespace();
    let scope = prepared.member_type_transport_scope(namespace)?;
    let method_id = method.original_type_context.as_ref()?.named_declaration_at(method.span, "method_declaration")?;
    let owner_id = owner.source_names.as_ref()?.original_declaration.as_ref()?;
    let original_owner = crate::original_java_authority::source_declaration_sites(namespace)
        .into_iter().map(|site| site.owner()).find(|candidate|
            candidate.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(owner_id))?;
    let original_member = original_owner.members.iter().find(|member| {
        let Member::Method(found) = member else { return false; };
        found.original_type_context.as_ref().and_then(|context|
            context.named_declaration_at(found.span, "method_declaration")) == Some(method_id)
    })?;
    let Member::Method(original) = original_member else { return None };
    let OriginalJavaTypeSelection::Declared { binary_name, module, origin, .. } =
        scope.member_declaration_graph(original_owner, original_member, MemberTypePosition::MethodParameter(0), &original.params.first()?.ty)?
    else { return None };
    if module != "java.base" || *origin != OriginalSelectedTypeOrigin::Class {
        return None;
    }
    match binary_name.as_str() {
        ITERATOR => Some(ITERATOR),
        ITERABLE => Some(ITERABLE),
        _ => None,
    }
}

fn checked_iterator_factory<'a>(
    owner: &TypeDecl, method: &'a MethodDecl, facts: &FactSet, scope: &PreparedConstructorBodyScope<'_>,
) -> Option<&'a Expr> {
    let [
        Stmt::VarDecl { is_final: true, source_name, initializer: Some(birth), .. },
        Stmt::Return(Some(expression @ Expr::Lambda { params, body: LambdaBody::Block(lambda), .. })),
    ] = method.body.as_ref()?.statements.as_slice() else { return None };
    let [Stmt::LabeledBlock { label, body }] = lambda.statements.as_slice() else { return None };
    if label != crate::java_ir::SYNCHRONIZED_MONITOR_BLOCK || !params.is_empty() {
        return None;
    }
    let (monitor, body) = crate::java_ir::synchronized_monitor_block_parts(body);
    if !matches!(monitor, Expr::Var(name, _) if name == source_name)
        || !crate::native_operation_backend::default_owner("java.lang.Object", facts)
    {
        return None;
    }
    let selected = scope.new_selection_for_type(owner, birth).ok()??;
    let selected = selected.original_selection();
    if selected.target_binary_owner() != "java.lang.Object" || selected.target_module() != "java.base"
        || selected.target_origin() != ConstructorTargetOrigin::Class
        || selected.declared_erasure_descriptor() != "()V"
    {
        return None;
    }
    let [Stmt::Return(Some(Expr::Ternary { condition, then_expr, else_expr, .. }))] =
        body.statements.as_slice() else { return None };
    let Expr::Call { args, .. } = then_expr.as_ref() else { return None };
    let [next] = args.as_slice() else { return None };
    if !is_param_call(condition, method) || !is_param_call(next, method) {
        return None;
    }
    stock_method(scope, owner, condition, ITERATOR, "hasNext", "()Z", facts)?;
    stock_method(scope, owner, next, ITERATOR, "next", "()Ljava/lang/Object;", facts)?;
    stock_method(scope, owner, then_expr, OPTIONAL, "ofNullable", "(Ljava/lang/Object;)Ljava/util/Optional;", facts)?;
    stock_method(scope, owner, else_expr, OPTIONAL, "empty", "()Ljava/util/Optional;", facts)?;
    Some(expression)
}

fn is_param_call(expression: &Expr, method: &MethodDecl) -> bool {
    matches!(expression, Expr::Call { receiver: Some(receiver), args, .. }
        if args.is_empty() && matches!(receiver.as_ref(), Expr::Var(name, _)
            if name == &method.params[0].name || name == &method.params[0].source_name))
}

fn stock_method(
    scope: &PreparedConstructorBodyScope<'_>, owner: &TypeDecl, expression: &Expr,
    binary: &str, name: &str, descriptor: &str, facts: &FactSet,
) -> Option<()> {
    let Expr::Call { args, resolved, .. } = expression else { return None };
    let actuals = resolved.as_ref().map(|call| call.arg_target_types.as_slice()).unwrap_or_default();
    if !crate::native_operation_backend::default_owner(binary, facts)
        || !crate::native_operation_backend::default_member(binary, name, args.len(), actuals, facts)
    {
        return None;
    }
    let selected = scope.method_selection(owner, expression).ok()??;
    let selected = selected.original_selection();
    (selected.target_binary_owner() == binary && selected.target_module() == "java.base"
        && selected.target_origin() == "CLASS" && selected.java_name() == name
        && selected.declared_erasure_descriptor() == descriptor).then_some(())
}
