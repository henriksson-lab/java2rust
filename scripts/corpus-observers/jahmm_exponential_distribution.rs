mod probe {
    use translated::{ExponentialDistribution, RandomDistribution};

    fn scaled(value: f64) -> String {
        if value.is_nan() {
            return "nan".to_owned();
        }
        if value == f64::INFINITY {
            return "+inf".to_owned();
        }
        if value == f64::NEG_INFINITY {
            return "-inf".to_owned();
        }
        let scaled = value * 1_000_000_000_000.0;
        let lower = scaled.floor();
        let rounded = if scaled - lower >= 0.5 {
            lower + 1.0
        } else {
            lower
        };
        (rounded as i64).to_string()
    }

    fn row(name: &str, distribution: &dyn RandomDistribution, input: f64) {
        println!(
            "{name}={}|{}",
            scaled(distribution.probability(input)),
            scaled(distribution.log_probability(input))
        );
    }

    fn reject(name: &str, rate: f64) {
        match ExponentialDistribution::new(rate) {
            Ok(_) => println!("{name}=accepted"),
            Err(error) => println!(
                "{name}={}|{}",
                error.get_class().get_name(),
                error.message().scalar_string().unwrap(),
            ),
        }
    }

    pub fn run() {
        let unit = ExponentialDistribution::new(1.0).unwrap();
        let half = ExponentialDistribution::new(0.5).unwrap();
        let twice = ExponentialDistribution::new(2.0).unwrap();
        let nan = ExponentialDistribution::new(f64::NAN).unwrap();
        println!(
            "rates={:?}|{:?}|{:?}",
            unit.rate(),
            half.rate(),
            twice.rate()
        );

        for (name, distribution, input) in [
            ("unit-origin", &unit, 0.0),
            ("half-origin", &half, -0.0),
            ("twice-origin", &twice, 0.0),
            ("unit-positive", &unit, 0.5),
            ("half-positive", &half, 1.0),
            ("twice-positive", &twice, 1.5),
            ("negative-unclamped", &twice, -0.5),
            ("positive-infinity", &unit, f64::INFINITY),
            ("nan-input", &unit, f64::NAN),
            ("nan-rate", &nan, 1.0),
        ] {
            row(name, distribution, input);
        }

        let interface: &dyn RandomDistribution = &twice;
        let density = interface.probability(0.5);
        let round_trip = (density.ln() - interface.log_probability(0.5)).abs() < 1.0e-12;
        println!(
            "interface={}|{round_trip}|{}",
            scaled(density),
            interface.generate() >= 0.0
        );

        reject("zero", 0.0);
        reject("negative-zero", -0.0);
        reject("negative", -1.0);
    }
}

fn main() {
    probe::run();
}
