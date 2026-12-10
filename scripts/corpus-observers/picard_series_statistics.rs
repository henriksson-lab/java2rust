use translated::{JavaBoxedDouble, SeriesStats};

fn bits(value: f64) -> String {
    let bits = if value.is_nan() {
        f64::NAN.to_bits()
    } else {
        value.to_bits()
    };
    format!("{bits:x}")
}

fn state(label: &str, stats: &SeriesStats) {
    println!(
        "{label}={},{}|{},{},{}|{},{},{}|{},{},{}",
        stats.get_count(),
        stats.get_uniq(),
        bits(stats.get_last()),
        bits(stats.get_min()),
        bits(stats.get_max()),
        bits(stats.get_mean()),
        bits(stats.get_median()),
        bits(stats.get_std().unwrap()),
        bits(stats.get_percentile(0.0)),
        bits(stats.get_percentile(75.0)),
        bits(stats.get_percentile(100.0)),
    );
}

fn check_boxed_key_order() {
    let expected = [
        f64::NEG_INFINITY,
        -7.0,
        -0.0,
        0.0,
        7.0,
        f64::INFINITY,
        f64::NAN,
    ];
    let mut keys = std::collections::BTreeSet::new();
    for value in expected.into_iter().rev() {
        assert!(keys.insert(JavaBoxedDouble::value_of(value)));
    }
    let negative_nan = f64::from_bits(0xfff8_0000_0000_0100);
    assert!(!keys.insert(JavaBoxedDouble::value_of(negative_nan)));
    let actual: Vec<_> = keys
        .iter()
        .map(|value| bits(value.primitive_value()))
        .collect();
    assert_eq!(actual, expected.map(bits));
}

fn main() {
    check_boxed_key_order();

    let mut stats = SeriesStats::new();
    state("empty", &stats);
    stats.add(2.0).unwrap();
    state("single", &stats);
    for value in [2.0, 0.0, 2.0, 4.0, 4.0, 6.0, 8.0] {
        stats.add(value).unwrap();
    }
    state("weighted", &stats);
    state("repeat", &stats);

    let mut zero = SeriesStats::new();
    for value in [-0.0, 0.0, -0.0] {
        zero.add(value).unwrap();
    }
    state("signedZero", &zero);
}
