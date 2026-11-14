use super::*;
use crate::facts::{FactProvenance, FactSet, TypeCapabilityOverride};
fn named(name: &str) -> JavaType {
    JavaType::Named {
        name: name.into(),
        args: vec![],
    }
}
fn source_facts(name: &str) -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts
        .type_capability_overrides
        .push(TypeCapabilityOverride {
            type_name: name.into(),
            copy: None,
            clone: None,
            string_like: None,
            sequence_like: None,
            implements: vec![],
            extends: None,
            final_type: Some(false),
            object_safe_trait: None,
            provenance: FactProvenance::ParsedSource,
        });
    facts
}
#[test]
fn qualified_readers_share_constructor_and_value_carriers() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    for (java, rust) in [
        ("java.io.Reader", "Reader"),
        ("java.io.StringReader", "StringReader"),
        ("java.io.BufferedReader", "BufferedReader"),
    ] {
        let ty = named(java);
        assert_eq!(
            crate::emit::emit_type(&rust_type_for_java_type_with_facts(&ty, &facts)),
            rust
        );
        let path = crate::call_lowering::constructor_owner_associated_path_projection(
            &RustSlotShape::for_storage(ty),
            "new",
            &facts,
            None,
        );
        assert_eq!(crate::emit::emit_expr(&path), format!("{rust}::new"));
    }
    assert_eq!(
        crate::external_packs::embedded_external_super_rust_name("java.io.BufferedReader"),
        "BufferedReader"
    );
}
#[test]
fn reader_lookalikes_keep_source_constructor_and_storage_names() {
    for java in [
        "example.Reader",
        "example.StringReader",
        "example.BufferedReader",
        "java.io.StringReader",
    ] {
        let facts = source_facts(java);
        let ty = named(java);
        let rust = crate::java_naming::rust_name_for_java_named_type(java);
        assert_eq!(
            crate::emit::emit_type(&rust_type_for_java_type_with_facts(&ty, &facts)),
            rust
        );
        let path = crate::call_lowering::constructor_owner_associated_path_projection(
            &RustSlotShape::for_storage(ty),
            "new",
            &facts,
            None,
        );
        assert_eq!(crate::emit::emit_expr(&path), format!("{rust}::new"));
    }
}
#[test]
fn qualified_buffered_reader_capacity_keeps_the_existing_overload_abi() {
    let ty = named("java.io.BufferedReader");
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    assert_eq!(
        crate::call_plan::unresolved_constructor_rust_name_for_facts(&ty, &facts, 2),
        "new_2"
    );
    assert_eq!(
        crate::slot_render::qualified_native_reader_carrier_name("example.BufferedReader"),
        None
    );
}
