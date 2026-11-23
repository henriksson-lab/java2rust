use java_date_runtime::{DateData, DecodeError, SymbolKind, ZoneField};

fn text(units: &[u16]) -> String { String::from_utf16(units).unwrap() }

#[test]
fn complete_inventory_retains_calendar_numeric_and_locale_identity_profiles() {
    let data = DateData::bundled();
    assert_eq!(data.locales().len(), 1034);
    assert_eq!(data.zone_table_count(), 202);
    assert_eq!(data.zone_row_count(), 74178);
    let us = data.exact_locale("en-US").unwrap();
    assert_eq!(us.calendar_kind(), "gregory");
    assert_eq!(us.zero_digit(), b'0' as u16);
    assert_eq!(text(us.symbol(SymbolKind::Months, 0).unwrap()), "January");
    assert_eq!(text(data.exact_locale("fr-FR").unwrap().symbol(SymbolKind::Months, 0).unwrap()), "janvier");
    assert_eq!(data.exact_locale("ar-EG").unwrap().zero_digit(), 0x0660);
    assert_eq!(data.exact_locale("th-TH").unwrap().calendar_kind(), "buddhist");
    let calendars: std::collections::BTreeSet<_> = data.locales().map(|profile| profile.calendar_kind()).collect();
    assert_eq!(calendars.into_iter().collect::<Vec<_>>(), ["buddhist", "gregory", "japanese"]);
    assert!(data.exact_locale("nn-NO").is_none());
    for key in ["no_NO_NY", "nn_NO"] {
        assert_eq!(data.exact_java_locale_key(key).unwrap().tag(), "nn-NO");
    }
    assert!(data.exact_locale("zz-ZZ").is_none());
    assert!(data.exact_locale("en-US-u-ca-japanese").is_none());
    assert!(data.exact_locale("EN-us").is_none());
    assert_eq!(data.exact_java_locale_key("").unwrap().tag(), "und");
}

#[test]
fn ambiguous_zone_names_retain_original_locale_order_and_all_columns() {
    let data = DateData::bundled();
    let us = data.exact_locale("en-US").unwrap();
    assert_eq!(us.zone_rows().len(), 600);
    let cst = |tag| data.exact_locale(tag).unwrap().zone_rows().filter(|row| {
        (1..=4).any(|index| text(row.fields().nth(index).unwrap()) == "CST")
    }).map(|row| text(row.field(ZoneField::Id))).collect::<Vec<_>>();
    let us_cst = cst("en-US");
    assert_eq!(us_cst.len(), 47);
    assert_eq!(&us_cst[..8], ["America/Chicago", "Asia/Shanghai", "CST", "CTT", "CST6CDT", "Asia/Macau", "Asia/Harbin", "Asia/Taipei"]);
    assert_eq!(cst("en-GB").len(), 11);
    for profile in data.locales() {
        for row in profile.zone_rows() {
            assert_eq!(row.fields().len(), 7);
            assert!(!row.field(ZoneField::Id).is_empty());
        }
        assert_eq!(profile.symbols(SymbolKind::Weekdays).len(), 8);
        assert_eq!(profile.symbol(SymbolKind::Weekdays, 0), Some([].as_slice()));
    }
}

fn integer(bytes: &mut Vec<u8>, value: u32) { bytes.extend(value.to_be_bytes()); }
fn tiny_dataset() -> Vec<u8> {
    let mut bytes = b"JDATE001".to_vec();
    let strings: &[&[u16]] = &[&[b'x' as u16], &[b'X' as u16], &[b'g' as u16], &[0xd800], &[b'Z' as u16]];
    integer(&mut bytes, strings.len() as u32);
    for units in strings {
        integer(&mut bytes, units.len() as u32);
        for unit in *units { bytes.extend(unit.to_be_bytes()); }
    }
    integer(&mut bytes, 1); // rows
    for index in [4, 3, 3, 3, 3, 3, 3] { integer(&mut bytes, index); }
    integer(&mut bytes, 1); // tables
    integer(&mut bytes, 1);
    integer(&mut bytes, 0);
    integer(&mut bytes, 1); // locales
    integer(&mut bytes, 0); // tag
    integer(&mut bytes, 1); // original key
    integer(&mut bytes, 2); // calendar
    bytes.extend(48u16.to_be_bytes());
    for _ in 0..6 { integer(&mut bytes, 1); integer(&mut bytes, 3); }
    integer(&mut bytes, 0);
    bytes
}

#[test]
fn indexed_decoder_preserves_utf16_without_repairing_surrogates() {
    let data = DateData::decode(&tiny_dataset()).unwrap();
    let profile = data.exact_locale("x").unwrap();
    assert_eq!(profile.symbol(SymbolKind::Months, 0), Some([0xd800].as_slice()));
    assert_eq!(profile.zone_rows().next().unwrap().field(ZoneField::StandardLong), [0xd800]);
}

#[test]
fn malformed_lengths_indices_and_trailing_data_fail_without_allocating_from_unchecked_counts() {
    let bytes = tiny_dataset();
    for length in [0, 7, 8, 9, 13, bytes.len() - 1] {
        assert!(DateData::decode(&bytes[..length]).is_err());
    }
    let mut huge = bytes.clone();
    huge[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(matches!(DateData::decode(&huge), Err(DecodeError::Truncated)));
    let mut bad_index = bytes.clone();
    // Header + string count + five one-unit strings + row count.
    bad_index[46..50].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(matches!(DateData::decode(&bad_index), Err(DecodeError::InvalidIndex)));
    let mut trailing = bytes;
    trailing.push(0);
    assert!(matches!(DateData::decode(&trailing), Err(DecodeError::TrailingBytes)));
}
