use java_charset_runtime::{Charset, CodecError, all, lookup};
use std::collections::HashMap;
fn bytes(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}
fn units(text: &str) -> Vec<u16> {
    (0..text.len())
        .step_by(4)
        .map(|i| u16::from_str_radix(&text[i..i + 4], 16).unwrap())
        .collect()
}
fn mix(hash: &mut u64, value: u64) {
    *hash = (*hash ^ value).wrapping_mul(0x100000001b3);
}
fn encoded(hash: &mut u64, input: &[u16], cs: Charset) {
    let b = cs.encode(input).unwrap();
    mix(hash, b.len() as u64);
    for v in b {
        mix(hash, v as u64);
    }
}
fn decoded(hash: &mut u64, input: &[u8], cs: Charset) {
    let u = cs.decode(input).unwrap();
    mix(hash, u.len() as u64);
    for v in u {
        mix(hash, v as u64);
    }
}
fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.iter().flat_map(|p| p.iter().copied()).collect()
}
#[test]
fn all_iso2022cnkr_profiles_match_java_snapshots_and_decoder_only_failures() {
    assert_eq!(all().filter(|c| c.has_iso2022cnkr_profile()).count(), 4);
    let inputs: HashMap<_, _> = include_str!("fixtures/inputs.tsv")
        .lines()
        .map(|line| {
            let f: Vec<_> = line.split('\t').collect();
            ((f[0], f[1]), f[2])
        })
        .collect();
    let mut observed = 0;
    for line in include_str!("fixtures/java.tsv").lines() {
        let f: Vec<_> = line.split('\t').collect();
        let cs = lookup(f[0]).unwrap();
        if !cs.has_iso2022cnkr_profile() {
            continue;
        }
        match f[1] {
            "R" => {
                if cs.can_encode() {
                    assert_eq!(cs.encoder_replacement().unwrap(), bytes(f[3]));
                } else {
                    assert_eq!(f[3], "!java.lang.UnsupportedOperationException");
                    assert_eq!(
                        cs.encoder_replacement(),
                        Err(CodecError::NoEncoder(cs.name()))
                    );
                }
                continue;
            }
            "E" => {
                let input = units(inputs[&("E", f[2])]);
                if cs.can_encode() {
                    assert_eq!(
                        cs.encode(&input).unwrap(),
                        bytes(f[3]),
                        "{} encode {}",
                        f[0],
                        f[2]
                    );
                } else {
                    assert_eq!(f[3], "!java.lang.UnsupportedOperationException");
                    assert_eq!(cs.encode(&input), Err(CodecError::NoEncoder(cs.name())));
                }
            }
            "D" => assert_eq!(
                cs.decode(&bytes(inputs[&("D", f[2])])).unwrap(),
                units(f[3]),
                "{} decode {}",
                f[0],
                f[2]
            ),
            _ => panic!("unknown Java record"),
        }
        observed += 1;
    }
    assert_eq!(observed, 120);
}
#[test]
fn iso2022cnkr_post_error_states_designations_line_resets_and_single_shifts_match_java() {
    let modes: HashMap<_, _> = include_str!("fixtures/iso2022cnkr-modes.tsv")
        .lines()
        .map(|line| {
            let f: Vec<_> = line.split('\t').collect();
            let reps: Vec<_> = f[3].split(',').map(|v| v.parse::<i32>().unwrap()).collect();
            (f[0], (f[1] == "true", f[2].parse::<u32>().unwrap(), reps))
        })
        .collect();
    let mut profiles = 0;
    for line in include_str!("fixtures/iso2022cnkr-state.tsv").lines() {
        let f: Vec<_> = line.split('\t').collect();
        let cs = lookup(f[0]).unwrap();
        let (korean, kinds, reps) = &modes[f[0]];
        let mut encode = 0xcbf29ce484222325;
        let mut decode = encode;
        let mut encodes = 0;
        let mut decodes = 0;
        for first in 0..=255 {
            decoded(&mut decode, &[first], cs);
            decodes += 1;
        }
        for pair in 0..=65535 {
            decoded(&mut decode, &[(pair >> 8) as u8, pair as u8], cs);
            decodes += 1;
        }
        let tail = &[
            0x52, 0x3b, 0x44, 0x21, 15, 65, 14, 0x52, 0x3b, 0x44, 0x21, 15,
        ];
        for state in 0..if *korean { 2 } else { 4 } {
            let prime = [
                27,
                36,
                41,
                if *korean {
                    67
                } else if state < 2 {
                    65
                } else {
                    71
                },
                if state & 1 == 0 { 15 } else { 14 },
            ];
            for pair in 0..=65535 {
                let data = [(pair >> 8) as u8, pair as u8];
                for marker in [
                    &[][..],
                    &[27][..],
                    &[27, 78][..],
                    &[27, 79][..],
                    &[27, 36][..],
                ] {
                    decoded(&mut decode, &concat(&[&prime, marker, &data, tail]), cs);
                    decodes += 1;
                }
            }
            for suffix in [
                &[27][..],
                &[27, 36][..],
                &[27, 36, 41][..],
                &[27, 78][..],
                &[27, 79][..],
            ] {
                decoded(&mut decode, &concat(&[&prime, suffix]), cs);
                decodes += 1;
            }
            for last in 0..=255 {
                for ss in [78, 79] {
                    decoded(&mut decode, &concat(&[&prime, &[27, ss, last]]), cs);
                    decodes += 1;
                }
            }
        }
        if cs.can_encode() {
            let allowed = *kinds >> 1;
            for flags in 0..8 {
                if flags & !allowed != 0 {
                    continue;
                }
                for shift in 0..2 {
                    if shift != 0 && flags & 1 == 0 {
                        continue;
                    }
                    let mut prime = Vec::new();
                    for kind in 1..4 {
                        if flags & (1 << (kind - 1)) != 0 {
                            prime.push(reps[kind - 1] as u16);
                        }
                    }
                    if shift == 0 {
                        prime.push(65);
                    }
                    let mut tail = Vec::new();
                    for pass in 0..2 {
                        for &rep in reps {
                            if rep >= 0 {
                                tail.push(rep as u16);
                            }
                        }
                        tail.push(65);
                        if pass == 0 {
                            tail.push(10);
                        }
                    }
                    let mut feed = |body: &[u16]| {
                        let mut input = prime.clone();
                        input.extend_from_slice(body);
                        input.extend_from_slice(&tail);
                        encoded(&mut encode, &input, cs);
                        encodes += 1;
                    };
                    for unit in 0..=65535 {
                        feed(&[unit as u16]);
                    }
                    for point in [0x10000, 0x1f600, 0x2000b, 0x10ffff] {
                        feed(char::from_u32(point).unwrap().encode_utf16(&mut [0; 2]));
                    }
                    for body in [
                        &[0xd800, 0xd800, 0xdc00][..],
                        &[0xd800, 0xdc00, 0xd800][..],
                        &[0xdc00, 0xd800, 0xdc00][..],
                        &[0xd800, 10, 0xdc00][..],
                    ] {
                        feed(body);
                    }
                }
            }
        } else {
            assert_eq!(cs.encode(&[]), Err(CodecError::NoEncoder(cs.name())));
        }
        assert_eq!(encodes.to_string(), f[1], "{} encode count", f[0]);
        assert_eq!(format!("{encode:016x}"), f[2], "{} encode state", f[0]);
        assert_eq!(decodes.to_string(), f[3], "{} decode count", f[0]);
        assert_eq!(format!("{decode:016x}"), f[4], "{} decode state", f[0]);
        profiles += 1;
    }
    assert_eq!(profiles, 4);
}
