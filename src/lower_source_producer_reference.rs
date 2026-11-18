//! Whole original producer header operations; syntax and physical authority are
//! independent and are replayed before constructing a typed callback.
use super::*;

pub(super) struct FunctionalClass {
    pub name: String,
    pub simple: String,
    pub parents: Vec<String>,
}
pub(super) fn functional_class(expr: &Expr, interface: &TypeDecl, ctx: LowerCtx) -> Option<FunctionalClass> {
    let origin = match expr {
        Expr::Lambda { origin, .. } | Expr::MethodReference { origin, .. } => origin,
        _ => return None,
    };
    let site = origin.original_site()?;
    let owner = if let Some((owner, field)) = ctx.current_field_initializer {
        if !current_field_initializer_origin_is_valid(owner, field, ctx) { return None; }
        owner
    } else { find_context_type_decl_by_erased_name(ctx, ctx.current_type?)? };
    if !ctx.source_emission.contains_declaration(owner)
        || !ctx.source_emission.contains_declaration(interface) { return None; }
    let names = owner.source_names.as_ref()?;
    let declaration = names.original_declaration.as_ref()?;
    if declaration.original_source_arc().as_ref() != site.original_source() { return None; }
    let span = site.source_span();
    if span.start() < owner.span.start() || span.end() > owner.span.end() { return None; }
    // Reuse the parser-owned immutable original index. This validates syntax
    // identity only; caller separately owns the current target/body/emitter.
    let parsed = crate::parser::parse_java_source(site.original_source());
    if parsed.diagnostics.has_errors() || !origin.matches_syntax(&parsed.original_syntax) { return None; }
    let kind = match site.kind() {
        crate::original_java_authority::FunctionalSiteKind::Lambda => "Lambda",
        crate::original_java_authority::FunctionalSiteKind::MethodReference => "MethodReference",
    };
    let stem = format!("{}$${kind}${}_{}", names.binary, span.start(), span.end());
    // A slash cannot occur in a Java source binary name. The original bound
    // owner plus exact site range distinguishes sites in this closed namespace.
    let name = format!("{stem}/java2rust");
    let simple = stem.rsplit('.').next()?.to_owned();
    let interface_name = interface.source_names.as_ref()?.binary.clone();
    Some(FunctionalClass { name, simple, parents: vec!["java.lang.Object".into(), interface_name] })
}

pub(super) fn callback_original_reference_method(
    method: &str, trait_name: &str, class: &FunctionalClass, synchronized: bool,
) -> String {
    let ctor = if synchronized { "JavaSyncErasedReference" } else { "JavaErasedValue" };
    let finish = if synchronized { ".local_view()" } else { "" };
    let name = format!("{:?}", class.name);
    let simple = format!("{:?}", class.simple);
    format!(r#"    fn {method}(&self) -> JavaErasedValue {{
        let original = std::clone::Clone::clone(self);
        let projection_original = std::clone::Clone::clone(&original);
        let equals_original = std::clone::Clone::clone(&original);
        let hash_original = std::clone::Clone::clone(&original);
        let string_original = std::clone::Clone::clone(&original);
        {ctor}::from_unprojected_source_reference(original)
            .with_source_interface_projection(move || std::boxed::Box::new(std::clone::Clone::clone(&projection_original)) as std::boxed::Box<dyn {trait_name}>)
            .with_java_runtime_class(JavaClass::<()>::synthetic_literal({name}, {simple}))
            .with_java_canonical_object_equals_projection(move || {{
                let owner = std::clone::Clone::clone(&equals_original);
                Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move |other: Option<&JavaErasedValue>| {{
                    Ok(other.is_some_and(|other| JavaReferenceIdentity::java_reference_identity(&owner) == other.java_reference_identity()))
                }})) as Box<dyn JavaCanonicalObjectEquals>
            }})
            .with_java_canonical_object_hash_projection(move || {{
                let owner = std::clone::Clone::clone(&hash_original);
                Box::new(JavaCanonicalObjectHashOperation::from_fn(move || Ok(JavaReferenceIdentity::java_reference_identity(&owner) as usize as i32))) as Box<dyn JavaCanonicalObjectHash>
            }})
            .with_java_canonical_object_string_projection(move || {{
                let owner = std::clone::Clone::clone(&string_original);
                Box::new(JavaCanonicalObjectStringOperation::from_fn(move || java_default_object_string_result(
                    &JavaClass::<()>::synthetic_literal({name}, {simple}),
                    || Ok(JavaReferenceIdentity::java_reference_identity(&owner) as usize as i32),
                ))) as Box<dyn JavaCanonicalObjectString>
            }}){finish}
    }}"#)
}

pub(super) fn materialize_cast(
    expr: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Cast { expr: inner, .. } = expr else { return None; };
    let method = ctx.current_method_decl?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    if !ctx.source_emission.contains_declaration(owner) { return None; }
    let materialization = ctx.signatures.method_header_origin_for_cast(
        owner, method, expr, ctx.support_local_type_program, ctx.representations, ctx.facts,
    )?;
    let target = ctx.signatures.method_signature(owner, method)?.return_shape()?.clone();
    if target.native_allocation.sync() {
        // Local original-reference availability is not a Sync receipt. The
        // runtime can preserve genuine Sync headers, but never upgrades one.
        return Some((crate::unsupported::compile_error_expr(
            "generic producer HEADER forwarding requires a separately certified Sync original-reference operation"), target));
    }
    let shape = match materialization {
        crate::signature::HeaderMaterialization::Null => {
            if target.optional_element_type().is_none() { return None; }
            return Some((RustExpr::shaped_as(RustExprShape::SlotAdapted,
                Some(target.clone()), RustExpr::Var("None".into())), target));
        }
        crate::signature::HeaderMaterialization::Canonical(shape) => {
            let value = lower_expr_for_slot_with_refinements(inner, env, Slot::Assignment(shape.clone()), ctx, refinements);
            let value = apply_result_propagation_policy_from_ctx(value, inner, env, ctx);
            return Some((value, shape));
        }
        crate::signature::HeaderMaterialization::OwningHeader(shape)
            | crate::signature::HeaderMaterialization::BorrowedProducer(shape) => shape,
    };
    let invocation = crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
        &shape, ctx.support_local_type_program, ctx.facts, ctx.representations, ctx.signatures,
    )?;
    let recipe = invocation.original;
    if !ctx.source_emission.contains_declaration(recipe.producer.declaration.declaration()) { return None; }
    let value = lower_expr_for_slot_with_refinements(inner, env, Slot::Assignment(shape.clone()), ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, inner, env, ctx);
    let completion = if crate::coercion::expr_is_result_propagated(&value) { RustExprShape::ResultPropagated }
        else if crate::coercion::rust_expr_is_result_panic_recovered(&value) { RustExprShape::ResultPanicRecovered }
        else { RustExprShape::SlotAdapted };
    let value = ctx.render_runtime_expr(&value);
    let mut produced = target;
    produced.java_ty = crate::types::without_nullable(&produced.java_ty).clone();
    produced.ownership = OwnershipShape::Owned;
    let code = if shape.optional_element_type().is_some() {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
        format!("({}).as_ref().map(|__java_original| __java_original.{}())", value.text(), recipe.method_name)
    } else { format!("({}).{}()", value.text(), recipe.method_name) };
    let value = crate::runtime_support::RenderedFragment::combine(code, &[&value]).into_expr();
    Some((RustExpr::shaped_as(completion, Some(produced.clone()), value), produced))
}

pub(super) fn erase_for_slot(
    expr: &Expr, env: &ShapeEnv, slot: &Slot, ctx: LowerCtx, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let target = slot_target_shape(slot)?;
    if target.ownership != OwnershipShape::Owned
        || !crate::erased_reference_storage::canonical_header_slot(target, ctx.facts) { return None; }
    let actual = physical_call_value_shape(expr, env, ctx);
    let invocation = crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
        &actual, ctx.support_local_type_program, ctx.facts, ctx.representations, ctx.signatures,
    )?;
    if !ctx.source_emission.contains_declaration(invocation.original.producer.declaration.declaration()) { return None; }
    if target.native_allocation.sync() { return Some(crate::unsupported::compile_error_expr(
        "SOURCE producer erasure requires a separate Sync original-reference receipt")); }
    let value = lower_expr_for_slot_with_refinements(expr, env, Slot::Assignment(actual.clone()), ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let completion = if crate::coercion::expr_is_result_propagated(&value) { RustExprShape::ResultPropagated }
        else if crate::coercion::rust_expr_is_result_panic_recovered(&value) { RustExprShape::ResultPanicRecovered }
        else { RustExprShape::SlotAdapted };
    let text = ctx.render_runtime_expr(&value);
    let mut produced = target.clone();
    produced.java_ty = crate::types::without_nullable(&target.java_ty).clone();
    let method = invocation.original.method_name;
    let code = if actual.optional_element_type().is_some() {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
        format!("({}).as_ref().map(|__java_header| __java_header.{method}())", text.text())
    } else { format!("({}).{method}()", text.text()) };
    let value = crate::runtime_support::RenderedFragment::combine(code, &[&text]).into_expr();
    Some(apply_expr_to_slot_via_plan(RustExpr::shaped_as(completion, Some(produced.clone()), value), produced, slot, ctx.facts))
}

pub(super) fn object_protocol_result(
    receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements,
    operation: SourceInterfaceObjectOperation,
) -> Option<RustExpr> {
    let actual = physical_call_value_shape(receiver, env, ctx);
    let invocation = crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
        &actual, ctx.support_local_type_program, ctx.facts, ctx.representations, ctx.signatures,
    )?;
    if !ctx.source_emission.contains_declaration(invocation.original.producer.declaration.declaration())
        || !native_object_erasure_uses_default_backend(&crate::parser::parse_type("java.lang.Object"), ctx) { return None; }
    let value = lower_expr_for_slot_with_refinements(receiver, env, Slot::Assignment(actual.clone()), ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
    let value = ctx.render_runtime_expr(&value);
    let method = invocation.original.method_name;
    let call = match operation {
        SourceInterfaceObjectOperation::ToString { .. } => "java_erased_any_object_string_result(&__java_original)",
        SourceInterfaceObjectOperation::Hash => "java_erased_any_hash_code_result(&__java_original)",
        SourceInterfaceObjectOperation::Class => "Ok::<_, JavaException>(__java_original.java_runtime_class().expect(\"original producer Class capability\"))",
    };
    let (snapshot, dispatch) = if actual.optional_element_type().is_some() {
        let null = match operation {
            SourceInterfaceObjectOperation::ToString { null_as_text: true } => "Ok(None)".to_string(),
            _ => format!("Err({})", emit::emit_expr(&crate::exception_lowering::java_null_pointer_exception_expr())),
        };
        (format!("({}).as_ref().map(|__java_header| __java_header.{method}())", value.text()),
            format!("match __java_snapshot {{ Some(__java_original) => {call}, None => {null} }}"))
    } else {
        (format!("({}).{method}()", value.text()), format!("{{ let __java_original = __java_snapshot; {call} }}"))
    };
    let result = crate::runtime_support::RenderedFragment::combine(
        format!("{{ let __java_snapshot = {{ {snapshot} }}; {dispatch} }}"), &[&value]).into_expr();
    Some(crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::ErasedObjectCore).preserve(result))
}
