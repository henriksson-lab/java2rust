use java_charset_runtime::{CodecError, LookupError, all, lookup, lookup_units};
use std::collections::HashMap;

fn bytes(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}
fn units(text: &str) -> Vec<u16> {
    (0..text.len())
        .step_by(4)
        .map(|index| u16::from_str_radix(&text[index..index + 4], 16).unwrap())
        .collect()
}

#[test]
fn full_registry_retains_every_pinned_name_alias_and_encoder_capability() {
    assert_eq!(all().len(), 173);
    assert_eq!(
        all().map(|charset| charset.aliases().len()).sum::<usize>(),
        790
    );
    assert_eq!(all().filter(|charset| !charset.can_encode()).count(), 2);
    for charset in all() {
        assert_eq!(lookup(charset.name()), Ok(charset));
        assert_eq!(lookup(&charset.name().to_ascii_uppercase()), Ok(charset));
        for alias in charset.aliases() {
            assert_eq!(lookup(alias), Ok(charset), "{alias}");
        }
    }
    assert_eq!(lookup(""), Err(LookupError::IllegalName));
    assert_eq!(lookup("bad name"), Err(LookupError::IllegalName));
    assert_eq!(lookup_units(&[0xd800]), Err(LookupError::IllegalName));
    assert_eq!(
        lookup("missing-provider"),
        Err(LookupError::UnsupportedName)
    );
}

#[test]
fn all_implemented_single_byte_profiles_match_independent_java_snapshots() {
    let inputs: HashMap<_, _> = include_str!("fixtures/inputs.tsv")
        .lines()
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            ((fields[0], fields[1]), fields[2])
        })
        .collect();
    let mut observed = 0;
    assert_eq!(
        all()
            .filter(|charset| charset.has_single_byte_profile())
            .count(),
        104
    );
    for line in include_str!("fixtures/java.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        if !charset.has_single_byte_profile() {
            continue;
        }
        match fields[1] {
            "R" => assert_eq!(charset.encoder_replacement().unwrap(), bytes(fields[3])),
            "E" => {
                let source = units(inputs[&("E", fields[2])]);
                assert_eq!(
                    charset.encode(&source).unwrap(),
                    bytes(fields[3]),
                    "{} encode {}",
                    fields[0],
                    fields[2]
                );
                observed += 1;
            }
            "D" => {
                let source = bytes(inputs[&("D", fields[2])]);
                assert_eq!(
                    charset.decode(&source).unwrap(),
                    units(fields[3]),
                    "{} decode {}",
                    fields[0],
                    fields[2]
                );
                observed += 1;
            }
            _ => panic!("unknown Java oracle record"),
        }
    }
    assert_eq!(observed, 3120);
}

#[test]
fn every_pinned_profile_has_a_snapshot_codec_and_decoder_only_guards_remain() {
    let pending: Vec<_> = all()
        .filter(|charset| !charset.has_snapshot_codec())
        .collect();
    assert!(pending.is_empty(), "{pending:?}");
    for charset in all().filter(|charset| !charset.can_encode()) {
        assert_eq!(
            charset.encode(&[]),
            Err(CodecError::NoEncoder(charset.name()))
        );
        assert_eq!(
            charset.encode(&[65]),
            Err(CodecError::NoEncoder(charset.name()))
        );
        assert_eq!(charset.decode(b"A").unwrap(), [65]);
    }
}

#[test]
fn stateless_double_byte_profiles_match_independent_java_snapshots() {
    let inputs: HashMap<_, _> = include_str!("fixtures/inputs.tsv")
        .lines()
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            ((fields[0], fields[1]), fields[2])
        })
        .collect();
    assert_eq!(
        all()
            .filter(|charset| charset.has_double_byte_profile())
            .count(),
        33
    );
    let mut observed = 0;
    for line in include_str!("fixtures/java.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        if !charset.has_double_byte_profile() {
            continue;
        }
        match fields[1] {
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
            "R" => {
                assert_eq!(charset.encoder_replacement().unwrap(), bytes(fields[3]));
                continue;
            }
            _ => panic!("unknown Java oracle record"),
        }
        observed += 1;
    }
    assert_eq!(observed, 990);
}

#[test]
fn unicode_snapshot_profiles_match_independent_java_bytes_and_code_units() {
    let inputs: HashMap<_, _> = include_str!("fixtures/inputs.tsv")
        .lines()
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            ((fields[0], fields[1]), fields[2])
        })
        .collect();
    assert_eq!(
        all()
            .filter(|charset| charset.has_unicode_profile())
            .count(),
        11
    );
    let mut observed = 0;
    for line in include_str!("fixtures/java.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        if !charset.has_unicode_profile() {
            continue;
        }
        match fields[1] {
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
            "R" => {
                assert_eq!(charset.encoder_replacement().unwrap(), bytes(fields[3]));
                continue;
            }
            _ => panic!("unknown Java oracle record"),
        }
        observed += 1;
    }
    assert_eq!(observed, 330);
}

#[test]
fn unicode_decoders_preserve_java_bom_surrogate_and_malformed_grouping() {
    let inputs: HashMap<_, _> = include_str!("fixtures/unicode-inputs.tsv")
        .lines()
        .map(|line| {
            let (index, data) = line.split_once('\t').unwrap();
            (index, bytes(data))
        })
        .collect();
    let mut observed = 0;
    for line in include_str!("fixtures/unicode.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let charset = lookup(fields[0]).unwrap();
        assert_eq!(
            charset.decode(&inputs[fields[1]]).unwrap(),
            units(fields[2]),
            "{} boundary {}",
            fields[0],
            fields[1]
        );
        observed += 1;
    }
    assert_eq!(observed, 429);
}

#[test]
fn empty_snapshots_preserve_registered_decoder_only_failures() {
    for charset in all() {
        assert_eq!(charset.decode(&[]), Ok(Vec::new()));
        if charset.can_encode() {
            assert_eq!(charset.encode(&[]), Ok(Vec::new()));
        } else {
            assert_eq!(
                charset.encode(&[]),
                Err(CodecError::NoEncoder(charset.name()))
            );
        }
    }
}
