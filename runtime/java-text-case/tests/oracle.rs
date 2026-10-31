use java_text_case_runtime::{
    Direction, PinnedWordCursor, convert, root_single_code_point_mapping,
    root_single_code_point_preserves_reference,
};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

fn units(value: &[u16]) -> String {
    value
        .iter()
        .map(|v| format!("{v:x}"))
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn pinned_mappings_context_identity_and_word_queries_match_independent_jvm_requests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temporary = std::env::temp_dir().join(format!(
        "java2rust-case-oracle-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temporary).unwrap();
    let compiled = Command::new("javac")
        .arg("-d")
        .arg(&temporary)
        .arg(root.join("tests/CaseDataOracle.java"))
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let mut requests = String::new();
    let mut expected = String::new();
    for point in (0..=0xffff).chain([0x10000, 0x10400, 0x10428, 0x1d400, 0x1d7ca, 0x10ffff]) {
        requests.push_str(&format!("M {point:x}\n"));
        let lower = root_single_code_point_mapping(point, Direction::Lower).unwrap();
        let upper = root_single_code_point_mapping(point, Direction::Upper).unwrap();
        for (direction, mapping) in [(Direction::Lower, &lower), (Direction::Upper, &upper)] {
            let input = if point <= 0xffff {
                vec![point as u16]
            } else {
                let point = point - 0x10000;
                vec![
                    0xd800 + (point >> 10) as u16,
                    0xdc00 + (point & 1023) as u16,
                ]
            };
            let converted = convert(&input, direction, "");
            assert_eq!(&*converted, mapping);
            assert_eq!(
                matches!(converted, std::borrow::Cow::Borrowed(_)),
                root_single_code_point_preserves_reference(point, direction).unwrap()
            );
        }
        expected.push_str(&format!(
            "{}|{}|{}|{}\n",
            units(&lower),
            units(&upper),
            root_single_code_point_preserves_reference(point, Direction::Lower).unwrap(),
            root_single_code_point_preserves_reference(point, Direction::Upper).unwrap()
        ));
    }
    let mut cases: Vec<Vec<u16>> = [
        "",
        "ΟΣ",
        "ΟΣΑ",
        "ΟΣ'Α",
        "ΟΣ.Α",
        "AภาษาไทยΣ",
        "AΣภาษาไทยB",
        "résumé café",
        "東京abc",
        "１２3.14 A",
        "\r\n\t a",
        "ภาษาไทยภาษาอังกฤษ",
        "กรุงเทพมหานครประเทศไทย",
        "AΣภาษาไทยB",
        "ΣไทยΣไทยΣ",
    ]
    .into_iter()
    .map(|s| s.encode_utf16().collect())
    .collect();
    cases.extend([
        vec![0xd800, 0x41, 0xdc00, 0x3a3],
        vec![0xffff, 0x41, 0xffff, 0x3a3],
        vec![0x41, 0xd801, 0xdc00, 0x3a3],
    ]);
    for prefix in ["", "a", "A", "i", "I", "ᵢ", "ⁱ", "ภาษาไทย", "\u{d7ff}"] {
        for middle in [
            "Σ",
            "I",
            "J",
            "Į",
            "İ",
            "Ì",
            "Í",
            "Ĩ",
            "i",
            "j",
            "ß",
            "\u{307}",
            "i\u{323}\u{307}",
            "I\u{323}",
        ] {
            for suffix in [
                "",
                "A",
                "a",
                "Σ",
                "ภาษาไทย",
                "\u{307}",
                "\u{301}",
                "\u{323}\u{307}",
                "\u{301}\u{307}",
                "\u{307}\u{301}",
            ] {
                cases.push(format!("{prefix}{middle}{suffix}").encode_utf16().collect());
            }
        }
    }
    let thai_words = [
        "ภาษา",
        "ไทย",
        "ภาษาไทย",
        "กรุงเทพ",
        "มหานคร",
        "ประเทศไทย",
        "การ",
        "งาน",
        "รัก",
        "กก",
        "มาก",
        "มากมาย",
        "ครับ",
        "ค่ะ",
        "เก้า",
        "เก้าอี้",
    ];
    for first in thai_words {
        for second in thai_words {
            cases.push(
                format!("AΣ{first}{second}{first}ΣB")
                    .encode_utf16()
                    .collect(),
            );
        }
    }
    let alphabet = [
        0, 0x20, 0x27, 0x2e, 0x3a, 0x2d, 0x5f, 0x41, 0x61, 0x49, 0x4a, 0x69, 0xdf, 0x130, 0x131,
        0x12e, 0x12f, 0xcc, 0xcd, 0x128, 0x301, 0x323, 0x1d62, 0x2071, 0x307, 0x345, 0x3a3, 0x391,
        0x3b1, 0xe01, 0xe20, 0xe32, 0xe48, 0x4e00, 0xd800, 0xdc00, 0xd801, 0xdc28, 0xffff,
    ];
    let mut state = 0x4e554d424552u64;
    for n in 0..4096 {
        let mut input = Vec::new();
        for _ in 0..n % 37 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            input.push(alphabet[state as usize % alphabet.len()]);
        }
        cases.push(input);
    }
    let case_count = cases.len();
    for input in cases {
        for tag in [
            "und",
            "en",
            "de",
            "lt",
            "tr",
            "az",
            "th",
            "th-Latn-US",
            "en-TH",
            "el",
            "ja",
        ] {
            let language = if tag == "und" {
                ""
            } else {
                tag.split('-').next().unwrap()
            };
            let lower = convert(&input, Direction::Lower, language);
            let upper = convert(&input, Direction::Upper, language);
            requests.push_str(&format!("C {tag}|{}\n", units(&input)));
            expected.push_str(&format!(
                "{}|{}|{}|{}\n",
                units(&lower),
                units(&upper),
                matches!(lower, std::borrow::Cow::Borrowed(_)),
                matches!(upper, std::borrow::Cow::Borrowed(_))
            ));
        }
        for tag in ["und", "th", "th-TH"] {
            requests.push_str(&format!("W {tag}|{}\n", units(&input)));
            let mut forward = PinnedWordCursor::new(&input, tag).unwrap();
            let mut boundaries = vec![0];
            while let Some(next) = forward.next_boundary() {
                boundaries.push(next);
            }
            expected.push_str(
                &boundaries
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
            );
            expected.push('\n');
            let mut queries: Vec<_> = (0..=input.len()).collect();
            queries.extend((0..=input.len()).rev());
            queries.extend([0, input.len(), 0]);
            requests.push_str(&format!(
                "B {tag}|{}|{}\n",
                units(&input),
                queries
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            ));
            let mut cursor = PinnedWordCursor::new(&input, tag).unwrap();
            for query in queries {
                expected.push(if cursor.is_boundary(query).unwrap() {
                    '1'
                } else {
                    '0'
                });
            }
            assert_eq!(cursor.is_boundary(input.len() + 1), None);
            expected.push('\n');
        }
    }
    // Files avoid pipe backpressure while the oracle emits the BMP sweep.
    let input = temporary.join("requests.txt");
    let output = temporary.join("observations.txt");
    fs::File::create(&input)
        .unwrap()
        .write_all(requests.as_bytes())
        .unwrap();
    let result = Command::new("java")
        .arg("-Xmx128m")
        .arg("-cp")
        .arg(&temporary)
        .arg("CaseDataOracle")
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
        panic!(
            "JVM case-data/word mismatch at request {mismatch}; fixture {}",
            temporary.display()
        );
    }
    println!(
        "JVM parity: {} requests; 65542 scalar mappings; {} contextual strings across 11 locales; forward/stateful boundaries across 3 locales",
        requests.lines().count(),
        case_count
    );
    fs::remove_dir_all(temporary).unwrap();
}
