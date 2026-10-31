use java_charset_runtime::{Charset, lookup};

fn mix(hash: &mut u64, value: u64) {
    *hash = (*hash ^ value).wrapping_mul(0x100000001b3);
}

fn encoded(hash: &mut u64, units: &[u16], charset: Charset) {
    let bytes = charset.encode(units).unwrap();
    mix(hash, bytes.len() as u64);
    for byte in bytes {
        mix(hash, byte as u64);
    }
}

fn decoded(hash: &mut u64, bytes: &[u8], charset: Charset) {
    let units = charset.decode(bytes).unwrap();
    mix(hash, units.len() as u64);
    for unit in units {
        mix(hash, unit as u64);
    }
}

fn next(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

#[test]
fn unicode_matches_independent_java_exhaustive_pairs_bmp_and_sequence_sweep() {
    sweep(include_str!("fixtures/unicode-sweep.tsv"), 11, 17, false);
}

#[test]
fn double_byte_matches_independent_java_exhaustive_pairs_bmp_and_sequence_sweep() {
    sweep(
        include_str!("fixtures/double-byte-sweep.tsv"),
        27,
        17,
        false,
    );
}

#[test]
fn hkscs_matches_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/hkscs-sweep.tsv"), 4, 1, true);
}

#[test]
fn jis_matches_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/jis-sweep.tsv"), 2, 1, false);
}

#[test]
fn euc_matches_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/euc-sweep.tsv"), 7, 1, false);
}

#[test]
fn gb18030_matches_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/gb18030-sweep.tsv"), 1, 1, false);
}

#[test]
fn ebcdic_matches_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/ebcdic-sweep.tsv"), 6, 1, false);
}

#[test]
fn iso2022jp_matches_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/iso2022jp-sweep.tsv"), 5, 1, false);
}

#[test]
fn iso2022cnkr_encoders_match_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/iso2022cnkr-sweep.tsv"), 3, 1, false);
}

#[test]
fn iscii_matches_java_for_every_scalar_byte_pair_and_sequence_sweep() {
    sweep(include_str!("fixtures/iscii-sweep.tsv"), 1, 1, false);
}

#[test]
fn gb18030_all_quad_lead_suffixes_and_malformed_consumption_match_java() {
    let fields: Vec<_> = include_str!("fixtures/gb18030-grammar.tsv")
        .trim()
        .split('\t')
        .collect();
    let charset = lookup("GB18030").unwrap();
    assert!(charset.has_gb18030_profile());
    let mut encode = 0xcbf29ce484222325;
    let mut decode = encode;
    let mut encodes = 0;
    let mut decodes = 0;
    for first in 0x81..=0xfe {
        for second in 0x30..=0x39 {
            decoded(&mut decode, &[first, second], charset);
            decodes += 1;
            for third in 0..=255 {
                decoded(&mut decode, &[first, second, third], charset);
                decodes += 1;
                for fourth in 0..=255 {
                    decoded(&mut decode, &[first, second, third, fourth], charset);
                    decodes += 1;
                }
            }
        }
    }
    let points = [
        0x80, 0xffff, 0x10000, 0x10ffff, 0x20ac, 0xe7c7, 0xd800, 0xdc00,
    ];
    for first in points {
        for second in points {
            let mut units = vec![65];
            for (index, point) in [first, second].into_iter().enumerate() {
                if index == 1 {
                    units.extend([0xd800, 66]);
                }
                if point <= 65535 {
                    units.push(point as u16);
                } else {
                    units.extend_from_slice(
                        char::from_u32(point).unwrap().encode_utf16(&mut [0; 2]),
                    );
                }
            }
            units.extend([0xdc00, 67]);
            encoded(&mut encode, &units, charset);
            encodes += 1;
        }
    }
    assert_eq!(fields[0], "GB18030");
    assert_eq!(encodes.to_string(), fields[1]);
    assert_eq!(
        format!("{encode:016x}"),
        fields[2],
        "GB18030 composed encoding"
    );
    assert_eq!(decodes.to_string(), fields[3]);
    assert_eq!(format!("{decode:016x}"), fields[4], "GB18030 quad grammar");
}

#[test]
fn euc_terminal_prefix_and_invalid_trail_consumption_matches_java() {
    let mut profiles = 0;
    for line in include_str!("fixtures/euc-prefix.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        let mut hash = 0xcbf29ce484222325;
        let mut observations = 0;
        for lead in [0x8e, 0x8f] {
            decoded(&mut hash, &[lead], charset);
            observations += 1;
            for second in 0..=255 {
                decoded(&mut hash, &[lead, second], charset);
                observations += 1;
                for third in 0..=255 {
                    decoded(&mut hash, &[lead, second, third], charset);
                    observations += 1;
                    for last in [0, 65, 0x80, 0x8e, 0x8f, 0xa1, 0xfe, 0xff] {
                        decoded(&mut hash, &[lead, second, third, last], charset);
                        observations += 1;
                    }
                }
            }
        }
        for plane in 0xa1..=0xb0 {
            for third in 0xa1..=0xfe {
                for last in 0..=255 {
                    decoded(&mut hash, &[0x8e, plane, third, last], charset);
                    observations += 1;
                }
            }
        }
        assert_eq!(
            observations.to_string(),
            fields[1],
            "{} prefix count",
            fields[0]
        );
        assert_eq!(
            format!("{hash:016x}"),
            fields[2],
            "{} prefix digest",
            fields[0]
        );
        profiles += 1;
    }
    assert_eq!(profiles, 7);
}

fn sweep(
    expected: &str,
    expected_profiles: usize,
    supplementary_stride: usize,
    hkscs_compositions: bool,
) {
    let mut profiles = 0;
    for line in expected.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        let mut encode = 0xcbf29ce484222325;
        let mut decode = encode;
        let mut encodes = 0;
        let mut decodes = 0;
        encoded(&mut encode, &[], charset);
        encodes += 1;
        decoded(&mut decode, &[], charset);
        decodes += 1;
        for unit in 0..=65535 {
            encoded(&mut encode, &[unit as u16], charset);
            encodes += 1;
        }
        for point in (0x10000..=0x10ffff).step_by(supplementary_stride) {
            let mut units = [0; 2];
            encoded(
                &mut encode,
                char::from_u32(point).unwrap().encode_utf16(&mut units),
                charset,
            );
            encodes += 1;
        }
        for byte in 0..=255 {
            decoded(&mut decode, &[byte as u8], charset);
            decodes += 1;
        }
        for pair in 0..=65535 {
            decoded(&mut decode, &[(pair >> 8) as u8, pair as u8], charset);
            decodes += 1;
        }
        let mut state = 0x654321ab;
        for sample in 0..32768 {
            let bytes: Vec<_> = (0..3 + sample % 8)
                .map(|_| next(&mut state) as u8)
                .collect();
            decoded(&mut decode, &bytes, charset);
            decodes += 1;
            let units: Vec<_> = (0..2 + sample % 7)
                .map(|_| next(&mut state) as u16)
                .collect();
            encoded(&mut encode, &units, charset);
            encodes += 1;
        }
        if hkscs_compositions {
            let points = [0x20021, 0x2003e, 0x20046, 0x2004e, 0x10ffff];
            for first in points {
                for second in points {
                    let mut units = vec![65];
                    let mut pair = [0; 2];
                    units.extend_from_slice(char::from_u32(first).unwrap().encode_utf16(&mut pair));
                    units.extend([0xd800, 66, 0xdc00]);
                    units
                        .extend_from_slice(char::from_u32(second).unwrap().encode_utf16(&mut pair));
                    units.push(0xfeff);
                    encoded(&mut encode, &units, charset);
                    encodes += 1;
                }
            }
        }
        assert_eq!(encodes.to_string(), fields[1], "{} encode count", fields[0]);
        assert_eq!(
            format!("{encode:016x}"),
            fields[2],
            "{} encode digest",
            fields[0]
        );
        assert_eq!(decodes.to_string(), fields[3], "{} decode count", fields[0]);
        assert_eq!(
            format!("{decode:016x}"),
            fields[4],
            "{} decode digest",
            fields[0]
        );
        profiles += 1;
    }
    assert_eq!(profiles, expected_profiles);
}

#[test]
fn jis_combining_lookahead_matches_all_java_candidate_successors_and_contexts() {
    use std::collections::HashMap;
    let inputs: HashMap<_, _> = include_str!("fixtures/jis-inputs.tsv")
        .lines()
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            ((fields[0], fields[1]), fields[2])
        })
        .collect();
    let mut profiles = 0;
    for line in include_str!("fixtures/jis-combining.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let name = fields[0];
        let charset = lookup(name).unwrap();
        let bases: Vec<_> = inputs[&(name, "B")]
            .split(',')
            .map(|unit| u16::from_str_radix(unit, 16).unwrap())
            .collect();
        let tokens: Vec<_> = inputs[&(name, "T")]
            .split(',')
            .map(|token| {
                let (bytes, units) = token.split_once('=').unwrap();
                (
                    u16::from_str_radix(bytes, 16).unwrap(),
                    [
                        u16::from_str_radix(&units[..4], 16).unwrap(),
                        u16::from_str_radix(&units[4..], 16).unwrap(),
                    ],
                )
            })
            .collect();
        assert_eq!(bases.len(), 21);
        assert_eq!(tokens.len(), 25);
        let mut encode = 0xcbf29ce484222325;
        let mut decode = encode;
        let mut encodes = 0;
        let mut decodes = 0;
        for base in bases {
            for next in 0..=65535 {
                encoded(&mut encode, &[base, next as u16], charset);
                encodes += 1;
            }
        }
        for (bytes, [a, b]) in &tokens {
            let (a, b) = (*a, *b);
            for units in [
                vec![a, b],
                vec![a],
                vec![a, a, b],
                vec![a, b, a],
                vec![a, b, 0xd800],
                vec![a, 0xd800, b],
                vec![a, 0xdc00, b],
                vec![0xd800, a, b],
            ] {
                encoded(&mut encode, &units, charset);
                encodes += 1;
            }
            for (_, other) in &tokens {
                encoded(&mut encode, &[a, b, other[0], other[1]], charset);
                encodes += 1;
            }
            let (x, y) = ((bytes >> 8) as u8, *bytes as u8);
            for bytes in [
                vec![x, y],
                vec![x, y, x, y],
                vec![65, x, y, 66],
                vec![x, y, x],
                vec![x, y, 128, x, y],
                vec![x],
                vec![x, y, 255, 65],
            ] {
                decoded(&mut decode, &bytes, charset);
                decodes += 1;
            }
        }
        assert_eq!(encodes.to_string(), fields[1], "{name} encode count");
        assert_eq!(format!("{encode:016x}"), fields[2], "{name} encode digest");
        assert_eq!(decodes.to_string(), fields[3], "{name} decode count");
        assert_eq!(format!("{decode:016x}"), fields[4], "{name} decode digest");
        profiles += 1;
    }
    assert_eq!(profiles, 2);
}
