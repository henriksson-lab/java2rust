#[path = "../../../src/java_fixed_date_context.rs"] mod context;
#[path = "../../../src/java_hybrid_calendar.rs"] mod calendar;
use java_date_runtime::{DateData, LocaleProfile, ZoneField};
use java_date_runtime::legacy_zone::LegacyZoneData;
use context::*;

fn units(value: &str) -> Vec<u16> { value.encode_utf16().collect() }
fn hex(value: &str) -> Vec<u16> { value.split(',').map(|s|u16::from_str_radix(s,16).unwrap()).collect() }
// Every name in these independent en-US originals is ASCII. This test leaf
// grants no general Unicode/JDK case or digit capability to the parser.
fn same(left: &[u16], right: &[u16]) -> bool {
    fn lower(unit: u16) -> u16 { if (65..=90).contains(&unit) { unit + 32 } else { unit } }
    left.len()==right.len() && left.iter().zip(right).all(|(&a,&b)|lower(a)==lower(b))
}
struct Selection { captured: String, live_calls: usize, matched: Result<(usize,JavaFixedDateZone),usize> }
fn select(input:&[u16],captured:&str,live:&str)->Selection {
    let symbols=DateData::bundled().exact_java_locale_key("en_US").unwrap();
    let mut captured=captured.to_string();let mut live_calls=0;
    let matched=java_fixed_date_match_zone(input,20,symbols,&mut captured,
        ||{live_calls+=1;Ok::<_,&'static str>(live.into())},same).unwrap();
    Selection{captured,live_calls,matched}
}

#[test]
fn twenty_eight_independent_original_prefix_failure_priority_and_mutation_rows() {
    let mut count=0;
    for line in include_str!("expected.stdout").lines() {
        let row:Vec<_>=line.split('|').collect();
        let input=hex(row[2]);let caps=select(&input,row[0],row[1]);
        if row[3]=="null" {
            let original_error=row[5].parse::<usize>().unwrap();
            match caps.matched {
                Err(error)=>assert_eq!(error,original_error,"{line}"),
                Ok((end,_))=>{
                    // Original full-parse failures AFTER a successful named zone:
                    // x instead of the required literal, or x as the year.
                    let error=if input.get(end)==Some(&32) {end+1}else{end};
                    assert_eq!(error,original_error,"{line}");
                }
            }
            assert_eq!(row[4],"0");
        } else {
            let(end,zone)=caps.matched.unwrap_or_else(|_|panic!("{line}"));
            assert_eq!(zone.epoch_from_wall(0),row[3].parse::<i64>().unwrap(),"{line}");
            assert_eq!(end+5,row[4].parse::<usize>().unwrap(),"{line}");
            assert_eq!(row[5],"-1");
        }
        assert_eq!(caps.captured,row[6],"calendar zone mutation: {line}");
        if input[20]==43 || input[20]==45 || same(&input[20..23],&units("GMT")) {
            assert_eq!(caps.live_calls,0,"numeric GMT/RFC must not read live defaults");
        }
        if row[0]=="America/Chicago" { assert_eq!(caps.live_calls,0); }
        count+=1;
    }
    assert_eq!(count,28);
}

#[test]
fn seventeen_previous_original_named_overrides_compose_with_legacy_wall_rules() {
    let mut count=0;
    for line in include_str!("../legacy_zone/expected.stdout").lines() {
        let row:Vec<_>=line.split('|').collect();
        if row[0]!="parse" { continue; }
        let input=units(row[2]);let selected=select(&input,row[1],"UTC");
        let(end,zone)=selected.matched.unwrap_or_else(|_|panic!("{line}"));
        // Fixed original records, not an alternative Java scanner: materialize
        // their explicit wall fields solely to exercise zone composition.
        let tokens:Vec<_>=row[2].split(' ').collect();
        let month=match tokens[1]{"Jan"=>1,"Mar"=>3,"Jul"=>7,"Nov"=>11,_=>panic!("unexpected original month")};
        let time:Vec<i32>=tokens[3].split(':').map(|x|x.parse().unwrap()).collect();
        let wall=calendar::java_hybrid_calendar_epoch_millis(calendar::JavaHybridCalendarFields{
            year:tokens[5].parse().unwrap(),month,day:tokens[2].parse().unwrap(),hour:time[0],minute:time[1],second:time[2],millisecond:0},0);
        assert_eq!(zone.epoch_from_wall(wall),row[3].parse::<i64>().unwrap(),"{line}");
        assert_eq!(end+5,input.len());
        count+=1;
    }
    assert_eq!(count,17);
}

#[test]
fn every_original_zone_row_has_exact_rules_and_nonempty_matching_names() {
    let data=DateData::bundled();let rules=LegacyZoneData::bundled();
    let mut ids=std::collections::BTreeSet::new();let mut rows=0;
    for locale in data.locales() {
        for row in locale.zone_rows() {
            let id=String::from_utf16(row.field(ZoneField::Id)).unwrap();
            assert!(rules.exact_zone(&id).is_some(),"{}: {id}",locale.java_locale_key());
            ids.insert(id);
            for field in [ZoneField::StandardLong,ZoneField::StandardShort,ZoneField::DaylightLong,ZoneField::DaylightShort] {
                assert!(!row.field(field).is_empty(),"empty match token");
            }
            rows+=1;
        }
    }
    assert_eq!(ids.len(),600);assert!(rows>600_000);
}

#[test]
fn default_lookup_configuration_failure_is_not_a_parse_error_and_does_not_mutate_id() {
    let symbols=DateData::bundled().exact_java_locale_key("en_US").unwrap();
    let mut id="UTC".to_string();
    let result=java_fixed_date_match_zone(&units("CST"),0,symbols,&mut id,||Err::<String,_>("default unavailable"),same);
    assert!(matches!(result,Err(JavaFixedDateZoneError::Configuration("default unavailable"))));
    assert_eq!(id,"UTC");
}
