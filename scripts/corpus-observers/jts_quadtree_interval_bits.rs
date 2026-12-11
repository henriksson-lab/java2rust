mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{DoubleBits, IntervalSize};

    fn bits(value: f64) -> String {
        let bits = if value.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            value.to_bits()
        };
        format!("{bits:x}")
    }

    pub fn run() {
        for exponent in [-1023, -1022, -3, 0, 17, 1023, 1024] {
            match DoubleBits::power_of2(exponent) {
                Ok(power) => println!(
                    "power={exponent}|{}|{}",
                    bits(power),
                    DoubleBits::exponent(power)
                ),
                Err(error) => println!(
                    "power={exponent}|{}|{}",
                    error.get_class().get_name(),
                    error.message().scalar_string().unwrap()
                ),
            }
        }

        for value in [
            0.0,
            -0.0,
            f64::from_bits(1),
            -5.75,
            3.125,
            f64::INFINITY,
            f64::from_bits(0x7ff0_0000_0000_0001),
        ] {
            let parsed = DoubleBits::new(value);
            println!(
                "decode={}|{}|{}|{}|{}|{}",
                bits(value),
                parsed.biased_exponent(),
                parsed.get_exponent(),
                parsed.get_bit(63),
                bits(parsed.get_double()),
                bits(DoubleBits::truncate_to_power_of_two(value))
            );
        }

        let a = Rc::new(RefCell::new(DoubleBits::new(1.25)));
        let b = Rc::new(RefCell::new(DoubleBits::new(1.5)));
        println!(
            "common={}|{}|{}|{}|{}",
            DoubleBits::num_common_mantissa_bits_with_outer(a.clone(), b),
            DoubleBits::num_common_mantissa_bits_with_outer(a.clone(), a.clone()),
            bits(DoubleBits::maximum_common_mantissa(1.25, 1.5)),
            bits(DoubleBits::maximum_common_mantissa(1.25, 2.5)),
            bits(DoubleBits::maximum_common_mantissa(-0.0, 2.5))
        );
        DoubleBits::zero_lower_bits_with_outer(a.clone(), 52);
        DoubleBits::zero_lower_bits_with_outer(a.clone(), 64);
        println!(
            "mask={}|{}|{}",
            bits(DoubleBits::get_double_with_outer(a.clone())),
            DoubleBits::get_bit_with_outer(a.clone(), 52),
            DoubleBits::get_bit_with_outer(a, 116)
        );

        let text = DoubleBits::to_binary_string(-3.125);
        println!("binary={}", text.scalar_string().unwrap());
        println!(
            "width={}|{}|{}|{}|{}|{}",
            IntervalSize::is_zero_width(1.0, 1.0).unwrap(),
            IntervalSize::is_zero_width(-0.0, 0.0).unwrap(),
            IntervalSize::is_zero_width(1.0, 1.0_f64.next_up()).unwrap(),
            IntervalSize::is_zero_width(1.0, 1.0 + 2.0_f64.powi(-50)).unwrap(),
            IntervalSize::is_zero_width(1.0, 1.0 + 2.0_f64.powi(-49)).unwrap(),
            IntervalSize::is_zero_width(-1024.0, -1023.0).unwrap(),
        );
    }
}

fn main() {
    probe::run();
}
