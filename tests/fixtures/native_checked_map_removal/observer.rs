mod probe {
    use std::{any::Any, fmt::Display, rc::Rc};
    use translated::{
        CheckedRemovalTable, JavaBoxedInteger, JavaReferenceIdentity, RemovalTraceKey,
    };

    type Key = Rc<RemovalTraceKey>;

    fn key(value: i32) -> Key {
        Rc::new(RemovalTraceKey::new(value).unwrap())
    }

    fn object(value: i32) -> Option<Box<dyn Any>> {
        Some(Box::new(
            RemovalTraceKey::__java_erased_reference_with_object_equals(key(value)),
        ))
    }

    fn row(name: &str, value: impl Display) {
        let trace = RemovalTraceKey::take_trace().unwrap();
        println!(
            "{name}={value}|{}",
            String::from_utf16(trace.units()).unwrap()
        );
    }

    pub fn run() {
        let mut table = CheckedRemovalTable::<Key>::new();
        let view = table.view();
        let typed_failure = view.remove_result(&Some(key(-1))).err().unwrap();
        let expected = RemovalTraceKey::expected_failure().unwrap().unwrap();
        assert_eq!(
            typed_failure.reference_identity(),
            expected.reference_identity()
        );
        let typed_trace = RemovalTraceKey::take_trace().unwrap();
        assert_eq!(String::from_utf16(typed_trace.units()).unwrap(), "h-1;");
        row(
            "freshGet",
            view.get_result(&Some(key(-1))).unwrap().is_none(),
        );
        let erased_failure = table.remove(object(-1)).err().unwrap();
        row(
            "freshRemove",
            erased_failure.reference_identity() == expected.reference_identity(),
        );
        let alias = JavaBoxedInteger::value_of(1400);
        for value in 0..16 {
            view.put_result(Some(key(value)), (value == 9).then(|| alias.clone()))
                .unwrap();
        }
        RemovalTraceKey::take_trace().unwrap();
        let mut previous = view.entry_pairs_for_immediate_read();
        let removed = table.remove(object(9)).unwrap().unwrap();
        row(
            "root",
            format!(
                "{}|{}",
                removed.java_reference_identity() == alias.java_reference_identity(),
                table.size()
            ),
        );
        let error = previous.next().unwrap().err().unwrap();
        row(
            "cursor",
            error.is_instance(&["ConcurrentModificationException"]),
        );
        row(
            "missing",
            format!(
                "{}|{}",
                table.remove(object(40)).unwrap().is_none(),
                table.size()
            ),
        );
        row(
            "mappedNull",
            format!(
                "{}|{}",
                table.remove(object(8)).unwrap().is_none(),
                table.size()
            ),
        );
        row("retained", alias.primitive_value());
    }
}

fn main() {
    probe::run();
}
