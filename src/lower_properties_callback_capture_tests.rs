use super::*;
fn context() -> LowerCtx<'static> {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation=true;
    tests::lower_test_ctx_with_facts(facts)
}
fn properties(sync: bool, nullable: bool, ownership: OwnershipShape, target: crate::slot_shape::BorrowTarget) -> RustSlotShape {
    let ty = JavaType::Named { name:"java.util.Properties".into(),args:vec![] };
    let mut shape = RustSlotShape::for_storage(if nullable {crate::types::nullable_java_type(ty)} else {ty});
    shape.native_allocation=crate::storage_strategy::StoragePlacement::new(false,false,sync);
    shape.ownership=ownership;shape.borrow_target=target;shape
}
#[test]
fn capture_copies_actual_local_sync_and_nullable_header_loans_without_payload_or_domain_change() {
    let ctx=context();
    for sync in [false,true] {
        for nullable in [false,true] {
            for ownership in [OwnershipShape::Owned,OwnershipShape::SharedBorrow,OwnershipShape::MutableBorrow] {
                for target in [crate::slot_shape::BorrowTarget::Carrier,crate::slot_shape::BorrowTarget::Payload] {
                    let actual=properties(sync,nullable,ownership,target);
                    let copied=native_properties_callback_capture_copy(RustExpr::Var("original".into()),&actual,ctx)
                        .expect("actual selected Properties owning header");
                    let text=emit::emit_expr(&copied);
                    let header=if sync {"JavaSyncProperties"} else {"JavaProperties"};
                    assert!(text.contains(header)&&text.contains("as std::clone::Clone>::clone"),"{actual:?}: {text}");
                    if nullable && ownership!=OwnershipShape::Owned && target==crate::slot_shape::BorrowTarget::Payload {
                        assert!(text.contains(".as_ref().map("),"nullable payload loans preserve Java null and own the header: {text}");
                        assert!(text.contains(&format!("<{header} as std::clone::Clone>")),"{text}");
                    } else if nullable {
                        assert!(text.contains(&format!("<Option<{header}> as std::clone::Clone>")),"{text}");
                    }
                    assert!(!text.contains("::new(")&&!text.contains("local_view")&&!text.contains("synchronized"),
                        "clone only the selected original header, without allocation/domain conversion: {text}");
                }
            }
        }
    }
}
#[test]
fn capture_refuses_source_foreign_bare_mutable_view_and_same_rust_replacement() {
    let ctx=context();let base=properties(false,false,OwnershipShape::Owned,crate::slot_shape::BorrowTarget::Carrier);
    for name in ["Properties","foreign.Properties"] {
        let mut wrong=base.clone();wrong.java_ty=JavaType::Named{name:name.into(),args:vec![]};
        assert!(native_properties_callback_capture_copy(RustExpr::Var("value".into()),&wrong,ctx).is_none());
    }
    let mut wrong=base.clone();wrong.view=ViewShape::Str;
    assert!(native_properties_callback_capture_copy(RustExpr::Var("value".into()),&wrong,ctx).is_none());
    wrong=base.clone();wrong.nominal_java_ty=Some(JavaType::Named{name:"source.Properties".into(),args:vec![]});
    assert!(native_properties_callback_capture_copy(RustExpr::Var("value".into()),&wrong,ctx).is_none());
    for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name:"java.util.Properties".into(),rust_type_name:"JavaProperties".into(),reference_identity_method:None,provenance,
        });
        let changed=tests::lower_test_ctx_with_facts(facts);
        assert!(native_properties_callback_capture_copy(RustExpr::Var("value".into()),&base,changed).is_none(),"{provenance:?}");
    }
}
