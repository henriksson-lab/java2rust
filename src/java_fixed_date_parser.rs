// Internal scanner for the one audited CLI pattern. No Java API admission,
// calendar conversion, object identity or process-default lookup is implied.
use java_date_runtime::{LocaleProfile, SymbolKind};
use java_date_runtime::format_profile::FormatProfile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedDateParseFailure { pub error_offset: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixedDateUnsupportedConfiguration {
    NumberProfile,
    CalendarKind,
    NumericSymbols,
    InvalidDigitCapability,
    InvalidZoneCapability,
}
#[derive(Debug, PartialEq, Eq)]
pub enum FixedDateParserError<E> {
    Parse(FixedDateParseFailure),
    Configuration(E),
    UnsupportedConfiguration(FixedDateUnsupportedConfiguration),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixedDateYearSource { Numeric, CalendarDisplayName, CalendarDefaultZero }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedDateMatchedZone<Z> { pub end: usize, pub zone: Z }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedDateFields<Z> {
    /// Sunday=1. Recognized syntax; explicit year/month/day wins over weekday.
    pub weekday: i32,
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub year_source: FixedDateYearSource,
    pub zone: Z,
    pub consumed: usize,
}

/// Leaf authorities are supplied by the embedding's genuine Java runtime.
/// `decimal_digit` is Java Character.digit(char,10), not Rust scalar to_digit.
/// Case matching is Java String.regionMatches(ignoreCase=true) on exact UTF16
/// regions. Zone matching executes once at zzz, after numeric SP/TAB skipping;
/// it owns preferred/captured/live-default ordering and returns an absolute end.
/// Configuration errors must never be relabelled malformed input.
pub trait FixedDateCapabilities {
    type Zone;
    type ConfigurationError;
    fn decimal_digit(&self, unit: u16) -> Option<u8>;
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> bool;
    fn match_zone(&mut self, input: &[u16], start: usize)
        -> Result<FixedDateMatchedZone<Self::Zone>, FixedDateParserError<Self::ConfigurationError>>;
}

/// Parse exactly EEE MMM dd HH:mm:ss zzz yyyy. All input/cursors stay UTF16.
/// Numeric fields are signed, prefix-parsed and unnormalized; the caller owns
/// calendar leniency, wall-offset resolution, Date birth and exception messages.
/// A successful parse intentionally leaves trailing input unconsumed.
pub fn parse_fixed_date<C: FixedDateCapabilities>(
    input: &[u16], symbols: LocaleProfile<'_>, number: &FormatProfile, caps: &mut C,
) -> Result<FixedDateFields<C::Zone>, FixedDateParserError<C::ConfigurationError>> {
    if !number.parse_integer_only || number.grouping_used {
        return Err(unsupported(FixedDateUnsupportedConfiguration::NumberProfile));
    }
    let numeric_year_required = match number.calendar_kind.as_slice() {
        [103,114,101,103,111,114,121] | [98,117,100,100,104,105,115,116] => true,
        [106,97,112,97,110,101,115,101] => false,
        _ => return Err(unsupported(FixedDateUnsupportedConfiguration::CalendarKind)),
    };
    if number.exponent_separator.is_empty() || number.nan.is_empty() || number.infinity.is_empty() {
        return Err(unsupported(FixedDateUnsupportedConfiguration::NumericSymbols));
    }
    let mut at = 0;
    let weekday = text_field(input, at, symbols, SymbolKind::Weekdays, SymbolKind::ShortWeekdays, true, caps)?;
    at = weekday.1; literal(input, &mut at, 32)?;
    let month = text_field(input, at, symbols, SymbolKind::Months, SymbolKind::ShortMonths, false, caps)?;
    at = month.1; literal(input, &mut at, 32)?;
    let day = required_number(input, &mut at, number, caps)?; literal(input, &mut at, 32)?;
    let hour = required_number(input, &mut at, number, caps)?; literal(input, &mut at, 58)?;
    let minute = required_number(input, &mut at, number, caps)?; literal(input, &mut at, 58)?;
    let second = required_number(input, &mut at, number, caps)?; literal(input, &mut at, 32)?;
    let zone_start = skipped(input, at);
    if zone_start == input.len() { return Err(parse_error(zone_start)); }
    let zone = caps.match_zone(input, zone_start)?;
    if zone.end <= zone_start || zone.end > input.len() {
        return Err(unsupported(FixedDateUnsupportedConfiguration::InvalidZoneCapability));
    }
    at = zone.end; literal(input, &mut at, 32)?;
    let original_year_start = at;
    let year_start = skipped(input, at);
    if year_start == input.len() { return Err(parse_error(year_start)); }
    let parsed = number_prefix(input, year_start, number, caps)?;
    // In non-Gregorian SDF's YEAR branch, the original unskipped field start
    // is used for calendar display names even when numeric parsing succeeded.
    let named = if !numeric_year_required {
        number.year_long_names.as_ref().and_then(|names| {
            let mut best = None;
            for (name, value) in names {
                if starts_case(input, original_year_start, name, caps)
                    && best.is_none_or(|(_, end)| original_year_start + name.len() > end)
                { best = Some((*value, original_year_start + name.len())); }
            }
            best
        })
    } else { None };
    let (year, consumed, year_source) = if let Some((value, end)) = named {
        (value, end, FixedDateYearSource::CalendarDisplayName)
    } else if let Some((value, end)) = parsed {
        (value, end, FixedDateYearSource::Numeric)
    } else if numeric_year_required { return Err(parse_error(year_start)); }
    else { (0, year_start, FixedDateYearSource::CalendarDefaultZero) };
    Ok(FixedDateFields { weekday: weekday.0, year, month: month.0, day, hour, minute, second,
        year_source, zone: zone.zone, consumed })
}

fn parse_error<E>(error_offset: usize) -> FixedDateParserError<E> {
    FixedDateParserError::Parse(FixedDateParseFailure { error_offset })
}
fn unsupported<E>(value: FixedDateUnsupportedConfiguration) -> FixedDateParserError<E> {
    FixedDateParserError::UnsupportedConfiguration(value)
}
fn skipped(input: &[u16], mut at: usize) -> usize {
    while matches!(input.get(at), Some(32 | 9)) { at += 1; } at
}
fn literal<E>(input: &[u16], at: &mut usize, unit: u16) -> Result<(), FixedDateParserError<E>> {
    if input.get(*at) != Some(&unit) { return Err(parse_error(*at)); } *at += 1; Ok(())
}
fn starts(input: &[u16], at: usize, token: &[u16]) -> bool {
    !token.is_empty() && input.get(at..).is_some_and(|s| s.starts_with(token))
}
fn starts_case<C: FixedDateCapabilities>(input: &[u16], at: usize, token: &[u16], caps: &C) -> bool {
    !token.is_empty() && at.checked_add(token.len()).and_then(|end| input.get(at..end))
        .is_some_and(|s| caps.equals_ignore_case(s, token))
}
fn text_field<C: FixedDateCapabilities>(input: &[u16], at: usize, symbols: LocaleProfile<'_>,
    long: SymbolKind, short: SymbolKind, long_first: bool, caps: &C,
) -> Result<(i32, usize), FixedDateParserError<C::ConfigurationError>> {
    let error_at = skipped(input, at);
    if error_at == input.len() { return Err(parse_error(error_at)); }
    let mut best = None;
    // Actual EEE first tries LONG_FORMAT, then SHORT_FORMAT. MMM uses a merged
    // SHORT_FORMAT/LONG_FORMAT vocabulary with longest matching token.
    for kind in [long, short] {
        for (index, token) in symbols.symbols(kind).enumerate() {
            if starts_case(input, at, token, caps) && best.is_none_or(|(_, end)| at + token.len() > end) {
                let field = if matches!(kind, SymbolKind::Months | SymbolKind::ShortMonths) { index as i32 + 1 } else { index as i32 };
                best = Some((field, at + token.len()));
            }
        }
        if long_first && best.is_some() { break; }
    }
    best.ok_or_else(|| parse_error(error_at))
}
fn required_number<C: FixedDateCapabilities>(input: &[u16], at: &mut usize, profile: &FormatProfile, caps: &C)
    -> Result<i32, FixedDateParserError<C::ConfigurationError>> {
    let begin = skipped(input, *at);
    if let Some((value, end)) = number_prefix(input, begin, profile, caps)? { *at = end; Ok(value) }
    else { Err(parse_error(begin)) }
}

/// Actual DecimalFormat integer prefix plus Number.intValue semantics. This
/// deliberately differs from Integer.parseInt: in-range Longs narrow modulo
/// 2^32; nonintegral/out-of-Long results use Double's truncating/saturating cast.
fn number_prefix<C: FixedDateCapabilities>(input: &[u16], start: usize, profile: &FormatProfile, caps: &C)
    -> Result<Option<(i32, usize)>, FixedDateParserError<C::ConfigurationError>> {
    if starts(input, start, &profile.nan) { return Ok(Some((0, start + profile.nan.len()))); }
    let positive = input.get(start..).is_some_and(|s| s.starts_with(&profile.positive_prefix));
    let negative = input.get(start..).is_some_and(|s| s.starts_with(&profile.negative_prefix));
    let negative = match (positive, negative) {
        (false, false) => return Ok(None),
        (true, false) => false, (false, true) => true,
        (true, true) => {
            if profile.positive_prefix.len() == profile.negative_prefix.len() {
                return Err(unsupported(FixedDateUnsupportedConfiguration::NumberProfile));
            }
            profile.negative_prefix.len() > profile.positive_prefix.len()
        }
    };
    let (prefix, suffix) = if negative { (&profile.negative_prefix, &profile.negative_suffix) }
        else { (&profile.positive_prefix, &profile.positive_suffix) };
    let mut at = start + prefix.len();
    if starts(input, at, &profile.infinity) {
        at += profile.infinity.len();
        if !input.get(at..).is_some_and(|s| s.starts_with(suffix)) { return Ok(None); }
        return Ok(Some((if negative { i32::MIN } else { i32::MAX }, at + suffix.len())));
    }
    let mut digits = Vec::new();
    while let Some(&unit) = input.get(at) {
        let Some(digit) = caps.decimal_digit(unit) else { break; };
        if digit > 9 { return Err(unsupported(FixedDateUnsupportedConfiguration::InvalidDigitCapability)); }
        digits.push(digit); at += 1;
    }
    if digits.is_empty() { return Ok(None); }
    let mut exponent = 0i32;
    if starts(input, at, &profile.exponent_separator) {
        let mut end = at + profile.exponent_separator.len();
        // The original exporter verifies this prefix equals the private
        // DecimalFormatSymbols.getMinusSignText for all admitted profiles.
        // It may contain bidi units beyond the legacy minus_sign char.
        let exp_negative = starts(input, end, &profile.negative_prefix);
        if exp_negative { end += profile.negative_prefix.len(); }
        let exp_start = end;
        let mut exp_value = Some(0u64);
        while let Some(&unit) = input.get(end) {
            let Some(digit) = caps.decimal_digit(unit) else { break; };
            if digit > 9 { return Err(unsupported(FixedDateUnsupportedConfiguration::InvalidDigitCapability)); }
            exp_value = exp_value.and_then(|v| v.checked_mul(10))
                .and_then(|v| v.checked_add(u64::from(digit)))
                .filter(|&v| v <= i64::MAX as u64 + u64::from(exp_negative));
            end += 1;
        }
        // DecimalFormat consumes an exponent only when its DigitList fits a
        // Long. It then narrows that Long to int before applying the sign.
        if end > exp_start {
            if let Some(value) = exp_value {
                at = end;
                exponent = if exp_negative { (value as i32).wrapping_neg() } else { value as i32 };
            }
        }
    }
    if !input.get(at..).is_some_and(|s| s.starts_with(suffix)) { return Ok(None); }
    let value = number_int_value(&digits, exponent, negative);
    Ok(Some((value, at + suffix.len())))
}
fn number_int_value(digits: &[u8], exponent: i32, negative: bool) -> i32 {
    let first = digits.iter().position(|&d| d != 0).unwrap_or(digits.len());
    let digits = &digits[first..];
    if digits.is_empty() { return 0; }
    // DigitList.decimalAt is a Java int: its addition wraps even when the
    // exponent itself fit Long. getDouble interprets .digits E decimalAt.
    let decimal_at = (digits.len() as i32).wrapping_add(exponent);
    let exponent = i64::from(decimal_at) - digits.len() as i64;
    let removed = if exponent < 0 { exponent.unsigned_abs() as usize } else { 0 };
    let integral = removed <= digits.len() && digits[digits.len() - removed..].iter().all(|&d| d == 0);
    if integral {
        let significant = &digits[..digits.len() - removed];
        let appended = if exponent > 0 { exponent as usize } else { 0 };
        if significant.len().saturating_add(appended) <= 19 {
            let mut magnitude = Some(0u64);
            for &digit in significant.iter().chain(std::iter::repeat(&0).take(appended)) {
                magnitude = magnitude.and_then(|v| v.checked_mul(10)).and_then(|v| v.checked_add(u64::from(digit)));
            }
            if let Some(magnitude) = magnitude.filter(|&v| v <= i64::MAX as u64 + u64::from(negative)) {
                let value = if negative { 0u64.wrapping_sub(magnitude) as i64 } else { magnitude as i64 };
                return value as i32;
            }
        }
    }
    let mut text = String::with_capacity(digits.len() + 24);
    if negative { text.push('-'); }
    for &digit in digits { text.push(char::from(b'0' + digit)); }
    text.push('e'); text.push_str(&exponent.to_string());
    // Decimal syntax is constructed from measured integer/exponent tokens only.
    // Rust's f64 conversion and saturating cast implement Double.intValue here.
    text.parse::<f64>().expect("constructed finite decimal syntax") as i32
}

#[cfg(test)]
#[path = "../tests/fixtures/fixed_date_parser/contracts.rs"]
mod tests;
