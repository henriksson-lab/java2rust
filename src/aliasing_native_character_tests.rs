use super::*;
use crate::slot_shape::{RustSlotShape, ViewShape};
fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}
fn slots(sync: bool) -> (RustSlotShape, RustSlotShape, RustSlotShape) {
    let source = RustSlotShape::for_storage(crate::java_character_reference_plan::java_type());
    let mut array = RustSlotShape::for_storage(crate::parser::parse_type("Object[]"));
    array.view = ViewShape::ReferenceArray;
    if sync { array.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true); }
    let target = RustSlotShape::for_storage(crate::types::nullable_java_type(crate::parser::parse_type("Object")));
    (source, array, target)
}
#[test]
fn checked_reference_array_character_cell_transfer_preserves_original_owner_in_both_domains() {
    let facts = facts();
    for sync in [false, true] {
        let (source, array, target) = slots(sync);
        assert!(native_character_array_store_preserves_owner(&source, &array, &target, &TypeEnv::new(), &facts));
        let mut nullable = source.clone();
        nullable.java_ty = crate::types::nullable_java_type(nullable.java_ty);
        assert!(native_character_array_store_preserves_owner(&nullable, &array, &target, &TypeEnv::new(), &facts));
    }
}
#[test]
fn character_store_alias_certificate_rejects_source_binder_provider_and_unrepresented_array() {
    let facts = facts(); let (source, array, target) = slots(false);
    let mut env = TypeEnv::new(); env.insert_type_param_declaration("java", None);
    assert!(!native_character_array_store_preserves_owner(&source, &array, &target, &env, &facts));
    let mut mapped = facts.clone();
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "JavaBoxedCharacter".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(!native_character_array_store_preserves_owner(&source, &array, &target, &TypeEnv::new(), &mapped));
    let parsed = crate::parser::parse_java_source("class Character { int value; }");
    let mut source_facts = facts.clone(); source_facts.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    let fake = RustSlotShape::for_storage(crate::parser::parse_type("Character"));
    assert!(!native_character_array_store_preserves_owner(&fake, &array, &target, &TypeEnv::new(), &source_facts));
    let mut plain = array.clone(); plain.view = ViewShape::Native;
    assert!(!native_character_array_store_preserves_owner(&source, &plain, &target, &TypeEnv::new(), &facts));
    let mut copied = source; copied.ownership = crate::slot_shape::OwnershipShape::CopyValue;
    assert!(!native_character_array_store_preserves_owner(&copied, &array, &target, &TypeEnv::new(), &facts));
}
#[test]
fn actual_covariant_character_array_cell_store_does_not_report_a_payload_copy_alias() {
    let translated = crate::translate_source(r#"
class CharacterStoreAliasProbe {
 static boolean run() {
  Character another = new Character('A');
  Character[] array = new Character[] {null};
  Object[] objects = array;
  objects[0] = another;
  boolean rejected = false;
  try { objects[0] = "wrong"; } catch (ArrayStoreException expected) { rejected = true; }
  if (!rejected || array[0] != another) return false;
  objects[0] = null;
  return objects[0] == null && array[0] == null && another.charValue() == 'A';
 }
}
"#);
    assert!(!translated.diagnostics.iter().any(|row| row.code() == "observable_alias"), "{:?}", translated.diagnostics);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.split_once("impl CharacterStoreAliasProbe {").expect("actual source implementation").1;
    assert!(owner.contains("java_reference_array_non_null"), "checked covariant view remains in use: {owner}");
    assert!(owner.contains(".set_result("), "type-checked cell mutation remains in use: {owner}");
    assert!(owner.contains("__java_provider_6a6176612e6c616e672e436861726163746572_local"), "store retains current genuine Character owner: {owner}");
}
