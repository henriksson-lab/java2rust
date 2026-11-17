use super::*;
use super::tests::lower_test_ctx_with_facts;

fn object() -> JavaType { JavaType::Named { name: "java.lang.Object".into(), args: vec![] } }
fn local(nullable: bool, sync: bool) -> LocalPlan {
    let mut shape = RustSlotShape::for_storage(if nullable { crate::types::nullable_java_type(object()) } else { object() });
    shape.retain_nominal_java_type(&object());
    shape.erased_reference_storage.require_canonical_at(&[]);
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, sync);
    LocalPlan::new(crate::binding_id::BindingId::new(crate::binding_id::BindingKind::Local, "value", 0),
        "value".into(), shape.java_ty.clone(), shape, false)
}
fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}

#[test]
fn canonical_object_local_preserves_complete_required_and_nullable_domain_across_initializer_refinement() {
    let ctx = lower_test_ctx_with_facts(facts());
    for nullable in [false, true] {
        for sync in [false, true] {
            let local = local(nullable, sync);
            assert!(solved_canonical_object_local_header(&local, &object(), ctx));
            let expected = local.shape().clone();
            for initializer in [crate::parser::parse_expr("new Object()"), crate::parser::parse_expr("properties.put(key,value)")] {
                let refined = refine_local_plan_from_initializer(local.clone(), &object(), Some(&initializer), &ShapeEnv::new(), ctx);
                assert_eq!(refined.shape(), &expected, "actual checked storage survives constructor and nullable native result summaries");
                assert_eq!(refined.binding(), local.binding());
            }
        }
    }
}

#[test]
fn canonical_object_local_gate_rejects_legacy_any_foreign_and_replaced_backends() {
    let ctx = lower_test_ctx_with_facts(facts());
    let mut legacy = local(false, false);
    legacy.shape_mut().erased_reference_storage = Default::default();
    legacy.shape_mut().native_allocation = Default::default();
    assert!(!solved_canonical_object_local_header(&legacy, &object(), ctx), "legacy Any is never promoted by the local refinement gate");
    let selected = local(false, false);
    assert!(!solved_canonical_object_local_header(&selected, &JavaType::Named { name: "foreign.Object".into(), args: vec![] }, ctx));
    let mut mapped = facts();
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Object".into(), rust_type_name: "JavaErasedValue".into(), reference_identity_method: None,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(!solved_canonical_object_local_header(&selected, &object(), lower_test_ctx_with_facts(mapped)),
        "equal Rust spelling does not prove the selected native Object backend");
}

#[test]
fn actual_properties_object_local_initializers_keep_canonical_storage_in_emitted_owner() {
    let source = r#"import java.util.Properties;
        class CanonicalPropertiesLocals {
            static boolean run(Properties values) {
                Object previous = new Object();
                values.put("old", previous);
                Object prior = values.put("old", "replacement");
                return "old".equals(prior) || prior == previous;
            }
        }"#;
    let translated = crate::translate_source_with_facts(source, &facts());
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.find("impl CanonicalPropertiesLocals").expect("source owner implementation");
    let owner = &translated.rust[owner..];
    for name in ["previous", "prior"] {
        let declaration = owner.lines().find(|line| line.contains(&format!("let {name}:")) || line.contains(&format!("let mut {name}:")))
            .unwrap_or_else(|| panic!("missing actual source local {name}: {owner}"));
        let declared_type = declaration.split_once('=').map(|(header, _)| header).expect("actual local initializer");
        assert!(declared_type.contains("JavaErasedValue") && !declared_type.contains("Box<dyn std::any::Any>"), "{declaration}");
    }
    assert!(!owner.contains("native String.equals argument needs"), "canonical result remains eligible for the existing equality consumer: {owner}");
}
