//! Fresh whole-buffer Japanese detection. Candidate probes are internal;
//! detection must persist across calls in a future reusable decoder.
use crate::{Charset, lookup};

pub(crate) struct Probe {
    pub consumed: usize,
    pub error: bool,
    pub units: Vec<u16>,
}

fn candidate(name: &str) -> Charset {
    static CANDIDATES: std::sync::OnceLock<[Charset; 4]> = std::sync::OnceLock::new();
    let candidates = CANDIDATES.get_or_init(|| {
        ["Shift_JIS", "EUC-JP", "ISO-2022-JP", "x-JISAutoDetect"]
            .map(|name| lookup(name).expect("pinned Japanese candidate"))
    });
    candidates[match name {
        "Shift_JIS" => 0,
        "EUC-JP" => 1,
        "ISO-2022-JP" => 2,
        "x-JISAutoDetect" => 3,
        _ => unreachable!("internal Japanese candidate"),
    }]
}

/// Return the fresh decoder's selected candidate, if any, for this complete
/// buffer. This is diagnostic snapshot information, not a streaming detector.
pub fn detect_snapshot(bytes: &[u8]) -> Option<Charset> {
    let offset = bytes.iter().position(|b| *b >= 128 || *b == 27)?;
    let bytes = &bytes[offset..];
    let jis = candidate("ISO-2022-JP");
    if bytes[0] == 27
        && !jis
            .entry()
            .iso2022jp
            .as_ref()
            .unwrap()
            .japanese_probe(bytes)
            .error
    {
        return Some(jis);
    }
    let sjis = candidate("Shift_JIS");
    let euc = candidate("EUC-JP");
    let s = sjis
        .entry()
        .double_byte
        .as_ref()
        .unwrap()
        .japanese_probe(bytes);
    let e = euc
        .entry()
        .variable_width
        .as_ref()
        .unwrap()
        .japanese_probe(bytes);
    if s.error && e.error {
        return Some(sjis);
    }
    if s.error != e.error {
        return Some(if s.error { euc } else { sjis });
    }
    if s.consumed == 0 && e.consumed == 0 {
        return None;
    }
    if s.consumed != e.consumed {
        return Some(if e.consumed > s.consumed { euc } else { sjis });
    }
    let mut hiragana = 0;
    let mut kana = 0;
    for unit in e.units {
        hiragana += usize::from((0x3040..=0x309f).contains(&unit));
        kana += usize::from((0xff65..=0xff9f).contains(&unit));
    }
    Some(if hiragana > 1 || kana > 1 { euc } else { sjis })
}

pub(crate) fn decode(bytes: &[u8]) -> Vec<u16> {
    let offset = bytes
        .iter()
        .position(|b| *b >= 128 || *b == 27)
        .unwrap_or(bytes.len());
    let mut units: Vec<u16> = bytes[..offset].iter().map(|b| *b as u16).collect();
    if let Some(cs) = detect_snapshot(bytes) {
        units.extend(cs.decode(&bytes[offset..]).expect("implemented candidate"));
    } else if offset != bytes.len() {
        // With no candidate selected, the remaining incomplete input is one
        // malformed sequence when the String snapshot signals end-of-input.
        units.push(0xfffd);
    }
    units
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mix(hash: &mut u64, value: u64) {
        *hash = (*hash ^ value).wrapping_mul(0x100000001b3);
    }
    struct Group {
        count: usize,
        hashes: [u64; 5],
    }
    impl Group {
        fn new() -> Self {
            Self {
                count: 0,
                hashes: [0xcbf29ce484222325; 5],
            }
        }
        fn feed(&mut self, bytes: &[u8]) {
            self.count += 1;
            let choice = match detect_snapshot(bytes).map(Charset::name) {
                None => 0,
                Some("Shift_JIS") => 1,
                Some("EUC-JP") => 2,
                Some("ISO-2022-JP") => 3,
                other => panic!("unexpected choice {other:?}"),
            };
            mix(&mut self.hashes[0], choice);
            let units = decode(bytes);
            mix(&mut self.hashes[1], units.len() as u64);
            for unit in units {
                mix(&mut self.hashes[1], unit as u64);
            }
            let probes = [
                candidate("Shift_JIS")
                    .entry()
                    .double_byte
                    .as_ref()
                    .unwrap()
                    .japanese_probe(bytes),
                candidate("EUC-JP")
                    .entry()
                    .variable_width
                    .as_ref()
                    .unwrap()
                    .japanese_probe(bytes),
                candidate("ISO-2022-JP")
                    .entry()
                    .iso2022jp
                    .as_ref()
                    .unwrap()
                    .japanese_probe(bytes),
            ];
            for (hash, probe) in self.hashes[2..].iter_mut().zip(probes) {
                mix(hash, probe.consumed as u64);
                mix(hash, u64::from(probe.error));
                mix(hash, probe.units.len() as u64);
                for unit in probe.units {
                    mix(hash, unit as u64);
                }
            }
        }
        fn check(self, label: &str) {
            let line = include_str!("../tests/fixtures/japanese-auto.tsv")
                .lines()
                .find(|line| line.split('\t').next() == Some(label))
                .expect("oracle group");
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(self.count.to_string(), fields[1], "{label} count");
            for (index, hash) in self.hashes.into_iter().enumerate() {
                assert_eq!(
                    format!("{hash:016x}"),
                    fields[index + 2],
                    "{label} hash {index}"
                );
            }
        }
    }
    #[test]
    fn fresh_selection_replacement_and_strict_probes_match_java() {
        for length in 0..=3 {
            let mut g = Group::new();
            let mut bytes = vec![0; length];
            for value in 0u32..(1 << (8 * length)) {
                for (p, b) in bytes.iter_mut().enumerate() {
                    *b = (value >> (8 * (length - 1 - p))) as u8;
                }
                g.feed(&bytes);
            }
            g.check(&format!("length-{length}"));
        }
        let prefixes: &[&[u8]] = &[
            &[27, 36, 66],
            &[27, 40, 74],
            &[27, 40, 73],
            &[27, 36, 64],
            &[27, 36, 66, 14],
            &[27, 36, 66, 14, 27, 40, 74, 15],
            &[65, 66],
            &[164, 162],
            &[142, 166],
        ];
        for (i, prefix) in prefixes.iter().enumerate() {
            let mut g = Group::new();
            for value in 0u32..65536 {
                let mut bytes = prefix.to_vec();
                bytes.extend([(value >> 8) as u8, value as u8]);
                g.feed(&bytes);
            }
            g.check(&format!("prefix-{i}"));
        }
        let mut g = Group::new();
        let mut state = 0x5eedc0deu32;
        for sample in 0..200000 {
            let mut bytes = vec![0; 3 + sample % 61];
            for b in &mut bytes {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                *b = state as u8;
            }
            g.feed(&bytes);
        }
        g.check("random");
        let mut g = Group::new();
        let tokens: &[&[u8]] = &[
            &[164, 162],
            &[164, 164],
            &[165, 171],
            &[142, 166],
            &[198, 252],
            &[143, 162, 175],
            &[65],
            &[27, 36, 66, 36, 34],
            &[255],
        ];
        for a in tokens {
            for b in tokens {
                for c in tokens {
                    for d in tokens {
                        let bytes: Vec<u8> = [*a, *b, *c, *d].concat();
                        g.feed(&bytes);
                    }
                }
            }
        }
        g.check("ambiguous");
    }

    #[test]
    fn ambiguous_text_and_terminal_inputs_keep_snapshot_semantics() {
        let cs = candidate("x-JISAutoDetect");
        assert!(cs.has_snapshot_codec());
        assert!(!cs.can_encode());
        assert_eq!(cs.encode(&[]), Err(crate::CodecError::NoEncoder(cs.name())));
        assert_eq!(detect_snapshot(b"ASCII"), None);
        assert_eq!(detect_snapshot(&[0x82]), None);
        assert_eq!(cs.decode(&[0x82]).unwrap(), [0xfffd]);
        assert_eq!(detect_snapshot(&[0xa4, 0xa2]).unwrap().name(), "Shift_JIS");
        assert_eq!(cs.decode(&[0xa4, 0xa2]).unwrap(), [0xff64, 0xff62]);
        assert_eq!(
            detect_snapshot(&[0xa4, 0xa2, 0xa4, 0xa4]).unwrap().name(),
            "EUC-JP"
        );
        assert_eq!(
            cs.decode(&[0xa4, 0xa2, 0xa4, 0xa4]).unwrap(),
            [0x3042, 0x3044]
        );
        assert_eq!(detect_snapshot(&[0x8f, 0]).unwrap().name(), "EUC-JP");
        assert_eq!(
            detect_snapshot(&[27, 36, 66, 255]).unwrap().name(),
            "Shift_JIS"
        );
        assert_eq!(detect_snapshot(&[27]).unwrap().name(), "ISO-2022-JP");
        assert_eq!(cs.decode(&[27]).unwrap(), [0xfffd]);
    }
}
