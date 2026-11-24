use new_java2rust::runtime_assets::RuntimeBundle;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path};
use std::process::Command;

#[path = "common/mod.rs"]
mod common;

#[test]
fn date_bundle_contains_complete_observations_and_its_reproduction_tools() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let bundle = RuntimeBundle::JavaDate;
    let mut expected: BTreeSet<String> = ["Cargo.toml", "Cargo.lock", "README.md"]
        .map(|name| format!("runtime/java-date/{name}"))
        .into_iter().collect();
    for folder in ["src", "data", "tests", "examples", "licenses"] {
        collect_files(root, &root.join("runtime/java-date").join(folder), &mut expected);
    }
    expected.extend([
        "scripts/export-java-date-data.py".to_owned(),
        "scripts/export-java-date-data.java".to_owned(),
        "scripts/export-java-legacy-zone-data.py".to_owned(),
        "scripts/export-java-legacy-zone-data.java".to_owned(),
        "scripts/export-java-date-profile-data.java".to_owned(),
        "scripts/export-java-date-profile-data.py".to_owned(),
        "scripts/java_date_asset_inventory.py".to_owned(),
    ]);
    let mut actual = BTreeSet::new();
    for asset in bundle.files() {
        assert!(Path::new(asset.relative_path()).components()
            .all(|part| matches!(part, Component::Normal(_))));
        assert!(actual.insert(asset.relative_path().to_owned()));
        assert_eq!(asset.bytes(), fs::read(root.join(asset.relative_path())).unwrap());
    }
    assert_eq!(actual, expected);
    assert_eq!(RuntimeBundle::from_name("java-date"), Some(bundle));
}

#[test]
fn date_observations_export_as_a_standalone_generated_dependency() {
    let rust = "// java2rust-runtime-bundle: java-date\n// java2rust-runtime-bundle: java-date\n";
    assert_eq!(RuntimeBundle::required_by_rust(rust).collect::<Vec<_>>(), [RuntimeBundle::JavaDate]);
    common::cargo_test_generated_modules(
        "portable_date_observations",
        vec![common::GeneratedCrateModule {
            name: "date_observations",
            rust: rust.into(),
            tests: r#"
#[test] fn decoder_has_original_ordered_locale_data() {
    use java_date_runtime::{DateData, SymbolKind, ZoneField};
    let data=DateData::bundled();
    let profile=data.exact_locale("en-US").unwrap();
    assert_eq!(profile.calendar_kind(), "gregory");
    assert_eq!(profile.symbol(SymbolKind::ShortMonths,0).unwrap(), [74,97,110]);
    assert!(profile.zone_rows().any(|row| row.field(ZoneField::Id)==[85,84,67]));
    assert!(data.exact_locale("unexported-configuration").is_none());
    use java_date_runtime::legacy_zone::{LegacyZoneData, OffsetMode, ZoneOffsets};
    let zones=LegacyZoneData::bundled();
    let new_york=zones.exact_zone("America/New_York").unwrap();
    assert_eq!(new_york.offsets(0,OffsetMode::Utc),ZoneOffsets{raw:-18_000_000,dst:0});
    assert!(zones.exact_zone("unexported-configuration").is_none());
    let profiles=java_date_runtime::format_profile::FormatProfileData::bundled();
    let arabic=profiles.by_java_key(&"ar_EG".encode_utf16().collect::<Vec<_>>()).unwrap();
    assert_eq!(arabic.negative_prefix,[0x061c,0x002d]);
    assert!(arabic.parse_integer_only);assert!(!arabic.grouping_used);
}
"#,
        }],
    );
}

#[test]
fn copied_producer_exports_its_date_observations_and_refuses_existing_destination() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let base = std::env::temp_dir().join(format!("java2rust-date-bundle-{unique}"));
    fs::create_dir(&base).unwrap();
    let producer = base.join("frozen-producer");
    fs::copy(env!("CARGO_BIN_EXE_new-java2rust"), &producer).unwrap();
    let destination = base.join("vendor");
    let export = || Command::new(&producer)
        .args(["emit-runtime-assets", "java-date"])
        .arg(&destination).current_dir(&base).output().unwrap();
    let result = export();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert_eq!(String::from_utf8(result.stdout).unwrap().lines()
        .filter(|line| line.starts_with("asset\t")).count(), RuntimeBundle::JavaDate.files().len());
    for asset in RuntimeBundle::JavaDate.files() {
        assert_eq!(asset.bytes(), fs::read(destination.join(asset.relative_path())).unwrap());
    }
    let marker = destination.join("runtime/java-date/data/date-data.bin");
    fs::write(&marker, b"keep existing bytes").unwrap();
    assert!(!export().status.success());
    assert_eq!(fs::read(marker).unwrap(), b"keep existing bytes");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn case_bundle_contains_its_complete_package_and_reproduction_generator() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let core = root.join("runtime/java-text-case");
    let bundle = RuntimeBundle::JavaTextCase;
    let mut expected: BTreeSet<String> = [
        "runtime/java-text-case/Cargo.toml",
        "runtime/java-text-case/Cargo.lock",
        "runtime/java-text-case/README.md",
        "scripts/GenerateJavaCaseData.java",
    ]
    .map(str::to_owned)
    .into_iter()
    .collect();
    for folder in ["src", "data", "tests"] {
        collect_files(root, &core.join(folder), &mut expected);
    }
    let mut actual = BTreeSet::new();
    for asset in bundle.files() {
        assert!(
            Path::new(asset.relative_path())
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        );
        assert!(
            actual.insert(asset.relative_path().to_owned()),
            "duplicate asset"
        );
        assert_eq!(
            asset.bytes(),
            fs::read(root.join(asset.relative_path())).unwrap(),
            "{}",
            asset.relative_path()
        );
    }
    assert_eq!(actual, expected);
    assert_eq!(RuntimeBundle::from_name("java-text-case"), Some(bundle));
}

#[test]
fn generated_consumer_admits_each_required_runtime_once() {
    let rust = "// java2rust-runtime-bundle: java-text-case\n// java2rust-runtime-bundle: java-charset\n// java2rust-runtime-bundle: java-text-case\n";
    assert_eq!(
        RuntimeBundle::required_by_rust(rust).collect::<Vec<_>>(),
        [RuntimeBundle::JavaCharset, RuntimeBundle::JavaTextCase]
    );
    assert_eq!(
        RuntimeBundle::required_by_rust("// unrelated text").count(),
        0
    );
    common::cargo_test_generated_modules(
        "both_portable_runtimes",
        vec![common::GeneratedCrateModule {
            name: "both",
            rust: rust.into(),
            tests: r#"
#[test] fn both_dependencies_are_present_and_operational() {
    let utf8=java_charset_runtime::lookup("UTF-8").unwrap();
    let input=utf8.decode("AภาษาไทยΣ".as_bytes()).unwrap();
    let root=java_text_case_runtime::convert(&input,java_text_case_runtime::Direction::Lower,"");
    let thai=java_text_case_runtime::convert(&input,java_text_case_runtime::Direction::Lower,"th");
    assert_eq!(String::from_utf16(&root).unwrap(),"aภาษาไทยς");
    assert_eq!(String::from_utf16(&thai).unwrap(),"aภาษาไทยσ");
}
"#,
        }],
    );
}

#[test]
fn copied_producer_exports_relocatable_case_data_and_refuses_mixed_assets() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = std::env::temp_dir().join(format!("java2rust-case-bundle-{unique}"));
    fs::create_dir(&base).unwrap();
    let producer = base.join("frozen-producer");
    fs::copy(env!("CARGO_BIN_EXE_new-java2rust"), &producer).unwrap();
    let first = base.join("first");
    fs::create_dir(&first).unwrap();
    let exported = first.join("vendor");
    let export = || {
        Command::new(&producer)
            .args(["emit-runtime-assets", "java-text-case"])
            .arg(&exported)
            .current_dir(&base)
            .output()
            .unwrap()
    };
    let result = export();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout)
            .unwrap()
            .lines()
            .filter(|s| s.starts_with("asset\t"))
            .count(),
        RuntimeBundle::JavaTextCase.files().len()
    );
    for asset in RuntimeBundle::JavaTextCase.files() {
        assert_eq!(
            asset.bytes(),
            fs::read(exported.join(asset.relative_path())).unwrap()
        );
    }
    let data = RuntimeBundle::JavaTextCase
        .files()
        .iter()
        .find(|asset| asset.relative_path().ends_with("jdk19-case.bin"))
        .unwrap();
    let marker = exported.join(data.relative_path());
    fs::write(&marker, b"different producer").unwrap();
    assert!(!export().status.success());
    assert_eq!(fs::read(&marker).unwrap(), b"different producer");
    fs::write(marker, data.bytes()).unwrap();
    fs::create_dir(first.join("src")).unwrap();
    fs::write(
        first.join("Cargo.toml"),
        r#"[package]
name="relocated-case-consumer"
version="0.0.0"
edition="2024"
[dependencies]
java-text-case-runtime={path="vendor/runtime/java-text-case"}
"#,
    )
    .unwrap();
    fs::write(first.join("src/main.rs"),r#"
use java_text_case_runtime::{convert,Direction};
use std::borrow::Cow;
fn main() {
    use java_text_case_runtime::locale::Locale;
    let locale=Locale::from_legacy_parts(&[84,82],&[117,115],&[],false);
    assert_eq!(locale.language(),[116,114]);assert_eq!(locale.country(),[85,83]);
    assert!(locale.java_identity_eq(&locale.clone()));assert!(!locale.java_identity_eq(&locale.java_clone()));
    assert!(Locale::CHINA.java_identity_eq(&Locale::PRC));
    use java_text_case_runtime::locale_defaults::{LocaleDefaults,Category};
    let defaults=LocaleDefaults::new(Locale::US);
    let factory=Locale::factory_legacy_parts(&[116,114],&[],&[],false);
    let same_factory=Locale::factory_legacy_parts(&[84,82],&[],&[],false);
    assert!(factory.java_identity_eq(&same_factory));
    defaults.set_generic(Some(factory.clone())).unwrap();
    let escaped=defaults.generic();
    defaults.set_category(Some(Category::Display),Some(Locale::GERMAN)).unwrap();
    assert!(escaped.java_identity_eq(&factory));
    assert!(defaults.category_if_initialized(Category::Format).unwrap().java_identity_eq(&factory));
    let unchanged=[0x61]; assert!(matches!(convert(&unchanged,Direction::Lower,"tr"),Cow::Borrowed(_)));
    let surrogate=[0xd800];assert!(matches!(convert(&surrogate,Direction::Upper,""),Cow::Owned(_)));
    assert_eq!(&*convert(&[0x49,0x323,0x307],Direction::Lower,"tr"),[0x69,0x323]);
    let text="AภาษาไทยΣ".encode_utf16().collect::<Vec<_>>();
    assert_eq!(String::from_utf16(&convert(&text,Direction::Lower,"th")).unwrap(),"aภาษาไทยσ");
}
"#).unwrap();
    let relocated = base.join("relocated");
    fs::rename(first, &relocated).unwrap();
    let output = Command::new(env!("CARGO"))
        .args(["run", "--offline", "--quiet"])
        .current_dir(&relocated)
        .env("CARGO_TARGET_DIR", base.join("target"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\nfixture: {}",
        String::from_utf8_lossy(&output.stderr),
        base.display()
    );
    fs::remove_dir_all(base).unwrap();
}

fn collect_files(root: &Path, current: &Path, paths: &mut BTreeSet<String>) {
    for entry in fs::read_dir(current).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(root, &path, paths);
        } else {
            paths.insert(
                path.strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_owned(),
            );
        }
    }
}

#[test]
fn charset_bundle_contains_the_complete_package_and_its_external_source_dependency() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let core = root.join("runtime/java-charset");
    let bundle = RuntimeBundle::JavaCharset;
    let mut expected: BTreeSet<String> = [
        "runtime/java-charset/Cargo.toml",
        "runtime/java-charset/Cargo.lock",
        "runtime/java-charset/README.md",
        "src/java_text.rs",
    ]
    .map(str::to_owned)
    .into_iter()
    .collect();
    for folder in ["src", "data", "tests"] {
        collect_files(root, &core.join(folder), &mut expected);
    }
    let mut actual = BTreeSet::new();
    for asset in bundle.files() {
        assert!(
            Path::new(asset.relative_path())
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        );
        assert!(
            actual.insert(asset.relative_path().to_owned()),
            "duplicate asset"
        );
        assert_eq!(
            asset.bytes(),
            fs::read(root.join(asset.relative_path())).unwrap(),
            "{}",
            asset.relative_path()
        );
    }
    assert_eq!(actual, expected);
    assert_eq!(RuntimeBundle::from_name("java-charset"), Some(bundle));
    assert_eq!(RuntimeBundle::from_name("missing"), None);
}

#[test]
fn copied_producer_exports_a_relocatable_charset_package_and_refuses_mixed_assets() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = std::env::temp_dir().join(format!("java2rust-runtime-bundle-{unique}"));
    fs::create_dir(&base).unwrap();
    let producer = base.join("frozen-producer");
    fs::copy(env!("CARGO_BIN_EXE_new-java2rust"), &producer).unwrap();
    let first = base.join("first");
    fs::create_dir(&first).unwrap();
    let exported = first.join("vendor");
    let output = Command::new(&producer)
        .args(["emit-runtime-assets", "java-charset"])
        .arg(&exported)
        .current_dir(&base)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .filter(|line| line.starts_with("asset\t"))
            .count(),
        RuntimeBundle::JavaCharset.files().len()
    );
    for asset in RuntimeBundle::JavaCharset.files() {
        assert_eq!(
            asset.bytes(),
            fs::read(exported.join(asset.relative_path())).unwrap()
        );
    }
    let marker = exported.join("runtime/java-charset/data/registry.tsv");
    fs::write(&marker, b"other producer's registry").unwrap();
    let refused = Command::new(&producer)
        .args(["emit-runtime-assets", "java-charset"])
        .arg(&exported)
        .current_dir(&base)
        .output()
        .unwrap();
    assert!(!refused.status.success());
    assert_eq!(fs::read(&marker).unwrap(), b"other producer's registry");
    // Restore from the actual embedded asset, then move the complete consumer.
    let registry = RuntimeBundle::JavaCharset
        .files()
        .iter()
        .find(|asset| asset.relative_path() == "runtime/java-charset/data/registry.tsv")
        .unwrap();
    fs::write(marker, registry.bytes()).unwrap();
    fs::create_dir(first.join("src")).unwrap();
    fs::write(
        first.join("Cargo.toml"),
        r#"[package]
name = "relocated-charset-consumer"
version = "0.0.0"
edition = "2024"
[dependencies]
java-charset-runtime = { path = "vendor/runtime/java-charset" }
"#,
    )
    .unwrap();
    fs::write(
        first.join("src/main.rs"),
        r#"
use java_charset_runtime::{all, lookup, CodecError};
fn main() {
    assert_eq!(all().len(), 173);
    assert!(all().all(|cs| cs.has_snapshot_codec()));
    assert_eq!(all().map(|cs| cs.aliases().len()).sum::<usize>(), 790);
    assert_eq!(lookup("cp1252").unwrap().encode(&[0x20ac,0xd800]).unwrap(), [128,63]);
    assert_eq!(lookup("UTF-16BE").unwrap().encode(&[0xd800]).unwrap(), [255,253]);
    assert_eq!(lookup("ISO-2022-JP").unwrap().encode(&[0x3042]).unwrap(), b"\x1b$B$\x22\x1b(B");
    let auto = lookup("x-JISAutoDetect").unwrap();
    assert_eq!(auto.decode(&[0xa4,0xa2,0xa4,0xa4]).unwrap(), [0x3042,0x3044]);
    assert_eq!(auto.encode(&[]), Err(CodecError::NoEncoder("x-JISAutoDetect")));
}
"#,
    )
    .unwrap();
    let relocated = base.join("relocated");
    fs::rename(first, &relocated).unwrap();
    let output = Command::new(env!("CARGO"))
        .args(["run", "--offline", "--quiet"])
        .current_dir(&relocated)
        .env("CARGO_TARGET_DIR", base.join("target"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\nfixture: {}",
        String::from_utf8_lossy(&output.stderr),
        base.display()
    );
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn asset_cache_retains_producer_authority_on_resume_and_rejects_tree_changes() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = std::env::temp_dir().join(format!("java2rust asset cache {unique}"));
    fs::create_dir(&base).unwrap();
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/focused-provenance.sh");
    let output = Command::new("bash").arg("-c").arg(r#"
set -euo pipefail
source "$1"
focused_record_translation_producer "$2" "$3/producer.tsv" debug test
focused_load_translation_producer "$3/producer.tsv"
first="$(focused_prepare_runtime_assets "$2" "$translation_producer_sha256" java-charset "$3/cache")"
resume="$(focused_prepare_runtime_assets "$3/missing-producer" "$translation_producer_sha256" java-charset "$3/cache")"
[[ "$first" == "$resume" ]]
if focused_prepare_runtime_assets "$2" "$translation_producer_sha256" other-kind "$3/cache"; then exit 1; fi
if focused_prepare_runtime_assets "$2" "$(printf '%064d' 0)" java-charset "$3/cache"; then exit 1; fi
cp "$first/runtime/java-charset/data/registry.tsv" "$3/registry.original"
printf 'changed' > "$first/runtime/java-charset/data/registry.tsv"
if focused_prepare_runtime_assets "$2" "$translation_producer_sha256" java-charset "$3/cache"; then exit 1; fi
cp "$3/registry.original" "$first/runtime/java-charset/data/registry.tsv"
rm "$first/runtime/java-charset/data/registry.tsv"
if focused_prepare_runtime_assets "$2" "$translation_producer_sha256" java-charset "$3/cache"; then exit 1; fi
cp "$3/registry.original" "$first/runtime/java-charset/data/registry.tsv"
printf 'extra' > "$first/unrecorded"
if focused_prepare_runtime_assets "$2" "$translation_producer_sha256" java-charset "$3/cache"; then exit 1; fi
rm "$first/unrecorded"
focused_prepare_runtime_assets "$3/missing-producer" "$translation_producer_sha256" java-charset "$3/cache" > /dev/null
focused_prepare_runtime_assets "$3/missing-producer" "$translation_producer_sha256" java-charset "$3/cache" --copy-to "$3/assembled" > /dev/null
cmp "$3/registry.original" "$3/assembled/runtime/java-charset/data/registry.tsv"
focused_prepare_runtime_assets "$3/missing-producer" "$translation_producer_sha256" java-charset "$3/cache" --copy-to "$3/assembled" > /dev/null
printf 'mixed' > "$3/assembled/runtime/java-charset/data/registry.tsv"
if focused_prepare_runtime_assets "$2" "$translation_producer_sha256" java-charset "$3/cache" --copy-to "$3/assembled"; then exit 1; fi
"#).arg("asset-cache-test").arg(helper).arg(env!("CARGO_BIN_EXE_new-java2rust")).arg(&base).output().unwrap();
    assert!(
        output.status.success(),
        "{}\nfixture: {}",
        String::from_utf8_lossy(&output.stderr),
        base.display()
    );
    fs::remove_dir_all(base).unwrap();
}
