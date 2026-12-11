use super::*;
use crate::original_java_authority::{
    InvocationMode, OriginalDeclarationId, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin,
    ReceiverRole,
};
use crate::runtime_support::{RuntimeNeed, RuntimeNeeds};

const COMPARATOR: &str = "java.util.Comparator";

/// Keep the original callback domain when entering a checked TreeMap.
/// A Comparator<C> variable may carry an unchecked assignment.
pub(super) fn lower(
    expression: &Expr,
    env: &ShapeEnv,
    target: &RustSlotShape,
    ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm()
        || target.ownership != OwnershipShape::Owned
        || target.native_allocation.sync()
        || !matches!(target.view, ViewShape::CheckedTreeComparator(_))
    {
        return None;
    }
    let JavaType::Named { name, args } = crate::types::without_nullable(&target.java_ty) else {
        return None;
    };
    if name != COMPARATOR || !matches!(args.as_slice(), [JavaType::Nullable(_)]) {
        return None;
    }
    if let Some(reverse) = stock_factory(expression, ctx) {
        let comparator = function_call_projection(
            RustExpr::path(["java_tree_stock_comparator"]),
            vec![
                RustExpr::Literal(reverse.to_string()),
                RustExpr::raw_leaf("|key| java_retain_source_capture_field(key)"),
            ],
        );
        return Some(finish(
            comparator,
            target,
            RuntimeNeeds::one(RuntimeNeed::NativeCheckedTreeMap),
        ));
    }
    if let Expr::Var(binding, _) = expression
        && let Some(method) = lexical_method_identity(ctx)
        && env.is_projected_comparator_local(binding, &method)
    {
        let source = env.local_shape(binding)?.clone();
        if source.optional_element_type().is_some() || source.native_allocation.sync() {
            return None;
        }
        let value = lower_expr_with_refinements(expression, env, ctx, &ExprRefinements::default());
        let value = apply_clone_projection(force_shared_borrow_projection(value));
        let result = function_call_projection(
            RustExpr::path(["java_tree_retype_projected_comparator"]),
            vec![
                value,
                RustExpr::raw_leaf("|key| java_retain_source_capture_field(key)"),
            ],
        );
        return Some(finish(
            result,
            target,
            RuntimeNeeds::one(RuntimeNeed::NativeCheckedTreeMap),
        ));
    }

    let Expr::Cast { expr: producer, .. } = expression else {
        return None;
    };
    if !matches!(producer.as_ref(), Expr::Lambda { .. }) {
        return None;
    }
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let original = ctx.prepared_original_types?;
    let selected = [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .find_map(|program| {
            original
                .constructor_body_scope(program)
                .ok()
                .flatten()?
                .written_type_operation_target(owner, expression)
        })?;
    let (comparator, checked_argument, _, needs) =
        lower_producer(producer, &selected, None, env, ctx)?;
    let result = function_call_projection(
        RustExpr::path(["java_tree_retype_comparator"]),
        vec![
            comparator,
            checked_argument,
            RustExpr::raw_leaf("|key| java_retain_source_capture_field(key)"),
        ],
    );
    Some(finish(result, target, needs))
}

pub(super) fn lower_local(
    statement: &Stmt,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<(RustExpr, RustSlotShape, BindingId)> {
    let Stmt::VarDecl {
        is_final: true,
        ty,
        source_name,
        name,
        initializer: Some(initializer),
        binding: Some(binding),
        ..
    } = statement
    else {
        return None;
    };
    if ctx.representations.world_plan().is_jvm()
        || !java_type_is_comparator(ty)
        || binding.kind() != crate::binding_id::BindingKind::Local
    {
        return None;
    }
    let producer = match initializer {
        Expr::Lambda { .. } => initializer,
        Expr::Cast { expr, .. } if matches!(expr.as_ref(), Expr::Lambda { .. }) => expr.as_ref(),
        _ => return None,
    };
    let (method, owner) = lexical_method(ctx)?;
    let original = ctx.prepared_original_types?;
    let types = original.member_type_transport_scope(original.namespace())?;
    let selected = [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .find_map(|program| {
            let scope = original.constructor_body_scope(program).ok().flatten()?;
            let selected = types.local_declaration_graph(&scope, owner, method, statement)?;
            if matches!(initializer, Expr::Cast { .. })
                && scope
                    .written_type_operation_target(owner, initializer)
                    .as_ref()
                    != Some(selected)
            {
                return None;
            }
            demanded_by_checked_constructor(
                &scope,
                owner,
                method,
                statement,
                source_name,
                name,
                ctx,
            )
            .then_some(selected)
        })?;
    let (comparator, checked_argument, shape, needs) =
        lower_producer(producer, selected, Some(ty), env, ctx)?;
    let projected = function_call_projection(
        RustExpr::path(["java_tree_comparator_with_erased_projection"]),
        vec![comparator, checked_argument],
    );
    Some((needs.preserve(projected), shape, binding.clone()))
}

fn lexical_method<'a>(ctx: LowerCtx<'a>) -> Option<(&'a MethodDecl, &'a TypeDecl)> {
    let owner = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    Some((
        ctx.current_method_decl?,
        find_context_type_decl_by_erased_name(ctx, owner)?,
    ))
}

fn lexical_method_identity(ctx: LowerCtx<'_>) -> Option<OriginalDeclarationId> {
    let (method, _) = lexical_method(ctx)?;
    method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")
        .cloned()
}

pub(super) fn mark_local(binding: &BindingId, env: &mut ShapeEnv, ctx: LowerCtx<'_>) {
    if let Some(method) = lexical_method_identity(ctx) {
        env.mark_projected_comparator_local(binding, &method);
    }
}

fn demanded_by_checked_constructor(
    scope: &crate::original_string_type_binding::PreparedConstructorBodyScope<'_>,
    owner: &TypeDecl,
    method: &MethodDecl,
    declaration: &Stmt,
    source_name: &str,
    name: &str,
    ctx: LowerCtx<'_>,
) -> bool {
    let Some(body) = &method.body else {
        return false;
    };
    let Some(index) = body.statements.iter().position(|stmt| stmt == declaration) else {
        return false;
    };
    // These are direct later statements of the same Java block. A second
    // declaration of this name cannot be introduced within this lexical scope.
    body.statements[index + 1..].iter().any(|statement| {
        let expression = match statement {
            Stmt::VarDecl { initializer: Some(expression), .. }
            | Stmt::Return(Some(expression)) | Stmt::Expr(expression) => expression,
            _ => return false,
        };
        let Expr::New { args, .. } = expression else { return false; };
        let [Expr::Var(use_name, _)] = args.as_slice() else { return false; };
        if use_name != source_name && use_name != name {
            return false;
        }
        let Some(selected) = scope.new_selection_for_type(owner, expression).ok().flatten() else {
            return false;
        };
        let selected = selected.original_selection();
        let Some(target_id) = selected.target_source_declaration() else { return false; };
        let Some(target_owner_id) = selected.target_source_owner() else { return false; };
        let mut owners = crate::original_java_authority::source_declaration_sites(scope.current_program())
            .into_iter().map(|site| site.owner()).filter(|candidate|
                candidate.source_names.as_ref().and_then(|names| names.original_declaration.as_ref())
                    == Some(target_owner_id));
        let Some(target_owner) = owners.next() else { return false; };
        if owners.next().is_some() {
            return false;
        }
        if !ctx.source_emission.contains_declaration(target_owner) {
            return false;
        }
        target_owner.members.iter().any(|member| {
            let Member::Constructor(ctor) = member else { return false; };
            if crate::original_string_type_binding::named_executable_context(member)
                != Some(crate::original_java_authority::OriginalExecutableContext::NamedCallable(target_id.clone()))
            {
                return false;
            }
            ctx.signatures.constructor_signature(target_owner, ctor)
                .is_some_and(|signature| matches!(signature.params(),
                    [parameter] if matches!(parameter.shape().view, ViewShape::CheckedTreeComparator(_))))
        })
    })
}

fn lower_producer(
    producer: &Expr,
    selected: &OriginalJavaTypeSelection,
    nominal: Option<&JavaType>,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<(RustExpr, RustExpr, RustSlotShape, RuntimeNeeds)> {
    let OriginalJavaTypeSelection::Declared {
        binary_name,
        module,
        origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None,
        arguments,
    } = selected
    else {
        return None;
    };
    let [selected_child] = arguments.as_slice() else {
        return None;
    };
    if binary_name != COMPARATOR || module != "java.base" {
        return None;
    }
    let (child, argument) = argument_bridge(selected_child, ctx)?;
    let object_argument = matches!(argument, ArgumentBridge::Object);
    let mut source = RustSlotShape::for_storage(comparator_of(child));
    if let Some(nominal) = nominal {
        source.retain_nominal_java_type(nominal);
    }
    if object_argument {
        source.erased_reference_storage.require_canonical_at(&[0]);
    }

    let selected = native_callback_inputs::SelectedCallbackInputs::retained(&source, env, ctx)?;
    let [left, right] = selected.inputs(&source, env, ctx)? else {
        return None;
    };
    let input = render(left, ctx);
    if render(right, ctx) != input || render(&source, ctx) != format!("Comparator<{input}>") {
        return None;
    }
    let physical = format!("Comparator<{input}>");
    let mut needs = RuntimeNeeds::one(RuntimeNeed::NativeCheckedTreeMap);
    let checked_argument: String = match (argument, physical.as_str()) {
        (ArgumentBridge::Object, "Comparator<Option<JavaErasedValue>>") => {
            "java_tree_comparator_object_argument".into()
        }
        (ArgumentBridge::Object, "Comparator<Option<Box<dyn std::any::Any>>>") => {
            "java_tree_comparator_legacy_object_argument".into()
        }
        (ArgumentBridge::String, "Comparator<Option<JavaString>>") => {
            "java_tree_comparator_reference_argument::<JavaString>".into()
        }
        (ArgumentBridge::CharSequence, "Comparator<Option<JavaLocalCharSequence>>") => {
            needs.extend(&RuntimeNeeds::one(RuntimeNeed::ErasedSequenceFactories));
            "|header| java_erased_sequence_cast_result(header.map(|value| value as &dyn std::any::Any))".into()
        }
        (ArgumentBridge::ClosedSource(runtime), rendered)
            if rendered == format!("Comparator<Option<{runtime}>>") =>
        {
            format!("java_tree_comparator_reference_argument::<{runtime}>")
        }
        _ => return None,
    };
    let qualified = if object_argument {
        qualify_object_lambda_parameters(producer, ctx)
    } else {
        None
    };
    let comparator = lower_functional_slot_lambda(
        qualified.as_ref().unwrap_or(producer),
        env,
        &Slot::Assignment(source.clone()),
        ctx,
    )?;
    Some((
        comparator,
        RustExpr::raw_leaf(checked_argument),
        source,
        needs,
    ))
}

fn qualify_object_lambda_parameters(producer: &Expr, ctx: LowerCtx<'_>) -> Option<Expr> {
    let Expr::Lambda { origin, params, body } = producer else {
        return None;
    };
    let native_object = |param: &LambdaParam| {
        param.ty.as_ref().is_some_and(|ty| {
            matches!(ty, JavaType::Named { name, args } if name == "Object" && args.is_empty())
                && native_object_erasure_uses_default_backend(ty, ctx)
                && !java_type_is_in_scope_type_parameter(ty, ctx)
        })
    };
    if !params.iter().any(native_object) {
        return None;
    }
    // The attributed Comparator<Object> target proves that the written
    // parameter names denote its Object domain. Keep the original binders.
    let mut params = params.clone();
    for param in &mut params {
        if native_object(param) {
            param.ty = Some(crate::parser::parse_type("java.lang.Object"));
        }
    }
    Some(Expr::Lambda { origin: origin.clone(), params, body: body.clone() })
}

fn finish(result: RustExpr, target: &RustSlotShape, needs: RuntimeNeeds) -> RustExpr {
    let result = if target.optional_element_type().is_some() {
        option_some_projection(result)
    } else {
        result
    };
    needs.preserve(RustExpr::shaped_as(
        RustExprShape::SlotAdapted,
        Some(target.clone()),
        result,
    ))
}

fn stock_factory(expression: &Expr, ctx: LowerCtx<'_>) -> Option<bool> {
    let Expr::Call { args, .. } = expression else {
        return None;
    };
    if !args.is_empty() || !crate::native_operation_backend::default_owner(COMPARATOR, ctx.facts) {
        return None;
    }
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let original = ctx.prepared_original_types?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = original.constructor_body_scope(program).ok().flatten() else {
            continue;
        };
        let Some(selection) = scope.method_selection(owner, expression).ok().flatten() else {
            continue;
        };
        let selection = selection.original_selection();
        let method = selection.java_name();
        const RESULT: &str = "Ljava/util/Comparator;";
        const DESCRIPTOR: &str = "()Ljava/util/Comparator;";
        if selection.target_binary_owner() != COMPARATOR
            || selection.target_module() != "java.base"
            || selection.target_origin() != "CLASS"
            || selection.invocation_mode() != InvocationMode::Static
            || !matches!(
                selection.receiver_role(),
                ReceiverRole::Type | ReceiverRole::None
            )
            || selection.declared_erasure_descriptor() != DESCRIPTOR
            || selection.instantiated_descriptor() != DESCRIPTOR
            || selection.invocation_result_descriptor() != RESULT
            || !selection.argument_descriptors().is_empty()
            || selection.declared_varargs()
            || !selection.modifiers().iter().any(|flag| flag == "PUBLIC")
            || !crate::native_operation_backend::default_member(
                COMPARATOR,
                method,
                0,
                &[],
                ctx.facts,
            )
        {
            return None;
        }
        return match method {
            "naturalOrder" => Some(false),
            "reverseOrder" => Some(true),
            _ => None,
        };
    }
    None
}

enum ArgumentBridge {
    Object,
    String,
    CharSequence,
    ClosedSource(String),
}

fn argument_bridge(
    child: &OriginalJavaTypeSelection,
    ctx: LowerCtx<'_>,
) -> Option<(JavaType, ArgumentBridge)> {
    let OriginalJavaTypeSelection::Declared {
        binary_name,
        module,
        origin,
        enclosing: None,
        arguments,
    } = child
    else {
        return None;
    };
    if !arguments.is_empty() {
        return None;
    }
    let named = |name: &str| JavaType::Named {
        name: name.into(),
        args: Vec::new(),
    };
    if *origin == OriginalSelectedTypeOrigin::Class && module == "java.base" {
        if !crate::native_operation_backend::default_owner(binary_name, ctx.facts) {
            return None;
        }
        return match binary_name.as_str() {
            "java.lang.Object" => Some((named(binary_name), ArgumentBridge::Object)),
            "java.lang.String" => Some((JavaType::String, ArgumentBridge::String)),
            "java.lang.CharSequence" => Some((named(binary_name), ArgumentBridge::CharSequence)),
            _ => None,
        };
    }
    if *origin != OriginalSelectedTypeOrigin::Source {
        return None;
    }
    let declaration = ctx.representations.current_source_declaration_in_program(
        binary_name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    if declaration.kind != TypeKind::Class
        || !declaration.modifiers.contains(&Modifier::Final)
        || !declaration.type_params.is_empty()
    {
        return None;
    }
    let child = named(&declaration.name);
    if java_type_is_source_hierarchy_carrier(&child, ctx.representations) {
        return None;
    }
    let placement = crate::storage_strategy::effective_storage_placement(
        ctx.facts.storage_placement_for(&declaration.name),
        ctx.representations.storage_placement_for(&declaration.name),
    );
    if !placement.shared() || !placement.is_implemented() {
        return None;
    }
    let runtime = render(&RustSlotShape::for_storage(child.clone()), ctx);
    Some((child, ArgumentBridge::ClosedSource(runtime)))
}

fn comparator_of(child: JavaType) -> JavaType {
    JavaType::Named {
        name: COMPARATOR.into(),
        args: vec![crate::types::nullable_java_type(child)],
    }
}

fn render(shape: &RustSlotShape, ctx: LowerCtx<'_>) -> String {
    crate::emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        shape,
        ctx.facts,
        ctx.representations,
    ))
}
