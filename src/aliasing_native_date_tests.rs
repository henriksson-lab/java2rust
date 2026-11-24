use super::*;
use crate::slot_shape::RustSlotShape;
fn facts() -> FactSet {
    let mut f = crate::stdlib::rust_stdlib_signature_facts();
    f.java_string_identity_representation = true;
    f
}
fn ty(name: &str) -> JavaType { crate::parser::parse_hierarchy_type(name) }
fn alias(canonical: bool) -> ObservableAlias {
    let source = RustSlotShape::for_storage(ty("java.util.Date"));
    let mut target = RustSlotShape::for_storage(ty("java.lang.Object"));
    if canonical { target.erased_reference_storage.require_canonical_at(&[]); }
    let mut alias = ObservableAlias::new("P.run".into(),"date".into(),"object".into(),"object".into(),"date".into(),ty("java.lang.Object"),Some(ty("java.util.Date")),false,MutationKind::MutatingCall { method: "toString".into() });
    alias.native_date_selection_current = true;
    alias.source_transfer_shapes = Some((source,target));
    alias
}
#[test]
fn exact_date_erasure_retains_owner_in_canonical_and_legacy_object_storage() {
    let f=facts();
    for canonical in [false,true] {
        assert!(native_date_reference_alias_is_represented(&alias(canonical), &Program::default(), &f, &RepresentationPlan::default()));
    }
    let effect=f.external_api_effect_for_receiver_with_arity_or_rust_name(Some("Object"),"toString",Some(0)).unwrap();
    assert_eq!(effect.receiver_mutability,ReceiverMutabilityFact::MutatesReceiver,"virtual Object effect remains conservative");
}
#[test]
fn date_erasure_certificate_requires_current_lexical_provider_and_physical_header() {
    let f=facts();
    assert!(native_date_selected(&ty("java.util.Date"),&TypeEnv::default(),&f));
    let mut env=TypeEnv::default();env.insert_type_param_declaration("java",None);
    assert!(!native_date_selected(&ty("java.util.Date"),&env,&f));
    assert!(!native_date_object_destination_current(&ty("java.lang.Object"),&env,&f));
    let mut replaced=f.clone();
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {type_name:"java.util.Date".into(),rust_type_name:"JavaUtilDate".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
    assert!(!native_date_selected(&ty("java.util.Date"),&TypeEnv::default(),&replaced));
    let parsed=crate::parser::parse_java_source("class Date { int value; }");
    let mut source=f.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(!native_date_selected(&ty("Date"),&TypeEnv::default(),&source));
    for damage in 0..3 {
        let mut a=alias(true);
        let (actual,target)=a.source_transfer_shapes.as_mut().unwrap();
        match damage {
            0=>a.native_date_selection_current=false,
            1=>actual.view=crate::slot_shape::ViewShape::Str,
            _=>target.ownership=crate::slot_shape::OwnershipShape::SharedBorrow,
        }
        assert!(!native_date_reference_alias_is_represented(&a,&Program::default(),&f,&RepresentationPlan::default()));
    }
}
#[test]
fn actual_date_to_object_alias_keeps_virtual_effect_without_copy_error() {
    let translated=crate::translate_source(r#"
class DateAliasProbe {
 static long run() {
  java.util.Date first = new java.util.Date(0);
  Object object = first;
  String text = object.toString();
  return first.getTime();
 }
}
"#);
    assert!(!translated.diagnostics.iter().any(|row|row.code()=="observable_alias"),"{:?}",translated.diagnostics);
    let owner=translated.rust.split_once("impl DateAliasProbe {").expect("actual source implementation").1;
    assert!(owner.contains("java_original_reference()"),"retains genuine Date owner: {owner}");
}
