//! Explicit Boolean value reads for the existing default scalar backend.
//! This grants no Boolean reference identity or java.lang.Number capability.
use super::*;

fn owner(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let ty = crate::types::without_nullable(ty);
    let JavaType::Named { name, args } = ty else {
        return false;
    };
    args.is_empty()
        && matches!(name.as_str(), "Boolean" | "java.lang.Boolean")
        && !java_type_is_in_scope_type_parameter(ty, ctx)
        && !env.type_env().is_type_parameter_name(name)
        && !crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        && crate::effective_facts::EffectiveFacts::new(ctx.facts).native_boxed_boolean(ty)
}

fn owned_transport(actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    if !owner(&actual.java_ty, env, ctx) {
        return None;
    }
    if !owner(actual.nominal_java_type(), env, ctx) {
        return None;
    }
    if !matches!(actual.ownership,
        OwnershipShape::Owned | OwnershipShape::CopyValue | OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow) {
        return None;
    }
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    if !captured_assignment_boolean_value_copy(&owned, ctx) {
        return None;
    }
    let full =
        rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations);
    let physical =
        rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
    if matches!(actual.ownership, OwnershipShape::Owned | OwnershipShape::CopyValue) {
        return (physical == full).then_some(owned);
    }
    let loan = |inner: &RustType| RustType::Ref {
        mutable: actual.ownership == OwnershipShape::MutableBorrow,
        lifetime: None,
        inner: Box::new(inner.clone()),
    };
    let full_loan = physical == loan(&full);
    let optional_loan = actual.optional_element_type().is_some()
        && physical == RustType::Option(Box::new(loan(&RustType::Bool)));
    (full_loan || optional_loan).then_some(owned)
}

pub(super) fn lower(
    call: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    _refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() || ctx.prepared_original_types.is_none() {
        return None;
    }
    let Expr::Call {
        origin,
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = call
    else {
        return None;
    };
    if !matches!(name.as_str(), "booleanValue" | "boolean_value") || !args.is_empty() {
        return None;
    }
    let site = origin.original_site()?;
    if site.original_name() != "booleanValue" {
        return None;
    }
    // Keep the operation attached to the actual original executable, rather
    // than accepting a synthetic method name against a coincidental Rust bool.
    if let Some(method) = ctx.current_method_decl {
        let declaration = method
            .original_type_context
            .as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        if site.executable_context()
            != &crate::original_java_authority::OriginalExecutableContext::NamedCallable(
                declaration.clone(),
            )
        {
            return None;
        }
    } else if let Some(constructor) = ctx.current_constructor_decl {
        let declaration = constructor
            .original_type_context
            .as_ref()?
            .named_declaration_at(constructor.span, "constructor_declaration")?;
        if site.executable_context()
            != &crate::original_java_authority::OriginalExecutableContext::NamedCallable(
                declaration.clone(),
            )
        {
            return None;
        }
    } else {
        let declaration = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
        let original = declaration
            .source_names
            .as_ref()?
            .original_declaration
            .as_ref()?;
        if original.original_source_arc().as_ref() != site.original_source()
            || site.source_span().start() < declaration.span.start()
            || site.source_span().end() > declaration.span.end()
        {
            return None;
        }
    }
    for spelling in ["Boolean", "java.lang.Boolean"] {
        if !crate::native_operation_backend::default_owner(spelling, ctx.facts)
            || !crate::native_operation_backend::default_member(
                spelling,
                "booleanValue",
                0,
                &[],
                ctx.facts,
            )
            || !crate::native_operation_backend::default_member(
                spelling,
                "boolean_value",
                0,
                &[],
                ctx.facts,
            )
        {
            return None;
        }
    }
    if let Some(selected) = resolved {
        if selected.kind != crate::java_ir::CallKind::Instance
            || !selected.invocation_is_consistent()
            || !selected.arg_target_types.is_empty()
            || selected.return_type != JavaType::Primitive(PrimitiveType::Boolean)
            || !matches!(
                selected.declaring_type.as_str(),
                "Boolean" | "java.lang.Boolean"
            )
            || !owner(
                &JavaType::Named {
                    name: selected.declaring_type.clone(),
                    args: vec![],
                },
                env,
                ctx,
            )
        {
            return None;
        }
        if let Some(invocation) = &selected.invocation {
            if invocation.declaration.java_name != "booleanValue"
                || !invocation.declaration.declared_params.is_empty()
            {
                return None;
            }
        }
    }
    // Static field storage remains authoritative even when a previous branch
    // proved a different read present. Each Java expression reads once anew.
    let actual =
        if let Some((owner, field)) = static_storage_field_decl_for_expr(receiver, env, ctx) {
            ctx.signatures.required_declared_field_shape(owner, field)
        } else {
            current_instance_field_shape_with_env(receiver, env, ctx)
                .unwrap_or_else(|| physical_call_value_shape(receiver, env, ctx))
        };
    #[cfg(test)] eprintln!("BOOLEAN_VALUE_PRODUCER method={:?} receiver={receiver:?} actual={actual:?}", ctx.current_method);
    let owned = owned_transport(&actual, env, ctx)?;
    let value = lower_expr_for_slot_with_refinements(
        receiver,
        env,
        Slot::Argument(owned.clone()),
        ctx,
        &ExprRefinements::default(),
    );
    let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
    let value = if owned.optional_element_type().is_some() {
        unwrap_required_java_value(value, ctx)
    } else {
        value
    };
    Some(RustExpr::shaped_as(
        RustExprShape::ResultPropagated,
        Some(RustSlotShape::for_storage(JavaType::Primitive(
            PrimitiveType::Boolean,
        ))),
        value,
    ))
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
class P {
 static int calls;
 static Boolean read(boolean missing) throws Exception {
  calls++; if(calls<0) throw new Exception("checked"); return missing ? null : true;
 }
 static boolean required() { Boolean value=true; return value.booleanValue(); }
 static boolean nullable(Boolean value) { return value.booleanValue(); }
 static boolean checked() throws Exception { return read(false).booleanValue(); }
 static boolean nullFlow() { return nullable(null); }
 static boolean probe(Boolean value) { return value.booleanValue(); }
}
"#;
    fn prepared(source: &str, name: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", source)]);
        native_path_original_contracts::prepared_batch_method(batch, "P", name)
    }
    #[test]
    fn original_boolean_value_reads_complete_nullable_and_checked_receivers_once() {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
        for name in ["required", "nullable", "checked"] {
            let (ctx, _, method) =
                native_path_original_contracts::prepared_batch_method(batch, "P", name);
            let owner = ctx
                .program
                .types
                .iter()
                .find(|ty| Some(ty.name.as_str()) == ctx.current_type)
                .unwrap();
            let function = lower_method(ctx.program, owner, method, ctx);
            let text = emit::emit_file(&RustFile {
                items: vec![RustItem::Function(function)],
            });
            assert!(!text.contains(".boolean_value("), "{text}");
            assert!(!text.contains("compile_error!"), "{text}");
            if name == "nullable" {
                assert!(text.contains("NullPointerException"), "{text}");
            }
            if name == "checked" {
                assert_eq!(text.matches("::read(").count(), 1, "{text}");
                assert!(text.contains('?'), "checked receiver completion: {text}");
            }
        }
    }
    #[test]
    fn original_boolean_value_rejects_same_bool_member_type_and_constructor_replacements() {
        let (ctx, env, method) = prepared(SOURCE, "probe");
        let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("actual call");
        };
        assert!(lower(call, &env, ctx, &ExprRefinements::default()).is_some());
        for provenance in [
            crate::facts::FactProvenance::UserOverride,
            crate::facts::FactProvenance::ExternalLibraryPack,
        ] {
            let mut facts = ctx.facts.clone();
            facts.external_crate_api_mapping_facts.push(
                crate::facts::ExternalCrateApiMappingFact {
                    receiver_type: "java.lang.Boolean".into(),
                    method_name: "booleanValue".into(),
                    arg_count: Some(0),
                    rust_name: "boolean_value".into(),
                    provenance,
                },
            );
            assert!(
                lower(
                    call,
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    },
                    &ExprRefinements::default()
                )
                .is_none()
            );
            let mut facts = ctx.facts.clone();
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: "java.lang.Boolean".into(),
                    rust_type_name: "bool".into(),
                    reference_identity_method: None,
                    provenance,
                },
            );
            assert!(
                lower(
                    call,
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    },
                    &ExprRefinements::default()
                )
                .is_none()
            );
            let mut facts = ctx.facts.clone();
            facts.external_crate_constructor_mapping_facts.push(
                crate::facts::ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: "java.lang.Boolean".into(),
                    arg_count: 0,
                    rust_type_name: Some("bool".into()),
                    rust_name: "new".into(),
                    provenance,
                },
            );
            assert!(
                lower(
                    call,
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    },
                    &ExprRefinements::default()
                )
                .is_none()
            );
        }
    }
    #[test]
    fn original_boolean_value_rejects_source_and_type_binder_receivers() {
        for source in [
            "class Boolean { boolean booleanValue(){return false;} } class P { static boolean probe(Boolean value){return value.booleanValue();} }",
            "interface Contract {boolean booleanValue();} class P<Boolean extends Contract> { boolean probe(Boolean value){return value.booleanValue();} }",
        ] {
            let (ctx, env, method) = prepared(source, "probe");
            let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else {
                panic!("actual call");
            };
            assert!(lower(call, &env, ctx, &ExprRefinements::default()).is_none());
        }
    }
}
