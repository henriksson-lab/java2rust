use crate::java_hybrid_calendar::{JavaHybridCalendarFields, java_hybrid_calendar_epoch_millis};

fn fields(
    year: i32,
    month: i32,
    day: i32,
    hour: i32,
    minute: i32,
    second: i32,
) -> JavaHybridCalendarFields {
    JavaHybridCalendarFields {
        year,
        month,
        day,
        hour,
        minute,
        second,
        millisecond: 0,
    }
}

#[test]
fn default_hybrid_calendar_matches_twenty_three_independent_jdk19_originals() {
    // Original parser outputs, not results calculated by this implementation:
    // tests/fixtures/hybrid_calendar/expected-jdk19.txt and PROVENANCE.json.
    let cases = [
        ("epoch", fields(1970, 1, 1, 0, 0, 0), 0, 0),
        ("short24", fields(24, 1, 1, 0, 0, 0), 0, -61_410_009_600_000),
        ("year0", fields(0, 1, 1, 0, 0, 0), 0, -62_167_392_000_000),
        (
            "negative1",
            fields(-1, 1, 1, 0, 0, 0),
            0,
            -62_198_928_000_000,
        ),
        (
            "julian1500leap",
            fields(1500, 2, 29, 0, 0, 0),
            0,
            -14_825_894_400_000,
        ),
        (
            "gregorian1700notleap",
            fields(1700, 2, 29, 0, 0, 0),
            0,
            -8_515_238_400_000,
        ),
        ("oct4", fields(1582, 10, 4, 0, 0, 0), 0, -12_219_379_200_000),
        (
            "oct5gap",
            fields(1582, 10, 5, 0, 0, 0),
            0,
            -12_219_292_800_000,
        ),
        (
            "oct10gap",
            fields(1582, 10, 10, 0, 0, 0),
            0,
            -12_218_860_800_000,
        ),
        (
            "oct14gap",
            fields(1582, 10, 14, 0, 0, 0),
            0,
            -12_218_515_200_000,
        ),
        (
            "oct15",
            fields(1582, 10, 15, 0, 0, 0),
            0,
            -12_219_292_800_000,
        ),
        (
            "sep40",
            fields(1582, 9, 40, 0, 0, 0),
            0,
            -12_218_860_800_000,
        ),
        (
            "sep50",
            fields(1582, 9, 50, 0, 0, 0),
            0,
            -12_218_860_800_000,
        ),
        ("oct0", fields(1582, 10, 0, 0, 0, 0), 0, -12_219_724_800_000),
        (
            "oct4plus24",
            fields(1582, 10, 4, 24, 0, 0),
            0,
            -12_219_292_800_000,
        ),
        (
            "oct15minus24",
            fields(1582, 10, 15, -24, 0, 0),
            0,
            -12_218_515_200_000,
        ),
        (
            "oct15minus1sec",
            fields(1582, 10, 15, 0, 0, -1),
            0,
            -12_218_428_801_000,
        ),
        (
            "oct4plus86400sec",
            fields(1582, 10, 4, 0, 0, 86400),
            0,
            -12_219_292_800_000,
        ),
        (
            "ordinaryoverflow",
            fields(1970, 1, 32, 25, 61, 61),
            0,
            2_772_121_000,
        ),
        (
            "ordinarydayzero",
            fields(2024, 3, 0, 0, 0, 0),
            0,
            1_709_164_800_000,
        ),
        (
            "ordinarynegativehour",
            fields(1970, 1, 1, -1, 0, 0),
            0,
            -3_600_000,
        ),
        (
            "cutoverplus0200",
            fields(1582, 10, 15, 0, 0, 0),
            7_200_000,
            -12_219_300_000_000,
        ),
        (
            "cutoverminus0200",
            fields(1582, 10, 4, 23, 0, 0),
            -7_200_000,
            -12_219_289_200_000,
        ),
    ];
    let oracle = include_str!("../tests/fixtures/hybrid_calendar/expected-jdk19.txt");
    for (label, fields, offset, expected) in cases {
        let original = oracle
            .lines()
            .find(|line| line.split('|').next() == Some(label))
            .expect("every acceptance row has a recorded original JDK observation");
        let original_millis: i64 = original.split('|').nth(2).unwrap().parse().unwrap();
        assert_eq!(expected, original_millis, "original oracle {label}");
        assert_eq!(
            java_hybrid_calendar_epoch_millis(fields, offset),
            expected,
            "{label}"
        );
    }
}

#[test]
fn signed_subday_fields_use_floor_day_carry() {
    let mut date = fields(1970, 1, 1, 0, 0, 0);
    date.millisecond = -1;
    assert_eq!(java_hybrid_calendar_epoch_millis(date, 0), -1);
    date.millisecond = 86_400_001;
    assert_eq!(java_hybrid_calendar_epoch_millis(date, 0), 86_400_001);
    assert_eq!(
        java_hybrid_calendar_epoch_millis(fields(1970, 1, 1, 0, -1, 0), 0),
        -60_000
    );
}

#[test]
fn month_normalization_crosses_year_zero_without_changing_astronomical_numbering() {
    assert_eq!(
        java_hybrid_calendar_epoch_millis(fields(1, 0, 1, 0, 0, 0), 0),
        java_hybrid_calendar_epoch_millis(fields(0, 12, 1, 0, 0, 0), 0)
    );
    assert_eq!(
        java_hybrid_calendar_epoch_millis(fields(-1, 13, 1, 0, 0, 0), 0),
        -62_167_392_000_000
    );
    assert_eq!(
        java_hybrid_calendar_epoch_millis(fields(1969, 13, 1, 0, 0, 0), 0),
        0
    );
}
