mod probe {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    use translated::{
        AutoCloseable, CloseAtEndIterator, Consumer, JavaBoxedInteger, JavaException, JavaIterator,
        JavaIteratorRemoveStatus,
    };

    type Item = Option<JavaBoxedInteger>;

    fn text(value: &Item) -> String {
        value
            .as_ref()
            .map_or_else(|| "null".to_owned(), JavaBoxedInteger::java_numeric_text)
    }

    fn values_text(values: &[Item]) -> String {
        format!(
            "[{}]",
            values.iter().map(text).collect::<Vec<_>>().join(", ")
        )
    }

    fn record_closes(closes: &Rc<Cell<i32>>) -> AutoCloseable {
        let closes = closes.clone();
        AutoCloseable::from_shared_fn(move || closes.set(closes.get() + 1))
    }

    pub fn run() {
        let items = vec![
            Some(JavaBoxedInteger::value_of(1)),
            None,
            Some(JavaBoxedInteger::value_of(3)),
        ];
        let values = Rc::new(RefCell::new(items.clone()));
        let backing = values.clone();
        let traversal = JavaIterator::new_with_remove(items, move |index| {
            backing.borrow_mut().remove(index);
            Ok(JavaIteratorRemoveStatus::Applied)
        });
        let closes = Rc::new(Cell::new(0));
        let cursor = CloseAtEndIterator::new(Some(traversal), Some(record_closes(&closes)));
        println!("start={}|{}", cursor.has_next().unwrap(), closes.get());
        println!("first={}", text(&cursor.next().unwrap()));
        cursor.remove().unwrap();
        println!("remove={}", values_text(&values.borrow()));

        let remaining = Rc::new(RefCell::new(Vec::new()));
        let action = {
            let remaining = remaining.clone();
            Consumer::from_shared_fn(move |value| remaining.borrow_mut().push(value))
        };
        cursor.for_each_remaining(Some(action)).unwrap();
        println!(
            "remaining={}|{}",
            values_text(&remaining.borrow()),
            closes.get()
        );
        let exhausted = cursor.next().unwrap_err();
        assert!(exhausted.is_instance(&["NoSuchElementException"]));
        println!("exhausted={}", closes.get());
        println!("close={}|{}", cursor.has_next().unwrap(), closes.get());
        println!("closeAgain={}|{}", cursor.has_next().unwrap(), closes.get());

        let close_failure = JavaException::new("IOException", "close failed".to_owned());
        let throwing_closer = {
            let close_failure = close_failure.clone();
            AutoCloseable::from_shared_fallible_fn(move || Err(close_failure.clone()))
        };
        let empty = JavaIterator::<Item>::new(Vec::new());
        let failing_close = CloseAtEndIterator::new(Some(empty), Some(throwing_closer));
        let thrown = failing_close.has_next().unwrap_err();
        assert!(thrown.is_instance(&["RuntimeException"]));
        println!(
            "closeFailure={}",
            thrown.cause().unwrap().reference_identity() == close_failure.reference_identity()
        );

        let failure = JavaException::new("IllegalStateException", "iterator failed".to_owned());
        let (has_failure, next_failure, bulk_failure) =
            (failure.clone(), failure.clone(), failure.clone());
        let delegate = JavaIterator::new_live(
            move || Err(has_failure.clone()),
            move || Err(next_failure.clone()),
            || unreachable!("unused delegate remove"),
        )
        .with_bulk(move |action| {
            let Some(action) = action else {
                return Ok(());
            };
            action.accept_result(Some(JavaBoxedInteger::value_of(7)))?;
            Err(bulk_failure.clone())
        });
        let failing_delegate =
            CloseAtEndIterator::new(Some(delegate), Some(record_closes(&closes)));
        let thrown = failing_delegate.has_next().unwrap_err();
        println!(
            "hasNextFailure={}|{}",
            thrown.reference_identity() == failure.reference_identity(),
            closes.get()
        );
        failing_delegate.for_each_remaining(None).unwrap();
        let printer = Consumer::from_shared_fn(|value: Item| println!("callback={}", text(&value)));
        let thrown = failing_delegate
            .for_each_remaining(Some(printer))
            .unwrap_err();
        println!(
            "remainingFailure={}|{}",
            thrown.reference_identity() == failure.reference_identity(),
            closes.get()
        );

        let error = JavaException::new("AssertionError", "close error".to_owned());
        let saved = error.clone();
        let failing_close = CloseAtEndIterator::new(
            Some(JavaIterator::<Item>::new(Vec::new())),
            Some(AutoCloseable::from_shared_fallible_fn(move || {
                Err(saved.clone())
            })),
        );
        assert_eq!(
            failing_close.has_next().unwrap_err().reference_identity(),
            error.reference_identity()
        );
        let null_close = CloseAtEndIterator::new(Some(JavaIterator::<Item>::new(Vec::new())), None);
        let null = null_close.has_next().unwrap_err();
        assert!(null.cause().unwrap().is_instance(&["NullPointerException"]));
    }
}

fn main() {
    probe::run();
}
