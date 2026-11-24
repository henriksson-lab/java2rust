#![allow(dead_code)]
#[path = "../../../src/java_date_environment.rs"] mod java_date_environment;
#[path = "../../../src/java_fixed_date_context.rs"] mod java_fixed_date_context;
#[path = "../../../src/java_fixed_date_parser.rs"] mod java_fixed_date_parser;
#[path = "../../../src/java_hybrid_calendar.rs"] mod java_hybrid_calendar;
#[path = "../../../src/java_fixed_date_format.rs"] mod java_fixed_date_format;
mod date {
    use super::java_hybrid_calendar::{java_hybrid_calendar_fields_from_epoch_millis,java_calendar_weekday_from_epoch_millis};
    include!("../../../src/java_util_date.rs");
}
mod text {
    include!("../../../src/java_text.rs");
    include!("../../../src/java_casefold_table.rs");
    include!("../../../src/java_case_insensitive_order.rs");
    include!("../../../runtime/java-math/src/numeric_text.rs");
    pub fn same(left:&[u16],right:&[u16])->bool {
        let left=JavaUtf16::from_units(left.to_vec());let right=JavaUtf16::from_units(right.to_vec());
        left.units().len()==right.units().len() && java_case_insensitive_string_difference(&left,&right)==0
    }
}
use java_date_environment::*;
use java_fixed_date_format::*;
use java_fixed_date_parser::*;
use java_text_case_runtime::locale::Locale;
use java_date_runtime::{DateData,format_profile::FormatProfileData};
use std::sync::Arc;
fn units(value:&str)->Vec<u16>{value.encode_utf16().collect()}
fn hex(value:&str)->Vec<u16>{if value.is_empty(){vec![]}else{value.split(',').map(|x|u16::from_str_radix(x,16).unwrap()).collect()}}
struct Text;
impl JavaFixedDateTextLeaves for Text {
    fn decimal_digit(&self,unit:u16)->Option<u8>{text::java_numeric_decimal_digit(unit)}
    fn equals_ignore_case(&self,left:&[u16],right:&[u16])->bool{text::same(left,right)}
}
fn formatter(key:&str,zone:&str)->(Arc<JavaDateEnvironment>,JavaFixedDateFormatter){
    let(language,country,variant)=match key {
        "fr_FR"=>("fr","FR",""),"ar_EG"=>("ar","EG",""),"th_TH"=>("th","TH",""),
        "ja_JP_JP_#u-ca-japanese"=>("ja","JP","JP"),_=>("en","US",""),
    };
    let locale=Locale::from_legacy_parts(&units(language),&units(country),&units(variant),false);
    let environment=Arc::new(JavaDateEnvironment::from_boot_profile(JavaDateBootProfile{
        generic_locale:locale.clone(),format_locale:locale,timezone:JavaDateZoneSelection::exact_id(zone).unwrap()}));
    let snapshot=environment.capture_format_defaults().unwrap();
    // Explicit profile-resolution seam, not an available-key fallback policy.
    let symbols=DateData::bundled().exact_java_locale_key(key).unwrap();
    let number=FormatProfileData::bundled().by_java_key(&units(key)).unwrap();
    let calendar=match number.calendar_kind.as_slice(){
        [98,117,100,100,104,105,115,116]=>JavaFixedDateCalendar::Buddhist,
        [106,97,112,97,110,101,115,101]=>JavaFixedDateCalendar::Japanese{era_start_year:2019},
        _=>JavaFixedDateCalendar::Gregorian,
    };
    let formatter=JavaFixedDateFormatter::new_resolved(environment.clone(),snapshot,symbols,number,calendar);
    (environment,formatter)
}

#[test]
fn original_entry_and_calendar_records_flow_through_real_formatter_to_owned_date(){
    let mut count=0;let mut null=0;
    for line in include_str!("cases.tsv").lines(){
        let row:Vec<_>=line.split('\t').collect();
        if row[4]=="NULL"{null+=1;continue;}
        let zone=if row[0]=="entry"&&["explicitUTCwithNYdefault","englishwithFrenchdefault","french"].contains(&row[1]){"America/New_York"}else{"UTC"};
        let (_,formatter)=formatter(row[2],zone);
        let result=formatter.parse_millis(&hex(row[3]),&Text);
        if row[4]=="OK"{
            let(millis,consumed)=result.unwrap_or_else(|_|panic!("{line}"));
            assert_eq!(millis,row[7].parse::<i64>().unwrap(),"{line}");
            if row[5]!="-"{assert_eq!(consumed,row[5].parse::<usize>().unwrap(),"{line}");}
            let date=date::JavaUtilDate::new(millis);let alias=date.clone();let cloned=date.java_clone();
            assert_eq!(date.get_time(),millis);assert!(date.same_reference(&alias));assert!(!date.same_reference(&cloned));
            assert!(date.java_object_equals(Some(&cloned)));
        }else{
            assert!(matches!(result,Err(FixedDateParserError::Parse(FixedDateParseFailure{error_offset}))if error_offset==row[6].parse::<usize>().unwrap()),"{line}");
        }
        count+=1;
    }
    assert_eq!(count,102);assert_eq!(null,1);
}

#[test]
fn captured_live_default_and_retained_failed_name_selection_follow_original_priorities(){
    let(environment,formatter)=formatter("en_US","UTC");
    environment.set_timezone_selection(JavaDateZoneSelection::exact_id("Asia/Shanghai").unwrap());
    // Original UTCcaptured/Shanghai-live CST => Shanghai, including mutation
    // when the following year is invalid. Changing live default afterwards
    // must not replace that captured name priority.
    assert!(matches!(formatter.parse_millis(&units("Thu Jan 01 00:00:00 CST x"),&Text),Err(FixedDateParserError::Parse(FixedDateParseFailure{error_offset:24}))));
    environment.set_timezone_selection(JavaDateZoneSelection::exact_id("America/Chicago").unwrap());
    assert_eq!(formatter.parse_millis(&units("Thu Jan 01 00:00:00 CST 1970"),&Text).ok(),Some((-28_800_000,28)));
    assert_eq!(formatter.parse_millis(&units("Thu Jan 01 00:00:00 GMT+01:00 1970"),&Text).ok(),Some((-3_600_000,34)));
    assert_eq!(formatter.parse_millis(&units("Thu Jan 01 00:00:00 CST 1970"),&Text).ok(),Some((-28_800_000,28)));
}
