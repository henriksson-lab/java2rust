mod probe {
    use std::{any::Any, cell::RefCell, rc::Rc};
    use translated::{
        __JavaWildcardClassViewTuple as View, ComparableTuple, JavaBoxedInteger, JavaClass,
        JavaErasedValue, JavaString, RawComparableTupleBoundary as Caller,
        RawComparableTupleBoundary_Part as Part, RawComparableTupleBoundary_Trace as Trace, Tuple,
        TupleValue,
    };

    type TraceOwner = Rc<RefCell<Trace>>;
    type PartOwner = Rc<RefCell<Part>>;

    fn foreign() -> Option<JavaErasedValue> {
        Some(
            JavaErasedValue::from_unprojected_source_reference(Rc::new(()))
                .with_java_runtime_class(JavaClass::<()>::literal("java.lang.Object")),
        )
    }

    fn trace() -> TraceOwner {
        Rc::new(RefCell::new(Trace::new()))
    }

    fn part(trace: &TraceOwner, event: i32, id: i32, unequal: i32) -> PartOwner {
        Rc::new(RefCell::new(Part::new(trace.clone(), event, id, unequal)))
    }

    fn pair<A: Any + Clone, B: Any + Clone>(a: A, b: B) -> Option<JavaErasedValue> {
        let pair = ComparableTuple::new(Some(a), Some(b)).unwrap();
        Some(View::__java_class_view_from_header_erased_carrier(
            TupleValue::from(Rc::new(pair)),
        ))
    }

    fn plain_pair<A: Any, B: Any>(a: A, b: B) -> Option<JavaErasedValue> {
        Some(View::__java_class_view_from_header_erased(Rc::new(
            Tuple::new(Some(a), Some(b)),
        )))
    }

    fn row(
        name: &str,
        trace: TraceOwner,
        left: Option<JavaErasedValue>,
        right: Option<JavaErasedValue>,
    ) {
        let outcome = match Caller::compare(trace.clone(), left, right) {
            Ok(value) => value.to_string(),
            Err(error) => {
                let name = error.class_name();
                if name.contains('.') {
                    name.to_owned()
                } else {
                    format!("java.lang.{name}")
                }
            }
        };
        println!("{name}={outcome}|{}", Trace::events_with_outer(trace));
    }

    fn parts(trace: &TraceOwner) -> (PartOwner, PartOwner) {
        (part(trace, 1, 0, i32::MIN), part(trace, 2, 0, -19))
    }

    pub fn run() {
        let owner = trace();
        let (a, b) = parts(&owner);
        row("foreignArgument", owner, pair(a, b), foreign());
        let owner = trace();
        let (a, b) = parts(&owner);
        row(
            "baseTupleArgument",
            owner,
            pair(a.clone(), b.clone()),
            plain_pair(a, b),
        );
        row("foreignReceiver", trace(), foreign(), None);
        row("nullReceiver", trace(), None, foreign());
        let owner = trace();
        let (a, b) = parts(&owner);
        row("nullArgument", owner, pair(a, b), None);
        let owner = trace();
        let a = part(&owner, 1, 0, i32::MIN);
        let other_a = part(&owner, 3, 1, 37);
        row(
            "differentBindersSkip",
            owner,
            pair(a, JavaString::fresh("unreached")),
            pair(other_a, JavaBoxedInteger::value_of(4)),
        );
        let owner = trace();
        let a = part(&owner, 1, 0, i32::MIN);
        let other_a = part(&owner, 3, 1, 37);
        row(
            "differentBindersReverse",
            owner,
            pair(other_a, JavaBoxedInteger::value_of(4)),
            pair(a, JavaString::fresh("unreached")),
        );
        let owner = trace();
        let (a, b) = parts(&owner);
        row(
            "differentBindersReach",
            owner,
            pair(a.clone(), b),
            pair(a, JavaString::fresh("wrong second type")),
        );
        let owner = trace();
        let (a, b) = parts(&owner);
        let fourth = part(&owner, 4, 1, 19);
        row(
            "equalFirstSignedSecond",
            owner,
            pair(a.clone(), b),
            pair(a, fourth),
        );
        let owner = trace();
        let (a, b) = parts(&owner);
        row(
            "differentFirstBinder",
            owner,
            pair(a, b.clone()),
            pair(JavaString::fresh("wrong first type"), b),
        );
    }
}

fn main() {
    probe::run();
}
