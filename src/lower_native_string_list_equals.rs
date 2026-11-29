//! Selected default native List<String>.equals with independent owner domains.
//! A semantic List declaration does not authorize replacement backends or leaves.
use super::*;

fn default_owner(owner: &str, ctx: LowerCtx) -> bool {
    crate::native_operation_backend::default_owner(owner, ctx.facts)
}
fn default_member(owner: &str, name: &str, arity: usize, args: &[JavaType], ctx: LowerCtx) -> bool {
    crate::native_operation_backend::default_member(owner, name, arity, args, ctx.facts)
}

fn list_owner(shape: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<String> {
    let JavaType::Named { name, args } = crate::types::without_nullable(&shape.java_ty) else { return None; };
    if args.len() != 1 || java_type_is_in_scope_type_parameter(&shape.java_ty, ctx)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
    { return None; }
    let owner = list_declaration_owner(name, env, ctx)?;
    if let Some(nominal) = shape.nominal_java_ty.as_ref() {
        let JavaType::Named { name, args } = crate::types::without_nullable(nominal) else { return None; };
        if args.len() != 1 || java_type_is_in_scope_type_parameter(nominal, ctx) { return None; }
        list_declaration_owner(name, env, ctx)?;
    }
    Some(owner)
}

fn list_declaration_owner(name: &str, env: &ShapeEnv, ctx: LowerCtx) -> Option<String> {
    if env.type_env().is_type_parameter_name(name.split('.').next().unwrap_or(name))
        || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
    { return None; }
    let leaf = name.strip_prefix("java.util.").unwrap_or(name);
    if leaf.contains('.') { return None; }
    let owner = format!("java.util.{leaf}");
    crate::stdlib::native_collection_metadata_owner(&owner)?;
    if !crate::stdlib::is_known_java_platform_subtype(&owner, "List") { return None; }
    for spelling in [name, leaf, owner.as_str(), "List", "java.util.List", "AbstractList", "java.util.AbstractList"] {
        if !default_owner(spelling, ctx) { return None; }
    }
    Some(owner)
}

fn string_child(shape: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<bool> {
    let child = crate::shape_projection::native_collection_stored_child_shape(shape, 0, ctx.facts, ctx.representations)?;
    if java_type_is_in_scope_type_parameter(&child.java_ty, ctx)
        || child.nominal_java_ty.as_ref().is_some_and(|ty| java_type_is_in_scope_type_parameter(ty, ctx))
        || !crate::native_jdk_string::header_slot_schema(&child,
            &crate::effective_facts::EffectiveFacts::new(ctx.facts))
    { return None; }
    for ty in [Some(&child.java_ty), child.nominal_java_ty.as_ref()].into_iter().flatten() {
        if let JavaType::Named { name, .. } = crate::types::without_nullable(ty)
            && crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        { return None; }
    }
    let expected = RustType::Named("JavaString".into());
    let nullable = child.optional_element_type().is_some();
    let expected = if nullable { RustType::Option(Box::new(expected)) } else { expected };
    if rust_type_for_slot_with_facts_and_representations(&child, ctx.facts, ctx.representations) != expected {
        return None;
    }
    Some(nullable)
}

/// A fresh factory is not authorized by a NativeCollectionStatic enum alone:
/// that early classification does not retarget every explicit provider ABI.
fn factory_backend(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let Expr::Call { receiver, name, args, resolved, .. } = expr else { return true; };
    let target = plan_call_expr_with_lower_context(receiver.as_deref(), name, args, resolved.as_ref(), ctx, env);
    if matches!(target, CallExprPlan::Target(CallTargetPlan::NativeCollectionStatic {
        method: crate::call_plan::NativeCollectionStaticMethod::ArraysAsList,
    })) {
        let types = args.iter().map(|arg| crate::types::infer_expr_type(arg, env.type_env())).collect::<Vec<_>>();
        ["Arrays", "java.util.Arrays"].into_iter().all(|owner|
            default_owner(owner, ctx) && default_member(owner, "asList", args.len(), &types, ctx))
    } else { true }
}

/// Private immutable selection. Public construction of arbitrary shape vectors
/// cannot grant this operation; actual operands are rechecked after lowering.
struct Selected<'a> {
    left: &'a Expr,
    right: &'a Expr,
    left_shape: RustSlotShape,
    right_shape: RustSlotShape,
}
impl<'a> Selected<'a> {
    fn select(call: &'a Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements) -> Option<Self> {
        if ctx.representations.world_plan().is_jvm() || !ctx.facts.java_string_identity_representation || ctx.prepared_original_types.is_none() { return None; }
        let Expr::Call { origin, receiver: Some(left), name, args, resolved, .. } = call else { return None; };
        let site = origin.original_site()?;
        if site.original_name() != "equals" { return None; }
        if let Some(method) = ctx.current_method_decl {
            let index = method.original_type_context.as_ref()?;
            let declaration = index.named_declaration_at(method.span, "method_declaration")?;
            if site.executable_context() != &crate::original_java_authority::OriginalExecutableContext::NamedCallable(declaration.clone()) {
                return None;
            }
        } else if let Some(constructor) = ctx.current_constructor_decl {
            let index = constructor.original_type_context.as_ref()?;
            let declaration = index.named_declaration_at(constructor.span, "constructor_declaration")?;
            if site.executable_context() != &crate::original_java_authority::OriginalExecutableContext::NamedCallable(declaration.clone()) {
                return None;
            }
        } else {
            let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
            let original = owner.source_names.as_ref()?.original_declaration.as_ref()?;
            if original.original_source_arc().as_ref() != site.original_source()
                || site.source_span().start() < owner.span.start() || site.source_span().end() > owner.span.end() {
                return None;
            }
        }
        let [right] = args.as_slice() else { return None; };
        if name != "equals" { return None; }
        let left_shape = equality_operand_shape_with_refinements(left, env, ctx, ctx.expr_shape_context(), refinements);
        let right_shape = equality_operand_shape_with_refinements(right, env, ctx, ctx.expr_shape_context(), refinements);
        let left_owner = list_owner(&left_shape, env, ctx)?;
        list_owner(&right_shape, env, ctx)?;
        string_child(&left_shape, env, ctx)?;
        string_child(&right_shape, env, ctx)?;
        if !factory_backend(left, env, ctx) || !factory_backend(right, env, ctx) { return None; }
        let argument_types = vec![crate::types::infer_expr_type(right, env.type_env())];
        for owner in [left_owner.as_str(), "List", "java.util.List", "AbstractList", "java.util.AbstractList", "Object", "java.lang.Object"] {
            if !default_owner(owner, ctx) || !default_member(owner, "equals", 1, &argument_types, ctx) { return None; }
        }
        for leaf in ["ArrayList", "LinkedList", "Vector", "Stack", "AbstractSequentialList"] {
            for owner in [leaf.to_string(), format!("java.util.{leaf}")] {
                if !default_owner(&owner, ctx) || !default_member(&owner, "equals", 1, &argument_types, ctx) { return None; }
            }
        }
        for owner in ["String", "java.lang.String"] {
            if !default_owner(owner, ctx) || !default_member(owner, "equals", 1, &argument_types, ctx) { return None; }
        }
        if let Some(selected) = resolved {
            if selected.kind != crate::java_ir::CallKind::Instance || !selected.invocation_is_consistent()
                || selected.return_type != JavaType::Primitive(PrimitiveType::Boolean)
                || selected.arg_target_types.len() != 1
                || !crate::effective_facts::EffectiveFacts::new(ctx.facts)
                    .native_erased_object_carrier(&selected.arg_target_types[0])
            { return None; }
            if selected.declaring_type != "Object" && selected.declaring_type != "java.lang.Object" {
                list_declaration_owner(&selected.declaring_type, env, ctx)?;
            }
            if !default_owner(&selected.declaring_type, ctx)
                || !default_member(&selected.declaring_type, "equals", 1, &argument_types, ctx)
            { return None; }
            if let Some(invocation) = &selected.invocation {
                if invocation.declaration.java_name != "equals"
                    || invocation.declaration.declared_params.len() != 1
                    || !crate::effective_facts::EffectiveFacts::new(ctx.facts)
                        .native_erased_object_carrier(&invocation.declaration.declared_params[0].ty)
                { return None; }
            }
        }
        Some(Self { left, right, left_shape, right_shape })
    }
    fn actual_child(&self, actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<bool> {
        if actual.ownership != OwnershipShape::Owned || actual.view != ViewShape::Native
            || actual.dispatch != DispatchShape::Concrete || !actual.native_allocation.shared()
            || !actual.native_allocation.is_implemented()
        { return None; }
        list_owner(actual, env, ctx)?;
        string_child(actual, env, ctx)
    }
}

fn snapshot(header: RustExpr, shape: &RustSlotShape, nullable_child: bool, name: &str) -> RustExpr {
    let payload = shared_storage_receiver_projection(header, shape.native_allocation, false);
    let copied = receiver_method_call_projection_exact(payload, "cloned_items", vec![]);
    // The semicolon completes and drops the allocation loan before any leaf
    // normalization. Only copied immutable String headers remain in this Vec.
    let tail = if nullable_child { RustExpr::Var(name.into()) } else {
        let iter = receiver_method_call_projection_exact(RustExpr::Var(name.into()), "into_iter", vec![]);
        let mapped = receiver_method_call_projection_exact(iter, "map", vec![RustExpr::path(["Some"])]);
        receiver_method_call_projection_exact(mapped, "collect", vec![])
    };
    RustExpr::Block { stmts: vec![ordered_assignment_let_stmt(name, copied)], tail: Some(Box::new(tail)) }
}

pub(super) fn lower(op: BinaryOp, call: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements) -> Option<RustExpr> {
    if !matches!(op, BinaryOp::Eq | BinaryOp::Ne) { return None; }
    let selected = Selected::select(call, env, ctx, refinements)?;
    let unsupported = || crate::unsupported::compile_error_expr("selected native String List.equals requires its actual owning native operand transport");
    let Some((left, left_owned)) = lower_native_comparison_operand(selected.left, &selected.left_shape, env, ctx, refinements) else { return Some(unsupported()); };
    let Some((right, right_owned)) = lower_native_comparison_operand(selected.right, &selected.right_shape, env, ctx, refinements) else { return Some(unsupported()); };
    let Some(left_nullable) = selected.actual_child(&left_owned, env, ctx) else { return Some(unsupported()); };
    let Some(right_nullable) = selected.actual_child(&right_owned, env, ctx) else { return Some(unsupported()); };
    #[cfg(test)]
    native_list_equals_contracts::record("selected-string-list-value", || format!("left={left_owned:?} right={right_owned:?}"));
    let vector = RustType::Vec(Box::new(RustType::Option(Box::new(RustType::Named("JavaString".into())))));
    let value = crate::coercion::staged_instance_call_projection(left, vec![right], |left, mut args| {
        let right = args.remove(0);
        let left_name = env.fresh_local_name("__java_string_list_equals_left");
        let right_name = env.fresh_local_name("__java_string_list_equals_right");
        let left_snapshot = env.fresh_local_name("__java_string_list_equals_left_snapshot");
        let right_snapshot = env.fresh_local_name("__java_string_list_equals_right_snapshot");
        let compare = RustExpr::Block {
            stmts: vec![
                RustStmt::Let { mutable: false, name: left_snapshot.clone(), ty: Some(vector.clone()), value: Some(snapshot(RustExpr::Var(left_name.clone()), &left_owned, left_nullable, "__java_string_list_left_items")) },
                RustStmt::Let { mutable: false, name: right_snapshot.clone(), ty: Some(vector.clone()), value: Some(snapshot(RustExpr::Var(right_name.clone()), &right_owned, right_nullable, "__java_string_list_right_items")) },
            ],
            tail: Some(Box::new(function_call_projection(RustExpr::path(["java_native_string_list_snapshot_equals"]), vec![
                force_shared_borrow_projection(RustExpr::Var(left_snapshot)), force_shared_borrow_projection(RustExpr::Var(right_snapshot)),
            ]))),
        };
        RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt(&left_name, unwrap_required_java_value(left, ctx))],
            tail: Some(Box::new(RustExpr::Match { expr: Box::new(right), arms: vec![
                crate::rust_ir::RustMatchArm { pattern: format!("Some({right_name})"), body: compare },
                crate::rust_ir::RustMatchArm { pattern: "None".into(), body: RustExpr::Literal("false".into()) },
            ] })),
        }
    });
    let value = if op == BinaryOp::Ne { logical_not_projection(value) } else { value };
    Some(crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeStringListEquals)
        .preserve(RustExpr::shaped_as(RustExprShape::ResultPropagated,
            Some(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Boolean))), value)))
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
import java.util.List;
import java.util.ArrayList;
import java.util.Arrays;
class P {
 static final List<String> values = new ArrayList<>();
 static List<String> get() { return values; }
 static boolean compare() { return get().equals(Arrays.asList("tail")); }
}
"#;
    fn prepared(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
        let batch = super::super::native_path_original_contracts::prepared_original_batch(vec![("P.java", source)]);
        let (ctx, env, method) = super::super::native_path_original_contracts::prepared_batch_method(batch, "P", "compare");
        let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual return call"); };
        (ctx, env, call)
    }
    #[test]
    fn original_native_string_list_equals_uses_independent_owned_domains() {
        let (ctx, env, call) = prepared(SOURCE);
        let selected = Selected::select(call, &env, ctx, &ExprRefinements::default()).expect("actual original native List/String contract");
        assert!(selected.left_shape.native_allocation.shared());
        let value = lower(BinaryOp::Eq, call, &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(!text.contains("compile_error!"), "{text}");
        assert_eq!(text.matches("java_native_string_list_snapshot_equals").count(), 1, "{text}");
        assert_eq!(text.matches("cloned_items()").count(), 2, "{text}");
        assert!(text.contains(".lock()") && text.contains(".borrow()"), "retain real sync/local roots: {text}");
    }
    #[test]
    fn original_native_string_list_equals_refuses_selected_method_type_and_constructor_replacements() {
        let (ctx, env, call) = prepared(SOURCE);
        assert!(Selected::select(call, &env, ctx, &ExprRefinements::default()).is_some());
        for provenance in [crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
            for (owner, name) in [("java.util.List", "equals"), ("java.util.ArrayList", "equals"), ("java.util.Arrays", "asList"), ("java.lang.String", "equals")] {
                let mut facts = ctx.facts.clone();
                facts.external_crate_api_mapping_facts.push(crate::facts::ExternalCrateApiMappingFact {
                    receiver_type: owner.into(), method_name: name.into(), arg_count: Some(1),
                    rust_name: crate::parser::to_snake_case(name), provenance,
                });
                assert!(Selected::select(call, &env, LowerCtx { facts: &facts, ..ctx }, &ExprRefinements::default()).is_none(), "same spelling replacement {owner}.{name} {provenance:?}");
            }
            let mut facts = ctx.facts.clone();
            facts.external_crate_constructor_mapping_facts.push(crate::facts::ExternalCrateConstructorMappingFact {
                pack_name: None, type_name: "java.util.List".into(), arg_count: 0,
                rust_type_name: Some("JavaNativeCollection".into()), rust_name: "new".into(), provenance,
            });
            assert!(Selected::select(call, &env, LowerCtx { facts: &facts, ..ctx }, &ExprRefinements::default()).is_none(), "constructor-only replacement");
            for owner in ["java.lang.String", "java.util.ArrayList"] {
                let mut facts = ctx.facts.clone();
                facts.external_crate_constructor_mapping_facts.push(crate::facts::ExternalCrateConstructorMappingFact {
                    pack_name: None, type_name: owner.into(), arg_count: 0,
                    rust_type_name: None, rust_name: "new".into(), provenance,
                });
                assert!(Selected::select(call, &env, LowerCtx { facts: &facts, ..ctx }, &ExprRefinements::default()).is_none(),
                    "constructor operation replacement without type row: {owner}");
            }
        }
    }
    #[test]
    fn original_native_string_list_equals_declines_source_string_list_and_binder_domains() {
        for source in [
            "class String {} class P { static java.util.List<String> get(){return new java.util.ArrayList<>();} static boolean compare(){return get().equals(get());} }",
            "class List<T> { public boolean equals(Object x){return true;} } class P {static List<java.lang.String> get(){return new List<>();} static boolean compare(){return get().equals(get());}}",
            "class P<String> { java.util.List<String> get(){return new java.util.ArrayList<>();} boolean compare(){return get().equals(get());}}",
        ] {
            let (ctx, env, call) = prepared(source);
            assert!(Selected::select(call, &env, ctx, &ExprRefinements::default()).is_none(), "SOURCE/binder values cannot acquire native final String/List semantics");
        }
    }
    #[test]
    fn original_native_string_list_equals_checks_nominal_and_declared_varargs_contracts() {
        let source = SOURCE.replace("Arrays.asList(\"tail\")", "Arrays.asList(\"tail\", \"other\")");
        let (ctx, env, call) = prepared(&source);
        let selected = Selected::select(call, &env, ctx, &ExprRefinements::default()).unwrap();
        let (_, mut actual) = lower_native_comparison_operand(selected.left, &selected.left_shape,
            &env, ctx, &ExprRefinements::default()).unwrap();
        actual.nominal_java_ty = Some(JavaType::Named { name: "java.util.Set".into(), args: vec![JavaType::String] });
        assert!(selected.actual_child(&actual, &env, ctx).is_none(), "physical List cannot certify contradictory nominal Set");
        let mut facts = ctx.facts.clone();
        facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.util.Arrays".into()), method_name: "asList".into(),
            arg_count: Some(1), returns_result: true, provenance: crate::facts::FactProvenance::UserOverride,
        });
        assert!(Selected::select(call, &env, LowerCtx { facts: &facts, ..ctx }, &ExprRefinements::default()).is_none(),
            "declared one-array varargs replacement vetoes expanded two-argument syntax");
    }

}
