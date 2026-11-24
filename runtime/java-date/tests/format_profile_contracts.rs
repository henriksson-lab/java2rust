// Also compiles directly with rustc --test; this is the actual producer decoder.
#[path = "../src/format_profile.rs"]
mod format_profile;
use format_profile::{AmbiguousLocaleTag, DecodeError, FormatProfileData};

fn units(text: &str) -> Vec<u16> { text.encode_utf16().collect() }

#[test]
fn exact_original_inventory_and_effective_sdf_flags() {
    let data = FormatProfileData::bundled();
    assert_eq!(data.profiles().len(), 1034);
    assert!(std::ptr::eq(data, FormatProfileData::bundled()));
    for profile in data.profiles() {
        assert!(profile.parse_integer_only);
        assert!(!profile.grouping_used);
        assert_eq!(profile.number_class, units("java.text.DecimalFormat"));
        assert!(std::ptr::eq(profile, data.by_java_key(&profile.java_locale_key).unwrap()));
    }
    assert!(data.by_java_key(&units("missing_LOCALE")).is_none());
    assert!(data.by_language_tag(&units("en-US-u-ca-japanese")).unwrap().is_none());
}

#[test]
fn original_arabic_affix_and_japanese_year_map_are_distinct_metadata() {
    let data = FormatProfileData::bundled();
    let arabic = data.by_java_key(&units("ar_EG")).unwrap();
    assert_eq!(arabic.negative_prefix, [0x061c, 0x002d]);
    assert_eq!(arabic.exponent_separator, units("اس"));
    assert_eq!(arabic.minus_sign, 0x002d);
    assert!(arabic.negative_suffix.is_empty());
    assert!(arabic.positive_prefix.is_empty());
    assert!(arabic.positive_suffix.is_empty());
    let english = data.by_java_key(&units("en_US")).unwrap();
    assert_eq!(english.negative_prefix, [0x002d]);
    assert_eq!(english.exponent_separator, units("E"));
    assert_eq!(english.nan, units("NaN"));
    assert_eq!(english.infinity, [0x221e]);
    assert_eq!(english.calendar_kind, units("gregory"));
    assert!(english.year_long_names.is_none());
    let japanese = data.by_java_key(&units("ja_JP_JP_#u-ca-japanese")).unwrap();
    assert_eq!(japanese.calendar_kind, units("japanese"));
    assert_eq!(japanese.year_long_names.as_ref().unwrap(), &[(vec![0x5143], 1)]);
    assert_eq!(data.profiles().iter().filter(|profile| profile.year_long_names.is_some()).count(), 1);
    assert!(data.by_language_tag(&units("ja-JP-u-ca-japanese")).unwrap().is_none());
    assert_eq!(data.by_java_key(&units("th_TH")).unwrap().calendar_kind, units("buddhist"));
}

#[test]
fn era_rows_preserve_selection_inputs_without_a_current_era_policy() {
    let eras = FormatProfileData::bundled().japanese_eras();
    assert_eq!(eras.len(), 5);
    assert_eq!(eras[0].index, 1);
    assert_eq!(eras[0].name, units("Meiji"));
    assert_eq!(eras[0].since_date, [1868, 1, 1, 0, 0, 0, 0]);
    assert_eq!(eras[0].since_millis, -3_218_832_000_000);
    assert_eq!(eras[4].index, 5);
    assert_eq!(eras[4].name, units("Reiwa"));
    assert_eq!(eras[4].abbreviation, units("R"));
    assert_eq!(eras[4].since_date, [2019, 5, 1, 0, 0, 0, 0]);
    assert_eq!(eras[4].since_millis, 1_556_668_800_000);
    assert!(eras.iter().all(|era| era.local_time));
    assert!(eras.windows(2).all(|pair| pair[0].since_millis < pair[1].since_millis));
}

fn integer(bytes: &mut Vec<u8>, value: i32) { bytes.extend(value.to_be_bytes()); }
fn text(bytes: &mut Vec<u8>, value: &[u16]) {
    integer(bytes, value.len() as i32);
    for unit in value { bytes.extend(unit.to_be_bytes()); }
}
fn fixture(rows: &[(&str, &str)], names: Option<&[(Vec<u16>, i32)]>, flag: u8) -> Vec<u8> {
    let mut bytes = b"FPF2".to_vec();
    integer(&mut bytes, rows.len() as i32);
    for (tag, key) in rows {
        for value in [tag, key, "gregory", "Calendar", "Number"] { text(&mut bytes, &units(value)); }
        bytes.extend([flag, 0]);
        // Malformed UTF16 is valid Java metadata, not an invalid scalar String.
        text(&mut bytes, &[0xd800, 0x0061, 0xdc00]);
        for _ in 0..3 { text(&mut bytes, &[]); }
        for value in ["E", "NaN", "∞"] { text(&mut bytes, &units(value)); }
        bytes.extend(0x002d_u16.to_be_bytes());
        integer(&mut bytes, names.map_or(-1, |names| names.len() as i32));
        for (name, year) in names.unwrap_or(&[]) { text(&mut bytes, name); integer(&mut bytes, *year); }
    }
    integer(&mut bytes, 0);
    bytes
}

#[test]
fn utf16_and_nullable_maps_roundtrip_without_scalar_conversion() {
    let names = [(vec![0xdc00], -3)];
    let bytes = fixture(&[("x", "x")], Some(&names), 1);
    let data = FormatProfileData::decode(&bytes).unwrap();
    let profile = data.by_java_key(&units("x")).unwrap();
    assert_eq!(profile.positive_prefix, [0xd800, 0x0061, 0xdc00]);
    assert_eq!(profile.year_long_names.as_ref().unwrap(), &names);
    let null = FormatProfileData::decode(&fixture(&[("x", "x")], None, 1)).unwrap();
    assert!(null.profiles()[0].year_long_names.is_none());
    let empty = FormatProfileData::decode(&fixture(&[("x", "x")], Some(&[]), 1)).unwrap();
    assert_eq!(empty.profiles()[0].year_long_names, Some(vec![]));
}

#[test]
fn ambiguous_tags_and_repeated_java_keys_are_not_guessed() {
    let data = FormatProfileData::decode(&fixture(&[("x", "a"), ("x", "b")], None, 1)).unwrap();
    assert_eq!(data.by_language_tag(&units("x")).unwrap_err(), AmbiguousLocaleTag);
    assert!(data.by_java_key(&units("a")).is_some());
    assert_eq!(FormatProfileData::decode(&fixture(&[("a", "x"), ("b", "x")], None, 1)).unwrap_err(), DecodeError::DuplicateLocaleKey);
    assert_eq!(FormatProfileData::decode(&fixture(&[("b", "b"), ("a", "a")], None, 1)).unwrap_err(), DecodeError::LocaleOrder);
}

#[test]
fn malformed_data_fails_closed_before_excessive_allocation() {
    let bytes = fixture(&[("x", "x")], None, 1);
    for end in 0..bytes.len() { assert!(FormatProfileData::decode(&bytes[..end]).is_err()); }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(FormatProfileData::decode(&trailing).unwrap_err(), DecodeError::TrailingBytes);
    let mut huge = bytes.clone();
    huge[4..8].copy_from_slice(&i32::MAX.to_be_bytes());
    assert_eq!(FormatProfileData::decode(&huge).unwrap_err(), DecodeError::Truncated);
    huge[4..8].copy_from_slice(&(-2_i32).to_be_bytes());
    assert_eq!(FormatProfileData::decode(&huge).unwrap_err(), DecodeError::InvalidCount);
    assert_eq!(FormatProfileData::decode(&fixture(&[("x", "x")], None, 2)).unwrap_err(), DecodeError::InvalidBoolean);
    let names = [(units("z"), 1), (units("a"), 2)];
    assert_eq!(FormatProfileData::decode(&fixture(&[("x", "x")], Some(&names), 1)).unwrap_err(), DecodeError::YearNameOrder);
}
