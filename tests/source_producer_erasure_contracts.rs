#[path = "common/mod.rs"]
mod common;

#[test]
fn producer_roles_and_nullable_storage_use_the_solved_declaration_contract() {
    common::verify_java_fixture_zero_contract(
        "sweep_producer_domains",
        "ProducerDomainsProbe",
        "tests/corpus/commons-sweep/ProducerDomainsProbe.java",
        include_str!("corpus/commons-sweep/ProducerDomainsProbe.java"),
        r#"
#[test] fn erased_domains() {
    assert_eq!(ProducerDomainsProbe::run().unwrap(), 0);
    let plain: Box<dyn ProducerDomainsProbe_Plain<JavaErasedValue>> = Box::new(
        __JavaEraseProducerProducerDomainsProbe_Plain::new(ProducerDomainsProbe::plain()));
    assert_eq!(plain.get().try_downcast_clone::<JavaBoxedInteger>().unwrap().primitive_value(), 17);
    let reordered: Box<dyn ProducerDomainsProbe_Reordered<JavaException, JavaErasedValue>> = Box::new(
        __JavaEraseProducerProducerDomainsProbe_Reordered::new(ProducerDomainsProbe::reordered()));
    let input = JavaString::from("identity");
    let output = reordered.apply(input.clone()).unwrap();
    assert!(java_reference_equals(Some(&input), Some(&output)));
    assert!(reordered.apply(JavaString::from("bad")).unwrap_err().is_instance(&["java.io.IOException"]));
    let optional: Box<dyn ProducerDomainsProbe_OptionalInput<JavaErasedValue>> = Box::new(
        __JavaEraseProducerProducerDomainsProbe_OptionalInput::new(ProducerDomainsProbe::optional().unwrap()));
    assert_eq!(optional.apply(None).unwrap().try_downcast_clone::<JavaBoxedInteger>().unwrap().primitive_value(), 0);
    assert_eq!(optional.apply(Some(JavaString::from("present"))).unwrap().try_downcast_clone::<JavaBoxedInteger>().unwrap().primitive_value(), 1);
    let nullable: Box<dyn ProducerDomainsProbe_Nullable<JavaErasedValue>> = Box::new(
        __JavaEraseProducerProducerDomainsProbe_Nullable::new(ProducerDomainsProbe::nullable()));
    assert!(nullable.get().is_none());
}
"#,
    );
}

#[test]
fn emitted_producer_view_defers_invocation_and_preserves_results_and_errors() {
    common::verify_java_fixture_zero_contract(
        "sweep_producer_erasure",
        "CheckedSourceCallbackProbe",
        "tests/corpus/commons-sweep/CheckedSourceCallbackProbe.java",
        include_str!("corpus/commons-sweep/CheckedSourceCallbackProbe.java"),
        r#"
type CheckedView<T> = Box<dyn CheckedSourceCallbackProbe_Checked<T, JavaException>>;
#[test] fn callback_view_is_lazy_and_shares_identity_and_state() {
    let calls = std::rc::Rc::new(std::cell::RefCell::new(vec![0]));
    let original = CheckedSourceCallbackProbe::create(calls.clone()).unwrap();
    let view: CheckedView<JavaErasedValue> = Box::new(
        __JavaEraseProducerCheckedSourceCallbackProbe_Checked::new(original.clone()));
    let alias = view.clone();
    assert_eq!(calls.borrow()[0], 0);
    assert!(java_reference_equals(Some(&original), Some(&view)));
    assert!(java_reference_equals(Some(&original), Some(&alias)));
    let input = JavaString::from("value");
    let result = view.apply(Some(input.clone())).unwrap().unwrap();
    assert_eq!(calls.borrow()[0], 1);
    assert!(java_reference_equals(Some(&result), Some(&input)));
    assert_eq!(result.try_downcast_clone::<i32>().unwrap_err().class_name(), "ClassCastException");
    assert_eq!(calls.borrow()[0], 1);
    assert_eq!(alias.apply(Some(JavaString::from("bad"))).unwrap_err().class_name(), "NumberFormatException");
    assert_eq!(calls.borrow()[0], 2);
    let recovered = alias.apply(Some(JavaString::from("after error"))).unwrap().unwrap();
    assert_eq!(recovered.try_downcast_clone::<JavaString>().unwrap(), JavaString::from("after error"));
    assert_eq!(calls.borrow()[0], 3);
    let checked: CheckedView<JavaErasedValue> = Box::new(
        __JavaEraseProducerCheckedSourceCallbackProbe_Checked::new(
            CheckedSourceCallbackProbe::checked_factory()));
    let error = checked.apply(Some(JavaString::from("bad"))).unwrap_err();
    assert!(error.is_instance(&["java.io.IOException"]));
    assert_eq!(error.message(), &JavaString::from("checked callback"));
}

// A Java Object result's ABI is not Rust Clone. This implementing caller
// verifies the generated generic adapter can move that result, while its
// callback handle itself remains cloneable and retains its allocation.
#[derive(Clone)]
struct ObjectProducer(std::rc::Rc<std::cell::Cell<i32>>);
impl CheckedSourceCallbackProbe_Checked<Box<dyn std::any::Any>, JavaException> for ObjectProducer {
    fn apply(&self, input: Option<JavaString>) -> Result<Option<Box<dyn std::any::Any>>, JavaException> {
        self.0.set(self.0.get() + 1);
        Ok(input.map(|value| Box::new(value) as Box<dyn std::any::Any>))
    }
    fn as_any(&self) -> &dyn std::any::Any { self }
    fn __java_reference_identity(&self) -> *const () { std::rc::Rc::as_ptr(&self.0).cast() }
    fn clone_any(&self) -> Box<dyn std::any::Any> { Box::new(self.clone()) }
    fn clone_box(&self) -> CheckedView<Box<dyn std::any::Any>> { Box::new(self.clone()) }
}
#[test] fn object_result_does_not_add_a_clone_bound_or_nested_runtime_type() {
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let original: CheckedView<Box<dyn std::any::Any>> = Box::new(ObjectProducer(calls.clone()));
    let view: CheckedView<JavaErasedValue> = Box::new(
        __JavaEraseProducerCheckedSourceCallbackProbe_Checked::new(original.clone()));
    assert_eq!(calls.get(), 0);
    assert!(java_reference_equals(Some(&original), Some(&view)));
    let input = JavaString::from("object");
    let result = view.apply(Some(input.clone())).unwrap().unwrap();
    assert_eq!(calls.get(), 1);
    assert!(view.apply(None).unwrap().is_none());
    assert_eq!(calls.get(), 2);
    assert!(java_reference_equals(Some(&result), Some(&input)));
    let recovered = result.try_downcast_clone::<JavaString>().unwrap();
    assert!(java_reference_equals(Some(&recovered), Some(&input)));
}
"#,
    );
}
