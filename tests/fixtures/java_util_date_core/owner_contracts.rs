#[path = "../../../src/java_hybrid_calendar.rs"]
mod calendar;
mod date {
    use super::calendar::{java_hybrid_calendar_fields_from_epoch_millis, java_calendar_weekday_from_epoch_millis};
    include!("../../../src/java_util_date.rs");
}
use date::{JavaUtilDate, JavaUtilDateTextEnvironment, JavaUtilDateZoneText};
use std::cell::Cell;

struct Zone {
    offset: i32,
    name: Vec<u16>,
    calls: Cell<usize>,
}
impl JavaUtilDateTextEnvironment for Zone {
    type Error = &'static str;
    fn date_text_zone(&self, _millis: i64) -> Result<JavaUtilDateZoneText, Self::Error> {
        self.calls.set(self.calls.get() + 1);
        Ok(JavaUtilDateZoneText { offset_millis: self.offset, short_name_utf16: self.name.clone() })
    }
}
fn units(value: &str) -> Vec<u16> { value.encode_utf16().collect() }
fn hex_units(value: &str) -> Vec<u16> {
    value.split(',').map(|unit| u16::from_str_radix(unit, 16).unwrap()).collect()
}

#[test]
fn forty_original_date_text_and_hash_rows_include_bce_cutover_and_extremes() {
    let mut count = 0;
    for line in include_str!("expected.stdout").lines() {
        let row: Vec<_> = line.split('|').collect();
        if row.len() != 6 { continue; }
        let millis = row[1].parse().unwrap();
        let zone = Zone { offset: row[2].parse().unwrap(), name: hex_units(row[3]), calls: Cell::new(0) };
        let value = JavaUtilDate::new(millis);
        assert_eq!(value.to_string_utf16_with_zone(&zone).unwrap(), hex_units(row[4]), "{line}");
        assert_eq!(value.java_object_hash_code(), row[5].parse::<i32>().unwrap(), "{line}");
        assert_eq!(zone.calls.get(), 1);
        count += 1;
    }
    assert_eq!(count, 40);
}

#[test]
fn retained_reference_and_java_clone_have_distinct_mutation_contracts() {
    let value = JavaUtilDate::new(0);
    let alias = value.clone();
    let original = value.java_original_reference();
    let separate = JavaUtilDate::new(0);
    let java_clone = value.java_clone();
    assert!(value.same_reference(&alias));
    assert_eq!(value.java_reference_identity(), original.java_reference_identity());
    assert!(!value.same_reference(&separate));
    assert!(!value.same_reference(&java_clone));
    assert!(value.java_object_equals(Some(&separate)));
    assert!(value.java_object_equals(Some(&java_clone)));
    assert!(!value.java_object_equals(None));
    alias.set_time(1234);
    assert_eq!(value.get_time(), 1234);
    assert_eq!(original.get_time(), 1234);
    assert_eq!(separate.get_time(), 0);
    assert_eq!(java_clone.get_time(), 0);
    assert!(!value.java_object_equals(Some(&separate)));
    assert!(value.java_object_equals(Some(&alias)));
}

#[test]
fn each_text_call_uses_current_zone_and_returns_fresh_units() {
    struct Current { ny: Cell<bool> }
    impl JavaUtilDateTextEnvironment for Current {
        type Error = ();
        fn date_text_zone(&self, millis: i64) -> Result<JavaUtilDateZoneText, ()> {
            assert_eq!(millis, 0);
            Ok(if self.ny.get() { JavaUtilDateZoneText { offset_millis: -18_000_000, short_name_utf16: units("EST") } }
                else { JavaUtilDateZoneText { offset_millis: 0, short_name_utf16: units("UTC") } })
        }
    }
    let environment = Current { ny: Cell::new(false) };
    let value = JavaUtilDate::new(0);
    let first = value.to_string_utf16_with_zone(&environment).unwrap();
    let second = value.to_string_utf16_with_zone(&environment).unwrap();
    assert_eq!(first, units("Thu Jan 01 00:00:00 UTC 1970"));
    assert_eq!(first, second);
    assert_ne!(first.as_ptr(), second.as_ptr());
    environment.ny.set(true);
    assert_eq!(value.to_string_utf16_with_zone(&environment).unwrap(), units("Wed Dec 31 19:00:00 EST 1969"));
    assert_eq!(value.get_time(), 0);
}

#[test]
fn injected_leaf_is_once_only_unlocked_lossless_and_propagates_failure() {
    struct Reenter { value: JavaUtilDate, fail: Cell<bool>, calls: Cell<usize> }
    impl JavaUtilDateTextEnvironment for Reenter {
        type Error = &'static str;
        fn date_text_zone(&self, snapshot: i64) -> Result<JavaUtilDateZoneText, Self::Error> {
            self.calls.set(self.calls.get() + 1);
            assert_eq!(self.value.get_time(), snapshot);
            self.value.set_time(snapshot + 1000);
            if self.fail.get() { return Err("unsupported current timezone"); }
            Ok(JavaUtilDateZoneText { offset_millis: 0, short_name_utf16: vec![0xd800, 0x0058, 0xdc00] })
        }
    }
    let value = JavaUtilDate::new(0);
    let environment = Reenter { value: value.clone(), fail: Cell::new(false), calls: Cell::new(0) };
    let mut expected = units("Thu Jan 01 00:00:00 ");
    expected.extend([0xd800, 0x0058, 0xdc00]);
    expected.extend(units(" 1970"));
    assert_eq!(value.to_string_utf16_with_zone(&environment).unwrap(), expected);
    assert_eq!(value.get_time(), 1000);
    assert_eq!(environment.calls.get(), 1);
    environment.fail.set(true);
    assert_eq!(value.to_string_utf16_with_zone(&environment), Err("unsupported current timezone"));
    assert_eq!(value.get_time(), 2000);
    assert_eq!(environment.calls.get(), 2);
}

#[test]
fn native_retained_header_supports_threads_without_holding_a_protocol_lock() {
    let value = JavaUtilDate::new(7);
    let alias = value.clone();
    std::thread::spawn(move || alias.set_time(42)).join().unwrap();
    assert_eq!(value.get_time(), 42);
}
