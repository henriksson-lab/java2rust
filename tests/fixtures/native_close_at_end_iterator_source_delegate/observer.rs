mod probe {
    use std::{cell::Cell, rc::Rc};
    use translated::{
        AutoCloseable, CloseAtEndSourceCall, Consumer, JavaException, JavaLocalNumber,
        JavaNumberAccess,
    };

    pub fn run() {
        let expected = JavaException::new("IllegalStateException", "iterator failed".to_owned());
        let source = Rc::new(CloseAtEndSourceCall::new(expected.clone()));
        let first = CloseAtEndSourceCall::delegate(source.clone());
        let second = CloseAtEndSourceCall::delegate(source);
        let same = first.identity() == second.identity();
        let closes = Rc::new(Cell::new(0));
        let close_calls = closes.clone();
        let close = AutoCloseable::from_shared_fn(move || close_calls.set(close_calls.get() + 1));
        let mut wrapper = CloseAtEndSourceCall::wrap(first, close);
        let has_failure = wrapper.has_next_result().unwrap_err().reference_identity()
            == expected.reference_identity();
        wrapper.for_each_remaining_result(None).unwrap();

        let sum = Rc::new(Cell::new(0));
        let tally = sum.clone();
        let consumer = Consumer::from_shared_fn(move |value: Option<JavaLocalNumber>| {
            tally.set(tally.get() + value.map_or(-1, |number| number.int_value_result().unwrap()));
        });
        let bulk_failure = CloseAtEndSourceCall::drain(&mut wrapper, Some(consumer))
            .unwrap_err()
            .reference_identity()
            == expected.reference_identity();
        println!(
            "{same}|{has_failure}|{bulk_failure}|{}|{}",
            sum.get(),
            closes.get()
        );
    }
}

fn main() {
    probe::run();
}
