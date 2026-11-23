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
    let day = if gregorian >= JAVA_HYBRID_GREGORIAN_CUTOVER_JDN {
        gregorian
    } else {
        julian
    };
    let epoch =
        (day - UNIX_EPOCH_JDN) * MILLIS_PER_DAY + time_of_day - i128::from(zone_offset_millis);
    epoch as i64
}
