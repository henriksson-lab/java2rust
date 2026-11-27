use crate::emit::emit_expr;
use super::*;
use super::tests::lower_test_ctx_with_facts;

fn named(name: &str) -> JavaType { JavaType::Named { name: name.into(), args: vec![] } }
fn object(nullable: bool, canonical: bool, sync: bool) -> RustSlotShape {
    let mut target = RustSlotShape::for_storage(named("java.lang.Object"));
    target.dispatch = DispatchShape::ErasedObject;
    target.view = ViewShape::ErasedObjectView;
    // Object's erased carrier already owns its Java allocation header. Local
    // storage has no additional Rc<RefCell<payload>> shell; Sync selects the
    // synchronized erased header domain, not mutable payload allocation.
    target.native_allocation = if sync {
        crate::storage_strategy::StoragePlacement::new(true, false, true)
    } else { crate::storage_strategy::StoragePlacement::default() };
    if nullable { target.java_ty = crate::types::nullable_java_type(target.java_ty); }
    if canonical { target.erased_reference_storage.require_canonical_at(&[]); }
    target
}
fn facts() -> FactSet {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;facts
}
fn mapping(facts: &mut FactSet, owner: &str, rust: &str) {
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: owner.into(), rust_type_name: rust.into(), reference_identity_method: None,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
}
fn source(facts: &mut FactSet, owner: &str) {
    facts.type_capability_overrides.push(crate::facts::TypeCapabilityOverride {
        type_name:owner.into(),copy:None,clone:None,string_like:None,sequence_like:None,
        implements:vec![],extends:None,final_type:None,object_safe_trait:None,
        provenance:crate::facts::FactProvenance::ParsedSource,
    });
}

#[test]
fn native_integer_general_object_store_keeps_header_factory_and_nullable_shell() {
    let ctx=lower_test_ctx_with_facts(facts());
    for nullable in [false,true] {
        let mut actual=RustSlotShape::for_storage(named("java.lang.Integer"));
        if nullable { actual.java_ty=crate::types::nullable_java_type(actual.java_ty); }
        let mut env=ShapeEnv::new();env.insert_local_shape("value",actual);
        let target=object(nullable,true,false);
        assert_eq!(target.native_allocation,crate::storage_strategy::StoragePlacement::default());
        assert_eq!(crate::emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&target,ctx.facts,ctx.representations)),
            if nullable { "Option<JavaErasedValue>" } else { "JavaErasedValue" },
            "canonical Object is the owning header, not an outer mutable shell");
        let expr=Expr::Var("value".into(), Default::default());
        let value=lower_canonical_erased_reference_for_slot(&expr,&env,&Slot::Assignment(target.clone()),ctx,&ExprRefinements::default()).expect("actual native Integer header");
        let rust=emit_expr(&value);
        assert!(rust.contains("JavaErasedValue::from_java_boxed_integer_with_object_equals"),"{rust}");
        assert!(!rust.contains("Box::new")&&!rust.contains("primitive_value")&&!rust.contains("JavaBoxedInteger::new"),"copy existing header, never rebuild numeric identity: {rust}");
        assert_eq!(rust.contains(".map("),nullable,"{rust}");
        assert_eq!(value.recorded_slot_shape(),Some(&target));
        assert!(lower_canonical_erased_reference_for_slot(&expr,&env,&Slot::Assignment(object(nullable,true,true)),ctx,&ExprRefinements::default()).is_none(),"local erasure cannot create synchronized storage");
    }
}

#[test]
fn integer_object_store_refuses_source_scalar_and_mapped_backend_even_same_rust_name() {
    let expr=Expr::Var("value".into(), Default::default());let target=Slot::Assignment(object(false,true,false));
    let mut env=ShapeEnv::new();env.insert_local_shape("value",RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)));
    assert!(lower_canonical_erased_reference_for_slot(&expr,&env,&target,lower_test_ctx_with_facts(facts()),&ExprRefinements::default()).is_none());
    for owner in ["Integer","java.lang.Integer"] {
        let mut env=ShapeEnv::new();env.insert_local_shape("value",RustSlotShape::for_storage(named(owner)));
        let mut changed=facts();source(&mut changed,owner);
        assert!(lower_canonical_erased_reference_for_slot(&expr,&env,&target,lower_test_ctx_with_facts(changed),&ExprRefinements::default()).is_none(),"SOURCE {owner}");
    }
    for rust in ["CustomInteger","JavaBoxedInteger"] {
        let mut env=ShapeEnv::new();env.insert_local_shape("value",RustSlotShape::for_storage(named("java.lang.Integer")));
        let mut changed=facts();mapping(&mut changed,"java.lang.Integer",rust);
        assert!(lower_canonical_erased_reference_for_slot(&expr,&env,&target,lower_test_ctx_with_facts(changed),&ExprRefinements::default()).is_none(),"selected provider owns endpoint even when named {rust}");
    }
}

#[test]
fn platform_object_cast_string_uses_actual_legacy_or_canonical_child_erasure() {
    let ctx=lower_test_ctx_with_facts(facts());let env=ShapeEnv::new();
    for text in ["(Object)\"fixed\"","(java.lang.Object)\"fixed\"","(Object)(java.lang.Object)\"fixed\""] {
        let expr=crate::parser::parse_expr(text);
        for canonical in [false,true] {
            let target=object(false,canonical,false);
            let value=lower_native_string_array_element_erasure(&expr,&target,&env,ctx,&ExprRefinements::default()).expect("selected platform Object upcast retains native String header");
            let rust=emit_expr(&value);
            assert!(rust.contains("JavaErasedValue::from_java_string_with_object_equals"),"{text}: {rust}");
            assert_eq!(rust.contains("Box::new"),!canonical,"actual stored-child ABI chooses boxing: {rust}");
            assert_eq!(rust.matches("intern_literal").count(),1,"operand once: {rust}");
            assert_eq!(value.recorded_slot_shape(),Some(&target));
        }
    }
}

#[test]
fn object_cast_string_refuses_source_binder_foreign_and_custom_endpoints() {
    let target=object(false,false,false);let expr=crate::parser::parse_expr("(Object)\"fixed\"");
    let mut binder=ShapeEnv::new();binder.insert_type_param_declaration("Object",None);
    assert!(lower_native_string_array_element_erasure(&expr,&target,&binder,lower_test_ctx_with_facts(facts()),&ExprRefinements::default()).is_none());
    let mut changed=facts();source(&mut changed,"Object");
    assert!(lower_native_string_array_element_erasure(&expr,&target,&ShapeEnv::new(),lower_test_ctx_with_facts(changed),&ExprRefinements::default()).is_none());
    let foreign=crate::parser::parse_expr("(foreign.Object)\"fixed\"");
    assert!(lower_native_string_array_element_erasure(&foreign,&target,&ShapeEnv::new(),lower_test_ctx_with_facts(facts()),&ExprRefinements::default()).is_none());
    for owner in ["Object","java.lang.Object"] {
        let expr=Expr::Cast { origin: Default::default(), ty:named(owner),expr:Box::new(Expr::Literal(Literal::String("fixed".into()))) };
        let mut changed=facts();mapping(&mut changed,owner,"CustomObject");
        assert!(lower_native_string_array_element_erasure(&expr,&target,&ShapeEnv::new(),lower_test_ctx_with_facts(changed),&ExprRefinements::default()).is_none(),"mapped cast endpoint {owner}");
    }
}
