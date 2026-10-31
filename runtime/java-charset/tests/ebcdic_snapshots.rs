use java_charset_runtime::{Charset, all, lookup};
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
#[test]
fn all_ebcdic_profiles_match_original_java_snapshots_and_replacements() {
    assert_eq!(
        all().filter(|charset| charset.has_ebcdic_profile()).count(),
        6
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
        if !charset.has_ebcdic_profile() {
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
    assert_eq!(observed, 180);
}
#[test]
fn ebcdic_shift_error_recovery_and_replacement_match_original_java_in_both_modes() {
    let primers: HashMap<_, _> = include_str!("fixtures/ebcdic-primers.tsv")
        .lines()
        .map(|line| {
            let (name, data) = line.split_once('\t').unwrap();
            (name, bytes(data))
        })
        .collect();
    let mut profiles = 0;
    for line in include_str!("fixtures/ebcdic-state.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        let db = &primers[fields[0]];
        assert_eq!(db.len(), 4);
        assert_eq!((db[0], db[3]), (14, 15));
        let mut encode = 0xcbf29ce484222325;
        let mut decode = encode;
        let mut encodes = 0;
        let mut decodes = 0;
        let tails = [
            vec![],
            vec![15, 0xc1],
            vec![14, db[1], db[2]],
            vec![db[1], db[2], 15],
        ];
        for mode in 0..2 {
            for pair in 0..=65535 {
                for tail in &tails {
                    let mut data = Vec::new();
                    if mode == 1 {
                        data.push(14);
                    }
                    data.extend([(pair >> 8) as u8, pair as u8]);
                    data.extend_from_slice(tail);
                    decoded(&mut decode, &data, charset);
                    decodes += 1;
                }
            }
            let prefix = if mode == 0 { 65 } else { 0x4e00 };
            for unit in 0..=65535 {
                encoded(&mut encode, &[prefix, unit as u16, 0x4e00, 65], charset);
                encodes += 1;
            }
            for point in [0x10000, 0x1f600, 0x20000, 0x10ffff] {
                let mut pair = [0; 2];
                let pair = char::from_u32(point).unwrap().encode_utf16(&mut pair);
                encoded(
                    &mut encode,
                    &[prefix, pair[0], pair[1], 0x4e00, 65],
                    charset,
                );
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
    assert_eq!(profiles, 6);
}
