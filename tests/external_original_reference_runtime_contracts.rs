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

const RESULT_PROVIDER_PACK: &str = "external-pack probe.provider probe.Provider rust-crate-mapping mapped target=provider_runtime rust-type=Provider string-abi=utf16 reference-identity=java_identity_eq\nexternal-pack-original-reference probe.provider probe.Provider target=provider_runtime rust-type=Provider string-abi=utf16 original=java_original_reference identity=java_reference_identity equals=java_object_equals hash=java_object_hash_code text=java_object_to_string_utf16 class=java_original_class_name parents=java_original_class_parents sync-original=java_sync_original_reference";

#[test]
fn provider_operation_result_metadata_is_explicit_and_preserves_legacy_contracts() {
    use new_java2rust::facts::ExternalOriginalOperationAbi::{JavaResult,Value};
    let read=|suffix:&str|new_java2rust::external_packs::parse_external_pack_manifest(&format!("{RESULT_PROVIDER_PACK}{suffix}\n"));
    for (suffix,equals,hash) in [("",Value,Value),(" equals-abi=value hash-abi=value",Value,Value),(" equals-abi=java-result hash-abi=java-result",JavaResult,JavaResult),(" equals-abi=java-result",JavaResult,Value),(" hash-abi=java-result",Value,JavaResult)] {
        let parsed=read(suffix);assert!(!parsed.diagnostics().has_errors(),"{suffix}: {:?}",parsed.diagnostics());
        let facts=parsed.facts();assert_eq!(facts.external_original_reference_provider_facts.len(),1);
        let op=&facts.external_original_reference_provider_facts[0];assert_eq!(op.equals_abi,equals);assert_eq!(op.hash_abi,hash);
    }
    for suffix in [" equals-abi=result"," hash-abi=java_result"," equals-abi="," equals-abi=value equals-abi=java-result"," hash-abi=value hash-abi=value"," text-abi=java-result"] {
        let parsed=read(suffix);assert!(parsed.diagnostics().has_errors(),"{suffix}");assert!(parsed.facts().external_original_reference_provider_facts.is_empty());
    }
    let mut value=read("").into_parts().0;
    let result=read(" equals-abi=java-result hash-abi=java-result").into_parts().0;
    assert_ne!(value.external_original_reference_provider_facts,result.external_original_reference_provider_facts);
    value.extend_from(result);assert_eq!(value.external_original_reference_provider_facts.len(),2,"ABI-only changes remain conflicting contracts, not a deduplicated receipt");
    let translated=new_java2rust::translate_source_with_facts("import probe.Provider; class Probe { static Object value(Provider value) { return value; } }",&value);
    assert!(!translated.rust.contains("impl JavaHashCode for provider_runtime::Provider"),"conflicting result ABIs cannot export a header factory");
}

#[test]
fn java_result_provider_operations_keep_java_errors_and_native_failures_distinct() {
    let parsed=new_java2rust::external_packs::parse_external_pack_manifest(&format!("{RESULT_PROVIDER_PACK} equals-abi=java-result hash-abi=java-result\n"));
    assert!(!parsed.diagnostics().has_errors(),"{:?}",parsed.diagnostics());let mut facts=parsed.into_parts().0;facts.java_string_identity_representation=true;
    let translated=new_java2rust::translate_source_with_facts(r#"
import probe.Provider;
class Probe {
    static Object value(Provider value) { return value; }
    static boolean caught(Object value) { try { return value.equals(value); } catch (Throwable error) { return false; } }
    static int caughtHash(Object value) { try { return value.hashCode(); } catch (Throwable error) { return -7; } }
}
"#,&facts);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    assert!(translated.rust.contains("impl JavaHashCode for provider_runtime::Provider"));
    common::cargo_verify_generated_modules_with_expected_tests("java_result_provider_operations",vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests:r#"
mod provider_runtime {
    use super::*;
    #[derive(Debug)] pub struct NativeFailure;
    struct State { error: std::sync::Mutex<Option<JavaException>>, native: std::sync::atomic::AtomicBool, calls: std::sync::atomic::AtomicUsize }
    #[derive(Clone)] pub struct Provider(std::sync::Arc<State>);
    impl Provider {
        pub fn new() -> Self {Self(std::sync::Arc::new(State{error:std::sync::Mutex::new(None),native:std::sync::atomic::AtomicBool::new(false),calls:std::sync::atomic::AtomicUsize::new(0)}))}
        pub fn java_original_reference(&self)->Self{self.clone()}
        pub fn java_sync_original_reference(&self)->Self{self.clone()}
        pub fn java_reference_identity(&self)->*const (){std::sync::Arc::as_ptr(&self.0).cast()}
        pub fn java_identity_eq(&self,other:&Self)->bool{std::sync::Arc::ptr_eq(&self.0,&other.0)}
        pub fn java_original_class_name(&self)->&'static str{"probe.Provider"}
        pub fn java_original_class_parents(&self)->&'static [&'static str]{&["java.lang.Object"]}
        pub fn java_object_to_string_utf16(&self)->Vec<u16>{vec![80]}
        pub fn set_error(&self,error:JavaException){*self.0.error.lock().unwrap()=Some(error);}
        pub fn set_native_failure(&self){self.0.native.store(true,std::sync::atomic::Ordering::SeqCst);}
        pub fn calls(&self)->usize{self.0.calls.load(std::sync::atomic::Ordering::SeqCst)}
        fn operation(&self)->Result<(),JavaException>{
            self.0.calls.fetch_add(1,std::sync::atomic::Ordering::SeqCst);
            if self.0.native.load(std::sync::atomic::Ordering::SeqCst){std::panic::panic_any(NativeFailure);}
            let error=self.0.error.lock().unwrap().clone();if let Some(error)=error{Err(error)}else{Ok(())}
        }
        pub fn java_object_equals(&self,other:Option<&Self>)->Result<bool,JavaException>{self.operation()?;Ok(other.is_some_and(|other|self.java_identity_eq(other)))}
        pub fn java_object_hash_code(&self)->Result<i32,JavaException>{self.operation()?;Ok(37)}
    }
}
mod provider_result_probe {
    use super::*;
    fn provider_equals(left:&dyn std::any::Any,right:Option<&dyn std::any::Any>)->Result<bool,JavaException>{
        match java_try_erased_any_equals_result(left,right){JavaObjectEqualsDispatch::Ready(value)=>value,_=>panic!("missing complete provider equals operation")}
    }
    fn error()->JavaException{JavaException::with_cause("IllegalStateException","outer",JavaException::new("IllegalArgumentException","cause"))}
    fn check(error:JavaException,expected:&JavaException){assert_eq!(error.reference_identity(),expected.reference_identity());assert_eq!(error.get_cause().unwrap().reference_identity(),expected.get_cause().unwrap().reference_identity());}
    #[test]
    fn factory_and_identity_are_nonexecuting_and_value_results_are_unwrapped(){
        let value=provider_runtime::Provider::new();let header=JavaErasedValue::new(value.java_original_reference());
        let clone=header.clone();assert_eq!(header.java_reference_identity(),clone.java_reference_identity());assert_eq!(value.calls(),0);
        assert!(provider_equals(&header,Some(&clone)).unwrap());assert_eq!(java_erased_any_hash_code_result(&header).unwrap(),37);
        assert!(!JavaObjectEquals::java_object_equals_result(&value,None).unwrap());assert_eq!(JavaHashCode::java_hash_code_result(&value).unwrap(),37);assert_eq!(value.calls(),4);
    }
    #[test]
    fn retained_java_error_and_cause_cross_null_peer_canonical_and_legacy_dispatch(){
        let value=provider_runtime::Provider::new();let expected=error();value.set_error(expected.clone());
        let header=JavaErasedValue::new(value.java_original_reference());let peer=JavaErasedValue::new(value.java_original_reference());assert_eq!(value.calls(),0);
        check(JavaObjectEquals::java_object_equals_result(&value,None).unwrap_err(),&expected);
        check(JavaObjectEquals::java_object_equals_result(&value,Some(&value)).unwrap_err(),&expected);
        check(JavaHashCode::java_hash_code_result(&value).unwrap_err(),&expected);
        check(provider_equals(&header,Some(&peer)).unwrap_err(),&expected);
        check(provider_equals(&header,None).unwrap_err(),&expected);
        check(java_erased_any_hash_code_result(&header).unwrap_err(),&expected);
        let legacy:Box<dyn std::any::Any>=Box::new(value.java_original_reference());
        check(provider_equals(&legacy,Some(&legacy)).unwrap_err(),&expected);
        check(java_erased_any_hash_code_result(&legacy).unwrap_err(),&expected);
        assert_eq!(value.calls(),8);
    }
    #[test]
    fn synchronized_headers_propagate_the_same_error_without_eager_calls(){
        let value=provider_runtime::Provider::new();let expected=error();value.set_error(expected.clone());
        let header=JavaSyncErasedReference::new(value.java_sync_original_reference());assert_eq!(value.calls(),0);
        let header=header.local_view();check(provider_equals(&header,Some(&header)).unwrap_err(),&expected);check(java_erased_any_hash_code_result(&header).unwrap_err(),&expected);
    }
    #[test]
    fn generated_catch_consumes_java_failures_but_resumes_native_capabilities(){
        let value=provider_runtime::Provider::new();value.set_error(error());
        assert!(!Probe::caught(Probe::value(&value)));assert_eq!(Probe::caught_hash(Probe::value(&value)),-7);
        value.set_native_failure();
        let failure=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||Probe::caught(Probe::value(&value)))).unwrap_err();assert!(failure.is::<provider_runtime::NativeFailure>());
        let failure=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||Probe::caught_hash(Probe::value(&value)))).unwrap_err();assert!(failure.is::<provider_runtime::NativeFailure>());
    }
}
"#.into()}],"2024",&[],4);
}

#[test]
fn equals_and_hash_result_modes_are_independent_in_compiled_provider_bridges() {
    let mut modules=Vec::new();
    for (module,fields,equals,hash,checks) in [
        ("equals_result","equals-abi=java-result hash-abi=value",
         "pub fn java_object_equals(&self,_:Option<&Self>)->Result<bool,JavaException>{Err(self.error.clone())}",
         "pub fn java_object_hash_code(&self)->i32{37}",
         "let error=provider_equals(&header,Some(&header)).unwrap_err();assert_eq!(error.reference_identity(),value.error.reference_identity());assert_eq!(java_erased_any_hash_code_result(&header).unwrap(),37);"),
        ("hash_result","equals-abi=value hash-abi=java-result",
         "pub fn java_object_equals(&self,other:Option<&Self>)->bool{other.is_some_and(|o|self.java_identity_eq(o))}",
         "pub fn java_object_hash_code(&self)->Result<i32,JavaException>{Err(self.error.clone())}",
         "assert!(provider_equals(&header,Some(&header)).unwrap());assert!(!provider_equals(&header,None).unwrap());let error=java_erased_any_hash_code_result(&header).unwrap_err();assert_eq!(error.reference_identity(),value.error.reference_identity());"),
    ] {
        let parsed=new_java2rust::external_packs::parse_external_pack_manifest(&format!("{RESULT_PROVIDER_PACK} {fields}\n"));assert!(!parsed.diagnostics().has_errors());let mut facts=parsed.into_parts().0;facts.java_string_identity_representation=true;
        let translated=new_java2rust::translate_source_with_facts("import probe.Provider; class Probe {static Object value(Provider value){return value;}}",&facts);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        let tests=format!(r#"
mod provider_runtime {{
    use super::*;
    #[derive(Clone)]pub struct Provider{{pub owner:std::sync::Arc<()>,pub error:JavaException}}
    impl Provider{{
        pub fn java_original_reference(&self)->Self{{self.clone()}}
        pub fn java_sync_original_reference(&self)->Self{{self.clone()}}
        pub fn java_reference_identity(&self)->*const (){{std::sync::Arc::as_ptr(&self.owner).cast()}}
        pub fn java_identity_eq(&self,other:&Self)->bool{{self.java_reference_identity()==other.java_reference_identity()}}
        pub fn java_original_class_name(&self)->&'static str{{"probe.Provider"}}
        pub fn java_original_class_parents(&self)->&'static [&'static str]{{&["java.lang.Object"]}}
        pub fn java_object_to_string_utf16(&self)->Vec<u16>{{vec![80]}}
        {equals}
        {hash}
    }}
}}
mod independent_result_probe{{
    use super::*;
    fn provider_equals(left:&dyn std::any::Any,right:Option<&dyn std::any::Any>)->Result<bool,JavaException>{{
        match java_try_erased_any_equals_result(left,right){{JavaObjectEqualsDispatch::Ready(value)=>value,_=>panic!("missing complete provider equals operation")}}
    }}
    #[test]fn independent_channels_execute_through_original_erased_birth(){{
        let value=provider_runtime::Provider{{owner:std::sync::Arc::new(()),error:JavaException::new("IllegalStateException","retained")}};
        let header=Probe::value(&value);
        {checks}
    }}
}}
"#);
        modules.push(common::GeneratedCrateModule{name:module,rust:translated.rust,tests:Box::leak(tests.into_boxed_str())});
    }
    common::cargo_verify_generated_modules_with_expected_tests("independent_provider_operation_modes",modules,"2024",&[],2);
}
