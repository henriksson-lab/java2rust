//! Positive source-protocol item recovery, separate from a Java checked cast.
//! Missing evidence is Unknown and never proves nonmembership.
use crate::facts::FactSet;
use crate::representation::RepresentationPlan;
use crate::slot_shape::{BorrowTarget, OwnershipShape, RustSlotShape};

#[derive(Clone, Debug)]
pub(crate) struct PositiveItemProjection {
    pub full_item: RustSlotShape,
    pub owned_payload_rust: String,
    pub nullable: bool,
}

pub(crate) fn plan(
    item: &RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<PositiveItemProjection> {
    let nullable = item.optional_element_type().is_some();
    let mut payload = match item.optional_element_type() {
        Some(ty) => crate::conversion_plan::optional_element_slot_shape(item, ty),
        None => item.clone(),
    };
    payload.ownership = OwnershipShape::Owned;
    payload.borrow_target = BorrowTarget::Carrier;
    let logical = crate::types::without_nullable(payload.nominal_java_type());
    if facts
        .source_interface_projection_plans
        .iter()
        .filter(|candidate| {
            candidate.target_aliases.contains(logical)
                && candidate.target_dispatch == payload.dispatch
        })
        .count()
        != 1
    {
        return None;
    }
    // Validate the supplied final representation context even if this is a
    // nested lookup inside another valid immutable lowering lease.
    let _lease = crate::source_interface_projection::acquire_catalog_lease(facts, representations)?;
    let catalog = crate::source_interface_projection::selected_capability_plan(&payload, facts)?;
    let object = crate::shape_projection::storage_shape_for_java_type(
        representations,
        crate::parser::parse_type("java.lang.Object"),
    );
    // Require the actual producer's positive typed-erasure contract too. A
    // declaration/catalog entry alone does not certify canonical transport.
    if !matches!(
        crate::source_interface_erasure::plan(&payload, &object, facts),
        crate::source_interface_erasure::TypedInterfaceErasure::Admitted(_)
    ) {
        return None;
    }
    let payload_rust = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &payload,
        facts,
        representations,
    );
    if crate::emit::emit_type(&payload_rust) != catalog.owned_rust_type {
        return None;
    }
    Some(PositiveItemProjection {
        full_item: item.clone(),
        owned_payload_rust: catalog.owned_rust_type.clone(),
        nullable,
    })
}

impl PositiveItemProjection {
    pub(crate) fn method(&self, item_rust: &crate::rust_ir::RustType) -> String {
        let absent = if self.nullable { "Some(None)" } else { "None" };
        let present = if self.nullable {
            format!(
                "java_source_interface_projection::<{}, _>(value).map(Some)",
                self.owned_payload_rust
            )
        } else {
            format!(
                "java_source_interface_projection::<{}, _>(value)",
                self.owned_payload_rust
            )
        };
        format!(
            "fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<{}> {{ match value {{ Some(value) => {present}, None => {absent} }} }}",
            crate::emit::emit_type(item_rust)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn finalized(source: &str) -> (FactSet, RepresentationPlan) {
        let parsed = crate::parser::parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let program = resolved.program;
        let semantic = crate::semantic_analysis::analyze_program(
            &program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &program,
            &semantic.usage,
            &resolved.facts,
        );
        let mut representations = crate::representation::plan_representations(&program, &facts);
        representations.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures = crate::signature::solve_signatures_and_provider_storage(
            &program,
            &mut representations,
            &semantic.usage,
            &mut facts,
            &program,
            None,
        )
        .into_parts()
        .0;
        representations.source_generic_allocations = signatures.source_generic_allocations.clone();
        representations.install_hierarchy_products(&program, &signatures);
        crate::source_interface_projection::publish(&program, &mut facts, &representations);
        (facts, representations)
    }
    const OPEN: &str = "interface Item { int read(); } class Bridge { static Object erase(Item value) { return value; } }";
    fn item(facts: &FactSet) -> RustSlotShape {
        facts
            .source_interface_projection_plans
            .iter()
            .find(|p| matches!(&p.target,crate::java_ir::JavaType::Named{name,..}if name=="Item"))
            .unwrap()
            .owned_shape
            .clone()
    }
    #[test]
    fn source_protocol_positive_item_uses_real_open_catalog_and_full_nullable_slot() {
        let (facts, reps) = finalized(OPEN);
        let required = item(&facts);
        let p = plan(&required, &facts, &reps)
            .expect("canonical external ABI is positive without concrete class inventory");
        assert_eq!(p.full_item, required);
        assert!(!p.nullable);
        let mut nullable = required.clone();
        let nominal = nullable.nominal_java_type().clone();
        nullable.java_ty = crate::types::nullable_java_type(nullable.java_ty);
        nullable.retain_nominal_java_type(&nominal);
        let p = plan(&nullable, &facts, &reps).unwrap();
        assert_eq!(p.full_item, nullable);
        assert!(p.nullable);
        let rust = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &nullable, &facts, &reps,
        );
        let body = p.method(&rust);
        assert!(
            body.contains("None => Some(None)"),
            "Java null is a known nullable item: {body}"
        );
        assert!(body.contains(".map(Some)"));
        assert!(!body.contains("ClassCastException") && !body.contains("expect("));
    }
    #[test]
    fn source_protocol_positive_item_rejects_unknown_wrong_owner_stale_and_sync_evidence() {
        let (facts, reps) = finalized(OPEN);
        let original = item(&facts);
        let mut wrong = original.clone();
        wrong.java_ty = crate::parser::parse_type("OtherItem");
        wrong.nominal_java_ty = None;
        assert!(
            plan(&wrong, &facts, &reps).is_none(),
            "matching physical trait alone is not owner evidence"
        );
        assert!(plan(&original, &FactSet::default(), &reps).is_none());
        let mut stale = facts.clone();
        stale.invalidate_source_interface_projection_catalog();
        assert!(plan(&original, &stale, &reps).is_none());
        let mut sync = original.clone();
        sync.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
        assert!(
            plan(&sync, &facts, &reps).is_none(),
            "no Local to Sync projection claim"
        );
    }
    #[test]
    fn source_protocol_positive_item_requires_actual_canonical_copy_and_supported_arity() {
        let (facts, reps) = finalized(
            "interface Item { int read(); } class Counter implements Item { public int read(){return 1;} }",
        );
        assert!(
            plan(&item(&facts), &facts, &reps).is_none(),
            "inline payload Clone is not Java identity"
        );
        let (facts, reps) = finalized(
            "interface Item<T> { T read(); } class Bridge { static Object erase(Item<String> item) {return item;} }",
        );
        let generic = crate::shape_projection::storage_shape_for_java_type(
            &reps,
            crate::parser::parse_type("Item<String>"),
        );
        assert!(plan(&generic, &facts, &reps).is_none());
    }
    #[test]
    fn source_protocol_positive_item_rejects_ambiguous_unqualified_owner() {
        let (facts, reps) = finalized(
            "class First { interface Item { int read(); } } class Second { interface Item { int read(); } }",
        );
        let mut target = facts
            .source_interface_projection_plans
            .first()
            .unwrap()
            .owned_shape
            .clone();
        target.java_ty = crate::parser::parse_type("Item");
        target.nominal_java_ty = None;
        assert!(
            plan(&target, &facts, &reps).is_none(),
            "unqualified ambiguous leaf must not select first catalog owner"
        );
    }
    #[test]
    fn source_protocol_positive_item_rejects_wrong_representation_even_under_valid_outer_lease() {
        let (facts, reps) = finalized(
            "interface Item { int read(); } class Counter implements Item { int n; public int read(){return ++n;} } class Bridge { static Object erase(Item value){return value;} static Object make(){Counter c=new Counter();return erase(c);} }",
        );
        let target = item(&facts);
        assert!(plan(&target, &facts, &reps).is_some());
        let wrong = RepresentationPlan::default();
        assert!(
            crate::source_interface_projection::acquire_catalog_lease(&facts, &wrong).is_none(),
            "fixture publication depends on actual canonical source storage"
        );
        assert!(plan(&target, &facts, &wrong).is_none());
        let _outer =
            crate::source_interface_projection::acquire_catalog_lease(&facts, &reps).unwrap();
        assert!(plan(&target, &facts, &reps).is_some());
        assert!(
            plan(&target, &facts, &wrong).is_none(),
            "facts address alone cannot borrow a different representation proof"
        );
    }
    #[test]
    fn source_protocol_positive_item_optional_borrowed_field_preserves_capability_erasure_priority()
    {
        let (facts, reps) = finalized(OPEN);
        let mut source = item(&facts);
        source.java_ty = crate::types::nullable_java_type(source.java_ty);
        let actual =
            crate::conversion_plan::LoweredType::optional_element_borrow_from_option_shape(
                source.clone(),
                source.optional_element_type().unwrap(),
                Some(OwnershipShape::SharedBorrow),
                &facts,
            )
            .unwrap();
        let target = crate::shape_projection::storage_shape_for_java_type(
            &reps,
            crate::types::nullable_java_type(crate::parser::parse_type("java.lang.Object")),
        );
        let slot = crate::conversion_plan::Slot::Argument(target);
        assert!(matches!(
            crate::conversion_plan::lowered_slot_conversion_plan_with_facts(&actual, &slot, &facts),
            crate::conversion_plan::SlotConversionPlan::Shape(_)
        ));
        let expr = crate::rust_ir::RustExpr::MethodCall {
            receiver: Box::new(crate::rust_ir::RustExpr::Var("field".into())),
            method: "as_ref".into(),
            args: vec![],
        };
        let output =
            crate::emit::emit_expr(&crate::coercion::apply_lowered_expr_to_slot_with_facts(
                crate::coercion::LoweredExpr::new(expr, actual.clone()),
                &slot,
                &facts,
            ));
        assert_eq!(output.matches(".clone_any()").count(), 1, "{output}");
        assert!(
            output.contains("with_source_interface_projection"),
            "{output}"
        );
        assert!(!output.contains("Box::new(value.clone())"), "{output}");
        assert!(
            matches!(
                crate::conversion_plan::lowered_slot_conversion_plan_with_facts(
                    &actual,
                    &slot,
                    &FactSet::default()
                ),
                crate::conversion_plan::SlotConversionPlan::OptionalRustBorrowedFacadeReturn(_)
            ),
            "unknown source proofs retain existing facade route"
        );
    }
}
