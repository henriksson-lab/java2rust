use java_charset_runtime::{CodecError, Encoder, all, lookup};
use std::collections::{HashMap, HashSet};

const SAMPLE: &[u16] = &[
    65, 0x00e9, 0x20ac, 0x4e00, 0x3042, 0xac00, 0xd83d, 0xde00, 0xd800, 66, 0xdc00, 10, 0x4e00,
];
const COMBINING: &[u16] = &[
    0x02e9, 0x02e5, 0x02e9, 0x304b, 0x309a, 0x304b, 0xd800, 0xdc00, 0x00e6, 0x0300,
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn incremental_profiles_match_original_writer_flush_and_close_observations() {
    let mut sessions: HashMap<(&str, &str), (Encoder, Vec<u8>)> = HashMap::new();
    let mut names = HashSet::new();
    let mut rows = 0;
    for line in include_str!("fixtures/writer-stream-events.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 4);
        let [name, label, step, expected] = fields.as_slice() else {
            unreachable!()
        };
        let charset = lookup(name).unwrap();
        names.insert(*name);
        rows += 1;
        if *label == "no-encoder" {
            assert_eq!(
                Encoder::new(charset).unwrap_err(),
                CodecError::NoEncoder(charset.name())
            );
            assert_eq!(*expected, "UnsupportedOperationException");
            continue;
        }
        let key = (*name, *label);
        if *step == "0" {
            assert!(!sessions.contains_key(&key));
            let mut encoder = Encoder::new(charset).unwrap();
            assert!(encoder.encode(&[]).is_empty());
            sessions.insert(key, (encoder, Vec::new()));
        }
        let (encoder, output) = sessions.get_mut(&key).unwrap();
        if *step == "close" {
            output.extend(encoder.finish());
            assert!(encoder.is_closed());
            assert!(encoder.finish().is_empty());
        } else if *step != "0" {
            let input: &[u16] = match *label {
                "split" | "whole" => SAMPLE,
                "high" => &[0xd800],
                "pair" => &[0xd83d, 0xde00],
                "combining" | "combining-whole" => COMBINING,
                "prefix" => &[0x02e5],
                other => panic!("unexpected input scenario {other}"),
            };
            let input = if label.ends_with("whole") {
                input
            } else {
                let index: usize = step.parse().unwrap();
                &input[index - 1..index]
            };
            output.extend(encoder.encode(input));
            // A transport flush leaves any pending input and charset shift
            // state intact. An empty write must do the same.
            assert!(encoder.encode(&[]).is_empty());
        }
        assert_eq!(hex(output), *expected, "{name}/{label}/{step}");
        if *step == "close" {
            sessions.remove(&key);
        }
    }
    assert!(sessions.is_empty());
    assert_eq!(names.len(), all().count());
    assert_eq!(names.len(), 173);
    assert_eq!(rows, 7_697);
}
