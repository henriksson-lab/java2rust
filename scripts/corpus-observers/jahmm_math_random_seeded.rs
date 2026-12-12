use translated::JavaRandomState;

fn main() {
    for seed in [0, 1, -1, i64::MIN, i64::MAX] {
        let mut random = JavaRandomState::from_seed(seed);
        for draw in 0..8 {
            println!("{seed}|{draw}|{:x}", random.next_double().to_bits());
        }
    }
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..32 {
                    assert!((0.0..1.0).contains(&JavaRandomState::math_random()));
                }
            });
        }
    });
}
