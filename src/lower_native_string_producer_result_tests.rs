use super::*;

fn context() -> LowerCtx<'static> {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    tests::lower_test_ctx_with_facts(facts)
}
fn target() -> RustSlotShape {
    // This is the actual recipe's canonical root, not an array element whose
    // dispatch was rewritten to ErasedObject to make another proof pass.
    let mut shape = RustSlotShape::for_storage(crate::types::nullable_java_type(
        crate::parser::parse_type("java.lang.Object"),
    ));
    shape.erased_reference_storage.require_canonical_at(&[]);
    shape
}

#[test]
fn result_factory_accepts_actual_canonical_root_and_exact_nullable_header_loans() {
    let ctx = context();
    let mut target = target();
    target.nominal_java_ty = Some(JavaType::Named { name: "V".into(), args: vec![] });
    let requested = target.clone();
    assert_eq!(target.dispatch, DispatchShape::Concrete);
    for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
        for role in [crate::slot_shape::BorrowTarget::Carrier, crate::slot_shape::BorrowTarget::Payload] {
            let mut actual = RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String));
            actual.ownership = ownership;
            actual.borrow_target = role;
            let recipe = source_producer_bridge_canonical_factory(&actual, &target, None, ctx).unwrap();
            assert!(recipe.contains("JavaErasedValue::from_java_string_with_object_equals"), "{recipe}");
            assert_eq!(recipe.contains("<JavaString as std::clone::Clone>::clone"), ownership != OwnershipShape::Owned);
            assert!(!recipe.contains("to_string") && !recipe.contains("Some(") && !recipe.contains("Ok("));
        }
    }
    assert_eq!(target, requested, "logical SAM binder and actual dispatch are retained untouched");
    // Even an ErasedObject array slot keeps its original nominal Object gate;
    // SOURCE SAM binder authority is not an array-element ingress receipt.
    let mut array_target = target.clone();
    array_target.dispatch = DispatchShape::ErasedObject;
    assert!(native_string_array_element_erasure_for_shapes(
        &Expr::Literal(Literal::String("x".into())), &RustSlotShape::for_storage(JavaType::String), &array_target, ctx,
    ).is_none());
    // Existing array dispatch admission is unchanged by the common proof.
    assert!(native_string_array_element_erasure_for_shapes(
        &Expr::Literal(Literal::String("x".into())), &RustSlotShape::for_storage(JavaType::String), &target, ctx,
    ).is_none());
}

#[test]
fn result_factory_declines_foreign_backend_binders_text_views_and_sync_targets() {
    let ctx = context();
    let actual = RustSlotShape::for_storage(JavaType::String);
    let target = target();
    for owner in ["java.lang.String", "java.lang.Object"] {
        let mut facts = ctx.facts.clone();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: owner.into(), rust_type_name: if owner.ends_with("String") { "JavaString" } else { "JavaErasedValue" }.into(),
            reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
        });
        let replaced = LowerCtx { facts: Box::leak(Box::new(facts)), ..ctx };
        assert!(source_producer_bridge_canonical_factory(&actual, &target, None, replaced).is_none());
    }
    let mut foreign = actual.clone();
    foreign.nominal_java_ty = Some(crate::parser::parse_type("foreign.String"));
    assert!(source_producer_bridge_canonical_factory(&foreign, &target, None, ctx).is_none());
    let mut text = actual.clone();
    text.ownership = OwnershipShape::SharedBorrow;
    text.view = ViewShape::Str;
    assert!(source_producer_bridge_canonical_factory(&text, &target, None, ctx).is_none());
    let mut sync = target.clone();
    sync.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
    assert!(source_producer_bridge_canonical_factory(&actual, &sync, None, ctx).is_none());
    let mut native_facts = FactSet::default();
    native_facts.java_string_identity_representation = true;
    let scoped = generic_return_carrier_contracts::prepared_with_facts(
        "class P<String> { String value; static void run() {} }", &native_facts,
    );
    let binder = RustSlotShape::for_storage(JavaType::Named { name: "String".into(), args: vec![] });
    assert!(source_producer_bridge_canonical_factory(&binder, &target, None, scoped).is_none());
    let source = generic_return_carrier_contracts::prepared_with_facts(
        "class String {} class P { static void run() {} }", &native_facts,
    );
    assert!(source_producer_bridge_canonical_factory(&binder, &target, None, source).is_none());
}

#[test]
fn named_nullable_string_producer_translation_preserves_success_null_and_error_shells() {
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    let source = r#"
        interface PhysicalIdentityProducer<T,E extends Throwable> { T apply(String value) throws E; }
        class PhysicalIdentityTextSource implements PhysicalIdentityProducer<String,RuntimeException> {
            int calls;
            public String apply(String value) { calls++; if (value == null) return null; return value; }
        }
        public class P {
            static Object run(PhysicalIdentityProducer<?,?> original) throws Throwable {
                return original.apply("x");
            }
            static Object absent(PhysicalIdentityProducer<?,?> original) throws Throwable {
                return original.apply(null);
            }
        }
    "#;
    let root = std::env::temp_dir().join(format!("java2rust-string-producer-result-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("P.java");
    std::fs::write(&file, source).unwrap();
    let parsed = crate::parser::parse_java_source(source);
    let environment = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![file.clone()],
        encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap());
    let units = [(file.clone(), &parsed)];
    let mut facts = FactSet::default();
    facts.java_string_identity_representation = true;
    facts.original_object_equals_context = Some(environment.object_equals_context(&units).unwrap());
    facts.original_object_hash_context = Some(environment.object_hash_context(&units).unwrap());
    facts.original_raw_collection_context = Some(environment.raw_collection_context(&units).unwrap());
    let selected = environment.type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let identities = [(Some(file.as_path()), OriginalTypeUnitRole::Primary)];
    let translated = crate::translate_source_with_facts_and_original_type_context(source, &facts,
        crate::OriginalTypeSelectionBinding { context: &selected, units: &identities });
    std::fs::remove_dir_all(root).unwrap();
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let mut found = false;
    for implementation in translated.rust.split("impl PhysicalIdentityProducer<JavaErasedValue, JavaException> for ").skip(1) {
        let Some((header, body)) = implementation.split_once("fn apply(") else { continue; };
        if !header.split('{').next().unwrap().contains("PhysicalIdentityTextSource") { continue; }
        let body = body.split("fn as_any").next().unwrap();
        found = true;
        assert!(body.contains("Result<Option<JavaErasedValue>, JavaException>"), "{body}");
        assert!(body.contains(".map(|__java_producer_result|") && body.contains(".map(|__java_producer_value|"), "{body}");
        assert_eq!(body.matches("JavaErasedValue::from_java_string_with_object_equals").count(), 1, "{body}");
        assert!(!body.contains("compile_error!") && !body.contains("to_string"), "{body}");
    }
    assert!(found, "locate the actual named SOURCE producer implementation");
}
