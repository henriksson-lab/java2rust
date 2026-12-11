mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{
        IterableAdapter, JavaException, JavaIterator, JavaReferenceIdentity, JavaString,
    };

    fn repeat(label: &str, adapter: &mut IterableAdapter<JavaString>) {
        let error = adapter
            .iterator()
            .err()
            .expect("second retrieval must fail");
        let message = error.message().scalar_string().unwrap();
        println!("{label}|{}|{message}", error.get_class().get_name());
    }

    pub fn run() {
        let payload = JavaString::fresh("payload");
        let state = Rc::new(RefCell::new((Some(payload.clone()), String::new())));
        let has_next = state.clone();
        let next = state.clone();
        let backing = JavaIterator::new_live(
            move || {
                let mut state = has_next.borrow_mut();
                state.1.push('H');
                Ok(state.0.is_some())
            },
            move || {
                let mut state = next.borrow_mut();
                state.1.push('N');
                state
                    .0
                    .take()
                    .map(Some)
                    .ok_or_else(|| JavaException::new("NoSuchElementException", "consumed"))
            },
            || {
                Err(JavaException::new(
                    "UnsupportedOperationException",
                    "remove",
                ))
            },
        );
        let mut adapter = IterableAdapter::new(Some(backing.clone()));
        let mut view = adapter.iterator().unwrap().expect("non-null cursor");
        println!(
            "first|{}|{}",
            view.java_reference_identity() == backing.java_reference_identity(),
            state.borrow().1
        );
        let start = view.has_next_result().unwrap();
        let retained = view.next_result().unwrap().expect("non-null payload");
        let same = retained.java_identity_eq(&payload);
        let exhausted = !backing.has_next_result().unwrap();
        println!("shared|{start}|{same}|{exhausted}|{}", state.borrow().1);
        repeat("repeat", &mut adapter);
        println!("after-repeat|{}", state.borrow().1);

        let mut null_adapter = IterableAdapter::new(None);
        println!("null-first|{}", null_adapter.iterator().unwrap().is_none());
        repeat("null-repeat", &mut null_adapter);
    }
}

fn main() {
    probe::run();
}
