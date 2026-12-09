//! Positive-only Object to an authenticated owning SOURCE interface.
//! A failed positive query is unsupported, never evidence of Java nonmembership.
use super::*;
fn selected<'a>(
    target: &JavaType,
    ctx: LowerCtx<'a>,
) -> Option<&'a crate::source_interface_projection::SourceInterfaceProjectionPlan> {
    if ctx.representations.world_plan().is_jvm()
        || java_type_is_in_scope_type_parameter(target, ctx)
        || crate::types::nullable_element_type(target).is_some()
    {
        return None;
    }
    let JavaType::Named { name, args } = target else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let interface = ctx.representations.current_source_declaration_in_program(
        name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    if interface.kind != TypeKind::Interface
        || !interface.type_params.is_empty()
        || !ctx
            .source_emission
            .contains_exact_named_declaration(interface)
    {
        return None;
    }

    let _lease = crate::source_interface_projection::acquire_catalog_lease_with_source_context(
        ctx.facts,
        ctx.representations,
        ctx.support_local_type_program,
        ctx.signatures,
        ctx.source_emission,
    )?;
    let mut shape = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations,
        JavaType::Named {
            name: interface.name.clone(),
            args: vec![],
        },
    );
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if !matches!(
        shape.dispatch,
        DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. }
    ) {
        return None;
    }
    let plan = crate::source_interface_projection::selected_capability_plan(&shape, ctx.facts)?;
    if !plan.target_aliases.contains(target)
        || plan.canonical_copy_contract.is_none()
        || shape != plan.owned_shape
        || emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &shape,
            ctx.facts,
            ctx.representations,
        )) != plan.owned_rust_type
    {
        return None;
    }
    crate::source_interface_projection::current_header_copy_contract(
        &shape,
        Some(ctx.support_local_type_program),
        Some(ctx.signatures),
        ctx.facts,
        ctx.representations,
    )?;
    // support(plan) also contains direct positive leaf arms. Every referenced
    // header must belong to an actual emitted current source definition.
    if !plan.arms.is_empty() {
        // Replay each current declaration's header proof once within this
        // catalogue lease. Keep multiplicity: two authorities for the same
        // physical header must still refuse every matching arm.
        let mut header_counts = std::collections::BTreeMap::new();
        for leaf in ctx.support_local_type_program.types.iter().flat_map(type_decl_and_nested_types) {
            if !ctx.source_emission.contains_exact_named_declaration(leaf) { continue; }
            if let Some(header) = crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
                leaf, ctx.support_local_type_program, ctx.source_summary_type_program,
                ctx.facts, ctx.representations, ctx.signatures,
            ) {
                *header_counts.entry(header.physical_header).or_insert(0usize) += 1;
            }
        }
        for arm in &plan.arms {
            if header_counts.get(&arm.carrier) != Some(&1) { return None; }
        }
    }
    Some(plan)
}

/// Emit the existing positive factory/predicate generator once per output,
/// only for current owned interface contracts whose referenced bodies deploy.
pub(super) fn support(ctx: LowerCtx) -> Vec<RustItem> {
    let mut items = Vec::new();
    let mut names = BTreeSet::new();
    for interface in ctx
        .support_local_type_program
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
        .filter(|ty| ty.kind == TypeKind::Interface && ty.type_params.is_empty())
    {
        let ty = JavaType::Named {
            name: interface.name.clone(),
            args: vec![],
        };
        if let Some(plan) = selected(&ty, ctx) {
            if names.insert(plan.factory.clone()) {
                items.push(RustItem::Raw(crate::source_interface_projection::support(
                    plan,
                )));
            }
        }
    }
    items
}

pub(super) fn actual_shape(
    target: &JavaType,
    source: &RustSlotShape,
    ctx: LowerCtx,
) -> Option<RustSlotShape> {
    if source.dispatch != DispatchShape::ErasedObject {
        return None;
    }
    let plan = selected(target, ctx)?;
    let nullable = match &source.java_ty {
        JavaType::Nullable(inner) if !matches!(inner.as_ref(), JavaType::Nullable(_)) => true,
        _ if source.optional_element_type().is_none() => false,
        _ => return None,
    };
    let mut shape = plan.owned_shape.clone();
    if nullable {
        shape.java_ty = crate::types::optional_java_type(shape.java_ty);
    }
    Some(shape)
}
/// Value-level entry projection. Callers must separately authenticate the
/// original lambda and native SAM's logical input; this does not mint a cast
/// syntax site or reinterpret an erased physical parameter as a SOURCE value.
pub(super) fn callback_entry_value(
    target: &JavaType,
    source: &RustSlotShape,
    value: RustExpr,
    ctx: LowerCtx,
) -> Option<(RustSlotShape, RustExpr)> {
    let produced = actual_shape(target, source, ctx)?;
    let plan = selected(target, ctx)?;
    let positive = format!("{}_positive", plan.factory);
    let predicate = format!("{}_positive", plan.predicate);
    let query = |borrow: &str| {
        format!(
            "match {positive}({borrow}) {{ Some(__java_source_header) => __java_source_header, \
         None => match {predicate}({borrow}) {{ Some(false) => return Err(JavaException::new(\"ClassCastException\", \
         \"invalid native callback SOURCE input\")), _ => panic!(\"unsupported native callback SOURCE input: \
         original reference capability is not proved\") }} }}"
        )
    };
    let value = emit::emit_expr(&value);
    let text = if source.optional_element_type().is_some() {
        format!(
            "match ({value}).as_ref() {{ None => None, Some(__java_source_item) => Some({}) }}",
            query("__java_source_item")
        )
    } else {
        // Keep a temporary owner's lifetime across both capability probes;
        // even an effectful completed value is evaluated only once.
        format!("{{ let __java_entry_input = &({value}); {} }}", query("__java_entry_input"))
    };
    Some((produced, RustExpr::raw_leaf(text)))
}

pub(super) fn current_cast_site(
    origin: &crate::original_java_authority::TypeOperationExprOrigin,
    ctx: LowerCtx,
) -> Option<()> {
    let site = origin.original_site()?;
    if site.kind() != crate::original_java_authority::TypeOperationKind::Cast {
        return None;
    }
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
    } else if let Some(ctor) = ctx.current_constructor_decl {
        let declaration = ctor
            .original_type_context
            .as_ref()?
            .named_declaration_at(ctor.span, "constructor_declaration")?;
        if site.executable_context()
            != &crate::original_java_authority::OriginalExecutableContext::NamedCallable(
                declaration.clone(),
            )
        {
            return None;
        }
    } else {
        return None;
    }
    Some(())
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Cast {
        origin,
        ty,
        expr: source,
    } = expr
    else {
        return None;
    };
    current_cast_site(origin, ctx)?;
    let actual = physical_call_value_shape(source, env, ctx);
    let actual =
        refined_non_null_erased_source_shape(actual.clone(), source, refinements, ctx.facts)
            .unwrap_or(actual);
    let produced = actual_shape(ty, &actual, ctx)?;
    let plan = selected(ty, ctx)?;
    // Borrow the actual transport carrier. Moving Box<dyn Any> or cloning its
    // payload would change subsequent Object reads or Java reference identity.
    // A requested optional borrow slot may materialize an owned erased
    // payload. Lower the producer in its actual ABI instead, complete it
    // once, and keep its owner alive while querying the owning interface.
    let completed = lower_expr_with_refinements(source, env, ctx, refinements);
    let completed = apply_result_propagation_policy_from_ctx(completed, source, env, ctx);
    let owner = RustExpr::Var("__java_interface_owner".into());
    let positive = format!("{}_positive", plan.factory);
    let query = |value| {
        let call = function_call_projection(RustExpr::path([positive.as_str()]), vec![value]);
        RustExpr::Match{expr:Box::new(call),arms:vec![
            RustMatchArm{pattern:"Some(__java_interface_header)".into(),body:RustExpr::Var("__java_interface_header".into())},
            RustMatchArm{pattern:"None".into(),body:RustExpr::MacroCall{macro_name:"panic".into(),args:vec![RustExpr::Literal(
                "\"unsupported native SOURCE interface cast: runtime reference has no proven original interface capability\"".into())]}},
        ]}
    };
    let value = if actual.optional_element_type().is_some() {
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(owner.clone(), "as_ref", vec![]),
            "map",
            vec![RustExpr::Closure {
                is_move: false,
                params: vec![RustClosureParam {
                    pattern: "__java_interface_source".into(),
                    ty: None,
                }],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(query(RustExpr::Var(
                    "__java_interface_source".into(),
                )))),
            }],
        )
    } else {
        query(owner)
    };
    Some(RustExpr::shaped_as(
        RustExprShape::OwnedRecovery,
        Some(produced),
        RustExpr::Block {
            stmts: vec![RustStmt::Let {
                mutable: false,
                name: "__java_interface_owner".into(),
                ty: None,
                value: Some(force_shared_borrow_projection(RustExpr::Grouped(Box::new(completed)))),
            }],
            tail: Some(Box::new(value)),
        },
    ))
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
import java.util.List;import java.util.ArrayList;
class P {
 interface API {int read();}
 abstract static class Base implements API {int state;public int read(){return state;}}
 static class Child extends Base {final List<String> values=new ArrayList<>();public Child(){}}
 static Object owned(){return new Child();}
 static Object checked(boolean fail,boolean absent) throws Exception {if(fail)throw new Exception("checked");return absent?null:new Child();}
 static API cast(Object value){return (API)value;}
 static API checkedCast(boolean fail,boolean absent)throws Exception{return (API)checked(fail,absent);}
 static API localNull(){Object value=null;return (API)value;}
 static API canonical(){Object value=new Child();return (API)value;}
 static <API> API binder(Object value){return (API)value;}
 static boolean reuse(Object value){API a=(API)value;return value==a;}
 static int run(){return ((API)owned()).read();}
}
"#;
    fn context(name: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
        native_path_original_contracts::prepared_batch_method(batch, "P", name)
    }
    #[test]
    fn original_object_interface_cast_uses_positive_current_owned_factory_and_keeps_unknown_unsupported()
     {
        let (ctx, env, method) = context("cast");
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original cast")
        };
        let value = lower(expr, &env, ctx, &ExprRefinements::default())
            .expect("current nested original interface cast");
        let text = emit::emit_expr(&value);
        assert!(text.contains("_positive("), "{text}");
        assert!(
            text.contains("unsupported native SOURCE interface cast"),
            "{text}"
        );
        assert!(
            !text.contains("ClassCastException"),
            "unknown positive query is not negative coverage: {text}"
        );
        assert_eq!(value.recorded_shape(), Some(RustExprShape::OwnedRecovery));
        let helpers = emit::emit_file(&RustFile {
            items: support(ctx),
        });
        assert!(
            helpers.contains("java_source_interface_projection::<"),
            "{helpers}"
        );
        assert!(
            helpers.contains("Child") && helpers.contains("downcast_ref"),
            "{helpers}"
        );
        assert!(
            !helpers.contains("downcast_ref::<std::rc::Rc<P_Base>>"),
            "abstract declarations cannot be executable recovery arms: {helpers}"
        );
    }
    #[test]
    fn original_nullable_checked_object_interface_cast_completes_once_without_npe() {
        let (ctx, env, method) = context("checked_cast");
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original cast")
        };
        let value =
            lower(expr, &env, ctx, &ExprRefinements::default()).expect("nullable checked result");
        let text = emit::emit_expr(&value);
        assert_eq!(text.matches("::checked(").count(), 1, "{text}");
        assert!(text.contains('?') && !text.contains("??"), "{text}");
        assert!(text.contains("let __java_interface_owner = &("), "{text}");
        assert!(!text.contains("java_clone_erased_object_ref"), "a checked temporary must be borrowed in its actual ABI: {text}");
        assert!(text.contains(".map(|__java_interface_source|"), "{text}");
        assert!(!text.contains("NullPointerException"), "{text}");
        assert!(
            value
                .recorded_slot_shape()
                .unwrap()
                .optional_element_type()
                .is_some()
        );
        let (ctx, _, method) = context("reuse");
        let owner = find_context_type_decl_by_erased_name(ctx, "P").unwrap();
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(lower_method(
                ctx.program,
                owner,
                method,
                ctx,
            ))],
        });
        assert!(
            !text.contains("let __java_erased_object_value = value;"),
            "Object must remain available: {text}"
        );
        assert!(!text.contains("compile_error!"), "{text}");
    }
    #[test]
    fn original_null_and_canonical_object_interface_casts_keep_source_storage_and_binder_authority()
    {
        for name in ["local_null", "canonical"] {
            let (ctx, _, method) = context(name);
            let owner = find_context_type_decl_by_erased_name(ctx, "P").unwrap();
            let text = emit::emit_file(&RustFile {
                items: vec![RustItem::Function(lower_method(
                    ctx.program,
                    owner,
                    method,
                    ctx,
                ))],
            });
            assert!(!text.contains("compile_error!"), "{name}: {text}");
            assert!(text.contains("_positive("), "{name}: {text}");
            assert!(
                !text.contains("NullPointerException"),
                "{name}: a reference cast never dereferences: {text}"
            );
            if name == "local_null" {
                assert!(text.contains(".map(|__java_interface_source|"), "{text}");
                assert!(text.contains("let __java_interface_owner = &("), "{text}");
                assert!(!text.contains("java_clone_erased_object_ref"), "a nullable local must not materialize an owned erased clone: {text}");
            }
        }
        let (ctx, env, method) = context("binder");
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("actual binder cast")
        };
        assert!(
            lower(expr, &env, ctx, &ExprRefinements::default()).is_none(),
            "method binder cannot borrow nested API"
        );
    }
    #[test]
    fn original_object_interface_cast_refuses_stale_catalogue_replaced_owner_and_detached_operator()
    {
        let (ctx, env, method) = context("cast");
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original cast")
        };
        assert!(lower(expr, &env, ctx, &ExprRefinements::default()).is_some());
        let mut facts = ctx.facts.clone();
        facts.invalidate_source_interface_projection_catalog();
        assert!(
            lower(
                expr,
                &env,
                LowerCtx {
                    facts: &facts,
                    ..ctx
                },
                &ExprRefinements::default()
            )
            .is_none()
        );
        let mut detached = expr.clone();
        let Expr::Cast { origin, .. } = &mut detached else {
            unreachable!()
        };
        *origin = Default::default();
        assert!(lower(&detached, &env, ctx, &ExprRefinements::default()).is_none());
        let mut facts = ctx.facts.clone();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "P.API".into(),
                rust_type_name: "__JavaReferenceP_API".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(
            lower(
                expr,
                &env,
                LowerCtx {
                    facts: &facts,
                    ..ctx
                },
                &ExprRefinements::default()
            )
            .is_none()
        );
        let mut repeated = ctx.support_local_type_program.clone();
        repeated.types.extend(ctx.support_local_type_program.types.iter().cloned());
        assert!(
            lower(expr, &env, LowerCtx { support_local_type_program: &repeated, ..ctx },
                &ExprRefinements::default()).is_none(),
            "repeated source authorities cannot grant an unambiguous current header"
        );
    }
}
