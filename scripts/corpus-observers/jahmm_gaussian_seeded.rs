mod seeded_probe {
    use crate::{GaussianDistribution, JavaUtilRandom};

    fn sample(distribution: &GaussianDistribution) -> i64 {
        let value = distribution.generate().unwrap() * 1_000_000_000_000.0;
        let lower = value.floor();
        if value - lower >= 0.5 { (lower + 1.0) as i64 } else { lower as i64 }
    }

    fn bits(random: &JavaUtilRandom) -> u64 {
        random.next_double().to_bits()
    }

    pub fn run() {
        let unit = GaussianDistribution::new().unwrap();
        let shifted = GaussianDistribution::new_double_double(-1.5, 4.0).unwrap();
        let generator = GaussianDistribution::__static_random_generator().unwrap().unwrap();
        for seed in [0_i64, 1, -1, 123_456_789] {
            generator.set_seed(seed);
            println!("pair|{seed}|{}|{}|{:x}", sample(&unit), sample(&shifted), bits(&generator));

            generator.set_seed(seed);
            let first = sample(&unit);
            let uniform = bits(&generator);
            let second = sample(&shifted);
            println!("cached|{seed}|{first}|{uniform:x}|{second}");

            generator.set_seed(seed);
            let before = sample(&unit);
            generator.set_seed(seed);
            println!("reseed|{seed}|{before}|{}", sample(&unit));
        }
    }

}

fn main() {
    seeded_probe::run();
}
