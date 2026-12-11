mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::ArrayStack;

    fn bits(value: f64) -> String {
        let payload = if value.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            value.to_bits()
        };
        format!("{payload:x}")
    }

    pub fn run() {
        let stack = Rc::new(RefCell::new(ArrayStack::new_int(1).unwrap()));
        println!(
            "initial={}|{}",
            ArrayStack::is_empty_with_outer(stack.clone()),
            ArrayStack::size_with_outer(stack.clone())
        );
        let error = ArrayStack::peek_with_outer(stack.clone()).unwrap_err();
        println!("peek-error={}", error.get_class().get_name());
        let error = ArrayStack::pop_with_outer(stack.clone()).unwrap_err();
        println!("pop-error={}", error.get_class().get_name());
        for value in [-0.0, 3.125, f64::INFINITY, f64::NAN, -4.25, 0.0] {
            ArrayStack::push_with_outer(stack.clone(), value).unwrap();
            println!(
                "push={}|{}",
                ArrayStack::size_with_outer(stack.clone()),
                bits(ArrayStack::peek_with_outer(stack.clone()).unwrap())
            );
        }
        while !ArrayStack::is_empty_with_outer(stack.clone()) {
            let value = ArrayStack::pop_with_outer(stack.clone()).unwrap();
            println!(
                "pop={}|{}",
                bits(value),
                ArrayStack::size_with_outer(stack.clone())
            );
        }
        ArrayStack::push_with_outer(stack.clone(), 2.5).unwrap();
        println!(
            "reuse={}|{}",
            bits(ArrayStack::pop_with_outer(stack.clone()).unwrap()),
            ArrayStack::is_empty_with_outer(stack)
        );

        let default_stack = Rc::new(RefCell::new(ArrayStack::new().unwrap()));
        ArrayStack::push_with_outer(default_stack.clone(), 0.25).unwrap();
        println!(
            "default={}",
            bits(ArrayStack::pop_with_outer(default_stack).unwrap())
        );
        match ArrayStack::new_int(0) {
            Ok(_) => panic!("a zero capacity must throw"),
            Err(error) => println!(
                "capacity-error={}|{}",
                error.get_class().get_name(),
                String::from_utf16(error.message().units()).unwrap()
            ),
        }
    }
}

fn main() {
    probe::run();
}
