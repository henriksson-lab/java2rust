// java2rust-runtime-bundle: java-date
//! Fixed-pattern zone selection over original ordered symbols and legacy rules.
//! No Java TimeZone identity or default discovery is supplied here.
use java_date_runtime::{LocaleProfile, ZoneField, ZoneRow};
use java_date_runtime::legacy_zone::{LegacyZone, LegacyZoneData, OffsetMode};

#[derive(Clone, Copy)]
pub enum JavaFixedDateZone {
    Named { profile: LegacyZone<'static>, dst_override: Option<i32> },
    Fixed { offset_millis: i32 },
}
impl JavaFixedDateZone {
    pub fn epoch_from_wall(self, wall_millis: i64) -> i64 {
        let offset = match self {
            Self::Fixed { offset_millis } => offset_millis,
            Self::Named { profile, dst_override } => {
                let found = profile.offsets(wall_millis, OffsetMode::Wall);
                found.raw.wrapping_add(dst_override.unwrap_or(found.dst))
            }
        };
        wall_millis.wrapping_sub(i64::from(offset))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JavaFixedDateZoneError<E> {
    Configuration(E),
    MissingProfile(String),
}

/// Returns the absolute consumed end or absolute UTF16 failure offset. The
/// current-default callback is read only after the captured zone fails, and
/// never for numeric zones. A successful named selection updates calendar ID
/// immediately, including when a later field in the input fails.
pub fn java_fixed_date_match_zone<E>(
    input: &[u16], start: usize, symbols: LocaleProfile<'_>,
    calendar_zone_id: &mut String,
    mut current_default_id: impl FnMut() -> Result<String, E>,
    equals_ignore_case: impl Fn(&[u16], &[u16]) -> bool,
) -> Result<Result<(usize, JavaFixedDateZone), usize>, JavaFixedDateZoneError<E>> {
    let starts = |at: usize, token: &[u16]| input.get(at..at.saturating_add(token.len()))
        .is_some_and(|text| equals_ignore_case(text, token));
    let sign = |unit: Option<&u16>| match unit { Some(43) => Some(1), Some(45) => Some(-1), _ => None };
    if let Some(sign) = sign(input.get(start)) {
        return Ok(numeric_zone(input, start + 1, sign, false));
    }
    if starts(start, &[71, 77, 84]) {
        let end = start + 3;
        return Ok(match sign(input.get(end)) {
            Some(sign) => numeric_zone(input, end + 1, sign, true),
            None => Ok((end, JavaFixedDateZone::Fixed { offset_millis: 0 })),
        });
    }
    let row_for = |id: &str| symbols.zone_rows().find(|row|
        row.field(ZoneField::Id).iter().copied().eq(id.encode_utf16()));
    let match_row = |row: ZoneRow<'_>| {
        [ZoneField::StandardLong, ZoneField::StandardShort,
         ZoneField::DaylightLong, ZoneField::DaylightShort].into_iter()
            .find(|field| starts(start, row.field(*field)))
    };
    let mut selected = row_for(calendar_zone_id).and_then(|row|match_row(row).map(|field|(row,field)));
    if selected.is_none() {
        let live = current_default_id().map_err(JavaFixedDateZoneError::Configuration)?;
        selected = row_for(&live).and_then(|row|match_row(row).map(|field|(row,field)));
    }
    if selected.is_none() {
        selected = symbols.zone_rows().find_map(|row|match_row(row).map(|field|(row,field)));
    }
    let Some((row, field)) = selected else { return Ok(Err(start)); };
    // Producer-owned keys are scalar ASCII IDs. Missing rule support remains a
    // configuration failure and must not become a fabricated date ParseException.
    let id = String::from_utf16(row.field(ZoneField::Id)).expect("original zone ID");
    let profile = LegacyZoneData::bundled().exact_zone(&id)
        .ok_or_else(|| JavaFixedDateZoneError::MissingProfile(id.clone()))?;
    let (daylight, same_name) = match field {
        ZoneField::StandardLong => (false, equals_ignore_case(row.field(field), row.field(ZoneField::DaylightLong))),
        ZoneField::StandardShort => (false, equals_ignore_case(row.field(field), row.field(ZoneField::DaylightShort))),
        ZoneField::DaylightLong | ZoneField::DaylightShort => (true, false),
        _ => unreachable!(),
    };
    let dst_override = if same_name || (daylight && profile.dst_savings() == 0) { None }
        else { Some(if daylight { profile.dst_savings() } else { 0 }) };
    *calendar_zone_id = id;
    Ok(Ok((start + row.field(field).len(), JavaFixedDateZone::Named { profile, dst_override })))
}

fn numeric_zone(input: &[u16], mut at: usize, sign: i32, colon: bool)
    -> Result<(usize, JavaFixedDateZone), usize>
{
    fn read(input: &[u16], at: &mut usize) -> Result<u16, usize> {
        let index = *at; *at += 1; input.get(index).copied().ok_or(index)
    }
    fn digit(unit: u16) -> Option<i32> { (48..=57).contains(&unit).then(||i32::from(unit - 48)) }
    let first = read(input, &mut at)?;
    let mut hours = digit(first).ok_or(at - 1)?;
    let second = read(input, &mut at)?;
    if let Some(digit) = digit(second) { hours = hours * 10 + digit; }
    else if colon { at -= 1; }
    else { return Err(at - 1); }
    if hours > 23 { return Err(at - 1); }
    if colon && read(input, &mut at)? != 58 { return Err(at - 1); }
    let first = read(input, &mut at)?;
    let tens = digit(first).ok_or(at - 1)?;
    let second = read(input, &mut at)?;
    let minutes = tens * 10 + digit(second).ok_or(at - 1)?;
    if minutes > 59 { return Err(at - 1); }
    Ok((at, JavaFixedDateZone::Fixed { offset_millis: sign * (hours * 60 + minutes) * 60_000 }))
}
