//! Expectations are original pinned JDK19 queries, not engine-generated values.
//! See tests/fixtures/legacy_zone and original-boundaries-r1 receipt; mutable
//! rawOffsetDiff diagnostics are deliberately excluded from immutable acceptance.
use java_date_runtime::legacy_zone::{LegacyZoneData, LegacyZoneDecodeError, OffsetMode, ZoneOffsets};

fn mode(value: u8) -> OffsetMode { match value { 0 => OffsetMode::Utc, 1 => OffsetMode::Standard, 2 => OffsetMode::Wall, _ => unreachable!() } }

#[test]
fn exact_ids_aliases_and_fixed_profiles_do_not_invent_utc_fallback() {
    let data = LegacyZoneData::bundled();
    assert_eq!(data.tzdb_version(), "2022f");
    assert_eq!((data.zone_count(), data.alias_count()), (630, 266));
    assert_eq!(data.exact_alias("US/Eastern"), Some("America/New_York"));
    assert_eq!(data.exact_alias("PRC"), Some("Asia/Shanghai"));
    assert_eq!(data.exact_alias("CST"), Some("America/Chicago"));
    assert_eq!(data.exact_alias("EST"), None);
    assert!(data.exact_zone("unknown/zone").is_none());
    assert!(data.exact_zone("america/new_york").is_none());
    let est = data.exact_zone("EST").unwrap();
    assert_eq!(est.id(), "EST");
    assert_eq!(est.dst_savings(), 0);
    assert_eq!(est.raw_offset(), -18_000_000);
    for t in [i64::MIN, 0, i64::MAX] {
        for m in [OffsetMode::Utc, OffsetMode::Standard, OffsetMode::Wall] {
            assert_eq!(est.offsets(t, m), ZoneOffsets { raw: -18_000_000, dst: 0 });
        }
    }
}

#[test]
fn original_jdk_first_last_and_2100_rule_boundaries_all_modes() {
    // 816 immutable observations: signed first/last table boundaries, exact
    // transition ±1ms, all eight exported tail-rule/time-mode combinations,
    // northern/southern seasons and Lord Howe half-hour daylight savings.
    let data = LegacyZoneData::bundled();
    let mut checked = 0;
    let mut diagnostics = 0;
    for line in include_str!("fixtures/legacy_zone_boundaries/expected.tsv").lines() {
        let c: Vec<_> = line.split('\t').collect();
        assert_eq!(c.len(), 8);
        assert_eq!(c[0], "query");
        if c[1] == "mutated-rawdiff-diagnostic" { diagnostics += 1; continue; }
        let zone = c[2]; let m = c[3].parse().unwrap(); let millis = c[4].parse().unwrap();
        let raw = c[5].parse().unwrap(); let dst = c[6].parse().unwrap();
        assert_eq!(data.exact_zone(zone).unwrap().offsets(millis, mode(m)), ZoneOffsets { raw, dst }, "{zone} mode={m} millis={millis}");
        checked += 1;
    }
    assert_eq!((checked, diagnostics), (816, 3));
}

#[test]
fn original_twenty_nine_offset_and_named_override_compositions() {
    let data = LegacyZoneData::bundled();
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(-5364662400000, OffsetMode::Utc), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(-5364662400000, OffsetMode::Wall), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(-5364662400000, OffsetMode::Standard), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(-2208988800000, OffsetMode::Utc), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(-2208988800000, OffsetMode::Wall), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(-2208988800000, OffsetMode::Standard), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(0, OffsetMode::Utc), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(0, OffsetMode::Wall), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(0, OffsetMode::Standard), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-5364662400000, OffsetMode::Utc), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-5364662400000, OffsetMode::Wall), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-5364662400000, OffsetMode::Standard), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-2208988800000, OffsetMode::Utc), ZoneOffsets { raw: 29143000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-2208988800000, OffsetMode::Wall), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-2208988800000, OffsetMode::Standard), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(0, OffsetMode::Utc), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(0, OffsetMode::Wall), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(0, OffsetMode::Standard), ZoneOffsets { raw: 28800000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-2208902400000, OffsetMode::Utc), ZoneOffsets { raw: 29143000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-2208902400000, OffsetMode::Wall), ZoneOffsets { raw: 29143000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(-2208902400000, OffsetMode::Standard), ZoneOffsets { raw: 29143000, dst: 0 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(583718400000, OffsetMode::Utc), ZoneOffsets { raw: 28800000, dst: 3600000 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(583718400000, OffsetMode::Wall), ZoneOffsets { raw: 28800000, dst: 3600000 });
    assert_eq!(data.exact_zone("Asia/Shanghai").unwrap().offsets(583718400000, OffsetMode::Standard), ZoneOffsets { raw: 28800000, dst: 3600000 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(1615689000000, OffsetMode::Utc), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(1615689000000, OffsetMode::Wall), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(1615689000000, OffsetMode::Standard), ZoneOffsets { raw: -18000000, dst: 3600000 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(1636248600000, OffsetMode::Utc), ZoneOffsets { raw: -18000000, dst: 3600000 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(1636248600000, OffsetMode::Wall), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(1636248600000, OffsetMode::Standard), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(4102444800000, OffsetMode::Utc), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(4102444800000, OffsetMode::Wall), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(4102444800000, OffsetMode::Standard), ZoneOffsets { raw: -18000000, dst: 0 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(4118083200000, OffsetMode::Utc), ZoneOffsets { raw: -18000000, dst: 3600000 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(4118083200000, OffsetMode::Wall), ZoneOffsets { raw: -18000000, dst: 3600000 });
    assert_eq!(data.exact_zone("America/New_York").unwrap().offsets(4118083200000, OffsetMode::Standard), ZoneOffsets { raw: -18000000, dst: 3600000 });
    // Offset-field composition observed in the original SDF queries. This
    // verifies zone data plus optional explicit DST fields, not a Rust parser.
    let parsed: &[(&str, i64, Option<i32>, Option<i32>, i64)] = &[
        ("America/New_York", -5364662400000, None, Some(0), -5364644400000),
        ("America/New_York", -2208988800000, None, Some(0), -2208970800000),
        ("America/New_York", 1609459200000, None, Some(0), 1609477200000),
        ("America/New_York", -5364662400000, None, Some(3600000), -5364648000000),
        ("America/New_York", -2208988800000, None, Some(3600000), -2208974400000),
        ("America/New_York", 1609459200000, None, Some(3600000), 1609473600000),
        ("America/New_York", 1625356800000, None, Some(0), 1625374800000),
        ("America/New_York", 1625356800000, None, Some(3600000), 1625371200000),
        ("Asia/Shanghai", -2208988800000, None, Some(0), -2209017600000),
        ("Asia/Shanghai", -2208988800000, Some(28800000), Some(0), -2209017600000),
        ("Asia/Shanghai", -2208902400000, None, Some(0), -2208931543000),
        ("Asia/Shanghai", 583718400000, None, None, 583686000000),
        ("Asia/Shanghai", 583718400000, None, Some(0), 583689600000),
        ("America/New_York", 1615689000000, None, Some(0), 1615707000000),
        ("America/New_York", 1615689000000, None, Some(3600000), 1615703400000),
        ("America/New_York", 1636248600000, None, Some(0), 1636266600000),
        ("America/New_York", 1636248600000, None, Some(3600000), 1636263000000),
    ];
    assert_eq!(parsed.len(), 17);
    for &(id, wall, explicit_raw, explicit_dst, expected) in parsed {
        let inferred = data.exact_zone(id).unwrap().offsets(wall, OffsetMode::Wall);
        let result = wall - i64::from(explicit_raw.unwrap_or(inferred.raw)) - i64::from(explicit_dst.unwrap_or(inferred.dst));
        assert_eq!(result, expected, "{id} wall={wall}");
    }
}

#[test]
fn decoder_rejects_malformed_untrusted_inputs() {
    let bytes = include_bytes!("../data/legacy-zone-data.bin");
    for end in [0, 3, 4, 8, bytes.len() - 1] { assert!(LegacyZoneData::decode(&bytes[..end]).is_err(), "truncated at {end}"); }
    let mut bad = bytes.to_vec(); bad[0] ^= 1;
    assert!(matches!(LegacyZoneData::decode(&bad), Err(LegacyZoneDecodeError::Magic)));
    let mut bad = bytes.to_vec(); bad.push(0);
    assert!(matches!(LegacyZoneData::decode(&bad), Err(LegacyZoneDecodeError::TrailingBytes)));
    let mut bad = bytes.to_vec(); bad[4..8].copy_from_slice(&i32::MAX.to_be_bytes());
    assert!(LegacyZoneData::decode(&bad).is_err());
    let mut bad = bytes.to_vec(); bad[8] = 255;
    assert!(matches!(LegacyZoneData::decode(&bad), Err(LegacyZoneDecodeError::Text)));
}

#[test]
fn decoder_validates_indices_modes_flags_and_each_search_order() {
    mod probe {
        pub fn profile(transitions: &[i64], offsets: &[i32], tail: Option<&[i32]>, flag: u8) -> Vec<u8> {
            fn integer(b: &mut Vec<u8>, n: i32) { b.extend(n.to_be_bytes()); }
            fn text(b: &mut Vec<u8>, s: &str) { integer(b, s.len() as i32); b.extend(s.as_bytes()); }
            let mut b = b"JZL1".to_vec(); text(&mut b, "2022f"); integer(&mut b, 1); text(&mut b, "X");
            for n in [0, 0, 3_600_000, 0] { integer(&mut b, n); } b.push(flag);
            integer(&mut b, transitions.len() as i32); for t in transitions { b.extend(t.to_be_bytes()); }
            integer(&mut b, offsets.len() as i32); for &o in offsets { integer(&mut b, o); }
            if let Some(t) = tail { integer(&mut b, t.len() as i32); for &n in t { integer(&mut b, n); } }
            else { integer(&mut b, -1); }
            integer(&mut b, 0); b
        }
    }
    for bytes in [
        probe::profile(&[1], &[0], None, 0), // missing total index
        probe::profile(&[16], &[0], None, 0), // missing DST index
        probe::profile(&[0, 0], &[0], None, 0), // duplicate UTC key
        probe::profile(&[0, 4097], &[0, -2], None, 0), // ascending UTC, descending wall
        probe::profile(&[0], &[0], None, 2),
        probe::profile(&[0], &[0], Some(&[0; 9]), 0),
        probe::profile(&[0], &[0], Some(&[2, 8, -1, 7200000, 3, 10, 1, -1, 7200000, 0]), 0),
    ] { assert!(LegacyZoneData::decode(&bytes).is_err()); }
}
