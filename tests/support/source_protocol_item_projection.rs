use std::{
    any::Any,
    cell::{Cell, RefCell},
    rc::Rc,
};
#[derive(Clone)]
struct ExternalCounter(Rc<Cell<i32>>);
impl SourceProtocolItemProjectionProbe_Item for ExternalCounter {
    fn add(&self, delta: i32) -> i32 {
        let value = self.0.get() + delta;
        self.0.set(value);
        value
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn __java_reference_identity(&self) -> *const () {
        Rc::as_ptr(&self.0).cast()
    }
    fn clone_any(&self) -> Box<dyn Any> {
        Box::new(JavaErasedValue::from_native_reference(self.0.clone()))
    }
    fn clone_box(&self) -> Box<dyn SourceProtocolItemProjectionProbe_Item> {
        Box::new(self.clone())
    }
}
type Item = Option<Box<dyn SourceProtocolItemProjectionProbe_Item>>;
type View =
    JavaLocalSpliterator<Item, Consumer<Option<Box<dyn Any>>>, Comparator<Option<Box<dyn Any>>>>;
fn cursor(value: &ExternalCounter, fail: bool, end: i64) -> View {
    let root = Rc::new(RefCell::new(SourceProtocolItemProjectionProbe_Cursor::new(
        0,
        end,
        Some(value.clone_box()),
        fail,
    )));
    View::from_provider(root)
}
pub fn check() {
    let value = ExternalCounter(Rc::new(Cell::new(7)));
    let identity = Rc::as_ptr(&value.0).cast::<()>();
    let view = cursor(&value, false, 3);
    let projector = view.clone();
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let action = Consumer::from_shared_fallible_fn(move |erased: Option<Box<dyn Any>>| {
        let item = projector
            .project_item_from_erased(erased.as_deref())
            .expect("actual typed source producer must carry positive original Item capability")
            .expect("original caller supplied a non-null Item");
        assert_eq!(
            JavaReferenceIdentity::java_reference_identity(item.as_ref()),
            identity
        );
        item.add(2);
        count.set(count.get() + 1);
        Ok(())
    });
    assert!(view.try_advance_result(Some(action.clone())).unwrap());
    assert_eq!(value.0.get(), 9);
    assert_eq!(calls.get(), 1);
    view.for_each_remaining_result(Some(action)).unwrap();
    assert_eq!(value.0.get(), 13);
    assert_eq!(calls.get(), 3);
    assert_eq!(view.estimate_size_result().unwrap(), 0);
    assert_eq!(
        view.try_advance_result(None).unwrap_err().class_name(),
        "NullPointerException"
    );
    assert!(
        matches!(view.project_item_from_erased(None), Some(None)),
        "nullable Item: null is a known Java null, not Unknown"
    );
    let unrelated = 17_i32;
    assert!(
        view.project_item_from_erased(Some(&unrelated)).is_none(),
        "Unknown is not a fabricated CCE"
    );
    let failed = cursor(&value, true, 3);
    let untouched = Consumer::from_shared_fallible_fn(|_: Option<Box<dyn Any>>| {
        panic!("producer throws first")
    });
    assert_eq!(
        failed
            .try_advance_result(Some(untouched.clone()))
            .unwrap_err()
            .class_name(),
        "IllegalStateException"
    );
    assert_eq!(failed.estimate_size_result().unwrap(), 2);
    assert_eq!(value.0.get(), 13);
    assert_eq!(
        failed
            .for_each_remaining_result(Some(untouched))
            .unwrap_err()
            .class_name(),
        "IllegalStateException"
    );
    assert_eq!(failed.estimate_size_result().unwrap(), 0);
    assert_eq!(value.0.get(), 13);
    let thrown = cursor(&value, false, 2);
    let throwing = Consumer::from_shared_fallible_fn(|_: Option<Box<dyn Any>>| {
        Err(JavaException::new(
            "IllegalArgumentException",
            "action".to_string(),
        ))
    });
    assert_eq!(
        thrown
            .try_advance_result(Some(throwing))
            .unwrap_err()
            .class_name(),
        "IllegalArgumentException"
    );
    assert_eq!(thrown.estimate_size_result().unwrap(), 1);
    let null_root = Rc::new(RefCell::new(SourceProtocolItemProjectionProbe_Cursor::new(
        0, 2, None, false,
    )));
    let null_view = View::from_provider(null_root);
    let projector = null_view.clone();
    let null_calls = Rc::new(Cell::new(0));
    let calls = null_calls.clone();
    let null_action = Consumer::from_shared_fallible_fn(move |erased: Option<Box<dyn Any>>| {
        assert!(erased.is_none());
        assert!(matches!(
            projector.project_item_from_erased(erased.as_deref()),
            Some(None)
        ));
        calls.set(calls.get() + 1);
        Ok(())
    });
    assert!(
        null_view
            .try_advance_result(Some(null_action.clone()))
            .unwrap()
    );
    null_view
        .for_each_remaining_result(Some(null_action))
        .unwrap();
    assert_eq!(null_calls.get(), 2);
    assert_eq!(null_view.estimate_size_result().unwrap(), 0);
}
