mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{
        JavaClass, JavaErasedValue, RawComparableCaller as Caller,
        RawComparableCaller_Part as Part, RawComparableCaller_Trace as Trace,
    };

    type TraceOwner = Rc<RefCell<Trace>>;

    fn foreign() -> Option<JavaErasedValue> {
        Some(
            JavaErasedValue::from_unprojected_source_reference(Rc::new(()))
                .with_java_runtime_class(JavaClass::<()>::literal("java.lang.Object")),
        )
    }

    fn part(trace: &TraceOwner, result: i32) -> Option<JavaErasedValue> {
        Some(Part::__java_erased_reference_with_object_equals(Rc::new(
            RefCell::new(Part::new(trace.clone(), result)),
        )))
    }

    fn row(
        name: &str,
        trace: TraceOwner,
        left: Option<JavaErasedValue>,
        right: Option<JavaErasedValue>,
    ) {
        let result = match Caller::compare(trace.clone(), left, right) {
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
        println!("{name}={result}|{}", Trace::events_with_outer(trace));
    }

    pub fn run() {
        let create = || Rc::new(RefCell::new(Trace::new()));
        row("foreignReceiver", create(), foreign(), None);
        row("nullReceiver", create(), None, foreign());
        let trace = create();
        row(
            "foreignArgument",
            trace.clone(),
            part(&trace, -713),
            foreign(),
        );
        let trace = create();
        row("nullArgument", trace.clone(), part(&trace, -713), None);
        let trace = create();
        row(
            "signed",
            trace.clone(),
            part(&trace, i32::MIN),
            part(&trace, 903),
        );
    }
}

fn main() {
    probe::run();
}
