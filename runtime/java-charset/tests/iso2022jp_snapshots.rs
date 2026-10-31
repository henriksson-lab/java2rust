use java_charset_runtime::{Charset, all, lookup};
use std::collections::HashMap;
const ESC: [&[u8]; 5] = [b"\x1b(B", b"\x1b(J", b"\x1b(I", b"\x1b$B", b"\x1b$(D"];
const PRIME: [u16; 5] = [65, 0xa5, 0xff66, 0x3042, 0x2d8];
const TAIL: &[u8] = &[92, 126, 36, 34, 15, 92, 126, 36, 34];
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
fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.iter().flat_map(|part| part.iter().copied()).collect()
}
#[test]
fn all_iso2022jp_profiles_match_original_java_snapshots_and_replacements() {
    assert_eq!(
        all()
            .filter(|charset| charset.has_iso2022jp_profile())
            .count(),
        5
    );
    let inputs: HashMap<_, _> = include_str!("fixtures/inputs.tsv")
        .lines()
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            ((fields[0], fields[1]), fields[2])
        })
        .collect();
    let mut observed = 0;
    for line in include_str!("fixtures/java.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        if !charset.has_iso2022jp_profile() {
            continue;
        }
        match fields[1] {
            "R" => {
                assert_eq!(charset.encoder_replacement().unwrap(), bytes(fields[3]));
                continue;
            }
            "E" => assert_eq!(
                charset.encode(&units(inputs[&("E", fields[2])])).unwrap(),
                bytes(fields[3]),
                "{} encode {}",
                fields[0],
                fields[2]
            ),
            "D" => assert_eq!(
                charset.decode(&bytes(inputs[&("D", fields[2])])).unwrap(),
                units(fields[3]),
                "{} decode {}",
                fields[0],
                fields[2]
            ),
            _ => panic!("unknown original-Java record"),
        }
        observed += 1;
    }
    assert_eq!(observed, 150);
}
#[test]
fn iso2022jp_current_saved_escape_errors_and_replacement_policy_match_java() {
    let modes: HashMap<_, _> = include_str!("fixtures/iso2022jp-modes.tsv")
        .lines()
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            (
                fields[0],
                (
                    fields[1].parse::<u32>().unwrap(),
                    fields[2].parse::<u32>().unwrap(),
                ),
            )
        })
        .collect();
    let mut profiles = 0;
    for line in include_str!("fixtures/iso2022jp-state.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        let (dec_mask, enc_mask) = modes[fields[0]];
        let mut encode = 0xcbf29ce484222325;
        let mut decode = encode;
        let mut encodes = 0;
        let mut decodes = 0;
        for current in 0..5 {
            if dec_mask & (1 << current) == 0 {
                continue;
            }
            for saved in 0..5 {
                if dec_mask & (1 << saved) == 0 {
                    continue;
                }
                let prime = concat(&[ESC[saved], &[14], ESC[current]]);
                for pair in 0..=65535 {
                    let data = [(pair >> 8) as u8, pair as u8];
                    decoded(&mut decode, &concat(&[&prime, &data, TAIL]), charset);
                    decodes += 1;
                    decoded(&mut decode, &concat(&[&prime, &[27], &data, TAIL]), charset);
                    decodes += 1;
                }
                for last in 0..=255 {
                    decoded(
                        &mut decode,
                        &concat(&[&prime, &[27, 36, 40, last], TAIL]),
                        charset,
                    );
                    decodes += 1;
                }
                for suffix in [&[27][..], &[27, 36][..], &[27, 36, 40][..]] {
                    decoded(&mut decode, &concat(&[&prime, suffix]), charset);
                    decodes += 1;
                }
            }
        }
        for mode in 0..5 {
            if enc_mask & (1 << mode) == 0 {
                continue;
            }
            for unit in 0..=65535 {
                encoded(
                    &mut encode,
                    &[PRIME[mode], unit as u16, 0x3042, 65],
                    charset,
                );
                encodes += 1;
            }
            for point in [0x10000, 0x1f600, 0x20000, 0x10ffff] {
                let mut pair = [0; 2];
                let pair = char::from_u32(point).unwrap().encode_utf16(&mut pair);
                encoded(
                    &mut encode,
                    &[PRIME[mode], pair[0], pair[1], 0x3042, 65],
                    charset,
                );
                encodes += 1;
            }
            for payload in [
                &[0xd800, 0xd800, 0xdc00][..],
                &[0xd800, 0xdc00, 0xd800][..],
                &[0xdc00, 0xd800, 0xdc00][..],
                &[0xd800, 0x3042, 0xdc00][..],
                &[0xff76, 0xff9e][..],
            ] {
                let mut data = vec![PRIME[mode]];
                data.extend_from_slice(payload);
                data.extend([0x3042, 65]);
                encoded(&mut encode, &data, charset);
                encodes += 1;
            }
        }
        assert_eq!(encodes.to_string(), fields[1], "{} encode count", fields[0]);
        assert_eq!(
            format!("{encode:016x}"),
            fields[2],
            "{} encode state",
            fields[0]
        );
        assert_eq!(decodes.to_string(), fields[3], "{} decode count", fields[0]);
        assert_eq!(
            format!("{decode:016x}"),
            fields[4],
            "{} decode state",
            fields[0]
        );
        profiles += 1;
    }
    assert_eq!(profiles, 5);
}
