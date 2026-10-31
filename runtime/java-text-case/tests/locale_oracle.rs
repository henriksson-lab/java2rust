use java_text_case_runtime::{Direction, convert, locale::Locale};
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

fn units(value: &[u16]) -> String {
    value
        .iter()
        .map(|u| format!("{u:x}"))
        .collect::<Vec<_>>()
        .join(",")
}
fn text(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

#[test]
fn legacy_metadata_headers_hashes_and_casing_match_both_jvm_iso_policies() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temporary = std::env::temp_dir().join(format!(
        "java2rust-locale-oracle-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temporary).unwrap();
    let compiled = Command::new("javac")
        .arg("-d")
        .arg(&temporary)
        .arg(root.join("tests/LocaleDataOracle.java"))
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let mut cases = Vec::new();
    for language in [
        "", "en", "EN", "tr", "TR", "az", "lt", "th", "TH", "ja", "JA", "he", "HE", "iw", "yi",
        "ji", "id", "in", "İTR", "ß", "und",
    ] {
        for country in ["", "US", "us", "JP", "jp", "TH", "th", "GB", "éus", "001"] {
            for variant in [
                "", "MiXeD", "JP", "jp", "TH", "th", "POSIX", "_", "x_Y", "\0",
            ] {
                cases.push((text(language), text(country), text(variant)));
            }
        }
    }
    let alphabet = [
        0, 0x20, 0x2d, 0x5f, 0x41, 0x49, 0x4a, 0x50, 0x54, 0x48, 0x53, 0x61, 0x65, 0x69, 0x6e,
        0x72, 0x74, 0xdf, 0x130, 0xe01, 0xd800, 0xdc00, 0xffff,
    ];
    let mut state = 0x4c4f43414c45u64;
    for n in 0..4096 {
        let mut fields = [Vec::new(), Vec::new(), Vec::new()];
        for (i, field) in fields.iter_mut().enumerate() {
            for _ in 0..(n + i) % 9 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                field.push(alphabet[state as usize % alphabet.len()]);
            }
        }
        let [language, country, variant] = fields;
        cases.push((language, country, variant));
    }
    let input = temporary.join("requests.txt");
    let requests = cases
        .iter()
        .map(|(l, c, v)| format!("{}|{}|{}\n", units(l), units(c), units(v)))
        .collect::<String>()
        + "K\n";
    fs::write(&input, requests).unwrap();
    let sample = text("IİiıΣAภาษาไทยΣ");
    for old_iso in [false, true] {
        let mut expected = String::new();
        for (language, country, variant) in &cases {
            let locale = Locale::from_legacy_parts(language, country, variant, old_iso);
            let other = Locale::from_legacy_parts(language, country, variant, old_iso);
            let cloned = locale.java_clone();
            let factory = Locale::factory_legacy_parts(language, country, variant, old_iso);
            let second_factory = Locale::factory_legacy_parts(language, country, variant, old_iso);
            let lower = convert(&sample, Direction::Lower, locale.casing_language());
            let upper = convert(&sample, Direction::Upper, locale.casing_language());
            let fields = [
                units(locale.language()),
                units(locale.country()),
                units(locale.variant()),
                units(locale.script()),
                units(locale.extensions()),
                units(&locale.to_string_units()),
                locale.java_hash_code().to_string(),
                (locale == other).to_string(),
                locale.java_identity_eq(&other).to_string(),
                (locale == cloned).to_string(),
                locale.java_identity_eq(&cloned).to_string(),
                (locale == factory).to_string(),
                locale.java_identity_eq(&factory).to_string(),
                factory.java_identity_eq(&second_factory).to_string(),
                factory.java_identity_eq(&Locale::ENGLISH).to_string(),
                factory.java_identity_eq(&Locale::US).to_string(),
                units(&lower),
                units(&upper),
            ];
            expected.push_str(&fields.join("|"));
            expected.push('\n');
        }
        let constants = [
            Locale::ROOT,
            Locale::ENGLISH,
            Locale::FRENCH,
            Locale::GERMAN,
            Locale::ITALIAN,
            Locale::JAPANESE,
            Locale::KOREAN,
            Locale::CHINESE,
            Locale::SIMPLIFIED_CHINESE,
            Locale::TRADITIONAL_CHINESE,
            Locale::FRANCE,
            Locale::GERMANY,
            Locale::ITALY,
            Locale::JAPAN,
            Locale::KOREA,
            Locale::UK,
            Locale::US,
            Locale::CANADA,
            Locale::CANADA_FRENCH,
            Locale::CHINA,
            Locale::PRC,
            Locale::TAIWAN,
        ];
        let mut fields = Vec::new();
        for value in &constants {
            fields.extend([
                units(value.language()),
                units(value.country()),
                units(value.script()),
                units(&value.to_string_units()),
                value.java_hash_code().to_string(),
                constants
                    .iter()
                    .map(|other| {
                        if value.java_identity_eq(other) {
                            '1'
                        } else {
                            '0'
                        }
                    })
                    .collect(),
            ]);
        }
        expected.push_str(&fields.join("|"));
        expected.push('\n');
        let output = temporary.join(format!("observations-{old_iso}.txt"));
        let result = Command::new("java")
            .arg("-Xmx128m")
            .arg(format!("-Djava.locale.useOldISOCodes={old_iso}"))
            .arg("-cp")
            .arg(&temporary)
            .arg("LocaleDataOracle")
            .stdin(Stdio::from(fs::File::open(&input).unwrap()))
            .stdout(Stdio::from(fs::File::create(&output).unwrap()))
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let actual = fs::read_to_string(output).unwrap();
        if actual != expected {
            let mismatch = actual
                .lines()
                .zip(expected.lines())
                .position(|(a, b)| a != b)
                .unwrap_or(usize::MAX);
            fs::write(temporary.join(format!("expected-{old_iso}.txt")), expected).unwrap();
            panic!(
                "JVM Locale mismatch at request {mismatch}, oldISO={old_iso}; fixture {}",
                temporary.display()
            );
        }
    }
    println!(
        "JVM Locale parity: {} constructor requests plus 2 constant matrices across both ISO policies; 22 constants/484 identity pairs per matrix; exact UTF16 metadata/toString/hash, header/clone equality and contextual casing",
        cases.len() * 2
    );
    fs::remove_dir_all(temporary).unwrap();
}
