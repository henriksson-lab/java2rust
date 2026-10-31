use java_charset_runtime::{all, lookup};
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
#[test]
fn iscii_matches_original_java_snapshots_decomposition_and_terminal_output() {
    assert_eq!(all().filter(|cs| cs.has_iscii_profile()).count(), 1);
    let cs = lookup("x-ISCII91").unwrap();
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
        if f[0] != cs.name() {
            continue;
        }
        match f[1] {
            "R" => {
                assert_eq!(cs.encoder_replacement().unwrap(), bytes(f[3]));
                continue;
            }
            "E" => assert_eq!(
                cs.encode(&units(inputs[&("E", f[2])])).unwrap(),
                bytes(f[3])
            ),
            "D" => assert_eq!(
                cs.decode(&bytes(inputs[&("D", f[2])])).unwrap(),
                units(f[3])
            ),
            _ => panic!("unknown Java record"),
        }
        observed += 1;
    }
    assert_eq!(observed, 30);
    assert_eq!(cs.decode(&[0xea]).unwrap(), [0x0964]);
    assert_eq!(cs.decode(&[0xe8, 0xe9]).unwrap(), [0x094d, 0x200d]);
    assert_eq!(cs.encode(&[0x0958]).unwrap(), [0xb3, 0xe9]);
    assert_eq!(cs.decode(&[0xb3, 0xe9]).unwrap(), [0x0915, 0x093c]);
}
#[test]
fn iscii_all_byte_triples_flush_and_longer_error_contexts_match_original_java() {
    let cs = lookup("x-ISCII91").unwrap();
    let f: Vec<_> = include_str!("fixtures/iscii-context.tsv")
        .trim()
        .split('\t')
        .collect();
    let mut encode = 0xcbf29ce484222325;
    let mut decode = encode;
    let mut encodes = 0;
    let mut decodes = 0;
    let mut feed_decode = |input: &[u8]| {
        let u = cs.decode(input).unwrap();
        mix(&mut decode, u.len() as u64);
        for v in u {
            mix(&mut decode, v as u64);
        }
        decodes += 1;
    };
    for value in 0..0x1000000 {
        feed_decode(&[(value >> 16) as u8, (value >> 8) as u8, value as u8]);
    }
    for anchor in [
        0xa1, 0xa4, 0xa5, 0xa6, 0xa7, 0xb3, 0xd9, 0xe8, 0xe9, 0xea, 0xef, 0xf0, 0xff,
    ] {
        for next in 0..=255 {
            feed_decode(&[
                anchor, next, 255, 233, 232, 233, 234, 255, 65, 239, next, 234,
            ]);
        }
    }
    let mut feed_encode = |input: &[u16]| {
        let b = cs.encode(input).unwrap();
        mix(&mut encode, b.len() as u64);
        for v in b {
            mix(&mut encode, v as u64);
        }
        encodes += 1;
    };
    for unit in 0..=65535 {
        feed_encode(&[0x094d, unit as u16, 0x200c, 0x0958, 0x0965]);
        feed_encode(&[0x0915, 0x093c, unit as u16, 0x094d, 0x200d]);
    }
    for point in [0x10000, 0x1f600, 0x20000, 0x10ffff] {
        let mut p = [0; 2];
        let p = char::from_u32(point).unwrap().encode_utf16(&mut p);
        feed_encode(&[0x094d, p[0], p[1], 0x0965]);
    }
    assert_eq!(f[0], cs.name());
    assert_eq!(encodes.to_string(), f[1]);
    assert_eq!(format!("{encode:016x}"), f[2]);
    assert_eq!(decodes.to_string(), f[3]);
    assert_eq!(format!("{decode:016x}"), f[4]);
}
