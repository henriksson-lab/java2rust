//! Lower exact java.base reflection calls with an authenticated empty tail.
use super::*;
use crate::native_reflection_provider::{self, PublicMethodOperation};

fn result_shape(operation: PublicMethodOperation) -> RustSlotShape {
    let named = |name: &str| JavaType::Named { name: name.into(), args: Vec::new() };
    RustSlotShape::for_storage(match operation {
        PublicMethodOperation::Lookup => named("java.lang.reflect.Method"),
        PublicMethodOperation::Invoke => crate::types::nullable_java_type(named("java.lang.Object")),
    })
}

pub(super) fn shape(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    native_reflection_provider::originally_selected_public_method(
        expr, ctx.prepared_original_types, ctx.facts,
    ).map(result_shape)
}

pub(super) fn packet_needs_catalogue(ctx: LowerCtx<'_>) -> bool {
    !ctx.representations.world_plan().is_jvm()
        && ctx.prepared_original_types
            .and_then(|prepared| prepared.method_selections())
            .is_some_and(|selections| selections.contains(|selection| {
                selection.empty_reflection_varargs().is_some()
                    && native_reflection_provider::selected_public_method_operation(
                        selection, ctx.facts,
                    ) == Some(PublicMethodOperation::Lookup)
            }))
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let operation = native_reflection_provider::originally_selected_public_method(
        expr, ctx.prepared_original_types, ctx.facts,
    )?;
    let Expr::Call { receiver: Some(receiver), args, .. } = expr else { return None; };
    let [argument] = args.as_slice() else { return None; };
    let prepared = ctx.prepared_original_types?;
    let owner = ctx.current_type.and_then(|name| find_context_type_decl_by_erased_name(ctx, name))?;
    let original = [ctx.support_local_type_program, ctx.program].into_iter().find_map(|program| {
        let scope = prepared.constructor_body_scope(program).ok()??;
        scope.method_selection(owner, expr).ok().flatten()
    })?;
    let original = original.original_selection();
    if native_reflection_provider::selected_public_method_operation(original, ctx.facts) != Some(operation) {
        return None;
    }

    let stage = |source: &Expr| {
        let actual = physical_call_value_shape(source, env, ctx);
        let mut owned = actual.clone();
        owned.ownership = OwnershipShape::Owned;
        let value = lower_expr_for_slot_with_refinements(
            source, env, Slot::Assignment(owned.clone()), ctx, refinements,
        );
        let value = adapt_reused_owned_argument(value, source, &owned, Some(&actual), env, ctx);
        (ctx.render_runtime_expr(&value), owned)
    };
    let (receiver_value, receiver_shape) = stage(receiver);
    let receiver = if receiver_shape.optional_element_type().is_some() {
        "__java_reflection_receiver.as_ref().ok_or_else(|| JavaException::from_open_cause_constructor(\"NullPointerException\", None))?"
    } else {
        "&__java_reflection_receiver"
    };
    let (argument_value, argument) = match operation {
        PublicMethodOperation::Lookup => {
            let slot = Slot::Argument(RustSlotShape::for_storage(
                crate::types::nullable_java_type(JavaType::String),
            ));
            let value = lower_expr_for_slot_with_refinements(argument, env, slot, ctx, refinements);
            (Some(ctx.render_runtime_expr(&value)), "__java_reflection_argument")
        }
        PublicMethodOperation::Invoke if matches!(argument, Expr::Literal(Literal::Null)) => {
            (None, "None")
        }
        PublicMethodOperation::Invoke => {
            let (value, shape) = stage(argument);
            let view = if shape.optional_element_type().is_some() {
                "__java_reflection_argument.as_ref().map(|value| value as &dyn std::any::Any)"
            } else {
                "Some(&__java_reflection_argument as &dyn std::any::Any)"
            };
            (Some(value), view)
        }
    };
    let invoke = match operation {
        PublicMethodOperation::Lookup => {
            format!("java_native_get_public_noarg_method_result({receiver}, {argument})")
        }
        PublicMethodOperation::Invoke => format!(
            "({receiver}).invoke_result({argument}, {:?}, {:?})",
            original.caller_binary_owner(), original.caller_package(),
        ),
    };
    let argument_stage = argument_value.as_ref().map_or_else(String::new, |value| {
        format!("let __java_reflection_argument = {}; ", value.text())
    });
    let mut parts = vec![&receiver_value];
    parts.extend(argument_value.iter());
    let value = crate::runtime_support::RenderedFragment::combine(
        format!(
            "(|| -> Result<_, JavaException> {{ let __java_reflection_receiver = {}; {argument_stage}{invoke} }})()",
            receiver_value.text(),
        ),
        &parts,
    ).requiring(crate::runtime_support::RuntimeNeed::NativeMethodReflection).into_expr();
    Some((apply_result_value_policy_from_ctx(value, ctx), result_shape(operation)))
}

pub(super) fn runtime_support_item(items: &[RustItem], ctx: LowerCtx<'_>) -> RustItem {
    let catalogue = method_catalogue(items, ctx);
    RustItem::Raw(format!("{}\n{catalogue}", include_str!("java_native_method_reflection.rs")))
}

fn method_catalogue(items: &[RustItem], ctx: LowerCtx<'_>) -> String {
    // The Native java.base String model has a complete, final ancestry and
    // no public close() in that ancestry. Other erased platform owners must
    // establish their own executable entry or complete negative evidence.
    let mut rows = vec!["        \"java.lang.String\" => Some(JavaNativePublicMethodLookup::Absent),".to_string()];
    if let Some(prepared) = ctx.prepared_original_types
        && prepared.matches_current_declaration_census(ctx.support_local_type_program)
        && prepared.validate_owned_hierarchy_environment().is_ok()
    {
        let originals = prepared.units().iter().flat_map(|unit| {
            crate::original_java_authority::source_declaration_sites(unit)
        }).collect::<Vec<_>>();
        for site in crate::original_java_authority::source_declaration_sites(ctx.program) {
            let owner = site.owner();
            if !ctx.source_emission.contains_declaration(owner) {
                continue;
            }
            let Some(names) = owner.source_names.as_ref() else { continue; };
            let mut candidates = originals.iter().filter(|site| {
                site.owner().source_names.as_ref() == Some(names)
            });
            let Some(original) = candidates.next().map(|site| site.owner()) else { continue; };
            if candidates.next().is_some() || !plain_final_declaration(original)
                || !plain_final_declaration(owner)
            {
                continue;
            }
            let mut declarations = original.members.iter().filter_map(|member| match member {
                Member::Method(method) if method.name == "close" && method.params.is_empty()
                    && method.modifiers.contains(&Modifier::Public) => Some(method),
                _ => None,
            });
            let Some(declaration) = declarations.next() else {
                rows.push(format!("        {:?} => Some(JavaNativePublicMethodLookup::Absent),", names.binary));
                continue;
            };
            if declarations.next().is_some() || declaration.modifiers.contains(&Modifier::Static)
                || declaration.return_type != JavaType::Void || !declaration.type_params.is_empty()
            {
                continue;
            }
            let Some(method_id) = declaration.original_type_context.as_ref().and_then(|syntax| {
                syntax.named_declaration_at(declaration.span, "method_declaration")
            }) else { continue; };
            let mut current = owner.members.iter().filter_map(|member| match member {
                Member::Method(method) if method.original_type_context.as_ref().and_then(|syntax| {
                    syntax.named_declaration_at(method.span, "method_declaration")
                }) == Some(method_id) => Some(method),
                _ => None,
            });
            let Some(method) = current.next() else { continue; };
            if current.next().is_some() {
                continue;
            }
            let Some((header, endpoint, checked)) = emitted_owning_endpoint(owner, method, items, ctx)
            else { continue; };
            let invocation = format!("{endpoint}(std::clone::Clone::clone(__java_header))");
            let invocation = if checked { invocation } else { format!("Ok({invocation})") };
            let package = names.binary.rsplit_once('.').map_or("", |(package, _)| package);
            let public = original.modifiers.contains(&Modifier::Public);
            rows.push(format!(
                "        {:?} => {{ static METHOD: JavaNativePublicMethod = JavaNativePublicMethod {{ \
                    binary: {:?}, package: {package:?}, declaring_class_is_public: {public}, name: \"close\", \
                    invoke: |__java_object| {{ let __java_header = \
                        java_erased_object_downcast_ref::<{header}, dyn std::any::Any>(__java_object)?; \
                        Some({invocation}) }}, }}; Some(JavaNativePublicMethodLookup::Found(&METHOD)) }},",
                names.binary, names.binary,
            ));
        }
    }
    format!(
        "fn java_native_public_noarg_method_lookup(binary: &str, name: &[u16]) -> Option<JavaNativePublicMethodLookup> {{\n\
            if !\"close\".encode_utf16().eq(name.iter().copied()) {{ return None; }}\n\
            match binary {{\n    // java2rust: public-method-catalogue-begin\n{}\n\
            // java2rust: public-method-catalogue-end\n        _ => None,\n    }}\n}}",
        rows.join("\n"),
    )
}

fn plain_final_declaration(ty: &TypeDecl) -> bool {
    ty.kind == TypeKind::Class && ty.modifiers.contains(&Modifier::Final)
        && ty.type_params.is_empty() && ty.extends.is_none() && ty.implements.is_empty()
        && !ty.members.iter().any(|member| matches!(member, Member::Unsupported { .. }))
}

pub(super) fn emitted_owning_endpoint(
    owner: &TypeDecl,
    method: &MethodDecl,
    items: &[RustItem],
    ctx: LowerCtx<'_>,
) -> Option<(String, String, bool)> {
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !placement.shared() || !placement.is_implemented() {
        return None;
    }
    let header = shared_storage_handle_rust_type(owner, ctx);
    let owner_name = rust_use_name_for_source_type(owner);
    let companion = outer_this_companion_constructor_name(
        &crate::java_signature::source_method_rust_name(method),
    );
    let mut endpoints = items.iter().filter_map(|item| match item {
        RustItem::Impl(implementation) if implementation.trait_name.is_none()
            && implementation.target == owner_name => Some(&implementation.functions),
        _ => None,
    }).flatten().filter(|function| function.name == companion);
    let endpoint = endpoints.next()?;
    if endpoints.next().is_some() || endpoint.receiver.is_some() || !endpoint.type_params.is_empty()
        || !matches!(endpoint.params.as_slice(), [receiver] if receiver.ty == header)
    {
        return None;
    }
    let checked = match endpoint.return_type.as_ref() {
        Some(ty) if ty == &crate::exception_lowering::exception_result_type(RustType::Unit) => true,
        None | Some(RustType::Unit) => false,
        _ => return None,
    };
    Some((emit::emit_type(&header), format!("{owner_name}::{companion}"), checked))
}
