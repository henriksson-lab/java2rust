mod probe {
    use std::{any::Any, cell::RefCell, fmt::Display, rc::Rc};
    use translated::{
        HiddenCapture, JavaCanonicalObjectEqualsOperation, JavaCanonicalObjectHashOperation,
        JavaErasedValue, JavaString, PublicFinalCapture, PublicFinalCaptureValue,
        __JavaWildcardClassViewPublicFinalCapture as Wildcard,
    };

    type Trace = Rc<RefCell<String>>;

    fn boxed<T: Any>(value: Rc<PublicFinalCapture<T>>) -> Option<Box<dyn Any>> {
        Some(Box::new(Wildcard::__java_class_view_from_header_erased(value)))
    }

    fn boxed_child(value: Rc<HiddenCapture>) -> Option<Box<dyn Any>> {
        let carrier = PublicFinalCaptureValue::<JavaString>::from(value);
        Some(Box::new(Wildcard::__java_class_view_from_header_erased_carrier(carrier)))
    }

    fn row(name: &str, value: impl Display, trace: &Trace) {
        println!("{name}={value}|{}", std::mem::take(&mut *trace.borrow_mut()));
    }

    pub fn run() {
        let trace = Trace::default();
        let equals_trace = trace.clone();
        let hash_trace = trace.clone();
        let payload = JavaErasedValue::from_unprojected_source_reference(Rc::new(()))
            .with_java_canonical_object_equals_projection(move || {
                let trace = equals_trace.clone();
                Box::new(JavaCanonicalObjectEqualsOperation::from_fn(
                    move |other: Option<&JavaErasedValue>| {
                        trace.borrow_mut().push_str(if other.is_some() { "shared:value;" } else { "shared:null;" });
                        Ok(true)
                    },
                ))
            })
            .with_java_canonical_object_hash_projection(move || {
                let trace = hash_trace.clone();
                Box::new(JavaCanonicalObjectHashOperation::from_fn(move || {
                    trace.borrow_mut().push_str("shared:hash;");
                    Ok(71)
                }))
            });
        let first = Rc::new(PublicFinalCapture::new(Some(payload.clone())));
        let peer = Rc::new(PublicFinalCapture::new(Some(payload)));
        let absent = Rc::new(PublicFinalCapture::<JavaErasedValue>::new(None));
        row("sameOwner", PublicFinalCapture::equals_with_outer(first.clone(), boxed(first.clone())).unwrap(), &trace);
        row("samePayload", PublicFinalCapture::equals_with_outer(first.clone(), boxed(peer)).unwrap(), &trace);
        row("payloadNull", PublicFinalCapture::equals_with_outer(first.clone(), boxed(absent)).unwrap(), &trace);
        row("hash", PublicFinalCapture::hash_code_with_outer(first).unwrap(), &trace);

        let left = Rc::new(HiddenCapture::new(Some(JavaString::fresh("base")), JavaString::fresh("left")));
        let right = Rc::new(HiddenCapture::new(Some(JavaString::fresh("base")), JavaString::fresh("right")));
        let ordinary = Rc::new(PublicFinalCapture::new(Some(JavaString::fresh("base"))));
        let parent = PublicFinalCaptureValue::from(left);
        row("equalHidden", parent.equals(boxed_child(right)).unwrap(), &trace);
        row("differentClass", parent.equals(boxed(ordinary)).unwrap(), &trace);
        row("hashHidden", parent.hash_code().unwrap(), &trace);
    }
}

fn main() {
    probe::run();
}
