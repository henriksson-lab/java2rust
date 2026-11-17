//! Real immutable native boxing followed by the closed canonical operation.
use super::*;
use crate::coercion::apply_shape_coercion_plan;
use crate::rust_ir::RustExpr;
use crate::storage_strategy::StoragePlacement;
fn boxed(primitive: PrimitiveType) -> RustSlotShape {
    RustSlotShape::for_storage(crate::java_number_plan::numeric_wrapper_java_type(primitive).unwrap())
}
fn object(sync: bool) -> RustSlotShape {
    let mut shape = RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
    shape.ownership = OwnershipShape::Owned;
    shape.dispatch = DispatchShape::ErasedObject;
    shape.erased_reference_storage.require_canonical_at(&[]);
    shape.native_allocation = if sync { StoragePlacement::new(true, false, true) } else { Default::default() };
    shape
}
fn text(expr: &RustExpr) -> String { crate::emit::emit_expr(expr) }
fn source(facts: &mut FactSet, name: &str, provenance: crate::facts::FactProvenance) {
    facts.type_capability_overrides.push(crate::facts::TypeCapabilityOverride {
        type_name: name.into(), copy: None, clone: None, string_like: None,
        sequence_like: None, implements: vec![], extends: None, final_type: None,
        object_safe_trait: None, provenance,
    });
}
#[test]
fn all_six_exact_boxed_headers_use_closed_local_and_sync_operations() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    for primitive in [PrimitiveType::Byte, PrimitiveType::Short, PrimitiveType::Int,
        PrimitiveType::Long, PrimitiveType::Float, PrimitiveType::Double] {
        for sync in [false, true] {
            let actual = boxed(primitive); let target = object(sync);
            let receipt = native_boxed_canonical_erasure_plan(&actual, &target, &facts).unwrap();
            assert_eq!(receipt.actual(), &actual); assert_eq!(receipt.target(), &target);
            let plan = shape_coercion_plan_with_facts(&actual, &target, &facts);
            assert!(plan.unsupported_diagnostics().is_empty(), "{plan:?}");
            let value = apply_shape_coercion_plan(RustExpr::Var("existing".into()), &plan);
            let emitted = text(&value);
            assert_eq!(emitted.matches("existing").count(), 1, "{emitted}");
            assert!(emitted.contains(receipt.factory_method()), "{emitted}");
            assert!(emitted.contains(receipt.factory_owner()), "{emitted}");
            assert!(!emitted.contains("Clone") && !emitted.contains("value_of") && !emitted.contains("Any"), "{emitted}");
            assert_eq!(value.recorded_slot_shape(), Some(plan.target()));
        }
    }
}
#[test]
fn primitive_birth_and_optional_transport_apply_factory_once_after_operand() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
    for sync in [false, true] {
        let required = object(sync);
        let birth = native_numeric_reference_birth_plan(&actual, &required, &facts).unwrap();
        let value = apply_shape_coercion_plan(RustExpr::Var("operand".into()), birth.coercion());
        let emitted = text(&value);
        assert_eq!(emitted.matches("JavaBoxedInteger::value_of(operand)").count(), 1, "{emitted}");
        assert_eq!(emitted.matches("from_java_boxed_integer_with_object_equals").count(), 1, "{emitted}");
        let mut target = required.clone(); target.java_ty = crate::types::nullable_java_type(target.java_ty);
        let plan = shape_coercion_plan_with_facts(&actual, &target, &facts);
        assert!(plan.unsupported_diagnostics().is_empty(), "{plan:?}");
        let emitted = text(&apply_shape_coercion_plan(RustExpr::Var("operand".into()), &plan));
        assert_eq!(emitted.matches("value_of").count(), 1, "{emitted}");
        assert!(emitted.contains("Some("), "{emitted}");
        let mut loan = boxed(PrimitiveType::Int);
        loan.java_ty = crate::types::nullable_java_type(loan.java_ty);
        let plan = shape_coercion_plan_with_facts(&loan, &target, &facts);
        assert!(plan.unsupported_diagnostics().is_empty(), "{plan:?}");
        let emitted = text(&apply_shape_coercion_plan(RustExpr::Var("maybe".into()), &plan));
        assert!(emitted.contains(".map("), "None must pass through without factory invocation: {emitted}");
        assert_eq!(emitted.matches("from_java_boxed_integer_with_object_equals").count(), 1, "{emitted}");
    }
}
#[test]
fn closed_operation_keeps_completed_result_and_operand_evaluation_inside_factory() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = boxed(PrimitiveType::Int);
    let plan = shape_coercion_plan_with_facts(&actual, &object(false), &facts);
    let operand = crate::coercion::propagate_result_projection(RustExpr::raw_leaf("parse_once()"));
    let value = apply_shape_coercion_plan(operand, &plan);
    let emitted = text(&value);
    assert_eq!(emitted.matches("parse_once()").count(), 1, "{emitted}");
    assert_eq!(emitted.matches('?').count(), 1, "{emitted}");
    assert!(crate::coercion::expr_is_result_propagated(&value), "{value:?}");
}
#[test]
fn physical_schema_and_foreign_or_replaced_owner_cannot_borrow_factory() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = boxed(PrimitiveType::Int); let target = object(false);
    for name in ["Integer", "foreign.Integer", "java.lang.Boolean"] {
        let mut bad = actual.clone(); bad.java_ty = crate::parser::parse_type(name);
        assert!(native_boxed_canonical_erasure_plan(&bad, &target, &facts).is_none());
    }
    let mut bad = actual.clone(); bad.nominal_java_ty = Some(crate::parser::parse_type("foreign.Integer"));
    assert!(native_boxed_canonical_erasure_plan(&bad, &target, &facts).is_none());
    for ownership in [OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow, OwnershipShape::CopyValue] {
        let mut bad = actual.clone(); bad.ownership = ownership;
        assert!(native_boxed_canonical_erasure_plan(&bad, &target, &facts).is_none());
    }
    let mut bad = actual.clone(); bad.native_allocation = StoragePlacement::new(true, true, false);
    assert!(native_boxed_canonical_erasure_plan(&bad, &target, &facts).is_none());
    let mut bad = actual.clone(); bad.nested_native_allocations.push((vec![0], StoragePlacement::new(true,false,true)));
    assert!(native_boxed_canonical_erasure_plan(&bad, &target, &facts).is_none());
    for owner in ["java.lang.Integer", "java.lang.Object"] {
        for provenance in [crate::facts::FactProvenance::ParsedSource,
            crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
            let mut replaced = facts.clone(); source(&mut replaced, owner, provenance);
            assert!(native_boxed_canonical_erasure_plan(&actual, &target, &replaced).is_none(), "{owner}");
        }
    }
    let mut replaced = facts.clone();
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Integer".into(), rust_type_name: "JavaBoxedInteger".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(native_boxed_canonical_erasure_plan(&actual, &target, &replaced).is_none());
    // A lexical same-leaf SOURCE declaration is distinct from compiler boxing's FQN.
    let mut shadow = facts.clone(); source(&mut shadow, "Integer", crate::facts::FactProvenance::ParsedSource);
    assert_eq!(native_boxed_numeric_default_owner(&actual.java_ty, &shadow), Some(PrimitiveType::Int));
    assert!(native_boxed_canonical_erasure_plan(&actual, &target, &shadow).is_some());
}
#[test]
fn attached_builtin_virtual_operations_cannot_bypass_selected_member_providers() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = boxed(PrimitiveType::Int); let target = object(false);
    for receiver in ["java.lang.Integer", "java.lang.Object"] {
        for (method, arity) in [("equals", 1), ("hashCode", 0)] {
            let mut replaced = facts.clone();
            replaced.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
                receiver_type: Some(receiver.into()), method_name: method.into(),
                arg_count: Some(arity), returns_result: true,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
            let mut effect_replaced = facts.clone();
            let mut effect = facts.external_api_effect_facts.first().expect("real native effect catalogue").clone();
            effect.receiver_type = Some(receiver.into()); effect.method_name = method.into();
            effect.arg_count = Some(arity); effect.parameter_patterns = None;
            effect.provenance = crate::facts::FactProvenance::UserOverride;
            effect_replaced.external_api_effect_facts.push(effect);
            assert!(native_boxed_canonical_erasure_plan(&actual, &target, &effect_replaced).is_none());
            let mut return_replaced = facts.clone();
            return_replaced.external_rust_return_type_facts.push(crate::facts::ExternalRustReturnTypeFact {
                receiver_type: Some(receiver.into()), method_name: method.into(), arg_count: Some(arity),
                rust_type_name: "ProviderResult".into(), return_slot: crate::facts::FacadeSlot::Owned,
                borrowed_return_recovery: None, provenance: crate::facts::FactProvenance::UserOverride,
            });
            assert!(native_boxed_canonical_erasure_plan(&actual, &target, &return_replaced).is_none());
            // Owner proof remains a separate weaker predicate.
            assert_eq!(native_boxed_numeric_default_owner(&actual.java_ty, &replaced), Some(PrimitiveType::Int));
            assert!(native_boxed_canonical_erasure_plan(&actual, &target, &replaced).is_none());
            let mut replaced = facts.clone();
            replaced.external_crate_api_mapping_facts.push(crate::facts::ExternalCrateApiMappingFact {
                receiver_type: receiver.into(), method_name: method.into(), arg_count: Some(arity),
                rust_name: "provider_operation".into(), provenance: crate::facts::FactProvenance::ExternalLibraryPack,
            });
            assert!(native_boxed_canonical_erasure_plan(&actual, &target, &replaced).is_none());
            let mut replaced = facts.clone();
            replaced.facade_abi_facts.push(crate::facts::FacadeAbiFact {
                key: crate::facts::CallableKey::method(receiver, method, crate::facts::Staticness::Instance, arity),
                rust_path: "Provider::operation".into(), receiver: crate::facts::ReceiverAbi::BorrowedSelf,
                args: vec![crate::facts::FacadeSlot::Owned; arity], return_slot: crate::facts::FacadeSlot::Owned,
                result: crate::facts::ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
            assert!(native_boxed_canonical_erasure_plan(&actual, &target, &replaced).is_none());
        }
    }
    let mut unrelated = facts.clone();
    unrelated.external_crate_api_mapping_facts.push(crate::facts::ExternalCrateApiMappingFact {
        receiver_type: "java.lang.Integer".into(), method_name: "valueOf".into(), arg_count: Some(1),
        rust_name: "Provider::value_of".into(), provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(native_boxed_canonical_erasure_plan(&actual, &target, &unrelated).is_some(),
        "already-produced header erasure does not select a valueOf birth operation");
}
#[test]
fn compiler_boxing_uses_selected_value_of_primitive_overload_backend() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
    let target = object(false);
    let provider = |parameter: &str| crate::facts::FacadeAbiFact {
        key: crate::facts::CallableKey::method_with_params("java.lang.Integer", "valueOf",
            crate::facts::Staticness::Static, vec![crate::facts::TypePattern::exact(parameter)]),
        rust_path: "Provider::value_of".into(), receiver: crate::facts::ReceiverAbi::AssociatedFunction,
        args: vec![crate::facts::FacadeSlot::Owned], return_slot: crate::facts::FacadeSlot::Owned,
        result: crate::facts::ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
        provenance: crate::facts::FactProvenance::UserOverride,
    };
    let mut replaced = facts.clone(); replaced.facade_abi_facts.push(provider("int"));
    let plan = shape_coercion_plan_with_facts(&actual, &target, &replaced);
    assert!(plan.numeric_reference().is_none(), "selected provider owns primitive boxing birth");
    assert!(native_numeric_reference_birth_plan(&actual, &target, &replaced).is_none());
    // The real existing header still owns its builtin equals/hash operations.
    assert!(native_boxed_canonical_erasure_plan(&boxed(PrimitiveType::Int), &target, &replaced).is_some());
    let mut unrelated = facts; unrelated.facade_abi_facts.push(provider("java.lang.String"));
    let plan = shape_coercion_plan_with_facts(&actual, &target, &unrelated);
    assert!(plan.numeric_reference().is_some(), "String valueOf does not replace valueOf(int)");
    assert!(native_numeric_reference_birth_plan(&actual, &target, &unrelated).is_some());
}

#[test]
fn physical_object_factory_preserves_logical_number_and_scoped_binder_views() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = boxed(PrimitiveType::Int);
    for nominal in ["java.lang.Number", "T", "java.lang.Integer"] {
        for sync in [false, true] {
            let mut target = object(sync);
            target.nominal_java_ty = Some(crate::parser::parse_type(nominal));
            let receipt = native_boxed_canonical_erasure_plan(&actual, &target, &facts).unwrap();
            assert_eq!(receipt.target(), &target, "logical metadata survives physical ingress");
            let plan = shape_coercion_plan_with_facts(&actual, &target, &facts);
            assert!(plan.native_boxed_canonical_erasure().is_some());
            let value = apply_shape_coercion_plan(RustExpr::Var("original".into()), &plan);
            assert_eq!(value.recorded_slot_shape(), Some(&target));
            assert!(text(&value).contains("from_java_boxed_integer_with_object_equals"));
            let mut unproved = target;
            unproved.java_ty = crate::parser::parse_type(nominal);
            assert!(native_boxed_canonical_erasure_plan(&actual, &unproved, &facts).is_none(),
                "nominal spelling cannot manufacture the required physical Object endpoint");
        }
    }
}

#[test]
fn settled_source_producer_result_uses_physical_canonical_header_with_nominal_binder() {
    let source = "interface Producer<T,E extends Throwable>{T get() throws E;} class P { static Producer<java.lang.Integer,RuntimeException> run(){return () -> 1;} }";
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program, source)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let program = resolved.program;
    let semantic = crate::semantic_analysis::analyze_program(&program, &facts, &FactSet::default());
    facts = semantic.facts;
    facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(&program, &semantic.usage, &facts);
    let aliases = symbols.current_prepared_source_aliases(&program).unwrap();
    let mut reps = crate::representation::plan_representations_with_prepared_source_aliases(&program, &facts, Some(&aliases));
    reps.project_source_hierarchy_carriers_into_facts(&mut facts);
    let signatures = crate::signature::solve_signatures_and_provider_storage(
        &program, &mut reps, &semantic.usage, &mut facts, &program, None).into_parts().0;
    let owner = program.types.iter().find(|ty| ty.kind == crate::java_ir::TypeKind::Interface).unwrap();
    let declaration = reps.source_producer_declaration(owner, &program, &facts).unwrap();
    let signature = signatures.required_method_signature(owner, declaration.method());
    let settled = signature.return_shape().unwrap();
    assert!(crate::erased_reference_storage::canonical_header_slot(settled, &facts), "{settled:?}");
    assert_eq!(settled.nominal_java_type(), &declaration.method().return_type);
    assert!(matches!(settled.dispatch, DispatchShape::Concrete | DispatchShape::ErasedObject));
    // A primitive producer cannot return null. Project the ordinary Nullable
    // result shell, preserving the real settled nominal descriptor/domain.
    let target = match settled.optional_element_type() {
        Some(element) => optional_element_slot_shape_with_facts(settled, element, &facts),
        None => settled.clone(),
    };
    let plan = shape_coercion_plan_with_facts(&boxed(PrimitiveType::Int), &target, &facts);
    assert!(plan.native_boxed_canonical_erasure().is_some(), "{plan:?}");
    let emitted = apply_shape_coercion_plan(RustExpr::Var("header".into()), &plan);
    assert_eq!(emitted.recorded_slot_shape(), Some(plan.target()));
    assert!(text(&emitted).contains("from_java_boxed_integer_with_object_equals"));
    let mut concrete = target.clone(); concrete.dispatch = DispatchShape::Concrete;
    assert!(native_boxed_canonical_erasure_plan(&boxed(PrimitiveType::Int), &concrete, &facts).is_some());
    concrete.dispatch = DispatchShape::BoxedDynTrait { trait_name: "Object".into() };
    assert!(native_boxed_canonical_erasure_plan(&boxed(PrimitiveType::Int), &concrete, &facts).is_none());
}

#[test]
fn nullable_composite_diagnostics_preserve_inner_vetoes_and_outer_allocation_errors() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
    let mut target = object(false);
    target.java_ty = crate::types::nullable_java_type(target.java_ty);
    let valid = shape_coercion_plan_with_facts(&actual, &target, &facts);
    assert!(matches!(valid.optional(), OptionalShapeCoercionPolicy::Wrap { .. }));
    assert!(valid.unsupported_diagnostics().is_empty(), "{valid:?}");
    // Direct required conversion retains its own dispatch/ownership veto.
    let mut foreign = boxed(PrimitiveType::Int);
    foreign.java_ty = crate::parser::parse_type("foreign.Integer");
    let required = shape_coercion_plan_with_facts(&foreign, &object(false), &facts);
    assert!(matches!(required.optional(), OptionalShapeCoercionPolicy::NoChange));
    assert!(!required.unsupported_diagnostics().is_empty());
    let wrapped_foreign = shape_coercion_plan_with_facts(&foreign, &target, &facts);
    assert!(!wrapped_foreign.unsupported_diagnostics().is_empty(), "optional shell cannot hide a foreign element veto");
    let mut replaced = facts.clone();
    replaced.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
        receiver_type: Some("java.lang.Integer".into()), method_name: "equals".into(),
        arg_count: Some(1), returns_result: true, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let wrapped_provider = shape_coercion_plan_with_facts(&actual, &target, &replaced);
    assert!(!wrapped_provider.unsupported_diagnostics().is_empty(), "element factory provider veto survives boxing and wrapping");
    let mut nullable_foreign = foreign;
    nullable_foreign.java_ty = crate::types::nullable_java_type(nullable_foreign.java_ty);
    let mapped_foreign = shape_coercion_plan_with_facts(&nullable_foreign, &target, &facts);
    assert!(matches!(mapped_foreign.optional(), OptionalShapeCoercionPolicy::MapElement { .. }));
    assert!(!mapped_foreign.unsupported_diagnostics().is_empty(), "mapping also retains inner failure");
    // An independently selected outer allocation failure is orthogonal to
    // the successful element operation. Inject the negative policy directly
    // so this check cannot depend on the current solver choosing Preserve.
    let mut allocation_failure = valid;
    allocation_failure.native_allocation = NativeAllocationCoercionPolicy::UnsupportedPlacementChange {
        actual: Default::default(), target: StoragePlacement::new(true, true, true),
    };
    let diagnostics = allocation_failure.unsupported_diagnostics();
    assert_eq!(diagnostics.len(), 1, "only the genuine outer allocation veto remains: {diagnostics:?}");
    assert!(format!("{:?}", diagnostics[0]).contains("native_allocation_conversion_requires_adapter"));
}
