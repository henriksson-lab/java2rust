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
#[test]
fn all_euc_and_gb18030_profiles_match_independent_java_snapshots_and_replacements() {
    assert_eq!(
        all()
            .filter(|charset| charset.has_variable_width_profile() || charset.has_gb18030_profile())
            .count(),
        8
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
        if !charset.has_variable_width_profile() && !charset.has_gb18030_profile() {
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
    assert_eq!(observed, 240);
}
