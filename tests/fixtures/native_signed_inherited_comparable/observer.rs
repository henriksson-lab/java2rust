mod probe {
    use std::{cell::RefCell, fmt::Display, rc::Rc};
    use translated::{JavaCanonicalComparableOperation, JavaErasedValue, SignedPair};

    type Trace = Rc<RefCell<String>>;

    fn part(label: &'static str, number: i32, trace: Trace) -> JavaErasedValue {
        JavaErasedValue::from_unprojected_source_reference(Rc::new(()))
            .with_java_canonical_comparable_projection(move || {
                let trace = trace.clone();
                Box::new(JavaCanonicalComparableOperation::from_fn(
                    move |other: Option<&JavaErasedValue>| {
                        let outcome = if other.is_some() { "value" } else { "null" };
                        trace.borrow_mut().push_str(&format!("{label}:{outcome};"));
                        Ok(other.map_or(i32::MIN, |_| number))
                    },
                ))
            })
    }

    fn trace_row(label: &str, value: impl Display, trace: &Trace) {
        println!("{label}={value}|{}", std::mem::take(&mut *trace.borrow_mut()));
    }

    pub fn run() {
        let trace = Trace::default();
        let left = SignedPair::new(Some(part("left", 17, trace.clone())));
        let right = SignedPair::new(Some(part("right", -19, trace.clone())));
        let missing = SignedPair::<JavaErasedValue>::new(None);
        trace_row("forward", left.compare_member(Some(right.clone())).unwrap(), &trace);
        trace_row("reverse", right.compare_member(Some(left.clone())).unwrap(), &trace);
        trace_row("nullArgument", left.compare_member(Some(missing.clone())).unwrap(), &trace);
        let null = missing.compare_member(Some(right)).unwrap_err();
        assert!(null.is_instance(&["NullPointerException"]));
        trace_row("nullReceiver", "NullPointerException", &trace);
        let null_outer = left.compare_member(None).unwrap_err();
        assert!(null_outer.is_instance(&["NullPointerException"]));
        assert!(trace.borrow().is_empty());
    }
}

fn main() {
    probe::run();
}
