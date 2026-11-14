use super::*;

#[test]
fn generic_optional_header_loan_preserves_shared_and_sync_carriers() {
    for mutated in [false, true] {
        for sync in [false, true] {
            let mut facts = FactSet::default();
            facts.storage_strategies.insert("Item".into(),
                crate::storage_strategy::TypeStorageFacts::default()
                    .with_escape(crate::storage_strategy::Escape::Stored)
                    .with_mutated(mutated).with_static_reachable(sync));
            let ty = JavaType::Named { name: "Item".into(), args: vec![] };
            assert!(slot_java_type_is_shared_handle(&ty, &facts));
            let mut element = RustSlotShape::for_storage(ty);
            element.ownership = OwnershipShape::SharedBorrow;
            element.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
            let borrowed = project_optional_element_borrow_carrier_with_facts(
                RustExpr::Var("item".into()), &element, &facts).unwrap();
            assert_eq!(crate::emit::emit_expr(&borrowed), "item.as_ref()");
            assert_eq!(borrowed.recorded_slot_shape().unwrap().borrow_target,
                crate::slot_shape::BorrowTarget::Carrier);
            element.borrow_target = crate::slot_shape::BorrowTarget::Payload;
            let payload = project_optional_element_borrow_carrier_with_facts(
                RustExpr::Var("item".into()), &element, &facts).unwrap();
            let rendered = crate::emit::emit_expr(&payload);
            assert!(rendered.contains("map") && rendered.contains("**value"), "{rendered}");
        }
    }
}

#[test]
fn carrier_loan_keeps_mutability_and_does_not_create_owned_borrows() {
    let mut element = RustSlotShape::for_storage(JavaType::Named { name: "T".into(), args: vec![] });
    element.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    element.ownership = OwnershipShape::MutableBorrow;
    let loan = project_optional_element_borrow_carrier_with_facts(
        RustExpr::Var("item".into()), &element, &FactSet::default()).unwrap();
    assert_eq!(crate::emit::emit_expr(&loan), "item.as_mut()");
    element.ownership = OwnershipShape::Owned;
    assert!(project_optional_element_borrow_carrier_with_facts(
        RustExpr::Var("item".into()), &element, &FactSet::default()).is_none());
}
