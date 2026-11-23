//! The runtime type test consumes the same owning Character ABI as its producer.
use super::*;
use crate::facts::{ExternalCrateTypeMappingFact, FactProvenance};
fn facts() -> FactSet { crate::stdlib::rust_stdlib_signature_facts() }
fn character() -> JavaType { crate::java_character_reference_plan::java_type() }
fn object(nullable: bool) -> RustSlotShape {
    let ty=crate::parser::parse_type("java.lang.Object");
    let mut shape=RustSlotShape::for_storage(if nullable {crate::types::nullable_java_type(ty)} else {ty});
    shape.dispatch=DispatchShape::ErasedObject;
    shape
}
#[test]
fn erased_character_tests_recover_original_owner_and_preserve_null_false() {
    let facts=facts();
    let target=RustSlotShape::for_storage(character());
    for nullable in [false,true] {
        let check=plan_instanceof_check_with_facts(&object(nullable),&target,&facts);
        match &check {
            InstanceOfCheck::ErasedObjectType {target_type} if !nullable => assert_eq!(target_type,"JavaBoxedCharacter"),
            InstanceOfCheck::OptionalErasedObjectType {target_type} if nullable => assert_eq!(target_type,"JavaBoxedCharacter"),
            _=>panic!("unexpected Character test: {check:?}"),
        }
        let text=crate::emit::emit_expr(&crate::coercion::instanceof_check_projection(crate::rust_ir::RustExpr::Var("value".into()),&check));
        assert!(text.contains("java_erased_object_downcast_ref::<JavaBoxedCharacter>"),"{text}");
        assert!(!text.contains("::<JavaCodeUnit>"),"a copied char is not a Character owner: {text}");
        if nullable {assert!(text.contains("is_some_and"),"null must remain false: {text}");}
    }
    // Shared storage requirements are intrinsic to this immutable owner; do
    // not invent Arc<Mutex<...>> around the published runtime type target.
    let mut target=target;target.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,true);
    assert_eq!(erased_runtime_target_type(&target,"JavaCodeUnit".into(),&facts),"JavaBoxedCharacter");
    let number=RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Number"));
    assert!(matches!(plan_instanceof_check_with_facts(&object(false),&number,&facts),InstanceOfCheck::JavaNumberMarker));
}
#[test]
fn foreign_source_and_replaced_scalar_types_do_not_gain_character_header_permission() {
    let base=facts();
    let target=RustSlotShape::for_storage(character());
    let mut mapped=base.clone();mapped.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
        type_name:"java.lang.Character".into(),rust_type_name:"JavaBoxedCharacter".into(),
        reference_identity_method:None,provenance:FactProvenance::UserOverride,
    });
    assert_ne!(erased_runtime_target_type(&target,"JavaCodeUnit".into(),&mapped),"JavaBoxedCharacter");
    let parsed=crate::parser::parse_java_source("class Character {}");
    let mut source=base.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    let source_target=RustSlotShape::for_storage(crate::parser::parse_type("Character"));
    assert_ne!(erased_runtime_target_type(&source_target,"Character".into(),&source),"JavaBoxedCharacter");
    let foreign=RustSlotShape::for_storage(crate::parser::parse_type("other.Character"));
    assert_ne!(erased_runtime_target_type(&foreign,"OtherCharacter".into(),&base),"JavaBoxedCharacter");
    let primitive=RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Char));
    assert_ne!(erased_runtime_target_type(&primitive,"JavaCodeUnit".into(),&base),"JavaBoxedCharacter");
}
#[test]
fn caller_type_parameter_cannot_borrow_native_character_runtime_test() {
    let facts=facts();let mut env=ShapeEnv::new();
    env.insert_local_shape("value",object(false));
    env.insert_type_param_declaration("Character",None);
    let ctx=ExprShapeContext::new(None,None,Some(&facts));
    let plan=plan_instanceof(&crate::parser::parse_expr("value"),&crate::parser::parse_type("Character"),&env,ctx);
    assert!(matches!(plan.check(),InstanceOfCheck::Unsupported {..}),"{plan:?}");
    let plan=plan_instanceof(&crate::parser::parse_expr("value"),&character(),&env,ctx);
    assert!(matches!(plan.check(),InstanceOfCheck::ErasedObjectType {target_type} if target_type=="JavaBoxedCharacter"),"{plan:?}");
}
