use super::*;
#[test]
fn erased_reference_list_copy_uses_original_owner_operation_without_clone_bound() {
    let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let source = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.List".into(),
        args: vec![crate::types::nullable_java_type(JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        })],
    });
    let copy = native_collection_copy_snapshot(RustExpr::Var("source".into()), &source, ctx);
    let text = emit::emit_expr(&copy);
    assert!(
        text.contains("cloned_items_with(java_clone_optional_erased_object_ref)"),
        "{text}"
    );
    assert!(!text.contains("cloned_items()"), "{text}");
}
#[test]
fn typed_and_canonical_header_elements_keep_existing_clone_contract() {
    let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    for ty in ["java.util.List<String>", "java.util.List<Integer>"] {
        let source = RustSlotShape::for_storage(crate::parser::parse_type(ty));
        let copy = native_collection_copy_snapshot(RustExpr::Var("source".into()), &source, ctx);
        assert_eq!(emit::emit_expr(&copy), "source.cloned_items()");
    }
    let mut canonical = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.List".into(),
        args: vec![crate::types::nullable_java_type(JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        })],
    });
    canonical
        .erased_reference_storage
        .require_canonical_at(&[0]);
    let copy = native_collection_copy_snapshot(RustExpr::Var("source".into()), &canonical, ctx);
    assert_eq!(emit::emit_expr(&copy), "source.cloned_items()");
    canonical.require_native_allocation_at(
        &[0],
        crate::storage_strategy::StoragePlacement::new(true, false, true),
    );
    let copy = native_collection_copy_snapshot(RustExpr::Var("source".into()), &canonical, ctx);
    assert_eq!(emit::emit_expr(&copy), "source.cloned_items()");
}
#[test]
fn retained_array_list_copy_constructor_selects_erased_reference_copy_for_actual_stored_child() {
    let translated = crate::translate_source(
        r#"
class CollectionCopyProbe {
 static int run() {
  java.util.List<Object> values = new java.util.ArrayList<Object>();
  java.util.List<Object> alias = values;
  alias.add(null);
  java.util.List<Object> copied = new java.util.ArrayList<Object>(values);
  values.add(null);
  return copied.size();
 }
}
"#,
    );
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let start = translated
        .rust
        .find("impl CollectionCopyProbe {")
        .expect("source implementation");
    let owner = &translated.rust[start..];
    let method = owner.find("pub fn run(").expect("actual source method");
    let body = &owner[method..];
    assert!(
        body.contains("cloned_items_with(java_clone_optional_erased_object_ref)"),
        "{body}"
    );
    assert!(!body.contains(".cloned_items()"), "{body}");
}
