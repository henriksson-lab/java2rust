use java_charset_runtime::{CodecError, EncodeStatus, ReplacementEncoder, all, lookup};
use std::collections::{HashMap, HashSet};
fn bytes(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}
fn units(text: &str) -> Vec<u16> {
    text.as_bytes()
        .chunks_exact(4)
        .map(|part| u16::from_str_radix(std::str::from_utf8(part).unwrap(), 16).unwrap())
        .collect()
}
fn check_events(events: &str, expected_completed: usize, expected_rows: usize) {
    let mut sessions: HashMap<(&str, &str, &str, &str), (ReplacementEncoder, usize)> =
        HashMap::new();
    let mut profiles = HashSet::new();
    let mut rows = 0;
    let mut completed = 0;
    for line in events.lines().skip(1) {
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 15);
        let key = (f[0], f[1], f[2], f[3]);
        profiles.insert(f[0]);
        rows += 1;
        if f[4] == "1" {
            assert!(
                sessions
                    .insert(
                        key,
                        (ReplacementEncoder::new(lookup(f[0]).unwrap()).unwrap(), 0)
                    )
                    .is_none()
            );
        }
        let (encoder, position) = sessions.get_mut(&key).expect("actual existing session");
        assert_eq!(*position, f[6].parse::<usize>().unwrap());
        let mut output = vec![0; f[9].parse::<usize>().unwrap()];
        let actual = if f[5] == "encode" {
            let input = units(f[14]);
            let limit = f[7].parse::<usize>().unwrap();
            encoder.encode_into(&input[*position..limit], &mut output, f[13] == "true")
        } else {
            assert_eq!(f[5], "flush");
            encoder.finish_into(&mut output)
        };
        assert_eq!(
            actual.consumed,
            f[8].parse::<usize>().unwrap(),
            "consumed {key:?} step{} phase{} remaining{}",
            f[4],
            f[5],
            f[9]
        );
        assert_eq!(
            actual.produced,
            f[10].parse::<usize>().unwrap(),
            "produced {key:?} step{} phase{} remaining{}",
            f[4],
            f[5],
            f[9]
        );
        assert_eq!(
            &output[..actual.produced],
            bytes(f[11]),
            "bytes {key:?} step{}",
            f[4]
        );
        assert_eq!(
            actual.status,
            match f[12] {
                "UNDERFLOW" => EncodeStatus::Underflow,
                "OVERFLOW" => EncodeStatus::Overflow,
                x => panic!("unexpected {x}"),
            },
            "status {key:?} step{}",
            f[4]
        );
        *position += actual.consumed;
        if f[5] == "flush" && actual.status == EncodeStatus::Underflow {
            sessions.remove(&key);
            completed += 1;
        }
    }
    assert!(sessions.is_empty());
    assert_eq!(profiles.len(), 171);
    assert_eq!(completed, expected_completed);
    assert_eq!(rows, expected_rows);
    assert_eq!(all().count(), 173);
    for name in ["ISO-2022-CN", "x-JISAutoDetect"] {
        let cs = lookup(name).unwrap();
        assert_eq!(
            ReplacementEncoder::new(cs).unwrap_err(),
            CodecError::NoEncoder(cs.name())
        );
    }
}
#[test]
fn bounded_replacement_sessions_match_actual_jdk_cursors_output_and_results() {
    check_events(
        include_str!("fixtures/bounded-encoder-events.tsv"),
        30_096,
        136_658,
    );
}
#[test]
fn zero_capacity_and_exact_fill_sessions_match_actual_jdk_consumption_priority() {
    check_events(
        include_str!("fixtures/bounded-encoder-zero-events.tsv"),
        40_014,
        187_403,
    );
}

#[test]
fn all_bmp_pending_prefix_inventory_matches_actual_original_jdk() {
    let mut expected: HashMap<(&str, u16), (&str, &str)> = HashMap::new();
    for line in include_str!("fixtures/pending-encoder-prefixes.tsv")
        .lines()
        .skip(1)
    {
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 7);
        assert_eq!(f[2], "UNDERFLOW");
        assert_eq!(f[4], "UNDERFLOW");
        assert_eq!(f[6], "UNDERFLOW");
        assert!(
            expected
                .insert((f[0], u16::from_str_radix(f[1], 16).unwrap()), (f[3], f[5]))
                .is_none()
        );
    }
    assert_eq!(expected.len(), 42);
    // The table-driven prefix set is checked exhaustively below without
    // repeatedly allocating every profile's immutable runtime tables.
    for cs in all().filter(|cs| cs.can_encode()) {
        let mut count = 0;
        for unit in 0u16..=u16::MAX {
            if (0xd800..=0xdfff).contains(&unit) {
                continue;
            }
            let mut encoder = ReplacementEncoder::new(cs).unwrap();
            let mut output = [0; 16];
            let step = encoder.encode_into(&[unit], &mut output, false);
            assert_eq!(
                step.status,
                EncodeStatus::Underflow,
                "{}/{unit:x}",
                cs.name()
            );
            let pending = step.consumed == 1 && step.produced == 0;
            if let Some((end, flush)) = expected.get(&(cs.name(), unit)) {
                assert!(pending, "missing pending {}/{unit:x}", cs.name());
                count += 1;
                let step = encoder.encode_into(&[], &mut output, true);
                assert_eq!(step.consumed, 0);
                assert_eq!(&output[..step.produced], bytes(end));
                let step = encoder.finish_into(&mut output);
                assert_eq!(&output[..step.produced], bytes(flush));
                assert_eq!(step.status, EncodeStatus::Underflow);
            } else {
                assert!(!pending, "unexpected pending {}/{unit:x}", cs.name());
            }
        }
        assert_eq!(
            count,
            if matches!(cs.name(), "x-SJIS_0213" | "x-MS932_0213") {
                21
            } else {
                0
            }
        );
    }
}
