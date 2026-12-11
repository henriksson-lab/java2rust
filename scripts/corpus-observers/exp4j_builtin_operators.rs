mod probe {
    use translated::{JavaCodeUnit, JavaString, Operator, OperatorValue, Operators};

    fn code_unit(symbol: char) -> JavaCodeUnit {
        JavaCodeUnit(u16::try_from(u32::from(symbol)).unwrap())
    }

    fn lookup(symbol: char, arity: i32) -> Option<OperatorValue> {
        Operators::get_builtin_operator(code_unit(symbol), arity).unwrap()
    }

    fn same_operator(left: (char, i32), right: (char, i32)) -> bool {
        lookup(left.0, left.1)
            .unwrap()
            .java_identity_eq(&lookup(right.0, right.1).unwrap())
    }

    fn allowed(symbol: char) -> bool {
        Operator::is_allowed_operator_char(code_unit(symbol)).unwrap()
    }

    fn bits(value: f64) -> String {
        let bits = if value.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            value.to_bits()
        };
        format!("{bits:x}")
    }

    fn call(symbol: char, arity: i32, operands: &[f64]) {
        let operator = lookup(symbol, arity).unwrap();
        let name = operator.get_symbol().unwrap();
        let label = format!(
            "{symbol}:{arity}={}|{}|{}|{}|",
            name.scalar_string().unwrap(),
            operator.get_num_operands(),
            operator.is_left_associative(),
            operator.get_precedence(),
        );
        match operator.apply(operands.to_vec()) {
            Ok(value) => println!("{label}{}", bits(value)),
            Err(error) => println!(
                "{label}{}|{}",
                error.get_class().get_name(),
                error.message().scalar_string().unwrap()
            ),
        }
    }

    pub fn run() {
        let symbol = JavaString::fresh("custom");
        let retained = Operator::new(Some(symbol.clone()), 2, false, 37).unwrap();
        assert!(retained.get_symbol().unwrap().java_identity_eq(&symbol));
        assert_eq!(retained.get_num_operands(), 2);
        let absent = Operator::new(None, -1, true, -7).unwrap();
        assert!(absent.get_symbol().is_none());
        assert_eq!(absent.get_precedence(), -7);
        for (symbol, arity, operands) in [
            ('+', 2, &[1.5, 2.25][..]),
            ('-', 2, &[1.5, 2.25][..]),
            ('*', 2, &[2.5, -4.0][..]),
            ('/', 2, &[3.0, 2.0][..]),
            ('^', 2, &[-2.0, 3.0][..]),
            ('^', 2, &[-2.0, 0.5][..]),
            ('%', 2, &[-7.0, 2.0][..]),
            ('%', 2, &[-4.0, 2.0][..]),
            ('+', 1, &[-0.0][..]),
            ('-', 1, &[0.0][..]),
            ('-', 1, &[-0.0][..]),
            ('/', 2, &[1.0, 0.0][..]),
            ('/', 2, &[1.0, -0.0][..]),
            ('%', 2, &[1.0, 0.0][..]),
            ('%', 2, &[1.0, -0.0][..]),
            ('/', 2, &[1.0, f64::NAN][..]),
        ] {
            call(symbol, arity, operands);
        }

        println!(
            "arity-lookup={}|{}|{}|{}|{}",
            same_operator(('+', 0), ('+', 2)),
            same_operator(('-', -1), ('-', 2)),
            same_operator(('/', 1), ('/', 2)),
            same_operator(('^', 19), ('^', 2)),
            !same_operator(('+', 1), ('+', 2)),
        );
        println!(
            "unknown={}|{}|{}",
            lookup('?', 2).is_none(),
            lookup('!', 2).is_none(),
            lookup('§', 1).is_none()
        );

        let array = Operator::__static_ALLOWED_OPERATOR_CHARS()
            .unwrap()
            .unwrap();
        let count = array.lock().unwrap().len();
        println!(
            "allowed={count}|{}|{}|{}|{}|{}",
            allowed('+'),
            allowed('!'),
            allowed('§'),
            allowed('?'),
            allowed('−'),
        );
        let initial = {
            let mut values = array.lock().unwrap();
            std::mem::replace(&mut values[0], code_unit('?'))
        };
        println!(
            "array-alias={}|{}|{}",
            allowed('?'),
            allowed('+'),
            lookup('+', 2).is_some(),
        );
        array.lock().unwrap()[0] = initial;
        println!("restored={}|{}", allowed('+'), allowed('?'));
    }
}

fn main() {
    probe::run();
}
