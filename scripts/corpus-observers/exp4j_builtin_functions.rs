mod probe {
    use std::rc::Rc;
    use translated::{Function, FunctionValue, Functions, JavaString};

    fn lookup(name: &str) -> Option<FunctionValue> {
        Functions::get_builtin_function(&JavaString::fresh(name)).unwrap()
    }

    fn name_of(function: &FunctionValue) -> String {
        function
            .get_name()
            .unwrap()
            .scalar_string()
            .unwrap()
            .to_string()
    }

    fn bits(value: f64) -> String {
        let bits = if value.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            value.to_bits()
        };
        format!("{bits:x}")
    }

    fn call(name: &str, values: &[f64]) {
        let function = lookup(name).expect("registered function");
        let label = format!(
            "{name}={}|{}|",
            name_of(&function),
            function.get_num_arguments()
        );
        match function.apply(values.to_vec()) {
            Ok(value) => println!("{label}{}", bits(value)),
            Err(error) => println!(
                "{label}{}|{}",
                error.get_class().get_name(),
                error.message().scalar_string().unwrap()
            ),
        }
    }

    pub fn run() {
        for (name, values) in [
            ("sin", &[-0.0][..]),
            ("cos", &[0.0][..]),
            ("tan", &[-0.0][..]),
            ("cot", &[0.0][..]),
            ("cot", &[-0.0][..]),
            ("cot", &[f64::NAN][..]),
            ("asin", &[-0.0][..]),
            ("acos", &[1.0][..]),
            ("atan", &[-0.0][..]),
            ("sinh", &[-0.0][..]),
            ("cosh", &[0.0][..]),
            ("tanh", &[-0.0][..]),
            ("abs", &[-3.5][..]),
            ("abs", &[-0.0][..]),
            ("log", &[1.0][..]),
            ("log", &[0.0][..]),
            ("log", &[-1.0][..]),
            ("log10", &[100.0][..]),
            ("log2", &[2.0][..]),
            ("log1p", &[-0.0][..]),
            ("ceil", &[-0.25][..]),
            ("floor", &[-0.25][..]),
            ("sqrt", &[81.0][..]),
            ("sqrt", &[-1.0][..]),
            ("cbrt", &[-8.0][..]),
            ("pow", &[-2.0, 3.0][..]),
            ("pow", &[-4.0, 0.5][..]),
            ("exp", &[0.0][..]),
            ("expm1", &[-0.0][..]),
            ("signum", &[-3.0][..]),
            ("signum", &[0.25][..]),
            ("signum", &[-0.0][..]),
            ("signum", &[f64::NAN][..]),
        ] {
            call(name, values);
        }

        let sin = lookup("sin").unwrap();
        println!(
            "lookup={}|{}|{}|{}",
            sin.java_identity_eq(&lookup("sin").unwrap()),
            !sin.java_identity_eq(&lookup("cos").unwrap()),
            lookup("Sin").is_none(),
            lookup("unknown").is_none()
        );
        let empty = lookup("abs").unwrap().apply(Vec::new()).unwrap_err();
        println!("apply-empty={}|-", empty.get_class().get_name());
        call("abs", &[-0.25, 99.0]);

        for value in [
            None,
            Some(""),
            Some("_"),
            Some("x2"),
            Some("2x"),
            Some("x-y"),
            Some("Delta"),
            Some("Δ٢"),
            Some("𐐀"),
            Some("x y"),
        ] {
            let java_value = value.map(JavaString::fresh);
            let valid = Function::is_valid_function_name(java_value.as_ref()).unwrap();
            println!("valid={}|{valid}", value.unwrap_or("null"));
        }
        let first = Function::get_allowed_function_characters().unwrap();
        let second = Function::get_allowed_function_characters().unwrap();
        first.borrow_mut()[0] = translated::JavaCodeUnit(b'?' as u16);
        let second_values = second.borrow();
        let at = |position: usize| char::from_u32(second_values[position].as_u16().into()).unwrap();
        println!(
            "characters={}|{}|{}|{}|{}|{}|{}",
            first.borrow().len(),
            !Rc::ptr_eq(&first, &second),
            at(0),
            at(25),
            at(26),
            at(51),
            at(52)
        );
    }
}

fn main() {
    probe::run();
}
