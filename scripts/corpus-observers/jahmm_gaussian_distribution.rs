mod probe {
    use translated::{GaussianDistribution, RandomDistribution};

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
        let rounded = if scaled - lower >= 0.5 { lower + 1.0 } else { lower };
        (rounded as i64).to_string()
    }

    fn row(name: &str, distribution: &dyn RandomDistribution, input: f64) {
        println!(
            "{name}={}|{}",
            scaled(distribution.probability(input)),
            scaled(distribution.log_probability(input)),
        );
    }

    fn reject(name: &str, variance: f64) {
        match GaussianDistribution::new_double_double(3.0, variance) {
            Ok(_) => println!("{name}=accepted"),
            Err(error) => println!(
                "{name}={}|{}",
                error.get_class().get_name(),
                error.message().scalar_string().unwrap(),
            ),
        }
    }

    pub fn run() {
        let unit = GaussianDistribution::new().unwrap();
        let shifted = GaussianDistribution::new_double_double(-1.5, 4.0).unwrap();
        let signed = GaussianDistribution::new_double_double(-0.0, 0.25).unwrap();
        let nan = GaussianDistribution::new_double_double(0.0, f64::NAN).unwrap();
        println!(
            "parameters={:?}|{:?}|{:?}|{:?}|{:x}|{:?}",
            unit.mean(), unit.variance(), shifted.mean(), shifted.variance(),
            signed.mean().to_bits(), signed.variance(),
        );
        for (name, distribution, input) in [
            ("unit-center", &unit, 0.0),
            ("unit-one", &unit, 1.0),
            ("unit-negative-one", &unit, -1.0),
            ("shifted-center", &shifted, -1.5),
            ("shifted-one-deviation", &shifted, 0.5),
            ("shifted-two-deviations", &shifted, -5.5),
            ("narrow", &signed, 0.5),
            ("infinite-observation", &unit, f64::INFINITY),
            ("nan-observation", &unit, f64::NAN),
            ("nan-variance", &nan, 1.0),
        ] {
            row(name, distribution, input);
        }
        let interface: &dyn RandomDistribution = &shifted;
        let density = interface.probability(-0.5);
        let round_trip = (density.ln() - interface.log_probability(-0.5)).abs() < 1.0e-12;
        println!(
            "interface={}|{round_trip}|{}",
            scaled(density), interface.generate().unwrap().is_finite(),
        );
        reject("zero-variance", 0.0);
        reject("negative-zero-variance", -0.0);
        reject("negative-variance", -0.5);
    }
}

fn main() {
    probe::run();
}
