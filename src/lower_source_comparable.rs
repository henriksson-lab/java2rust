//! Draft preparation for a retained, translated Comparable<C> owner.
use super::*;
use crate::instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType};
use crate::original_java_authority::{OriginalHierarchyRelation, OriginalHierarchySelectedOwner};

pub(super) fn lower_raw_call(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let raw = &ctx.facts.native_generic_field_comparable;
    let selected = match raw.raw_call(expr, ctx.facts) {
        Some(selected) => selected,
        None => {
            crate::native_generic_field_comparable::raw_operands(expr, ctx.facts)?;
            return Some(crate::unsupported::compile_error_expr(
                "raw Comparable call requires its authenticated bootstrap cast and interface invocation",
            ));
        }
    };
    let (left, right) = selected.operands(expr, ctx.facts)?;
    let explicit_cast = selected.direct_formal().is_none();
    if explicit_cast {
        let Expr::Call { receiver: Some(cast), .. } = expr else { return None; };
        let Expr::Cast { origin, .. } = cast.as_ref() else { return None; };
        if source_interface_checked_cast::current_cast_site(origin, ctx).is_none() {
            return Some(crate::unsupported::compile_error_expr(
                "raw Comparable cast is outside its original context",
            ));
        }
    }
    let object = JavaType::Named { name: "java.lang.Object".into(), args: vec![] };
    if !native_object_erasure_uses_default_backend(&object, ctx) {
        return Some(crate::unsupported::compile_error_expr(
            "raw Comparable call requires the native retained Object carrier",
        ));
    }
    let mut slot = RustSlotShape::for_storage(crate::types::nullable_java_type(object));
    slot.erased_reference_storage.require_canonical_at(&[]);
    let retain = |operand| {
        let value = lower_expr_for_slot_with_refinements(
            operand, env, Slot::Argument(slot.clone()), ctx, refinements,
        );
        let value = apply_result_propagation_policy_from_ctx(value, operand, env, ctx);
        if matches!(value.unshaped(), RustExpr::Var(_)) {
            // Evaluation retains a reference without consuming the binding.
            // A loop may compare it again and Java can still store that alias.
            apply_clone_projection(value)
        } else {
            value
        }
    };
    let receiver = env.fresh_local_name("__java_raw_comparable_receiver");
    let argument = env.fresh_local_name("__java_raw_comparable_argument");
    let as_ref = |expr| receiver_method_call_projection_exact(expr, "as_ref", vec![]);
    let receiver_value = if explicit_cast {
        retain(left)
    } else {
        RustExpr::Var(receiver.clone())
    };
    let prepare = apply_result_value_policy_from_ctx(function_call_projection(
        RustExpr::path(["java_prepare_natural_order_receiver"]), vec![as_ref(receiver_value)],
    ), ctx);
    let invoke = apply_result_value_policy_from_ctx(function_call_projection(
        RustExpr::path(["java_invoke_prepared_comparable"]),
        vec![force_shared_borrow_projection(RustExpr::Var(receiver.clone())),
            as_ref(RustExpr::Var(argument.clone()))],
    ), ctx);
    let argument = ordered_assignment_let_stmt(&argument, retain(right));
    let prepare = ordered_assignment_let_stmt(&receiver, prepare);
    let stmts = if explicit_cast {
        vec![prepare, argument]
    } else {
        // Java stages the receiver value, completes the argument expression,
        // and only then invokes through the statically selected interface.
        vec![ordered_assignment_let_stmt(&receiver, retain(left)), argument, prepare]
    };
    let block = RustExpr::Block { stmts, tail: Some(Box::new(invoke)) };
    let completion = match ctx.result_propagation_mode {
        ResultPropagationMode::Propagate => RustExprShape::ResultPropagated,
        ResultPropagationMode::UncaughtPanic => RustExprShape::ResultPanicRecovered,
    };
    Some(crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeCheckedComparable)
        .preserve(RustExpr::shaped(completion, block)))
}

pub(super) fn lower_inherited_field_call(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() { return None; }
    let call = ctx.facts.native_generic_field_comparable.call(expr, ctx.facts)?;
    Some(lower_selected_field_call(expr, call, env, ctx, refinements).unwrap_or_else(|| {
        crate::unsupported::compile_error_expr("selected Comparable call requires its retained inherited field references")
    }))
}

fn lower_selected_field_call(
    expr: &Expr,
    selected: &crate::native_generic_field_comparable::Call,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Call { args, .. } = expr else { return None; };
    let [Expr::FieldAccess(qualifier, _, _)] = args.as_slice() else { return None; };
    let current = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let program = ctx.support_local_type_program;
    let owner = crate::original_java_authority::source_declaration_sites(program).into_iter()
        .map(|site| site.owner()).find(|owner| owner.source_names.as_ref() == Some(&selected.parent))?;
    let field = owner.members.iter().find_map(|member| {
        let Member::Field(field) = member else { return None; };
        (field.original_type_use.as_ref()?.declaration() == &selected.field).then_some(field)
    })?;
    if ctx.signatures.field_shape_for_declared_field(owner, field)?.optional_element_type().is_none() {
        return None;
    }
    let field = source_class_views::physical_field_name(owner, field, current, ctx)?;
    let placement = source_shared_storage_placement(&current.name, ctx);
    if placement.sync() { return None; }
    let left = match ctx.current_self_handle {
        Some(handle) => source_class_views::capture_field_read(placement, handle, &field),
        None => format!("self.{field}.as_ref().map(|value| java_retain_source_capture_field(value))"),
    };
    let receiver = env.fresh_local_name("__java_comparable_receiver");
    let argument = env.fresh_local_name("__java_comparable_argument");
    let mut operands = Vec::new();
    let right = if let Some(bridge) = ctx.generic_comparison_reader {
        let index = bridge
            .fields
            .iter()
            .position(|field| field == &selected.field)?;
        apply_result_value_policy_from_ctx(
            function_call_projection(
                RustExpr::Var(RIGHT_READER.into()),
                vec![RustExpr::Literal(format!("{index}usize"))],
            ),
            ctx,
        )
    } else {
        let qualifier_shape = physical_call_value_shape(qualifier, env, ctx);
        let qualifier_value = lower_expr_with_refinements(qualifier, env, ctx, refinements);
        let qualifier_value =
            apply_result_propagation_policy_from_ctx(qualifier_value, qualifier, env, ctx);
        let original_owner = env.fresh_local_name("__java_comparable_argument_owner");
        let qualifier = RustExpr::Var(original_owner.clone());
        let qualifier = if qualifier_shape.optional_element_type().is_some() {
            unwrap_required_java_value(
                receiver_method_call_projection_exact(qualifier, "as_ref", vec![]),
                ctx,
            )
        } else {
            qualifier
        };
        let field_loan = if placement.interior_mutable() {
            receiver_method_call_projection_exact(qualifier, "borrow", vec![])
        } else {
            qualifier
        };
        let read = receiver_method_call_projection_exact(
            field_projection(field_loan, &field),
            "as_ref",
            vec![],
        );
        let right = receiver_method_call_projection_exact(
            read,
            "map",
            vec![RustExpr::raw_leaf(
                "|value| java_retain_source_capture_field(value)",
            )],
        );
        operands.push(ordered_assignment_let_stmt(
            &original_owner,
            force_shared_borrow_projection(qualifier_value),
        ));
        right
    };
    let argument_ref =
        receiver_method_call_projection_exact(RustExpr::Var(argument.clone()), "as_ref", vec![]);
    let prepare = apply_result_value_policy_from_ctx(
        function_call_projection(
            RustExpr::path(["java_prepare_natural_order_receiver"]),
            vec![receiver_method_call_projection_exact(
                RustExpr::Raw(left),
                "as_ref",
                vec![],
            )],
        ),
        ctx,
    );
    let validate = apply_result_value_policy_from_ctx(
        function_call_projection(
            RustExpr::path(["java_check_retained_comparable_argument"]),
            vec![argument_ref.clone()],
        ),
        ctx,
    );
    let invoke = apply_result_value_policy_from_ctx(
        function_call_projection(
            RustExpr::path(["java_invoke_prepared_comparable"]),
            vec![
                force_shared_borrow_projection(RustExpr::Var(receiver.clone())),
                argument_ref,
            ],
        ),
        ctx,
    );
    let mut statements = vec![ordered_assignment_let_stmt(&receiver, prepare)];
    statements.extend(operands);
    statements.extend([
        ordered_assignment_let_stmt(&argument, right),
        expr_stmt(validate),
    ]);
    let block = RustExpr::Block {
        stmts: statements,
        tail: Some(Box::new(invoke)),
    };
    Some(
        crate::runtime_support::RuntimeNeeds::one(
            crate::runtime_support::RuntimeNeed::NativeCheckedComparable,
        )
        .preserve(RustExpr::shaped(RustExprShape::ResultPropagated, block)),
    )
}

const RIGHT_READER: &str = "__java_read_compare_argument";
pub(super) const PARAMETERIZED_COMPARISON: &str = "__java_compare_to_original_fields";

pub(super) fn emit_parameterized_companion(
    program: &Program,
    owner: &TypeDecl,
    method: &MethodDecl,
    entry: &mut RustFunction,
    ctx: LowerCtx<'_>,
) -> Option<RustFunction> {
    let bridge = ctx
        .facts
        .native_generic_field_comparable
        .source_bridge(owner, method, ctx.facts)?;
    let mut parents = crate::original_java_authority::source_declaration_sites(ctx.support_local_type_program)
        .into_iter()
        .map(|site| site.owner())
        .filter(|candidate| candidate.source_names.as_ref() == Some(&bridge.parent));
    let parent = parents.next()?;
    if parents.next().is_some() {
        return None;
    }
    let [_, right] = entry.params.as_slice() else {
        return None;
    };
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !placement.shared()
        || placement.sync()
        || !placement.is_implemented()
        || !emit::emit_type(&right.ty).starts_with("Option<")
        || entry.return_type.as_ref().map(emit::emit_type).as_deref() != Some("Result<i32, JavaException>")
    {
        return None;
    }
    let right_name = rust_parameter_binding_name(&right.name);
    let mut fields = Vec::new();
    for (index, declaration) in bridge.fields.iter().enumerate() {
        let field = parent.members.iter().find_map(|member| {
            let Member::Field(field) = member else {
                return None;
            };
            (field.original_type_use.as_ref()?.declaration() == declaration).then_some(field)
        })?;
        let field = source_class_views::physical_field_name(parent, field, owner, ctx)?;
        let read = source_class_views::capture_field_read(placement, "right", &field);
        fields.push(format!("{index} => Ok({read}),"));
    }
    let reader = format!(
        "move |index| {{ let right = {right_name}.as_ref().ok_or_else(|| JavaException::new(\"NullPointerException\", \"Comparable argument is null\"))?; match index {{ {} _ => unreachable!(\"checked comparison field index\") }} }}",
        fields.join("\n"),
    );
    let mut core = lower_method(
        program,
        owner,
        method,
        LowerCtx {
            current_self_handle: Some("__java_self"),
            generic_comparison_reader: Some(bridge),
            ..ctx
        },
    );
    let [_] = core.params.as_slice() else {
        return None;
    };
    core.name = PARAMETERIZED_COMPARISON.into();
    core.receiver = None;
    core.is_pub = false;
    core.is_pub_crate = true;
    core.params = vec![
        entry.params[0].clone(),
        RustParam {
            name: RIGHT_READER.into(),
            ty: RustType::Raw(
                "&mut dyn FnMut(usize) -> Result<Option<JavaErasedValue>, JavaException>".into(),
            ),
        },
    ];
    let replacement = SelfReceiverReplacement::java_self_handle_receiver(placement);
    core.body = core
        .body
        .into_iter()
        .map(|statement| replace_self_receiver_in_stmt_with_replacement(statement, &replacement))
        .collect();
    entry.body = vec![return_stmt(
        Some(function_call_projection(
            RustExpr::path(["Self", PARAMETERIZED_COMPARISON]),
            vec![
                RustExpr::Var("__java_self".into()),
                RustExpr::raw_leaf(format!("&mut {reader}")),
            ],
        )),
        false,
    )];
    Some(core)
}

const ARGUMENT_PRESENT: &str = "__java_comparison_argument_present";
const FIXED_ARGUMENT_COMPARISON: &str = "__java_compare_to_original_argument_presence";

#[derive(Debug)]
pub(super) struct ComparisonNullReads {
    sites: Vec<crate::original_java_authority::OriginalFieldSiteId>,
}

fn null_comparison_variable<'a>(op: BinaryOp, left: &'a Expr, right: &'a Expr) -> Option<&'a Expr> {
    if !matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
        return None;
    }
    match (left, right) {
        (variable @ Expr::Var(..), Expr::Literal(Literal::Null))
        | (Expr::Literal(Literal::Null), variable @ Expr::Var(..)) => Some(variable),
        _ => None,
    }
}

impl ComparisonNullReads {
    pub(super) fn lower(&self, op: BinaryOp, left: &Expr, right: &Expr) -> Option<RustExpr> {
        let variable = null_comparison_variable(op, left, right)?;
        let site = variable.value_origin()?.field_selection_site()?;
        if !self.sites.contains(site) {
            return None;
        }
        let present = RustExpr::Var(ARGUMENT_PRESENT.into());
        Some(if op == BinaryOp::Eq {
            logical_not_projection(present)
        } else {
            present
        })
    }
}

/// A deliberately small body domain. Without a real typed argument, an
/// escaping reference or anything that can inspect its fields is ineligible.
fn null_comparison_formals(
    method: &MethodDecl,
) -> Option<
    Vec<(
        BinaryOp,
        Option<crate::original_java_authority::OriginalFieldSiteId>,
    )>,
> {
    let [formal] = method.params.as_slice() else {
        return None;
    };
    let body = method.body.as_ref()?;
    if !body
        .statements
        .iter()
        .all(|stmt| matches!(stmt, Stmt::Expr(_) | Stmt::Return(Some(_))))
    {
        return None;
    }
    let mut opaque = false;
    let mut reads = Vec::new();
    let mut test_reads = Vec::new();
    let mut tests = Vec::new();
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if matches!(expr, Expr::Var(name, _) if name == &formal.name) {
            reads.push(std::ptr::from_ref(expr));
        }
        if matches!(
            expr,
            Expr::Raw(_)
                | Expr::Unsupported { .. }
                | Expr::Lambda { .. }
                | Expr::MethodReference { .. }
                | Expr::New { body: Some(_), .. }
                | Expr::Switch { .. }
        ) {
            opaque = true;
        }
        if let Expr::Binary { op, left, right } = expr
            && let Some(variable @ Expr::Var(name, origin)) =
                null_comparison_variable(*op, left, right)
            && name == &formal.name
        {
            test_reads.push(std::ptr::from_ref(variable));
            tests.push((*op, origin.field_selection_site().cloned()));
        }
    });
    (!opaque && !tests.is_empty() && test_reads == reads).then_some(tests)
}

fn fixed_argument_override(
    owner: &TypeDecl,
    method: &MethodDecl,
    ctx: LowerCtx<'_>,
) -> Option<(String, ComparisonNullReads)> {
    if owner.kind != TypeKind::Class
        || !owner.modifiers.contains(&Modifier::Final)
        || !owner.type_params.is_empty()
        || !owner.implements.is_empty()
        || !ctx.source_emission.contains_exact_named_declaration(owner)
        || !ctx
            .representations
            .matches_current_source_identity(owner, ctx.facts)
        || method.name != "compareTo"
        || !method.modifiers.contains(&Modifier::Public)
        || method
            .modifiers
            .iter()
            .any(|modifier| matches!(modifier, Modifier::Static | Modifier::Synchronized))
        || !method.type_params.is_empty()
        || method.return_type != JavaType::Primitive(PrimitiveType::Int)
    {
        return None;
    }
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !placement.shared() || placement.sync() || !placement.is_implemented() {
        return None;
    }
    let [formal] = method.params.as_slice() else {
        return None;
    };
    if formal.is_varargs() {
        return None;
    }
    let names = owner.source_names.as_ref()?;
    let owner_id = names.original_declaration.as_ref()?;
    let declaration = method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    if !declaration.is_direct_method_of(owner_id) {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    if !prepared.matches_current_declaration_census(ctx.support_local_type_program) {
        return None;
    }
    let original = prepared.selected_original_method(declaration)?;
    if original.owner.source_names.as_ref() != Some(names)
        || original.method.name != "compareTo"
        || original.method.return_type != JavaType::Primitive(PrimitiveType::Int)
    {
        return None;
    }
    let [original_formal] = original.method.params.as_slice() else {
        return None;
    };
    let OriginalHierarchySelectedOwner::Source {
        canonical,
        binary,
        declaration: parent_id,
    } = prepared.original_selected_superclass_owner(names, 1)?
    else {
        return None;
    };
    let (parent_owner, args) = prepared.original_bound_parent(names, 0, 1)?;
    if parent_owner != &BoundOwner::Source(canonical.clone()) || args.is_empty() {
        return None;
    }
    let current_super = crate::parser::parse_hierarchy_type(owner.extends.as_ref()?);
    let JavaType::Named {
        name: current_parent,
        args: current_args,
    } = current_super
    else {
        return None;
    };
    let parent = find_preferred_emitted_context_type_by_key(ctx, &current_parent)?;
    let parent_names = parent.source_names.as_ref()?;
    if &parent_names.canonical != canonical
        || &parent_names.binary != binary
        || parent_names.original_declaration.as_ref() != Some(parent_id)
        || !ctx.source_emission.contains_exact_named_declaration(parent)
        || parent.type_params.len() != args.len()
        || current_args.len() != args.len()
    {
        return None;
    }
    // This existing receipt proves that the exact superclass implements the
    // bootstrap Comparable of itself and emits the source typed body.
    let mut certified_parent_operations = parent.members.iter().filter_map(|member| {
        let Member::Method(method) = member else {
            return None;
        };
        if method.modifiers.contains(&Modifier::Final) {
            return None;
        }
        ctx.facts
            .native_generic_field_comparable
            .source_bridge(parent, method, ctx.facts)
    });
    certified_parent_operations.next()?;
    if certified_parent_operations.next().is_some() {
        return None;
    }
    let scope = prepared.hierarchy_owner_scope()?;
    let units: Vec<_> = prepared.units().iter().collect();
    let (mut types, _) =
        BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, Some(&scope));
    let expected = BoundType::Named {
        owner: parent_owner.clone(),
        args: args.to_vec(),
    };
    if types
        .bind_original_method_type(
            original.unit,
            &names.canonical,
            original.method,
            &original_formal.ty,
        )
        .ok()?
        != expected
    {
        return None;
    }
    let JavaType::Named {
        name: current_formal_parent,
        args: current_formal_args,
    } = crate::types::without_nullable(&formal.ty)
    else {
        return None;
    };
    if current_formal_args.len() != args.len()
        || find_preferred_emitted_context_type_by_key(ctx, current_formal_parent)?
            .source_names
            .as_ref()
            != Some(parent_names)
    {
        return None;
    }
    let lexical = crate::original_java_authority::OriginalExecutableContext::NamedCallable(
        declaration.clone(),
    );
    let original_tests = null_comparison_formals(original.method)?;
    let tests = null_comparison_formals(method)?;
    if !tests
        .iter()
        .map(|(op, _)| op)
        .eq(original_tests.iter().map(|(op, _)| op))
    {
        return None;
    }
    let sites = tests
        .into_iter()
        .map(|(_, site)| {
            let site = site?;
            (site.executable_context() == &lexical
                && site.original_name() == original_formal.source_name)
                .then_some(site)
        })
        .collect::<Option<Vec<_>>>()?;
    Some((binary.clone(), ComparisonNullReads { sites }))
}

pub(super) fn emit_fixed_argument_companion(
    program: &Program,
    owner: &TypeDecl,
    method: &MethodDecl,
    entry: &mut RustFunction,
    ctx: LowerCtx<'_>,
) -> Option<RustFunction> {
    let (_, reads) = fixed_argument_override(owner, method, ctx)?;
    let [receiver, argument] = entry.params.as_slice() else {
        return None;
    };
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !emit::emit_type(&argument.ty).starts_with("Option<")
        || !entry.where_bounds.is_empty()
        || !entry.type_params.is_empty()
        || !is_checked_or_plain_comparison(entry.return_type.as_ref()?)
    {
        return None;
    }
    let argument_binding = rust_parameter_binding_name(&argument.name);
    let mut core = lower_method(
        program,
        owner,
        method,
        LowerCtx {
            current_self_handle: Some("__java_self"),
            comparison_null_reads: Some(&reads),
            ..ctx
        },
    );
    if core.params.len() != 1
        || core.return_type != entry.return_type
        || !core.type_params.is_empty()
        || !core.where_bounds.is_empty()
    {
        return None;
    }
    let replacement = SelfReceiverReplacement::java_self_handle_receiver(placement);
    core.body = core
        .body
        .into_iter()
        .map(|stmt| replace_self_receiver_in_stmt_with_replacement(stmt, &replacement))
        .collect();
    core.name = FIXED_ARGUMENT_COMPARISON.into();
    core.receiver = None;
    core.is_pub = false;
    core.is_pub_crate = true;
    core.params = vec![
        receiver.clone(),
        RustParam {
            name: ARGUMENT_PRESENT.into(),
            ty: RustType::Bool,
        },
    ];
    entry.body = vec![return_stmt(
        Some(function_call_projection(
            RustExpr::path(["Self", FIXED_ARGUMENT_COMPARISON]),
            vec![
                RustExpr::Var("__java_self".into()),
                RustExpr::raw_leaf(format!("{argument_binding}.is_some()")),
            ],
        )),
        false,
    )];
    Some(core)
}

fn is_checked_or_plain_comparison(result: &RustType) -> bool {
    matches!(
        emit::emit_type(result).as_str(),
        "Result<i32, JavaException>" | "i32"
    )
}

pub(super) fn attach_fixed_argument_override(
    owner: &TypeDecl,
    ctx: LowerCtx<'_>,
) -> Option<String> {
    let mut overrides = owner.members.iter().filter_map(|member| {
        let Member::Method(method) = member else {
            return None;
        };
        let (binary, _) = fixed_argument_override(owner, method, ctx)?;
        Some((method, binary))
    });
    let (method, binary) = overrides.next()?;
    if overrides.next().is_some() {
        return None;
    }
    let rust_owner = crate::java_naming::rust_name_for_java_named_type(&owner.name);
    let call = format!(
        "{rust_owner}::{FIXED_ARGUMENT_COMPARISON}(std::clone::Clone::clone(&left), right.is_some())"
    );
    let call = if ctx
        .callable_analysis
        .method_exception_plan(owner, method)
        .wrap_returns_in_result()
    {
        call
    } else {
        format!("Ok({call})")
    };
    Some(format!(
        r#"
{{
    let captured = std::clone::Clone::clone(&value);
    JavaErasedValue::from_unprojected_source_reference(value)
       .with_java_canonical_comparable_projection(move || {{
           let left = std::clone::Clone::clone(&captured);
           Box::new(JavaCanonicalComparableOperation::from_fn(move |right: Option<&JavaErasedValue>| {{
               if let Some(value) = right {{
                   let original_class = java_erased_any_class_known(value)
                       .expect("erased Comparable argument needs its original runtime class");
                   if !JavaClass::<()>::literal({binary:?}).is_assignable_from(&original_class)
                       .expect("erased Comparable argument needs its original class relation")
                   {{
                       return Err(JavaException::new("ClassCastException", format!("{{}} cannot be cast to {{}}", original_class.get_name(), {binary:?})));
                   }}
               }}
               {call}
           }})) as Box<dyn JavaCanonicalComparable>
       }})
}}
"#
    ))
}

fn direct_original_comparison<'a>(ty: &'a TypeDecl, ctx: LowerCtx<'a>) -> Option<&'a MethodDecl> {
    const COMPARABLE: &str = "java.lang.Comparable";
    let object = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    if ty.kind != TypeKind::Class
        || !ty.modifiers.contains(&Modifier::Final)
        || !ty.type_params.is_empty()
        || !ctx.source_emission.contains_declaration(ty)
        || !ctx
            .representations
            .matches_current_source_identity(ty, ctx.facts)
        || !crate::native_operation_backend::default_owner(COMPARABLE, ctx.facts)
        || !crate::native_operation_backend::default_member(
            COMPARABLE,
            "compareTo",
            1,
            &[object],
            ctx.facts,
        )
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    if !prepared.matches_current_declaration_census(ctx.support_local_type_program) {
        return None;
    }
    let names = ty.source_names.as_ref()?;
    let owner_id = names.original_declaration.as_ref()?;
    let scope = prepared.hierarchy_owner_scope()?;
    let mut origins = prepared
        .units()
        .iter()
        .flat_map(|unit| {
            unit.types
                .iter()
                .flat_map(type_decl_and_nested_types)
                .map(move |declaration| (unit, declaration))
        })
        .filter(|(_, declaration)| declaration.source_names.as_ref() == Some(names));
    let (unit, origin) = origins.next()?;
    if origins.next().is_some()
        || !origin.type_params.is_empty()
        || origin.implements.len() != ty.implements.len()
    {
        return None;
    }
    let mut candidates = origin.implements.iter().enumerate().filter_map(|(index, interface)| {
        let written = crate::parser::parse_hierarchy_type(interface);
        let selected = scope.selected_owner(unit, origin, OriginalHierarchyRelation::Implements, index, &written)?;
        if !matches!(selected, OriginalHierarchySelectedOwner::Class { canonical, binary, module }
            if canonical == COMPARABLE && binary == COMPARABLE && module == "java.base")
        {
            return None;
        }
        let JavaType::Named { args, .. } = written else { return None; };
        let [argument] = args.as_slice() else { return None; };
        Some((index, argument.clone()))
    });
    let (index, parameter) = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    // Actual resolved nominal identity is checked independently of the
    // immutable hierarchy receipt. Borrowed and erased views are not
    // presumed to have the class's owning reference ABI.
    let JavaType::Named { name, args } =
        crate::parser::parse_hierarchy_type(ty.implements.get(index)?)
    else {
        return None;
    };
    if !matches!(name.as_str(), "Comparable" | COMPARABLE) || args.len() != 1 {
        return None;
    }

    let units: Vec<_> = prepared.units().iter().collect();
    let (mut types, _) =
        BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, Some(&scope));
    let expected = BoundType::Named {
        owner: BoundOwner::Source(names.canonical.clone()),
        args: vec![],
    };
    if types
        .bind_original_type(unit, &names.canonical, &parameter)
        .ok()?
        != expected
    {
        return None;
    }
    let mut operations = ty.members.iter().filter_map(|member| {
        let Member::Method(method) = member else {
            return None;
        };
        if method.name != "compareTo"
            || method.body.is_none()
            || !method.type_params.is_empty()
            || method.params.len() != 1
            || method.params[0].is_varargs()
            || method.return_type != JavaType::Primitive(PrimitiveType::Int)
            || !method.modifiers.contains(&Modifier::Public)
            || method.modifiers.contains(&Modifier::Static)
        {
            return None;
        }
        let id = method
            .original_type_context
            .as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        if !id.is_direct_method_of(owner_id) {
            return None;
        }
        let original = prepared.selected_original_method(id)?;
        if original.owner.source_names.as_ref() != Some(names)
            || original.method.name != "compareTo"
            || original.method.return_type != JavaType::Primitive(PrimitiveType::Int)
        {
            return None;
        }
        let [formal] = original.method.params.as_slice() else {
            return None;
        };
        (types
            .bind_original_method_type(original.unit, &names.canonical, original.method, &formal.ty)
            .ok()?
            == expected)
            .then_some(method)
    });
    let selected = operations.next()?;
    operations.next().is_none().then_some(selected)
}

/// Attach to the same header minted for Object callbacks. The original, exact
/// final-class bridge rejects a foreign argument before invoking compareTo.
pub(super) fn augment_factory(
    owner: &TypeDecl,
    ctx: LowerCtx<'_>,
    inventory: &crate::source_emission::SourceCallableEmissionInventory,
    header: &crate::representation_lowering::CanonicalSourceHeaderImpl,
    create: &str,
) -> Option<(String, String)> {
    if header.placement.sync() {
        return None;
    }
    let method = direct_original_comparison(owner, ctx)?;
    let formal = ctx
        .signatures
        .method_signature(owner, method)?
        .params()
        .first()?
        .shape();
    let argument_type =
        rust_type_for_slot_with_facts_and_representations(formal, ctx.facts, ctx.representations);
    let projected = &header.physical_header;
    if emit::emit_type(&argument_type) != format!("Option<{projected}>") {
        return None;
    }
    let declaration = crate::java_signature::JavaCallableKey::source_method_for_type(owner, method);
    let operation = inventory.exact_companion(&declaration, &[argument_type])?;
    if !operation.where_bounds.is_empty() {
        return None;
    }
    let native_call = format!(
        "{}::{}(std::clone::Clone::clone(&left), right)",
        operation.rust_owner, operation.rust_name,
    );
    let call = match operation.return_type.as_ref()? {
        RustType::I32 => format!("Ok({native_call})"),
        RustType::Generic { base, args }
            if base == "Result"
                && args.as_slice() == [RustType::I32, RustType::Named("JavaException".into())] =>
        {
            native_call
        }
        _ => return None,
    };
    let class_name = &owner.source_names.as_ref()?.binary;
    let expression = format!(
        r#"{create}.with_java_canonical_comparable_projection(move || {{
            let left = std::clone::Clone::clone(&comparable_original);
            Box::new(JavaCanonicalComparableOperation::from_fn(move |right: Option<&JavaErasedValue>| {{
                let right = java_source_comparable_argument::<{projected}>(right, {class_name:?})?;
                {call}
            }})) as Box<dyn JavaCanonicalComparable>
        }}).with_hash_map_comparable_class()"#,
    );
    Some((
        expression,
        "let comparable_original = std::clone::Clone::clone(&original);".into(),
    ))
}
