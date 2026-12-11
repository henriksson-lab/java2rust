mod probe {
    use std::{cell::RefCell, fmt::Write, rc::Rc};
    use translated::{
        JavaException, JavaIterator, JavaReferenceIdentity, JavaString, PeekIterator,
    };

    struct State {
        values: Vec<Option<JavaString>>,
        trace: String,
        position: usize,
    }

    struct Backing {
        state: Rc<RefCell<State>>,
        cursor: JavaIterator<Option<JavaString>>,
    }

    impl Backing {
        fn new(values: Vec<Option<JavaString>>) -> Self {
            let state = Rc::new(RefCell::new(State {
                values,
                trace: String::new(),
                position: 0,
            }));
            let has = state.clone();
            let next = state.clone();
            let remove = state.clone();
            let cursor = JavaIterator::new_live(
                move || {
                    let mut state = has.borrow_mut();
                    let position = state.position;
                    write!(&mut state.trace, "H{position}").unwrap();
                    Ok(position < state.values.len())
                },
                move || {
                    let mut state = next.borrow_mut();
                    let position = state.position;
                    write!(&mut state.trace, "N{position}").unwrap();
                    let value = state.values.get(position).cloned().ok_or_else(|| {
                        JavaException::new("NoSuchElementException", "source exhausted")
                    })?;
                    state.position += 1;
                    Ok(value)
                },
                move || {
                    remove.borrow_mut().trace.push('R');
                    Err(JavaException::new(
                        "AssertionError",
                        "wrapper remove delegated",
                    ))
                },
            );
            Self { state, cursor }
        }

        fn wrapper(&self) -> PeekIterator<JavaString> {
            PeekIterator::new(Some(self.cursor.clone()))
        }
    }

    fn same(value: Option<JavaString>, expected: &JavaString) -> bool {
        value.is_some_and(|item| item.java_identity_eq(expected))
    }

    fn exhausted(
        label: &str,
        result: Result<Option<JavaString>, JavaException>,
        backing: &Backing,
    ) {
        let error = result.unwrap_err();
        println!(
            "{label}|{}|{}|{}",
            error.get_class().get_name(),
            error.message().scalar_string().unwrap(),
            backing.state.borrow().trace,
        );
    }

    pub fn run() {
        let first = JavaString::fresh("a");
        let second = JavaString::fresh("b");
        let third = JavaString::fresh("c");
        let backing = Backing::new(vec![
            Some(first.clone()),
            Some(second.clone()),
            Some(third.clone()),
        ]);
        let mut peek = backing.wrapper();
        let mut alias = peek.get_underlying_iterator().unwrap();
        println!(
            "underlying|{}|{}",
            alias.java_reference_identity() == backing.cursor.java_reference_identity(),
            backing.state.borrow().trace,
        );
        println!(
            "cached|{}|{}|{}|{}",
            same(peek.peek().unwrap(), &first),
            same(peek.peek().unwrap(), &first),
            peek.has_next().unwrap(),
            backing.state.borrow().trace,
        );
        println!(
            "alias-consumption|{}|{}|{}|{}|{}",
            same(alias.next_result().unwrap(), &second),
            same(peek.next().unwrap(), &first),
            same(peek.next().unwrap(), &third),
            peek.has_next().unwrap(),
            backing.state.borrow().trace,
        );

        let error = peek.remove().unwrap_err();
        println!(
            "remove|{}|{}",
            error.get_class().get_name(),
            backing.state.borrow().trace
        );
        exhausted("peek-exhausted", peek.peek(), &backing);
        exhausted("next-exhausted", peek.next(), &backing);

        let with_null = Backing::new(vec![None, Some(second.clone())]);
        let mut peek_null = with_null.wrapper();
        println!(
            "null-peek|{}|{}",
            peek_null.peek().unwrap().is_none(),
            with_null.state.borrow().trace,
        );
        println!(
            "null-sentinel|{}|{}|{}|{}",
            same(peek_null.peek().unwrap(), &second),
            same(peek_null.next().unwrap(), &second),
            peek_null.has_next().unwrap(),
            with_null.state.borrow().trace,
        );

        let last_null = Backing::new(vec![None]);
        let mut peek_last_null = last_null.wrapper();
        println!(
            "final-null|{}|{}|{}",
            peek_last_null.peek().unwrap().is_none(),
            peek_last_null.has_next().unwrap(),
            last_null.state.borrow().trace,
        );
    }
}

fn main() {
    probe::run();
}
