// java2rust-runtime-bundle: java-text-case
// java2rust-runtime-bundle: java-date
//! Joining the audited fixed scanner, genuine defaults and calendar/zone rules.
//! Constructor/profile admission and Java exception/Object adapters are separate.
use super::java_date_environment::{JavaDateEnvironment, JavaDateFormatDefaultsSnapshot, JavaDateConfigurationError};
use super::java_fixed_date_parser::{self, FixedDateCapabilities, FixedDateMatchedZone, FixedDateParserError};
use super::java_fixed_date_context::{self, JavaFixedDateZone, JavaFixedDateZoneError};
use super::java_hybrid_calendar::{self, JavaCalendarSystem, JavaHybridCalendarFields};
use java_date_runtime::{LocaleProfile, format_profile::FormatProfile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaFixedDateCalendar {
    Gregorian,
    Buddhist,
    /// Actual class-initialization era policy supplies this start year.
    Japanese { era_start_year: i32 },
}

pub trait JavaFixedDateTextLeaves {
    fn decimal_digit(&self, unit: u16) -> Option<u8>;
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> bool;
}

type ZoneError = JavaFixedDateZoneError<JavaDateConfigurationError>;
pub type JavaFixedDateFormatError = FixedDateParserError<ZoneError>;

pub struct JavaFixedDateFormatter {
    environment: std::sync::Arc<JavaDateEnvironment>,
    _locale: java_text_case_runtime::locale::Locale,
    symbols: LocaleProfile<'static>,
    number: &'static FormatProfile,
    calendar: JavaFixedDateCalendar,
    calendar_zone_id: std::sync::Mutex<String>,
}

impl JavaFixedDateFormatter {
    /// The caller resolves resource, numeric and calendar policies independently
    /// from the retained requested locale. No tag truncation or UTC fallback.
    pub fn new_resolved(environment: std::sync::Arc<JavaDateEnvironment>,
        snapshot: JavaDateFormatDefaultsSnapshot, symbols: LocaleProfile<'static>,
        number: &'static FormatProfile, calendar: JavaFixedDateCalendar) -> Self
    {
        Self { environment, _locale: snapshot.locale, symbols, number, calendar,
            calendar_zone_id: std::sync::Mutex::new(snapshot.timezone.id().to_owned()) }
    }

    pub fn parse_millis(&self, input: &[u16], text: &impl JavaFixedDateTextLeaves)
        -> Result<(i64, usize), JavaFixedDateFormatError>
    {
        let calendar_zone_id = self.calendar_zone_id.lock().unwrap_or_else(|p|p.into_inner()).clone();
        let mut capabilities = Capabilities { formatter: self, text, calendar_zone_id };
        let fields = java_fixed_date_parser::parse_fixed_date(input, self.symbols, self.number, &mut capabilities)?;
        let year = match self.calendar {
            JavaFixedDateCalendar::Gregorian => fields.year,
            JavaFixedDateCalendar::Buddhist => fields.year.wrapping_sub(543),
            JavaFixedDateCalendar::Japanese { era_start_year } => fields.year.wrapping_add(era_start_year).wrapping_sub(1),
        };
        let calendar = JavaHybridCalendarFields { year, month: fields.month, day: fields.day,
            hour: fields.hour, minute: fields.minute, second: fields.second, millisecond: 0 };
        let wall = match self.calendar {
            JavaFixedDateCalendar::Japanese { .. } => java_hybrid_calendar::java_calendar_epoch_millis(calendar, 0, JavaCalendarSystem::Gregorian),
            _ => java_hybrid_calendar::java_hybrid_calendar_epoch_millis(calendar, 0),
        };
        Ok((fields.zone.epoch_from_wall(wall), fields.consumed))
    }
}

struct Capabilities<'a, T> {
    formatter: &'a JavaFixedDateFormatter,
    text: &'a T,
    calendar_zone_id: String,
}
impl<T: JavaFixedDateTextLeaves> FixedDateCapabilities for Capabilities<'_, T> {
    type Zone = JavaFixedDateZone;
    type ConfigurationError = ZoneError;
    fn decimal_digit(&self, unit: u16) -> Option<u8> { self.text.decimal_digit(unit) }
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> bool { self.text.equals_ignore_case(left, right) }
    fn match_zone(&mut self, input: &[u16], start: usize)
        -> Result<FixedDateMatchedZone<Self::Zone>, JavaFixedDateFormatError>
    {
        let matched = java_fixed_date_context::java_fixed_date_match_zone(input, start,
            self.formatter.symbols, &mut self.calendar_zone_id,
            ||self.formatter.environment.current_default_timezone().map(|zone|zone.id().to_owned()),
            |left,right|self.text.equals_ignore_case(left,right))
            .map_err(FixedDateParserError::Configuration)?
            .map_err(|error_offset|FixedDateParserError::Parse(java_fixed_date_parser::FixedDateParseFailure{error_offset}))?;
        // Named matching mutates the formatter's calendar before the later year
        // field is parsed. Numeric zones leave its zone ID unchanged.
        *self.formatter.calendar_zone_id.lock().unwrap_or_else(|p|p.into_inner()) = self.calendar_zone_id.clone();
        Ok(FixedDateMatchedZone { end: matched.0, zone: matched.1 })
    }
}
