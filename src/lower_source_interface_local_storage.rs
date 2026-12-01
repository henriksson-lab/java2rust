//! A local owns an interface adapter created by its initializer. A borrowed
//! interface parameter remains a loan; this rule concerns new local storage.
use super::*;

#[derive(Clone)]
pub(super) struct Plan {
    shape: RustSlotShape,
    initializer: Initializer,
}

#[derive(Clone)]
enum Initializer {
    Header {
        expression: Expr,
        actual: RustSlotShape,
        header: RustType,
    },
    Null,
    Conditional {
        condition: Expr,
        yes: Box<Initializer>,
        no: Box<Initializer>,
    },
}

impl Plan {
    pub(super) fn shape(&self) -> &RustSlotShape {
        &self.shape
    }

    pub(super) fn lower_initializer(
        &self,
        env: &ShapeEnv,
        ctx: LowerCtx,
        refinements: &ExprRefinements,
    ) -> RustExpr {
        let value = self.initializer.lower(&self.shape, env, ctx, refinements);
        // Each condition has completed its own checked boundary; SOURCE header
        // copies and the selected From adapter introduce no Java exception.
        RustExpr::shaped_as(
            RustExprShape::ResultPropagated,
            Some(self.shape.clone()),
            value,
        )
    }
}

impl Initializer {
    fn lower(
        &self,
        target: &RustSlotShape,
        env: &ShapeEnv,
        ctx: LowerCtx,
        refinements: &ExprRefinements,
    ) -> RustExpr {
        match self {
            Self::Null => RustExpr::path(["None"]),
            Self::Conditional { condition, yes, no } => {
                let condition_value = lower_expr_for_slot_with_refinements(
                    condition,
                    env,
                    condition_slot(),
                    ctx,
                    refinements,
                );
                let condition_value =
                    apply_result_propagation_policy_from_ctx(condition_value, condition, env, ctx);
                RustExpr::If {
                    condition: Box::new(condition_value),
                    then_expr: Box::new(yes.lower(target, env, ctx, refinements)),
                    else_expr: Box::new(no.lower(target, env, ctx, refinements)),
                }
            }
            Self::Header {
                expression,
                actual,
                header,
            } => {
                // Only a named owning header is selected below. Borrow it
                // before copying so the existing Java local is never moved
                // into a newly constructed interface wrapper.
                // This copy consumes the declared physical header carrier.
                // A surrounding non-null branch can refine a Var read to its
                // payload, but does not remove the Option stored in that Var.
                let value = lower_expr_with_refinements(
                    expression, env, ctx, &ExprRefinements::default(),
                );
                let clone = |reference| {
                    function_call_projection(
                        RustExpr::TraitAssociatedPath {
                            ty: header.clone(),
                            trait_name: "std::clone::Clone".into(),
                            member: "clone".into(),
                        },
                        vec![reference],
                    )
                };
                let copied = if actual.optional_element_type().is_some() {
                    receiver_method_call_projection_exact(
                        receiver_method_call_projection_exact(value, "as_ref", vec![]),
                        "map",
                        vec![single_untyped_closure_expr(
                            "__java_source_local_header",
                            clone(RustExpr::Var("__java_source_local_header".into())),
                        )],
                    )
                } else {
                    clone(force_shared_borrow_projection(value))
                };
                lower_source_subtype_to_supertype_slot(
                    &copied,
                    actual,
                    &Slot::Assignment(target.clone()),
                    env,
                    ctx,
                )
                .unwrap_or_else(|| {
                    crate::unsupported::compile_error_expr(
                        "selected SOURCE interface local lost its current owning adapter",
                    )
                })
            }
        }
    }
}

pub(super) fn plan(
    declared: &JavaType,
    current: &RustSlotShape,
    initializer: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<Plan> {
    if ctx.representations.world_plan().is_jvm()
        || !matches!(
            current.ownership,
            OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
        )
        || !matches!(current.view, ViewShape::Native | ViewShape::DynTraitView)
        || !matches!(
            current.dispatch,
            DispatchShape::Concrete
                | DispatchShape::DynTrait { .. }
                | DispatchShape::BoxedDynTrait { .. }
                | DispatchShape::ReferenceDynTrait { .. }
        )
    {
        return None;
    }
    let declared = crate::types::without_nullable(declared);
    let JavaType::Named { name, args } = declared else {
        return None;
    };
    if !args.is_empty()
        || env.type_env().is_type_parameter_name(name)
        || java_type_is_in_scope_type_parameter(declared, ctx)
    {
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
        || source_type_lowers_as_replacement_dispatch_item(interface, ctx)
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
    let canonical = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations,
        JavaType::Named {
            name: interface.name.clone(),
            args: vec![],
        },
    );
    let selected =
        crate::source_interface_projection::selected_capability_plan(&canonical, ctx.facts)?;
    if selected.canonical_copy_contract.is_none()
        || !selected.target_aliases.contains(declared)
        || !matches!(
            selected.owned_shape.dispatch,
            DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. }
        )
    {
        return None;
    }
    for ty in [&current.java_ty, current.nominal_java_type()] {
        if !selected
            .target_aliases
            .contains(crate::types::without_nullable(ty))
        {
            return None;
        }
    }
    let mut target = current.clone();
    target.ownership = OwnershipShape::Owned;
    target.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    target.dispatch = selected.owned_shape.dispatch.clone();
    target.view = selected.owned_shape.view.clone();
    // Compare complete storage domains independently from the spelling and
    // single optional shell of this actual local declaration.
    let mut required = target.clone();
    required.java_ty = selected.owned_shape.java_ty.clone();
    required.nominal_java_ty = selected.owned_shape.nominal_java_ty.clone();
    if required != selected.owned_shape {
        return None;
    }
    crate::source_interface_projection::current_header_copy_contract(
        &required,
        Some(ctx.support_local_type_program),
        Some(ctx.signatures),
        ctx.facts,
        ctx.representations,
    )?;
    if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &required,
        ctx.facts,
        ctx.representations,
    )) != selected.owned_rust_type
    {
        return None;
    }

    fn collect(
        expression: &Expr,
        target: &RustSlotShape,
        selected: &crate::source_interface_projection::SourceInterfaceProjectionPlan,
        interface: &TypeDecl,
        env: &ShapeEnv,
        ctx: LowerCtx,
    ) -> Option<Initializer> {
        match expression {
            Expr::Literal(Literal::Null) if target.optional_element_type().is_some() => {
                Some(Initializer::Null)
            }
            Expr::Ternary {
                condition,
                then_expr,
                else_expr,
                ..
            } => Some(Initializer::Conditional {
                condition: condition.as_ref().clone(),
                yes: Box::new(collect(then_expr, target, selected, interface, env, ctx)?),
                no: Box::new(collect(else_expr, target, selected, interface, env, ctx)?),
            }),
            Expr::Var(name, _) => {
                if env.local_shape(name).is_none() || env.binding_id(name).is_none() {
                    return None;
                }
                let actual = physical_call_value_shape(expression, env, ctx);
                let copy = current_source_reference_header_copy(&actual, ctx)?;
                if env.type_env().is_type_parameter_name(&copy.owner)
                    || !selected.arms.iter().any(|arm| arm.carrier == copy.header)
                    || actual.optional_element_type().is_some()
                        && target.optional_element_type().is_none()
                {
                    return None;
                }
                let source = ctx.representations.current_source_declaration_in_program(
                    &copy.owner,
                    ctx.facts,
                    ctx.support_local_type_program,
                )?;
                if !ctx.source_emission.contains_exact_named_declaration(source)
                    || source_type_lowers_as_replacement_dispatch_item(source, ctx)
                    || !crate::representation_lowering::implemented_interfaces_for_type(
                        ctx.support_local_type_program,
                        source,
                    )
                    .contains(&interface.name)
                    || !source_subtype_conversion_available(&copy.owner, &interface.name, ctx)
                {
                    return None;
                }
                let header = rust_type_for_slot_with_facts_and_representations(
                    &crate::conversion_plan::optional_element_slot_shape(
                        &copy.shape,
                        crate::types::without_nullable(&copy.shape.java_ty).clone(),
                    ),
                    ctx.facts,
                    ctx.representations,
                );
                if emit::emit_type(&header) != copy.header {
                    return None;
                }
                // Reuse the actual selected SOURCE conversion, not the text
                // of a From impl or an assumed trait-object unsizing rule.
                lower_source_subtype_to_supertype_slot(
                    &RustExpr::Var("__java_source_header_proof".into()),
                    &actual,
                    &Slot::Assignment(target.clone()),
                    env,
                    ctx,
                )?;
                Some(Initializer::Header {
                    expression: expression.clone(),
                    actual,
                    header,
                })
            }
            // Matching interface loans, arbitrary factories and casts retain
            // their existing planner. No independent alias/birth authority is
            // invented for this bounded named-class conversion rule.
            _ => None,
        }
    }
    let initializer = collect(initializer, &target, selected, interface, env, ctx)?;
    fn has_header(value: &Initializer) -> bool {
        match value {
            Initializer::Header { .. } => true,
            Initializer::Conditional { yes, no, .. } => has_header(yes) || has_header(no),
            Initializer::Null => false,
        }
    }
    has_header(&initializer).then_some(Plan {
        shape: target,
        initializer,
    })
}

#[cfg(test)]
mod contracts {
    use super::*;

    #[test]
    fn original_conditional_class_headers_select_owned_interface_local_storage() {
        let source = include_str!(
            "../tests/fixtures/native_nullable_trait_reborrow/NativeNullableTraitReborrowProbe.java"
        );
        let batch = native_path_original_contracts::prepared_original_batch(vec![(
            "NativeNullableTraitReborrowProbe.java",
            source,
        )]);
        let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(
            batch,
            "NativeNullableTraitReborrowProbe",
            "exercise",
        );
        let owner =
            find_context_type_decl_by_erased_name(ctx, "NativeNullableTraitReborrowProbe").unwrap();
        let signature = ctx.signatures.required_method_signature(owner, method);
        for local in signature.locals() {
            env.insert_local_shape_with_java_type_and_binding(
                local.name(),
                local.shape().clone(),
                local.java_ty().clone(),
                Some(local.binding().clone()),
            );
        }
        let (declared, initializer, binding) = method
            .body
            .as_ref()
            .unwrap()
            .statements
            .iter()
            .find_map(|stmt| match stmt {
                Stmt::VarDecl {
                    source_name,
                    ty,
                    initializer: Some(initializer),
                    binding: Some(binding),
                    ..
                } if source_name == "p" => Some((ty, initializer, binding)),
                _ => None,
            })
            .unwrap();
        let current = signature
            .locals()
            .iter()
            .find(|local| local.binding() == binding)
            .unwrap()
            .shape();
        let selected = plan(declared, current, initializer, &env, ctx).unwrap_or_else(|| {
            panic!("original class-to-interface initializer requires owning storage: {current:?}")
        });
        assert_eq!(selected.shape().ownership, OwnershipShape::Owned);
        assert_eq!(
            selected.shape().optional_element_type().is_some(),
            current.optional_element_type().is_some()
        );
        let text =
            emit::emit_expr(&selected.lower_initializer(&env, ctx, &ExprRefinements::default()));
        assert_eq!(text.matches("std::convert::Into::<").count(), 2, "{text}");
        assert!(
            text.contains("Clone>::clone(&left)") && text.contains("Clone>::clone(&right)"),
            "{text}"
        );
        assert!(
            !text.contains("&mut std::convert") && !text.contains("compile_error!"),
            "{text}"
        );

        // An existing interface loan is a different case: this rule must not
        // turn it into owning storage merely because the same interface has
        // canonical creation arms elsewhere in the program.
        assert!(
            plan(
                declared,
                current,
                &Expr::Var("p".into(), Default::default()),
                &env,
                ctx
            )
            .is_none()
        );
        let mut bad = current.clone();
        bad.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
        assert!(plan(declared, &bad, initializer, &env, ctx).is_none());
        let mut borrowed = env.clone();
        for name in ["left", "right"] {
            let mut shape = borrowed.local_shape(name).unwrap().clone();
            shape.ownership = OwnershipShape::SharedBorrow;
            borrowed.insert_local_shape(name, shape);
        }
        assert!(plan(declared, current, initializer, &borrowed, ctx).is_none());
        let empty = std::sync::Arc::new(crate::source_emission::SourceEmissionPlan::default());
        assert!(
            plan(
                declared,
                current,
                initializer,
                &env,
                LowerCtx {
                    source_emission: &empty,
                    ..ctx
                }
            )
            .is_none()
        );
        let JavaType::Named { name, .. } = crate::types::without_nullable(declared) else {
            panic!("SOURCE interface");
        };
        let mut shadow = env.clone();
        shadow.insert_type_param_declaration(name, None);
        assert!(plan(declared, current, initializer, &shadow, ctx).is_none());
        for provenance in [
            crate::facts::FactProvenance::UserOverride,
            crate::facts::FactProvenance::ExternalLibraryPack,
        ] {
            let mut facts = ctx.facts.clone();
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: name.clone(),
                    rust_type_name: "__JavaReferenceNativeNullableTraitReborrowProbe_Provider"
                        .into(),
                    reference_identity_method: None,
                    provenance,
                },
            );
            assert!(
                plan(
                    declared,
                    current,
                    initializer,
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    }
                )
                .is_none()
            );
        }
    }
}
