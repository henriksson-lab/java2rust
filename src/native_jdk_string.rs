//! One semantic owner key for the existing native JDK String backend.
//! A source TYPE named String is resolved to its source owner before this
//! contract is queried. Qualified spelling stays in java_ty/nominal metadata.
use crate::effective_facts::EffectiveFacts;
use crate::facts::FactProvenance;
use crate::java_ir::JavaType;
use crate::slot_shape::RustSlotShape;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NativeJdkStringOwner {
    _private: (),
}

/// A selected crate backend owns its physical representation. A constructor
/// mapping can supply the type without a direct type-map row; that route is
/// not a builtin header/layout certificate either.
pub(crate) fn replacement_backend_selected(owner:&str,facts:&EffectiveFacts<'_>)->bool {
    let base=facts.base_facts();
    let direct=base.external_crate_type_mapping_for(owner);
    let selected_type=facts.external_crate_rust_type_name_for(owner);
    facts.external_rust_crate_mapping_pack_for_type(owner).is_some()
        || direct.is_some_and(|mapping|mapping.provenance!=FactProvenance::BuiltinExternalModel)
        || (direct.is_none() && selected_type.is_some())
        || (selected_type.is_some() && base.external_crate_constructor_mapping_facts.iter()
            .filter(|candidate|candidate.rust_type_name.is_some()
                && candidate.provenance!=FactProvenance::BuiltinExternalModel
                && crate::facts::external_type_name_matches(&candidate.type_name,owner))
            .any(|candidate|base.external_crate_constructor_mapping_for(owner,candidate.arg_count)
                .is_some_and(|selected|selected.rust_type_name.is_some()&&selected.provenance!=FactProvenance::BuiltinExternalModel)))
}

/// Permission for the existing DEFAULT native owning-header backend, not
/// merely language String identity. Intrinsic literal identity is separate.
pub(crate) fn owner(ty: &JavaType, facts: &EffectiveFacts<'_>) -> Option<NativeJdkStringOwner> {
    match ty {
        // Source TYPE uses have already become their source/binder identity.
        // An unrelated short source String cannot veto this language type.
        JavaType::String=>{},
        JavaType::Named{name,args} if name=="java.lang.String" && args.is_empty()=>{},
        _=>return None,
    }
    if !facts.allows_platform_hierarchy_fallback("java.lang.String")
        || replacement_backend_selected("java.lang.String",facts) {return None;}
    if let Some(mapping)=facts.base_facts().external_crate_type_mapping_for("java.lang.String") {
        if mapping.provenance==FactProvenance::UserOverride || mapping.rust_type_name!="JavaString" {return None;}
    }
    Some(NativeJdkStringOwner{_private:()})
}

/// Immutable allocation-layout classification at an actual structural endpoint.
/// This is deliberately not a physical header, copy, or emission certificate.
/// Inspect raw shells before any idempotent nullable/read normalization.
pub(crate) fn allocation_owner_at_path(
    ty: &JavaType, path: &[usize], facts: &EffectiveFacts<'_>,
) -> Option<NativeJdkStringOwner> {
    fn required(mut ty: &JavaType) -> Option<&JavaType> {
        let mut nullable = false;
        loop {
            match ty {
                JavaType::Nullable(inner) => {
                    if nullable { return None; }
                    nullable = true; ty = inner;
                }
                JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(inner))) => ty = inner,
                _ => return Some(ty),
            }
        }
    }
    let mut current = ty;
    for index in path {
        current = match required(current)? {
            JavaType::Array(element) if *index == 0 => element,
            JavaType::Named { args, .. } => args.get(*index)?,
            _ => return None,
        };
    }
    owner(required(current)?, facts)
}

/// Both physical and preserved original nominal descriptions must select this
/// same owner. Only the synthetic nullable shell is permitted, never Optional.
pub(crate) fn slot_owner(
    shape: &RustSlotShape,
    facts: &EffectiveFacts<'_>,
) -> Option<NativeJdkStringOwner> {
    fn required(ty: &JavaType) -> &JavaType {
        match ty {
            JavaType::Nullable(inner) => inner,
            _ => ty,
        }
    }
    let nominal = shape.nominal_java_ty.as_ref().map(required);
    // Physical intrinsic storage may retain a qualified original descriptor.
    // The qualified descriptor supplies native authority independently of an
    // unrelated source leaf String; a contradictory nominal owner declines.
    let selected = if required(&shape.java_ty) == &JavaType::String {
        match nominal {
            Some(ty @ JavaType::Named { .. }) => owner(ty, facts)?,
            _ => owner(required(&shape.java_ty), facts)?,
        }
    } else {
        owner(required(&shape.java_ty), facts)?
    };
    if let Some(nominal) = nominal {
        owner(nominal, facts)?;
    }
    Some(selected)
}

pub(crate) fn intrinsic_literal_owner(expr: &crate::java_ir::Expr) -> Option<NativeJdkStringOwner> {
    matches!(
        expr,
        crate::java_ir::Expr::Literal(
            crate::java_ir::Literal::String(_) | crate::java_ir::Literal::StringUtf16(_)
        )
    )
    .then_some(NativeJdkStringOwner { _private: () })
}

pub(crate) fn same_default_backend_owner(
    actual: &JavaType,
    target: &JavaType,
    facts: &EffectiveFacts<'_>,
) -> bool {
    owner(actual, facts).is_some() && owner(target, facts).is_some()
}

/// Physical projection of an already selected qualified native owner. Retain
/// the complete original Java descriptor and every loan/domain/view qualifier.
/// This does not publish an owning-copy capability or a new source identity.
pub(crate) fn projected_slot(
    shape: &RustSlotShape,
    facts: &EffectiveFacts<'_>,
) -> Option<RustSlotShape> {
    let qualified = match &shape.java_ty {
        JavaType::Named { name, .. } if name == "java.lang.String" => false,
        JavaType::Nullable(inner) if matches!(inner.as_ref(), JavaType::Named {name,..} if name == "java.lang.String") => {
            true
        }
        _ => return None,
    };
    if !header_slot_schema(shape, facts) {
        return None;
    }
    let mut projected = shape.clone();
    if projected.nominal_java_ty.is_none() {
        projected.nominal_java_ty = Some(shape.java_ty.clone());
    }
    projected.java_ty = if qualified {
        JavaType::Nullable(Box::new(JavaType::String))
    } else {
        JavaType::String
    };
    Some(projected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slot_shape::{OwnershipShape, ViewShape};
    fn fq() -> JavaType {
        JavaType::Named {
            name: "java.lang.String".into(),
            args: vec![],
        }
    }
    #[test]
    fn native_jdk_string_selected_pack_and_constructor_backends_veto_default_owner() {
        use crate::facts::{ExternalLibraryPackFact,ExternalLibraryMode,ExternalApiCoverage,ExternalStringAbi,ExternalCrateConstructorMappingFact};
        let base=crate::stdlib::rust_stdlib_signature_facts();
        for constructor in [false,true] {
            let mut facts=base.clone();
            if constructor {
                facts.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact{
                    pack_name:None,type_name:"java.lang.String".into(),arg_count:1,rust_type_name:Some("MappedString".into()),rust_name:"create".into(),provenance:FactProvenance::UserOverride,
                });
                assert_eq!(facts.external_crate_rust_type_name_for("java.lang.String"),Some("MappedString"));
            } else {
                facts.external_library_packs.push(ExternalLibraryPackFact{
                    pack_name:"mapped-string".into(),package_prefix:"java.lang.String".into(),mode:ExternalLibraryMode::RustCrateMapping,coverage:ExternalApiCoverage::Mapped,rust_target:Some("mapped_string".into()),string_abi:ExternalStringAbi::Utf16,provenance:FactProvenance::UserOverride,
                });
                assert!(facts.external_rust_crate_mapping_pack_for_type("java.lang.String").is_some());
            }
            for ty in [JavaType::String,fq()] {
                assert!(owner(&ty,&EffectiveFacts::new(&base)).is_some());
                assert!(owner(&ty,&EffectiveFacts::new(&facts)).is_none());
                assert!(!same_default_backend_owner(&ty,&fq(),&EffectiveFacts::new(&facts)));
                assert!(projected_slot(&RustSlotShape::for_storage(fq()),&EffectiveFacts::new(&facts)).is_none());
            }
        }
    }
    #[test]
    fn native_jdk_string_backend_veto_cannot_be_crossed_via_intrinsic_type() {
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
            type_name:"java.lang.String".into(),rust_type_name:"CustomString".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride,
        });
        let effective=EffectiveFacts::new(&facts);
        for ty in [JavaType::String,fq()] {
            assert!(owner(&ty,&effective).is_none());
            assert!(!header_slot_schema(&RustSlotShape::for_storage(ty),&effective));
        }
        let mut normal=crate::stdlib::rust_stdlib_signature_facts();normal.java_string_identity_representation=true;
        let prior=projected_slot(&RustSlotShape::for_storage(fq()),&EffectiveFacts::new(&normal)).unwrap();
        assert!(header_slot_schema(&prior,&EffectiveFacts::new(&normal)));
        assert!(!header_slot_schema(&prior,&effective),"previous physical String plus retained qualified descriptor cannot replay header permission across a backend change");
        // Language-level literal identity does not certify a custom ABI or
        // permit a qualified default-backend alias crossing.
        assert!(intrinsic_literal_owner(&crate::java_ir::Expr::Literal(crate::java_ir::Literal::String("native".into()))).is_some());
        assert!(!same_default_backend_owner(&JavaType::String,&fq(),&effective));
        let mut unrelated=crate::facts::FactSet::default();
        unrelated.type_capability_overrides.push(crate::facts::TypeCapabilityOverride{
            type_name:"String".into(),copy:None,clone:None,string_like:None,sequence_like:None,implements:vec![],extends:None,final_type:None,object_safe_trait:None,provenance:FactProvenance::ParsedSource,
        });
        assert!(owner(&JavaType::String,&EffectiveFacts::new(&unrelated)).is_some());
        assert!(owner(&fq(),&EffectiveFacts::new(&unrelated)).is_some());
    }
    #[test]
    fn native_jdk_string_alias_conversion_retains_exact_requested_receipt() {
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
        for nullable in [false,true] {
            for reverse in [false,true] {
                for ownership in [OwnershipShape::Owned,OwnershipShape::SharedBorrow] {
                    let native=if nullable{JavaType::Nullable(Box::new(JavaType::String))}else{JavaType::String};
                    let qualified=if nullable{JavaType::Nullable(Box::new(fq()))}else{fq()};
                    let (actual_ty,target_ty)=if reverse{(qualified,native)}else{(native,qualified)};
                    let mut actual=RustSlotShape::for_storage(actual_ty);actual.ownership=ownership;
                    let target=RustSlotShape::for_storage(target_ty);
                    let plan=crate::conversion_plan::shape_coercion_plan_with_facts(&actual,&target,&facts);
                    assert_eq!(plan.target(),&target,"receipt must describe requested original qualifier");
                    assert!(plan.unsupported_diagnostics().is_empty(),"{actual:?} -> {target:?}: {plan:?}");
                    assert_eq!(crate::slot_render::rust_type_for_slot_with_facts(plan.target(),&facts),crate::slot_render::rust_type_for_slot_with_facts(&target,&facts));
                }
            }
        }
        // Nullable shell changes use the existing Optional rules; equivalence
        // of native logical owners never strips or invents that outer shell.
        let actual=RustSlotShape::for_storage(JavaType::String);
        let target=RustSlotShape::for_storage(JavaType::Nullable(Box::new(fq())));
        let plan=crate::conversion_plan::shape_coercion_plan_with_facts(&actual,&target,&facts);
        assert_eq!(plan.target(),&target);assert!(plan.unsupported_diagnostics().is_empty());
        let mut wrong=target.clone();wrong.nominal_java_ty=Some(JavaType::Nullable(Box::new(JavaType::Named{name:"source.String".into(),args:vec![]})));
        assert!(!header_slot_schema(&wrong,&EffectiveFacts::new(&facts)));
        let mut wrong=target;wrong.view=ViewShape::ReferenceArray;
        assert!(!header_slot_schema(&wrong,&EffectiveFacts::new(&facts)));
    }
    #[test]
    fn native_jdk_string_projection_keeps_original_qualifiers_and_header_abi() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        for nullable in [false, true] {
            for ownership in [
                OwnershipShape::Owned,
                OwnershipShape::SharedBorrow,
                OwnershipShape::MutableBorrow,
            ] {
                let mut shape = RustSlotShape::for_storage(if nullable {
                    JavaType::Nullable(Box::new(fq()))
                } else {
                    fq()
                });
                shape.ownership = ownership;
                let original = shape.clone();
                let projected = projected_slot(&shape, &EffectiveFacts::new(&facts)).unwrap();
                assert_eq!(projected.nominal_java_ty, Some(original.java_ty.clone()));
                assert_eq!(
                    projected.java_ty,
                    if nullable {
                        JavaType::Nullable(Box::new(JavaType::String))
                    } else {
                        JavaType::String
                    }
                );
                let mut restored = projected.clone();
                restored.java_ty = original.java_ty.clone();
                restored.nominal_java_ty = original.nominal_java_ty.clone();
                assert_eq!(
                    restored, original,
                    "only physical native type and retained descriptor change"
                );
                let rendered = crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts);
                assert_eq!(
                    rendered,
                    crate::slot_render::rust_type_for_slot_with_facts(&projected, &facts)
                );
                assert_ne!(
                    rendered,
                    crate::rust_ir::RustType::Named("JavaLangString".into())
                );
            }
        }
        let mut mismatch = RustSlotShape::for_storage(fq());
        mismatch.nominal_java_ty = Some(JavaType::Named {
            name: "source.String".into(),
            args: vec![],
        });
        assert!(projected_slot(&mismatch, &EffectiveFacts::new(&facts)).is_none());
        let mut generic = fq();
        if let JavaType::Named { args, .. } = &mut generic {
            args.push(JavaType::String);
        }
        assert!(owner(&generic, &EffectiveFacts::new(&facts)).is_none());
        assert!(owner(
            &JavaType::Named {
                name: "foreign.String".into(),
                args: vec![]
            },
            &EffectiveFacts::new(&facts)
        )
        .is_none());
        let mut unrelated = RustSlotShape::for_storage(fq());
        unrelated.view = ViewShape::Str;
        assert!(
            projected_slot(&unrelated, &EffectiveFacts::new(&facts)).is_some(),
            "view is preserved, not normalized away"
        );
    }
}

pub(crate) fn header_slot_schema(shape: &RustSlotShape, facts: &EffectiveFacts<'_>) -> bool {
    slot_owner(shape, facts).is_some()
        && shape.dispatch == crate::slot_shape::DispatchShape::Concrete
        && matches!(
            shape.view,
            crate::slot_shape::ViewShape::Native | crate::slot_shape::ViewShape::Str
        )
        && shape.nested_native_allocations.is_empty()
        && shape.nested_collection_views.is_empty()
        && shape.erased_reference_storage.paths().next().is_none()
}
pub(crate) fn qualified_slot_type(shape: &RustSlotShape) -> bool {
    matches!(crate::types::without_nullable(&shape.java_ty), JavaType::Named {name,args} if name == "java.lang.String" && args.is_empty())
}
