use super::*;
use crate::facts::{ExternalApiCoverage, ExternalCrateTypeMappingFact, ExternalLibraryMode,
    ExternalLibraryPackFact, ExternalStringAbi, FactProvenance};

fn rendered_paths(ty: &JavaType, facts: &FactSet) -> Vec<String> {
    let effective = EffectiveFacts::new(facts);
    let representations = RepresentationPlan::default();
    let mut rendered = vec![
        rust_type_for_java_type_with_effective_facts(ty, &effective),
        rust_type_for_java_type_with_facts_and_representations(ty, facts, &representations),
        rust_type_for_java_generic_arg_with_effective_facts(ty, &effective),
        rust_type_for_java_generic_arg_with_representations(ty, &effective, &representations),
    ];
    for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
        let mut shape = RustSlotShape::for_storage(ty.clone());
        shape.ownership = ownership;
        rendered.push(rust_type_for_slot_with_facts(&shape, facts));
        rendered.push(rust_type_for_slot_with_facts_and_representations(&shape, facts, &representations));
    }
    rendered.iter().map(crate::emit::emit_type).collect()
}

#[test]
fn qualified_throwable_native_carrier_covers_slots_nullable_and_generic_children() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    for owner in ["java.nio.InvalidMarkException", "java.nio.charset.IllegalCharsetNameException",
                  "java.nio.charset.UnsupportedCharsetException", "java.text.ParseException"] {
        let ty = crate::parser::parse_type(owner);
        let nullable = crate::types::nullable_java_type(ty.clone());
        let generic = JavaType::Named { name: "Holder".into(), args: vec![nullable.clone()] };
        for value in [&ty, &nullable, &generic] {
            for rendered in rendered_paths(value, &facts) {
                assert!(rendered.contains("JavaException"), "{value:?}: {rendered}");
                assert!(!rendered.contains("compile_error!"), "{rendered}");
            }
        }
    }
    for owner in ["InvalidMarkException", "foreign.InvalidMarkException", "__java_type_parameter_0"] {
        for rendered in rendered_paths(&crate::parser::parse_type(owner), &facts) {
            assert!(!rendered.contains("JavaException"), "unselected owner {owner}: {rendered}");
        }
    }
}

#[test]
fn qualified_throwable_backend_veto_never_reselects_the_native_carrier() {
    let ty = crate::parser::parse_type("java.nio.InvalidMarkException");
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
        type_name: "java.nio.InvalidMarkException".into(), rust_type_name: "SelectedException".into(),
        reference_identity_method: None, provenance: FactProvenance::UserOverride,
    });
    let nullable = crate::types::nullable_java_type(ty.clone());
    let generic = JavaType::Named { name: "Holder".into(), args: vec![nullable.clone()] };
    for value in [&ty, &nullable, &generic] {
        for rendered in rendered_paths(value, &facts) {
            assert!(rendered.contains("compile_error!") && rendered.contains("complete selected replacement recipe"), "{rendered}");
        }
    }
    facts.external_library_packs.push(ExternalLibraryPackFact {
        pack_name: "selected-exception".into(), package_prefix: "java.nio.InvalidMarkException".into(),
        mode: ExternalLibraryMode::RustCrateMapping, coverage: ExternalApiCoverage::Mapped,
        rust_target: Some("selected_exception".into()), string_abi: ExternalStringAbi::Utf8,
        provenance: FactProvenance::UserOverride,
    });
    for value in [&ty, &nullable, &generic] {
        for rendered in rendered_paths(value, &facts) {
            assert!(rendered.contains("selected_exception::SelectedException"), "{rendered}");
            assert!(!rendered.contains("JavaException") && !rendered.contains("compile_error!"), "{rendered}");
        }
    }
}

#[test]
fn qualified_throwable_source_declaration_retains_its_own_physical_type() {
    let source = "package java.nio; class InvalidMarkException { static java.nio.InvalidMarkException identity(java.nio.InvalidMarkException value) { return value; } }";
    let mut program = crate::parser::parse_java_source(source).program;
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut program, source)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut program]);
    let _prepared = receipt.seal_prepared(&program, &[&program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.extend_from(crate::resolve::declaration_facts_from_program(&program));
    let owner = &program.types[0];
    let ty = JavaType::Named { name: owner.name.clone(), args: vec![] };
    assert!(native_qualified_throwable_rust_type(&ty, &EffectiveFacts::new(&facts)).is_none());
    for value in [&ty, &crate::types::nullable_java_type(ty.clone())] {
        for rendered in rendered_paths(value, &facts) {
            assert!(!rendered.contains("JavaException") && !rendered.contains("compile_error!"), "{rendered}");
        }
    }
}
