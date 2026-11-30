//! Primitive consumers constrain the value conversion, never a Character owner's Copy ABI.
use super::*;
#[test]
fn native_character_signature_normalization_retains_owner_for_primitive_consumers() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    for nullable in [false,true] {
        let ty=crate::java_character_reference_plan::java_type();
        let ty=if nullable {crate::types::nullable_java_type(ty)} else {ty};
        for role in [SignatureSlotRole::Param{is_varargs:false},SignatureSlotRole::Return,SignatureSlotRole::Storage] {
            let mut constraints=vec![SignatureConstraint::RequiredOwnership(OwnershipShape::CopyValue),SignatureConstraint::RequiredDispatch(DispatchShape::ErasedObject),SignatureConstraint::RequiredView(ViewShape::ErasedObjectView)];
            normalize_source_hierarchy_dispatch_constraints(&ty,role,&RepresentationPlan::default(),&facts,&mut constraints,&[]);
            assert!(!constraints.contains(&SignatureConstraint::RequiredOwnership(OwnershipShape::CopyValue)),"{ty:?} {role:?}: {constraints:?}");
            assert!(constraints.contains(&SignatureConstraint::RequiredOwnership(OwnershipShape::Owned)),"{constraints:?}");
            assert!(constraints.contains(&SignatureConstraint::RequiredDispatch(DispatchShape::Concrete)),"{constraints:?}");
            assert!(constraints.contains(&SignatureConstraint::RequiredView(ViewShape::Native)),"{constraints:?}");
        }
    }
}
#[test]
fn foreign_character_provider_does_not_receive_native_signature_owner_authority() {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"java.lang.Character".into(),rust_type_name:"JavaBoxedCharacter".into(),reference_identity_method:None,
        provenance:FactProvenance::UserOverride,
    });
    let ty=crate::java_character_reference_plan::java_type();
    let mut constraints=vec![SignatureConstraint::RequiredOwnership(OwnershipShape::CopyValue)];
    normalize_source_hierarchy_dispatch_constraints(&ty,SignatureSlotRole::Storage,&RepresentationPlan::default(),&facts,&mut constraints,&[]);
    assert_eq!(constraints,vec![SignatureConstraint::RequiredOwnership(OwnershipShape::CopyValue)]);
}
