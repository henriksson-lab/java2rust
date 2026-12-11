mod probe {
    use translated::NumberUtil;

    pub fn run() {
        let cases = [
            ("same-finite", 5.0, 5.0, 0.0),
            ("within", 3.0, 3.125, 0.25),
            ("boundary", 3.0, 3.25, 0.25),
            ("outside", 3.0, 3.5, 0.25),
            ("reversed", 3.25, 3.0, 0.25),
            ("negative-tolerance", 3.0, 3.0, -0.5),
            ("negative-zero-tolerance", -0.0, 0.0, -0.0),
            ("nan-operand", f64::NAN, 0.0, f64::INFINITY),
            ("nan-tolerance", 0.0, 0.0, f64::NAN),
            ("same-infinity", f64::INFINITY, f64::INFINITY, 0.5),
            ("unbounded-tolerance", f64::INFINITY, 1.0, f64::INFINITY),
            ("very-small", f64::from_bits(1), 0.0, f64::from_bits(1)),
        ];
        for (name, left, right, tolerance) in cases {
            println!(
                "{name}={}",
                NumberUtil::equals_with_tolerance(left, right, tolerance)
            );
        }
    }
}

fn main() {
    probe::run();
}
