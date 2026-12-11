mod probe {
    use std::{cell::RefCell, fmt::Write, rc::Rc};
    use translated::{Iterable, Iterables, JavaException, JavaIterator, JavaString};

    struct State {
        values: Vec<Option<JavaString>>,
        trace: String,
        position: usize,
        failure: Option<(JavaException, bool)>,
    }

    struct Backing {
        state: Rc<RefCell<State>>,
        cursor: JavaIterator<Option<JavaString>>,
    }

    impl Backing {
        fn new(values: Vec<Option<JavaString>>, failure: Option<(JavaException, bool)>) -> Self {
            let state = Rc::new(RefCell::new(State {
                values,
                trace: String::new(),
                position: 0,
                failure,
            }));
            let has = state.clone();
            let next = state.clone();
            let cursor = JavaIterator::new_live(
                move || {
                    let mut state = has.borrow_mut();
                    let position = state.position;
                    write!(&mut state.trace, "H{position}").unwrap();
                    if position == 1
                        && let Some((marker, true)) = &state.failure
                    {
                        return Err(marker.clone());
                    }
                    Ok(position < state.values.len())
                },
                move || {
                    let mut state = next.borrow_mut();
                    let position = state.position;
                    write!(&mut state.trace, "N{position}").unwrap();
                    if position == 1
                        && let Some((marker, false)) = &state.failure
                    {
                        return Err(marker.clone());
                    }
                    let value =
                        state.values.get(position).cloned().ok_or_else(|| {
                            JavaException::new("NoSuchElementException", "consumed")
                        })?;
                    state.position += 1;
                    Ok(value)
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

        fn iterable(&self) -> Iterable<Option<JavaString>> {
            let state = self.state.clone();
            let cursor = self.cursor.clone();
            Iterable::from_shared_fallible_fn(move || {
                state.borrow_mut().trace.push('I');
                Ok(cursor.clone())
            })
        }
    }

    fn failure(name: &str, in_has_next: bool) {
        let marker = JavaException::new("IllegalStateException", "callback failure");
        let mut backing = Backing::new(
            vec![
                Some(JavaString::fresh("first")),
                Some(JavaString::fresh("second")),
            ],
            Some((marker.clone(), in_has_next)),
        );
        let observed = Iterables::slurp_iterator(&mut backing.cursor).unwrap_err();
        let state = backing.state.borrow();
        println!(
            "{name}|{}|{}|{}",
            observed.reference_identity() == marker.reference_identity(),
            state.trace,
            state.position
        );
    }

    pub fn run() {
        let first = JavaString::fresh("a");
        let last = JavaString::fresh("b");
        let mut backing = Backing::new(vec![Some(first.clone()), None, Some(last.clone())], None);
        let mut list = Iterables::slurp_iterable(backing.iterable()).unwrap();
        println!(
            "iterable|{}|{}|{}|{}|{}",
            list.len(),
            list[0].as_ref().unwrap().java_identity_eq(&first),
            list[1].is_none(),
            list[2].as_ref().unwrap().java_identity_eq(&last),
            backing.state.borrow().trace
        );
        list.push(Some(JavaString::fresh("extra")));
        let exhausted = Iterables::slurp_iterator(&mut backing.cursor).unwrap();
        println!(
            "exhausted|{}|{}|{}",
            exhausted.is_empty(),
            list.len(),
            backing.state.borrow().trace
        );

        let mut direct = Backing::new(vec![Some(first.clone()), Some(last.clone())], None);
        let consumed = direct.cursor.next_result().unwrap().unwrap();
        let partial = Iterables::slurp_iterator(&mut direct.cursor).unwrap();
        println!(
            "partial|{}|{}|{}|{}",
            consumed.java_identity_eq(&first),
            partial[0].as_ref().unwrap().java_identity_eq(&last),
            partial.len(),
            direct.state.borrow().trace
        );
        failure("has-next-failure", true);
        failure("next-failure", false);

        let trace = Rc::new(RefCell::new(String::new()));
        let source = trace.clone();
        let marker = JavaException::new("IllegalStateException", "factory failure");
        let error = marker.clone();
        let factory: Iterable<Option<JavaString>> = Iterable::from_shared_fallible_fn(move || {
            source.borrow_mut().push('I');
            Err(error.clone())
        });
        let observed = Iterables::slurp_iterable(factory).unwrap_err();
        println!(
            "factory-failure|{}|{}",
            observed.reference_identity() == marker.reference_identity(),
            trace.borrow()
        );
    }
}

fn main() {
    probe::run();
}
