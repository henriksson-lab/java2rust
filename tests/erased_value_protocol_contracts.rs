#[path = "common/mod.rs"]
mod common;

#[test]
fn current_self_object_erasure_retains_owner_for_reentrant_virtual_dispatch() {
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "reentrant_self_object","ReentrantSelfObjectProbe","tests/fixtures/ReentrantSelfObjectProbe.java",
            include_str!("fixtures/ReentrantSelfObjectProbe.java"),r#"
trait Value {fn value(self)->i32;}
impl Value for i32 {fn value(self)->i32 {self}}
impl<E:std::fmt::Debug> Value for Result<i32,E> {fn value(self)->i32 {self.unwrap()}}
#[test] fn callbacks_keep_the_same_owner_without_a_payload_guard() {assert_eq!(ReentrantSelfObjectProbe::run().value(),0);}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn cached_allocation_identity_does_not_replace_virtual_value_protocols() {
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "erased_value_protocols",
        "ErasedValueProtocolProbe",
        "tests/fixtures/ErasedValueProtocolProbe.java",
        include_str!("fixtures/ErasedValueProtocolProbe.java"),
        r#"
static PROTOCOL_TEST_LOCK:std::sync::Mutex<()>=std::sync::Mutex::new(());
trait Value {fn value(self)->i32;}
impl Value for i32 {fn value(self)->i32 {self}}
impl<E:std::fmt::Debug> Value for Result<i32,E> {fn value(self)->i32 {self.unwrap()}}
trait ObjectValue {fn object(self)->Box<dyn std::any::Any>;}
impl ObjectValue for Box<dyn std::any::Any> {fn object(self)->Box<dyn std::any::Any>{self}}
impl<T:ObjectValue> ObjectValue for Option<T> {fn object(self)->Box<dyn std::any::Any>{self.unwrap().object()}}
impl<T:ObjectValue,E:std::fmt::Debug> ObjectValue for Result<T,E> {fn object(self)->Box<dyn std::any::Any>{self.unwrap().object()}}
#[test] fn translated_java_value_and_callback_contract() {let _guard=PROTOCOL_TEST_LOCK.lock().unwrap();assert_eq!(ErasedValueProtocolProbe::run().value(),0);}
#[test] fn explicit_erased_source_header_preserves_null_and_self_override_calls() {
    let _guard=PROTOCOL_TEST_LOCK.lock().unwrap();
    ErasedValueProtocolProbe::reset_calls();
    let source=ErasedValueProtocolProbe::source().object();let value=JavaErasedValue::from_boxed_object(source);
    assert!(!java_erased_any_equals_result(&value,None).unwrap());
    assert!(java_erased_any_equals_result(&value,Some(&value)).unwrap());
    assert_eq!(java_erased_any_hash_code_result(&value).unwrap(),77);
    assert_eq!(ErasedValueProtocolProbe::call_count().value(),3);
}
#[test] fn synchronized_headers_use_native_values_and_keep_distinct_identities() {
    let left=JavaSyncErasedReference::from_native_reference(JavaBoxedInteger::new(192));
    let right=JavaSyncErasedReference::from_native_reference(JavaBoxedInteger::new(192));
    assert_ne!(left.java_reference_identity(),right.java_reference_identity());
    assert!(java_erased_any_equals_result(&left,Some(&right)).unwrap());
    assert_eq!(java_erased_any_hash_code_result(&left).unwrap(),192);
    let string=JavaSyncErasedReference::from_native_reference(JavaString::fresh("x"));
    let other=JavaSyncErasedReference::from_native_reference(JavaString::fresh("x"));
    assert!(java_erased_any_equals_result(&string,Some(&other)).unwrap());
    assert_eq!(java_erased_any_hash_code_result(&string).unwrap(),120);
    let array=java_register_sync_array_class(std::sync::Arc::new(std::sync::Mutex::new(vec![Some(JavaString::fresh("x"))])) ,"[Ljava.lang.String;");
    let array=JavaSyncErasedReference::from_native_reference(array);
    let alias=array.clone();assert!(java_erased_any_equals_result(&array,Some(&alias)).unwrap());
    assert_eq!(java_erased_any_hash_code_result(&array).unwrap(),java_erased_any_hash_code_result(&alias).unwrap());
}
"#,
    );
    }).unwrap().join().unwrap();
}
