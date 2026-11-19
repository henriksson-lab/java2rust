#[path = "common/mod.rs"]
mod common;

#[test]
fn selected_bigmath_original_headers_keep_object_number_and_sync_capabilities() {
    let parsed=new_java2rust::external_packs::parse_external_pack_manifest(include_str!("../runtime/java-math/manifests/big-integer.facts"));
    assert!(!parsed.diagnostics().has_errors(),"{:?}",parsed.diagnostics());
    let mut facts=parsed.into_parts().0;
    facts.java_string_identity_representation=true;
    let translated=new_java2rust::translate_source_with_facts(
        "import java.math.BigInteger; class Probe {static Object value(){return BigInteger.valueOf(42);}}",&facts);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let runtime=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/java-math");
    common::cargo_verify_generated_modules_with_dependencies(
        "selected_bigmath_original_headers",
        vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests:r#"
mod provider_runtime_probe {
    use super::*;
    #[test]
    fn checked_provider_cast_distinguishes_wrong_class_from_missing_evidence() {
        let original=java_math_runtime::BigInteger::value_of(42);
        let header=JavaErasedValue::new(original.java_original_reference());
        let recovered=__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&header).unwrap();
        assert!(recovered.java_identity_eq(&original));
        let legacy:Box<dyn std::any::Any>=Box::new(header.clone());
        let recovered=__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&legacy).unwrap();
        assert!(recovered.java_identity_eq(&original));
        let projected:JavaLocalNumber=java_checked_number_reference_cast(&legacy).unwrap();
        assert_eq!(projected.java_reference_identity(),original.java_reference_identity());
        let projected:JavaSyncNumber=java_checked_number_reference_cast(&legacy).unwrap();
        assert_eq!(projected.java_reference_identity(),original.java_reference_identity());
        let number=header.try_downcast_clone::<JavaLocalNumber>().unwrap();
        assert!(__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&number).unwrap().java_identity_eq(&original));
        let sync_number=header.try_downcast_clone::<JavaSyncNumber>().unwrap();
        assert!(__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&sync_number).unwrap().java_identity_eq(&original));
        let number_header=JavaErasedValue::new(number);
        assert!(__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&number_header).unwrap().java_identity_eq(&original));
        let wrong=JavaErasedValue::new(java_math_runtime::BigDecimal::new("42").unwrap());
        let error=__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&wrong).unwrap_err();
        assert!(error.is_instance(&["ClassCastException"]));
        struct Unknown;
        let unknown=JavaErasedValue::new(Unknown);
        assert!(java_checked_number_reference_cast::<JavaLocalNumber,_>(&unknown).err().expect("unknown projection remains unsupported").is_instance(&["UnsupportedOperationException"]));
        let text=JavaErasedValue::from_java_string_with_object_equals(JavaString::from_units(vec![120u16]));
        assert!(java_checked_number_reference_cast::<JavaLocalNumber,_>(&text).err().expect("known String is a nonmember").is_instance(&["ClassCastException"]));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&unknown))).is_err());
        // A positive Class relation alone supplies no original provider base.
        // This metadata-only negative probe deliberately has no owner adapter.
        let child_class=java_provider_runtime_class("probe.BigChild",&["java.math.BigInteger","java.lang.Number","java.lang.Object","java.io.Serializable","java.lang.Comparable"]).unwrap();
        let child=JavaErasedValue::new(Unknown).with_java_runtime_class(child_class);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||__java_provider_6a6176612e6d6174682e426967496e7465676572_cast(&child))).is_err(),"positive subtype without original base remains unsupported, not CCE");
        assert_eq!(header.java_reference_identity(),original.java_reference_identity(),"casts preserve source reuse");
    }
    #[test]
    fn same_original_all_capabilities_and_legacy_transport() {
        let original=java_math_runtime::BigInteger::value_of(42);
        let alias=original.java_original_reference();
        let distinct=java_math_runtime::BigInteger::new(vec![52u16,50]).unwrap();
        let header=JavaErasedValue::new(original.java_original_reference());
        assert_eq!(header.java_reference_identity(),original.java_reference_identity());
        assert!(header.try_downcast_clone::<java_math_runtime::BigInteger>().unwrap().java_identity_eq(&original));
        let other=JavaErasedValue::new(distinct);
        assert!(JavaObjectEqualsQuery::try_from_erased(Some(&header)).unwrap().matches_result(Some(&other)).unwrap());
        assert!(!JavaObjectEqualsQuery::try_from_erased(Some(&header)).unwrap().matches_result(None).unwrap());
        struct Unknown;
        let unknown=JavaErasedValue::new(Unknown);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||JavaObjectEqualsQuery::try_from_erased(Some(&header)).unwrap().matches_result(Some(&unknown)))).is_err(),"unknown payload cannot become Java null or false membership");
        assert_ne!(header.java_reference_identity(),other.java_reference_identity());
        assert_eq!(JavaObjectHashQuery::try_from_erased(Some(&header)).unwrap().hash_result().unwrap(),original.java_object_hash_code());
        assert_eq!(java_erased_any_hash_code_result(&header).unwrap(),original.java_object_hash_code());
        assert_eq!(java_erased_any_object_string_result(&header).unwrap().unwrap().units(),&[52u16,50]);
        assert_eq!(java_erased_any_class_known(&header).unwrap().get_name(),"java.math.BigInteger");
        assert!(java_is_number(&header));
        let number=header.try_downcast_clone::<JavaLocalNumber>().unwrap();
        assert_eq!(number.java_reference_identity(),original.java_reference_identity());
        assert_eq!(number.int_value_result().unwrap(),42);
        assert_eq!(number.long_value_result().unwrap(),42);
        assert_eq!(number.float_value_result().unwrap(),42.0);
        assert_eq!(number.double_value_result().unwrap(),42.0);
        assert_eq!(java_managed_number_projection::<JavaLocalNumber>(&header).type_test(),Some(true));
        let recovered:java_math_runtime::BigInteger=java_retarget_erased_generic_value_result(number).unwrap();
        assert!(recovered.java_identity_eq(&original));
        let synchronized=header.synchronized_reference().expect("actual provider Send+Sync export");
        let sync_number=synchronized.local_view().try_downcast_clone::<JavaSyncNumber>().unwrap();
        assert_eq!(sync_number.java_reference_identity(),original.java_reference_identity());
        assert_eq!(java_managed_number_projection::<JavaSyncNumber>(&synchronized).type_test(),Some(true));
        let legacy:Box<dyn std::any::Any>=Box::new(alias);
        let kept=java_try_retain_reference_identity(legacy.as_ref()).unwrap();
        drop(legacy);
        assert_eq!(kept.java_reference_identity(),original.java_reference_identity());
        let cloned=java_clone_erased_any_ref(&original);
        let complete=java_erased_reference_header_from_transport(cloned.as_ref()).expect("legacy clone preserves complete header");
        assert_eq!(complete.java_reference_identity(),original.java_reference_identity());
        assert!(JavaObjectEqualsQuery::try_from_erased(Some(&complete)).is_some());
    }
    #[test]
    fn decimal_scale_and_distinct_provider_type_are_real_object_semantics() {
        let first=JavaErasedValue::new(java_math_runtime::BigDecimal::new(vec![49u16,46,48]).unwrap());
        let second=JavaErasedValue::new(java_math_runtime::BigDecimal::new(vec![49u16,46,48,48]).unwrap());
        let integer=JavaErasedValue::new(java_math_runtime::BigInteger::value_of(1));
        let query=JavaObjectEqualsQuery::try_from_erased(Some(&first)).unwrap();
        assert!(!query.matches_result(Some(&second)).unwrap());
        assert!(!query.matches_result(Some(&integer)).unwrap());
        let number=first.try_downcast_clone::<JavaLocalNumber>().unwrap();
        assert_eq!(number.int_value_result().unwrap(),1);
        assert_eq!(number.long_value_result().unwrap(),1);
        assert_eq!(number.float_value_result().unwrap(),1.0);
        assert_eq!(number.double_value_result().unwrap(),1.0);
        let wrong=integer.try_downcast_clone::<java_math_runtime::BigDecimal>();
        assert!(wrong.is_err());
    }
}
"#}],"test","2021",&[("java-math-runtime",runtime.as_path())]);
}
