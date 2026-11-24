//! Pure lenient field conversion for the default Julian/Gregorian cutover.
//! Parsing, locale, zone-name resolution and Java reference ownership belong to
//! callers. The supplied zone offset is already resolved for this invocation.
//! Repository oracle evidence covers the 23 cases in
//! tests/fixtures/hybrid_calendar, not every representable i32 field tuple.

pub const JAVA_HYBRID_GREGORIAN_CUTOVER_JDN: i128 = 2_299_161;
const UNIX_EPOCH_JDN: i128 = 2_440_588;
const MILLIS_PER_DAY: i128 = 86_400_000;

/// Calendar fields use a one-based month and astronomical years: year zero is
/// 1 BC, year -1 is 2 BC. Signed fields are normalized leniently, not rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JavaHybridCalendarFields {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub millisecond: i32,
}

/// Explicit system selection for consumers such as Date text. Its selection
/// boundary is a caller policy, distinct from Calendar's local cutover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaCalendarSystem { Julian, Gregorian }

/// Recover normalized local fields without narrowing the epoch-plus-offset
/// intermediate. Astronomical year zero denotes 1 BC, as in the forward API.
pub fn java_calendar_fields_from_epoch_millis(
    epoch_millis: i64,
    zone_offset_millis: i32,
    system: JavaCalendarSystem,
) -> JavaHybridCalendarFields {
    let local = i128::from(epoch_millis) + i128::from(zone_offset_millis);
    let day = local.div_euclid(MILLIS_PER_DAY) + UNIX_EPOCH_JDN;
    let time = local.rem_euclid(MILLIS_PER_DAY);
    let (century, remainder) = match system {
        JavaCalendarSystem::Gregorian => {
            let shifted = day + 32_044;
            let century = (4 * shifted + 3).div_euclid(146_097);
            (century, shifted - (146_097 * century).div_euclid(4))
        }
        JavaCalendarSystem::Julian => (0, day + 32_082),
    };
    let years = (4 * remainder + 3).div_euclid(1_461);
    let remainder = remainder - (1_461 * years).div_euclid(4);
    let shifted_month = (5 * remainder + 2).div_euclid(153);
    let january_or_february = shifted_month.div_euclid(10);
    JavaHybridCalendarFields {
        year: (100 * century + years - 4_800 + january_or_february) as i32,
        month: (shifted_month + 3 - 12 * january_or_february) as i32,
        day: (remainder - (153 * shifted_month + 2).div_euclid(5) + 1) as i32,
        hour: (time / 3_600_000) as i32,
        minute: ((time / 60_000) % 60) as i32,
        second: ((time / 1_000) % 60) as i32,
        millisecond: (time % 1_000) as i32,
    }
}

/// Default Calendar inverse: choose the system using the normalized local day.
pub fn java_hybrid_calendar_fields_from_epoch_millis(
    epoch_millis: i64,
    zone_offset_millis: i32,
) -> JavaHybridCalendarFields {
    let day = (i128::from(epoch_millis) + i128::from(zone_offset_millis))
        .div_euclid(MILLIS_PER_DAY) + UNIX_EPOCH_JDN;
    let system = if day >= JAVA_HYBRID_GREGORIAN_CUTOVER_JDN {
        JavaCalendarSystem::Gregorian
    } else { JavaCalendarSystem::Julian };
    java_calendar_fields_from_epoch_millis(epoch_millis, zone_offset_millis, system)
}

/// Local weekday, with Sunday=0 through Saturday=6, independent of calendar.
pub fn java_calendar_weekday_from_epoch_millis(epoch_millis: i64, zone_offset_millis: i32) -> u8 {
    let day = (i128::from(epoch_millis) + i128::from(zone_offset_millis))
        .div_euclid(MILLIS_PER_DAY);
    (day + 4).rem_euclid(7) as u8
}

/// Convert default-cutover local fields to Java epoch milliseconds. Positive
/// offsets mean east of UTC. Final narrowing explicitly keeps the low 64 bits,
/// as a defined numeric narrowing policy. Compatibility of extreme i32 fields
/// with Java Calendar/parser overflow is unverified. Intermediate i128 arithmetic
/// cannot overflow for this API's i32 fields. No timezone or arbitrary-calendar
/// policy is implied.
pub fn java_hybrid_calendar_epoch_millis(
    fields: JavaHybridCalendarFields,
    zone_offset_millis: i32,
) -> i64 {
    calendar_epoch_millis(fields, zone_offset_millis, None)
}

/// Proleptic conversion with an explicitly selected calendar system. Japanese
/// calendar policy uses Gregorian arithmetic even before the hybrid cutover.
pub fn java_calendar_epoch_millis(
    fields: JavaHybridCalendarFields,
    zone_offset_millis: i32,
    system: JavaCalendarSystem,
) -> i64 {
    calendar_epoch_millis(fields, zone_offset_millis, Some(system))
}

fn calendar_epoch_millis(
    fields: JavaHybridCalendarFields,
    zone_offset_millis: i32,
    system: Option<JavaCalendarSystem>,
) -> i64 {
    let month_zero = i128::from(fields.month) - 1;
    let year = i128::from(fields.year) + month_zero.div_euclid(12);
    let month = month_zero.rem_euclid(12) + 1;
    let time = (((i128::from(fields.hour) * 60 + i128::from(fields.minute)) * 60
        + i128::from(fields.second))
        * 1_000)
        + i128::from(fields.millisecond);
    let day_carry = time.div_euclid(MILLIS_PER_DAY);
    let time_of_day = time.rem_euclid(MILLIS_PER_DAY);

    let january_or_february = (14 - month).div_euclid(12);
    let shifted_year = year + 4_800 - january_or_february;
    let shifted_month = month + 12 * january_or_february - 3;
    let base = i128::from(fields.day)
        + (153 * shifted_month + 2).div_euclid(5)
        + 365 * shifted_year
        + shifted_year.div_euclid(4);
    let gregorian =
        base - shifted_year.div_euclid(100) + shifted_year.div_euclid(400) - 32_045 + day_carry;
    let julian = base - 32_083 + day_carry;
    // Calendar selection uses the normalized LOCAL day. Subtracting the zone
    // first would select the wrong calendar near the historical boundary.
    let day = if system == Some(JavaCalendarSystem::Gregorian)
        || (system.is_none() && gregorian >= JAVA_HYBRID_GREGORIAN_CUTOVER_JDN) {
        gregorian
    } else {
        julian
    };
    let epoch =
        (day - UNIX_EPOCH_JDN) * MILLIS_PER_DAY + time_of_day - i128::from(zone_offset_millis);
    epoch as i64
}
