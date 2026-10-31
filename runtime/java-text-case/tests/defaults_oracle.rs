use java_text_case_runtime::{
    Direction, convert,
    locale::Locale,
    locale_defaults::{Category, LocaleDefaults, NullDefault},
};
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
#[test]
fn retained_default_category_and_escaped_snapshots_match_independent_jvm_transitions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temporary = std::env::temp_dir().join(format!(
        "java2rust-locale-defaults-oracle-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temporary).unwrap();
    let compiled = Command::new("javac")
        .arg("-d")
        .arg(&temporary)
        .arg(root.join("tests/LocaleDefaultsOracle.java"))
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let legacy = |language: &str, country: &str| {
        Locale::from_legacy_parts(
            &language.encode_utf16().collect::<Vec<_>>(),
            &country.encode_utf16().collect::<Vec<_>>(),
            &[],
            false,
        )
    };
    let headers = [
        Some(Locale::US),
        Some(legacy("tr", "")),
        Some(Locale::GERMAN),
        Some(legacy("lt", "")),
        Some(Locale::ROOT),
        Some(legacy("en", "US")),
        Some(legacy("th", "TH")),
        None,
    ];
    let defaults = LocaleDefaults::new(Locale::US);
    let mut requests = vec![
        "G".to_owned(),
        "D".to_owned(),
        "F".to_owned(),
        "S 1".to_owned(),
        "R".to_owned(),
        "T D 2".to_owned(),
        "D".to_owned(),
        "F".to_owned(),
        "G".to_owned(),
        "S 7".to_owned(),
        "T N 7".to_owned(),
        "S 4".to_owned(),
        "E 0".to_owned(),
    ];
    let mut state = 0x44454641554c54u64;
    let mut escaped_count = 1;
    for n in 0..8192 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let header = state as usize % headers.len();
        requests.push(match n % 11 {
            0 => "G".to_owned(),
            1 => "D".to_owned(),
            2 => "F".to_owned(),
            3 | 4 => format!("S {header}"),
            5 => format!("T D {header}"),
            6 => format!("T F {header}"),
            7 => format!("T N {header}"),
            8 => {
                escaped_count += 1;
                "R".to_owned()
            }
            _ => format!("E {}", state as usize % escaped_count),
        });
    }
    let mut expected = String::new();
    let mut escaped = Vec::new();
    let sample = "IΣAภาษาไทยΣ".encode_utf16().collect::<Vec<_>>();
    for request in &requests {
        let parts = request.split(' ').collect::<Vec<_>>();
        let mut error: Option<NullDefault> = None;
        let value = match parts[0] {
            "D" => defaults.initialize_category_if_unset(Category::Display, Locale::US),
            "F" => defaults.initialize_category_if_unset(Category::Format, Locale::US),
            "S" => {
                error = defaults
                    .set_generic(headers[parts[1].parse::<usize>().unwrap()].clone())
                    .err();
                defaults.generic()
            }
            "T" => {
                let category = match parts[1] {
                    "D" => Some(Category::Display),
                    "F" => Some(Category::Format),
                    _ => None,
                };
                error = defaults
                    .set_category(
                        category,
                        headers[parts[2].parse::<usize>().unwrap()].clone(),
                    )
                    .err();
                defaults.generic()
            }
            "R" => {
                let value = defaults.generic();
                escaped.push(value.clone());
                value
            }
            "E" => escaped[parts[1].parse::<usize>().unwrap()].clone(),
            _ => defaults.generic(),
        };
        let status = error.map_or_else(
            || "ok".to_owned(),
            |e| {
                format!(
                    "java.lang.NullPointerException:{}",
                    units(&e.setter_message().encode_utf16().collect::<Vec<_>>())
                )
            },
        );
        let identities = headers
            .iter()
            .map(|header| {
                if header
                    .as_ref()
                    .is_some_and(|header| value.java_identity_eq(header))
                {
                    '1'
                } else {
                    '0'
                }
            })
            .collect::<String>();
        let current = defaults.generic();
        expected.push_str(&format!(
            "{status}|{identities}|{}|{}|{}|{}\n",
            units(&value.to_string_units()),
            value.java_hash_code(),
            units(&convert(&sample, Direction::Lower, value.casing_language())),
            units(&convert(
                &sample,
                Direction::Lower,
                current.casing_language()
            ))
        ));
    }
    let input = temporary.join("requests.txt");
    let output = temporary.join("observations.txt");
    fs::write(&input, requests.join("\n") + "\n").unwrap();
    let result = Command::new("java")
        .args([
            "-Xmx128m",
            "-Duser.language=en",
            "-Duser.country=US",
            "-Duser.language.display=en",
            "-Duser.country.display=US",
            "-Duser.language.format=en",
            "-Duser.country.format=US",
            "-cp",
        ])
        .arg(&temporary)
        .arg("LocaleDefaultsOracle")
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
        fs::write(temporary.join("expected.txt"), expected).unwrap();
        panic!(
            "JVM default-state mismatch at request {mismatch}; fixture {}",
            temporary.display()
        );
    }
    println!(
        "JVM default-state parity: {} transitions, retained headers, category independence, escaped snapshots, exact null messages and selected/default casing",
        requests.len()
    );
    fs::remove_dir_all(temporary).unwrap();
}
