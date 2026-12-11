mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{
        IterableAdapter, IterableAdapterInterfaceBridge as Bridge, JavaException, JavaIterator,
        JavaReferenceIdentity, JavaString,
    };

    type Cursor = JavaIterator<Option<JavaString>>;
    type Adapter = Rc<RefCell<IterableAdapter<JavaString>>>;

    struct Backing {
        state: Rc<RefCell<(Option<Option<JavaString>>, String)>>,
        cursor: Cursor,
    }

    impl Backing {
        fn new(item: Option<JavaString>) -> Self {
            let state = Rc::new(RefCell::new((Some(item), String::new())));
            let read = state.clone();
            let take = state.clone();
            let cursor = JavaIterator::new_live(
                move || {
                    let mut state = read.borrow_mut();
                    state.1.push('H');
                    Ok(state.0.is_some())
                },
                move || {
                    let mut state = take.borrow_mut();
                    state.1.push('N');
                    state
                        .0
                        .take()
                        .ok_or_else(|| JavaException::new("NoSuchElementException", "consumed"))
                },
                || {
                    Err(JavaException::new(
                        "UnsupportedOperationException",
                        "remove",
                    ))
                },
            );
            Self { state, cursor }
        }

        fn trace(&self) -> String {
            self.state.borrow().1.clone()
        }
    }

    fn adapter(backing: Option<&Backing>) -> Adapter {
        Rc::new(RefCell::new(IterableAdapter::new(
            backing.map(|value| value.cursor.clone()),
        )))
    }

    fn cursor_matches(cursor: Option<&Cursor>, backing: Option<&Backing>) -> bool {
        match (cursor, backing) {
            (None, None) => true,
            (Some(cursor), Some(backing)) => {
                cursor.java_reference_identity() == backing.cursor.java_reference_identity()
            }
            _ => false,
        }
    }

    fn error_text(error: JavaException) -> String {
        format!(
            "{}|{}",
            error.get_class().get_name(),
            error.message().scalar_string().unwrap()
        )
    }

    fn mixed(name: &str, interface_first: bool, payload: Option<JavaString>) {
        let backing = payload.clone().map(|item| Backing::new(Some(item)));
        let adapter = adapter(backing.as_ref());
        let view = Bridge::view(adapter.clone());
        let other_view = Bridge::view(adapter.clone());
        let cursor = if interface_first {
            Bridge::invoke_adapter(adapter.clone())
        } else {
            IterableAdapter::iterator_with_outer(adapter.clone())
        }
        .unwrap();
        let trace = || {
            backing
                .as_ref()
                .map(Backing::trace)
                .unwrap_or_else(|| "-".into())
        };
        println!(
            "{name}-first|{}|{}|{}|{}|{}",
            view.java_reference_identity() == adapter.java_reference_identity(),
            view.java_reference_identity() == other_view.java_reference_identity(),
            cursor_matches(cursor.as_ref(), backing.as_ref()),
            cursor.is_none(),
            trace()
        );
        let repeated = if interface_first {
            IterableAdapter::iterator_with_outer(adapter)
        } else {
            Bridge::invoke(other_view)
        }
        .err()
        .expect("second retrieval must fail");
        println!("{name}-repeat|{}|{}", error_text(repeated), trace());
        if let (Some(mut cursor), Some(backing), Some(payload)) = (cursor, &backing, payload) {
            let has = cursor.has_next_result().unwrap();
            let same = cursor
                .next_result()
                .unwrap()
                .unwrap()
                .java_identity_eq(&payload);
            let shared = !backing.cursor.has_next_result().unwrap();
            println!("{name}-cursor|{has}|{same}|{shared}|{}", trace());
        }
    }

    pub fn run() {
        mixed(
            "concrete-then-interface",
            false,
            Some(JavaString::fresh("retained")),
        );
        mixed(
            "interface-then-concrete",
            true,
            Some(JavaString::fresh("retained")),
        );
        mixed("null-concrete-then-interface", false, None);
        mixed("null-interface-then-concrete", true, None);
        let null_item = Backing::new(None);
        let mut cursor = Bridge::invoke_adapter(adapter(Some(&null_item)))
            .unwrap()
            .unwrap();
        let same = cursor_matches(Some(&cursor), Some(&null_item));
        let present = cursor.has_next_result().unwrap();
        let absent_item = cursor.next_result().unwrap().is_none();
        let exhausted = !cursor.has_next_result().unwrap();
        println!("present-cursor-null-item|{same}|{present}|{absent_item}|{exhausted}");
        let present_count = Bridge::count_adapter(adapter(Some(&Backing::new(Some(
            JavaString::fresh("retained"),
        )))))
        .unwrap();
        let absent_count = Bridge::count_adapter(adapter(Some(&Backing::new(None)))).unwrap();
        println!("foreach-items|{present_count}|{absent_count}");
        let adapter = adapter(None);
        let view = Bridge::view(adapter.clone());
        let error = Bridge::count(view)
            .err()
            .expect("foreach must fail on a null cursor");
        println!("null-foreach|{}", error.get_class().get_name());
        let repeated = IterableAdapter::iterator_with_outer(adapter)
            .err()
            .expect("foreach must consume the gate");
        println!("null-foreach-repeat|{}", error_text(repeated));
    }
}

fn main() {
    probe::run();
}
