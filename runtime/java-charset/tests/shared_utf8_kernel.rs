//! The same source compiles standalone with rustc: the default kernel needs no
//! profile crate, codebooks, generated translator or IO/runtime bundle.
#[allow(dead_code)]
#[path = "../../../src/java_text.rs"]
mod java_text;
use java_text::{JavaUtf8EncodeStatus as Status, JavaUtf8Encoder, java_utf8_encode_into};
use std::collections::HashMap;
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn units(text: &str) -> Vec<u16> {
    text.as_bytes()
        .chunks_exact(4)
        .map(|x| u16::from_str_radix(std::str::from_utf8(x).unwrap(), 16).unwrap())
        .collect()
}
fn check_raw(events: &str, expected_rows: usize, expected_sessions: usize) {
    let mut sessions: HashMap<(&str, &str, &str), usize> = HashMap::new();
    let mut count = 0;
    let mut completed = 0;
    for line in events.lines().skip(1) {
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 15);
        if f[0] != "UTF-8" {
            continue;
        }
        count += 1;
        let key = (f[1], f[2], f[3]);
        if f[4] == "1" {
            assert!(sessions.insert(key, 0).is_none());
        }
        let position = sessions.get_mut(&key).unwrap();
        assert_eq!(*position, f[6].parse::<usize>().unwrap());
        let input = units(f[14]);
        let limit = f[7].parse::<usize>().unwrap();
        let mut output = vec![0; f[9].parse::<usize>().unwrap()];
        let step = java_utf8_encode_into(
            if f[5] == "encode" {
                &input[*position..limit]
            } else {
                &[]
            },
            &mut output,
            f[13] == "true",
        );
        assert_eq!(
            step.consumed,
            f[8].parse::<usize>().unwrap(),
            "consumed {key:?}/{}",
            f[4]
        );
        assert_eq!(
            step.produced,
            f[10].parse::<usize>().unwrap(),
            "produced {key:?}/{}",
            f[4]
        );
        assert_eq!(
            hex(&output[..step.produced]),
            f[11],
            "bytes {key:?}/{}",
            f[4]
        );
        assert_eq!(
            step.status,
            match f[12] {
                "UNDERFLOW" => Status::Underflow,
                "OVERFLOW" => Status::Overflow,
                x => panic!("{x}"),
            },
            "result {key:?}/{}",
            f[4]
        );
        *position += step.consumed;
        if f[5] == "flush" && step.status == Status::Underflow {
            sessions.remove(&key);
            completed += 1;
        }
    }
    assert!(sessions.is_empty());
    assert_eq!(count, expected_rows);
    assert_eq!(completed, expected_sessions);
}
#[test]
fn pure_shared_utf8_kernel_matches_original_bounded_and_zero_cursors() {
    assert_eq!(java_text::JAVA_UTF8_MAX_BYTES_PER_CHAR, 3.0);
    check_raw(
        include_str!("fixtures/bounded-encoder-events.tsv"),
        902,
        176,
    );
    check_raw(
        include_str!("fixtures/bounded-encoder-zero-events.tsv"),
        1222,
        234,
    );
}
#[test]
fn vec_utf8_session_preserves_original_writer_pending_and_close_events() {
    let sample = &[
        65, 0x00e9, 0x20ac, 0x4e00, 0x3042, 0xac00, 0xd83d, 0xde00, 0xd800, 66, 0xdc00, 10, 0x4e00,
    ];
    let combining = &[
        0x02e9, 0x02e5, 0x02e9, 0x304b, 0x309a, 0x304b, 0xd800, 0xdc00, 0x00e6, 0x0300,
    ];
    let mut sessions: HashMap<&str, (JavaUtf8Encoder, Vec<u8>)> = HashMap::new();
    let mut rows = 0;
    for line in include_str!("fixtures/writer-stream-events.tsv").lines() {
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(), 4);
        if f[0] != "UTF-8" {
            continue;
        }
        rows += 1;
        let label = f[1];
        let step = f[2];
        if step == "0" {
            assert!(
                sessions
                    .insert(label, (JavaUtf8Encoder::default(), Vec::new()))
                    .is_none()
            );
        }
        let (encoder, bytes) = sessions.get_mut(label).unwrap();
        if step == "close" {
            bytes.extend(encoder.finish());
            assert!(encoder.is_closed());
            assert!(encoder.finish().is_empty());
        } else if step != "0" {
            let input: &[u16] = match label {
                "split" | "whole" => sample,
                "high" => &[0xd800],
                "pair" => &[0xd83d, 0xde00],
                "combining" | "combining-whole" => combining,
                "prefix" => &[0x02e5],
                x => panic!("{x}"),
            };
            let selected = if label.ends_with("whole") {
                input
            } else {
                let index: usize = step.parse().unwrap();
                &input[index - 1..index]
            };
            bytes.extend(encoder.encode(selected));
            assert!(encoder.encode(&[]).is_empty());
        }
        assert_eq!(hex(bytes), f[3], "{label}/{step}");
        if step == "close" {
            sessions.remove(label);
        }
    }
    assert_eq!(rows, 45);
    assert!(sessions.is_empty());
}
