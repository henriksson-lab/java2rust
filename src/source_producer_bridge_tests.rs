use super::*;
#[test]
fn checked_nullable_bridge_calls_factory_on_successful_original_payload_once() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    let actual=RustSlotShape::for_storage(JavaType::Nullable(Box::new(crate::parser::parse_type("Token"))));
    let mut target=RustSlotShape::for_storage(JavaType::Nullable(Box::new(crate::parser::parse_type("java.lang.Object"))));
    target.ownership=OwnershipShape::Owned;target.erased_reference_storage.require_canonical_at(&[]);
    let calls=std::cell::Cell::new(0);
    let factory=|source:&RustSlotShape,destination:&RustSlotShape| {assert_eq!(source,&actual);assert_eq!(destination,&target);calls.set(calls.get()+1);Some("Token::original_header_factory".into())};
    let result=adapt_source_producer_canonical_result("Stateful::apply(original, input)",&actual,&target,
        MethodExceptionPlan::new(true),MethodExceptionPlan::new(true),&facts,Some(&factory)).unwrap();
    assert_eq!(calls.get(),1,"factory plan selected once; no Java invocation during recipe construction");
    assert_eq!(result.matches("Stateful::apply(").count(),1);
    assert!(result.contains(".map(|__java_producer_result|")&&result.contains(".map(|__java_producer_value|"),"checked/null shells preserved: {result}");
    assert_eq!(result.matches("Token::original_header_factory").count(),1);
    assert!(!result.contains("downcast")&&!result.contains("Clone")&&!result.contains("JavaErasedValue::new"));
    assert!(adapt_source_producer_canonical_result("call()",&actual,&target,MethodExceptionPlan::new(true),MethodExceptionPlan::new(false),&facts,Some(&factory)).is_none());
}
#[test]
fn canonical_result_does_not_reerase_or_require_a_factory_and_null_never_narrows() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    let mut target=RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));target.ownership=OwnershipShape::Owned;target.erased_reference_storage.require_canonical_at(&[]);
    let result=adapt_source_producer_canonical_result("already()",&target,&target,MethodExceptionPlan::new(false),MethodExceptionPlan::new(false),&facts,None).unwrap();
    assert_eq!(result.matches("already()").count(),1);assert!(!result.contains("from_")&&!result.contains("JavaErasedValue::new"));
    let mut nullable=target.clone();nullable.java_ty=JavaType::Nullable(Box::new(target.java_ty.clone()));
    assert!(adapt_source_producer_canonical_result("nullable()",&nullable,&target,MethodExceptionPlan::new(false),MethodExceptionPlan::new(false),&facts,None).is_none());
    assert!(adapt_source_producer_canonical_result("plain()",&RustSlotShape::for_storage(crate::parser::parse_type("Token")),&target,MethodExceptionPlan::new(false),MethodExceptionPlan::new(false),&facts,None).is_none(),"no factory means no invented erasure proof");
}

#[test]
fn native_identity_string_bridge_loans_nullable_header_without_deref_or_copy() {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let actual=RustSlotShape::for_storage(JavaType::Nullable(Box::new(JavaType::String)));
    let mut borrowed=actual.clone();borrowed.ownership=OwnershipShape::SharedBorrow;borrowed.view=ViewShape::Str;
    assert_eq!(emit_type(&rust_type_for_slot_with_facts(&actual,&facts)),"Option<JavaString>");
    assert_eq!(emit_type(&rust_type_for_slot_with_facts(&borrowed,&facts)),"Option<&JavaString>");
    let fragments=crate::runtime_support::FragmentBuilder::new(None);
    let adapted=trait_impl_forwarded_arg_with_facts("string",&actual,Some(&borrowed),&facts,&fragments);
    assert_eq!(adapted,"string.as_ref()");
    assert!(!adapted.contains("Clone")&&!adapted.contains("as_deref"));
    let mut legacy=facts.clone();legacy.java_string_identity_representation=false;
    assert!(native_string_header_forwarded_argument("string",&actual,&borrowed,&legacy).is_none());
    assert_eq!(trait_impl_forwarded_arg_with_facts("string",&actual,Some(&borrowed),&legacy,&fragments),"string.as_deref()");
    let mut source=actual.clone();source.nominal_java_ty=Some(JavaType::Nullable(Box::new(crate::parser::parse_type("source.String"))));
    assert!(native_string_header_forwarded_argument("string",&source,&borrowed,&facts).is_none());
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"java.lang.String".into(),rust_type_name:"JavaString".into(),reference_identity_method:None,
        provenance:crate::facts::FactProvenance::UserOverride,
    });
    assert!(native_string_header_forwarded_argument("string",&actual,&borrowed,&facts).is_none(),"same Rust spelling is not native header authority");
}

#[test]
fn nullable_original_source_carrier_loan_is_projected_before_header_factory() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    let mut actual=RustSlotShape::for_storage(JavaType::Nullable(Box::new(crate::parser::parse_type("Token"))));
    actual.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    let mut target=RustSlotShape::for_storage(JavaType::Nullable(Box::new(crate::parser::parse_type("java.lang.Object"))));
    target.ownership=OwnershipShape::Owned;target.erased_reference_storage.require_canonical_at(&[]);
    let factory=|_actual:&RustSlotShape,_target:&RustSlotShape|Some("original_header_loan_factory".to_string());
    for (ownership,projection) in [(OwnershipShape::SharedBorrow,"as_ref"),(OwnershipShape::MutableBorrow,"as_mut")] {
        actual.ownership=ownership;
        let result=adapt_source_producer_canonical_result("typed_source_call()",&actual,&target,
            MethodExceptionPlan::new(true),MethodExceptionPlan::new(true),&facts,Some(&factory)).unwrap();
        assert!(result.contains(&format!("__java_producer_result.{projection}().map(")),"project actual carrier loan before mapping: {result}");
        assert_eq!(result.matches("typed_source_call()").count(),1);
        assert_eq!(result.matches("original_header_loan_factory").count(),1);
        assert!(!result.contains("unwrap")&&!result.contains("borrow_mut")&&!result.contains("lock()"));
    }
}
