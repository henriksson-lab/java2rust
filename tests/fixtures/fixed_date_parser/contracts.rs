use super::*;
use java_date_runtime::{DateData, format_profile::FormatProfileData};

#[path = "../../../src/java_hybrid_calendar.rs"]
mod hybrid;

mod probe {
    use super::*;
    pub fn units(value: &str) -> Vec<u16> { value.encode_utf16().collect() }
    pub fn unhex(value: &str) -> Vec<u16> {
        if value.is_empty() { return vec![]; }
        value.split(',').map(|s| u16::from_str_radix(s,16).unwrap()).collect()
    }
    // These finite oracle inputs need ASCII ignorecase and exact non-ASCII
    // symbols; production integration supplies the actual Java runtime leaf.
    pub struct Capabilities { pub zones: usize, pub fail_configuration: bool, pub invalid_span: bool }
    impl Capabilities { pub fn new() -> Self { Self { zones: 0, fail_configuration: false, invalid_span: false } } }
    impl FixedDateCapabilities for Capabilities {
        type Zone = i32;
        type ConfigurationError = &'static str;
        fn decimal_digit(&self, u: u16) -> Option<u8> {
            for zero in [0x30,0x660,0x966,0xe50,0xff10] {
                if u >= zero && u-zero < 10 { return Some((u-zero) as u8); }
            } None
        }
        fn equals_ignore_case(&self, a: &[u16], b: &[u16]) -> bool {
            let lower = |u| if (65..=90).contains(&u) { u+32 } else { u };
            a.len()==b.len() && a.iter().copied().map(lower).eq(b.iter().copied().map(lower))
        }
        fn match_zone(&mut self, input: &[u16], at: usize) -> Result<FixedDateMatchedZone<i32>,FixedDateParserError<&'static str>> {
            self.zones+=1;
            if self.fail_configuration { return Err(FixedDateParserError::Configuration("zone provider")); }
            if self.invalid_span { return Ok(FixedDateMatchedZone { end: at, zone: 0 }); }
            for (name,zone) in [("GMT+02:00",7200000),("+0200",7200000),("UTC",0),("PST",-28800000),("PDT",-25200000)] {
                let name=units(name);
                if input.get(at..at+name.len()).is_some_and(|s|self.equals_ignore_case(s,&name)) {
                    return Ok(FixedDateMatchedZone { end: at+name.len(),zone });
                }
            }
            Err(FixedDateParserError::Parse(FixedDateParseFailure { error_offset:at }))
        }
    }
    pub fn run(input: &[u16], key: &str, caps: &mut Capabilities) -> Result<FixedDateFields<i32>,FixedDateParserError<&'static str>> {
        let symbols=DateData::bundled().exact_java_locale_key(key).unwrap();
        let number=FormatProfileData::bundled().by_java_key(&units(key)).unwrap();
        parse_fixed_date(input,symbols,number,caps)
    }
}

#[test]
fn retained_original_entry_lexical_and_calendar_profile_cursors() {
    let mut count=0;let mut nulls=0;
    for line in include_str!("cases.tsv").lines() {
        let c:Vec<_>=line.split('\t').collect();assert_eq!(c.len(),8);
        if c[4]=="NULL" {nulls+=1;continue;} // Nullable Java ABI belongs to wrapper.
        let input=probe::unhex(c[3]);let mut caps=probe::Capabilities::new();
        let result=probe::run(&input,c[2],&mut caps);
        if c[4]=="FAIL" {
            assert_eq!(result.unwrap_err(),FixedDateParserError::Parse(FixedDateParseFailure {error_offset:c[6].parse().unwrap()}),"{} {}",c[0],c[1]);
        } else {
            let fields=result.unwrap_or_else(|e|panic!("{} {}: {e:?}",c[0],c[1]));
            if c[5]!="-" {assert_eq!(fields.consumed,c[5].parse::<usize>().unwrap(),"{} {}",c[0],c[1]);}
            assert_eq!(caps.zones,1,"zone resolution executes once");
            // The scanner does not claim non-Gregorian calendar normalization.
            // The existing hybrid helper independently checks ordinary Gregorian
            // field composition for the original entry/lexical cases only.
            if c[2]=="en_US" && (c[0]=="entry" || c[0]=="lexical") && c[1]!="infinity-year" {
                let epoch=hybrid::java_hybrid_calendar_epoch_millis(hybrid::JavaHybridCalendarFields {
                    year:fields.year,month:fields.month,day:fields.day,hour:fields.hour,minute:fields.minute,second:fields.second,millisecond:0,
                },fields.zone);
                assert_eq!(epoch,c[7].parse::<i64>().unwrap(),"{} {}",c[0],c[1]);
            }
        }
        count+=1;
    }
    assert_eq!((count,nulls),(139,2));
}

#[test]
fn decimal_format_original_prefix_and_number_int_value_contracts() {
    let caps=probe::Capabilities::new();let mut count=0;
    for line in include_str!("numbers.tsv").lines() {
        let c:Vec<_>=line.split('\t').collect();assert_eq!(c.len(),5);
        let input=probe::unhex(c[1]);
        let number=FormatProfileData::bundled().by_java_key(&probe::units(c[0])).unwrap();
        let result=number_prefix(&input,0,number,&caps).unwrap();
        if c[2]=="FAIL" {assert!(result.is_none(),"{line}");}
        else {
            let value=c[2].rsplit(':').next().unwrap().parse::<i32>().unwrap();
            assert_eq!(result,Some((value,c[3].parse().unwrap())),"{line}");
        }
        count+=1;
    }
    assert_eq!(count,32);
}

#[test]
fn year_source_and_supplementary_units_are_not_silently_normalized() {
    let mut caps=probe::Capabilities::new();
    let symbols=DateData::bundled().exact_java_locale_key("ja_JP_JP_#u-ca-japanese").unwrap();
    let mut input=Vec::new();
    input.extend(symbols.symbol(SymbolKind::ShortWeekdays,2).unwrap());input.push(32);
    input.extend(symbols.symbol(SymbolKind::ShortMonths,0).unwrap());
    input.extend(probe::units(" 01 00:00:00 UTC 元"));
    let fields=probe::run(&input,"ja_JP_JP_#u-ca-japanese",&mut caps).unwrap();
    assert_eq!((fields.year,fields.year_source),(1,FixedDateYearSource::CalendarDisplayName));
    input.pop();input.extend([0xd835,0xdfde]);
    let fields=probe::run(&input,"ja_JP_JP_#u-ca-japanese",&mut caps).unwrap();
    assert_eq!((fields.year,fields.year_source),(0,FixedDateYearSource::CalendarDefaultZero));
    assert_eq!(fields.consumed,input.len()-2);
    let fields=probe::run(&probe::units("Thu Jan 01 00:00:00 UTC 24"),"en_US",&mut caps).unwrap();
    assert_eq!((fields.year,fields.year_source),(24,FixedDateYearSource::Numeric));
}

#[test]
fn configuration_and_invalid_capability_failures_stay_distinct_from_parse_errors() {
    let input=probe::units("Thu Jan 01 00:00:00 UTC 1970");
    let mut caps=probe::Capabilities::new();caps.fail_configuration=true;
    assert_eq!(probe::run(&input,"en_US",&mut caps).unwrap_err(),FixedDateParserError::Configuration("zone provider"));
    assert_eq!(caps.zones,1);
    let mut caps=probe::Capabilities::new();caps.invalid_span=true;
    assert_eq!(probe::run(&input,"en_US",&mut caps).unwrap_err(),unsupported(FixedDateUnsupportedConfiguration::InvalidZoneCapability));
}

#[test]
fn measured_exponent_narrowing_has_no_invented_range_rejection() {
    let caps=probe::Capabilities::new();
    let number=FormatProfileData::bundled().by_java_key(&probe::units("en_US")).unwrap();
    let mut count=0;
    for line in include_str!("exponent-diagnostics.tsv").lines() {
        let c:Vec<_>=line.split('\t').collect();
        let input=probe::unhex(c[1]);
        let value=c[2].rsplit(':').next().unwrap().parse::<i32>().unwrap();
        assert_eq!(number_prefix(&input,0,number,&caps).unwrap(),Some((value,c[3].parse().unwrap())),"{line}");
        count+=1;
    }
    assert_eq!(count,9);
}
