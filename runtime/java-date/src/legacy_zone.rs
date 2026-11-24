//! Immutable JDK19 legacy ZoneInfo observations and offset lookup.
//!
//! This is not a mutable TimeZone/SimpleTimeZone API. Unknown IDs stay unknown;
//! neither java.time rules nor a fabricated GMT fallback are used.
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyZoneDecodeError { Magic, Truncated, Text, Count, Order, Profile, Rule, TrailingBytes }
impl std::fmt::Display for LegacyZoneDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "invalid legacy zone data: {self:?}") }
}
impl std::error::Error for LegacyZoneDecodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffsetMode { Utc, Standard, Wall }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneOffsets { pub raw: i32, pub dst: i32 }

struct Profile {
    id: String, raw: i32, diff: i32, dst: i32,
    transitions: Option<Box<[i64]>>, offsets: Option<Box<[i32]>>, tail: Option<[Rule; 2]>,
}
#[derive(Clone, Copy)]
struct Rule { month: i32, day: i32, weekday: i32, time: i32, mode: i32 }

pub struct LegacyZoneData { version: String, zones: Vec<Profile>, aliases: Vec<(String, String)> }
#[derive(Clone, Copy)]
pub struct LegacyZone<'a> { profile: &'a Profile }

impl LegacyZoneData {
    pub fn bundled() -> &'static Self {
        static DATA: OnceLock<LegacyZoneData> = OnceLock::new();
        DATA.get_or_init(|| Self::decode(include_bytes!("../data/legacy-zone-data.bin"))
            .expect("producer-owned legacy zone observations must decode"))
    }
    pub fn tzdb_version(&self) -> &str { &self.version }
    pub fn zone_count(&self) -> usize { self.zones.len() }
    pub fn alias_count(&self) -> usize { self.aliases.len() }
    pub fn exact_zone(&self, id: &str) -> Option<LegacyZone<'_>> {
        self.zones.binary_search_by(|p| p.id.as_str().cmp(id)).ok()
            .map(|i| LegacyZone { profile: &self.zones[i] })
    }
    /// The recorded alias target; this does not invent aliases for fixed IDs.
    pub fn exact_alias(&self, id: &str) -> Option<&str> {
        self.aliases.binary_search_by(|p| p.0.as_str().cmp(id)).ok().map(|i| self.aliases[i].1.as_str())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, LegacyZoneDecodeError> {
        use LegacyZoneDecodeError as E;
        let mut r = Reader { bytes, at: 0 };
        if r.take(4)? != b"JZL1" { return Err(E::Magic); }
        let version = r.text()?;
        if version.is_empty() { return Err(E::Profile); }
        let count = r.count(30)?;
        let mut zones: Vec<Profile> = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.text()?;
            if id.is_empty() || zones.last().is_some_and(|p| p.id >= id) { return Err(E::Order); }
            let raw = r.i32()?; let diff = r.i32()?; let dst = r.i32()?;
            let _checksum = r.i32()?;
            if r.take(1)?[0] > 1 { return Err(E::Profile); }
            let transitions = r.longs()?; let offsets = r.ints()?; let params = r.ints()?;
            let tail = match params {
                None => None,
                Some(p) if p.len() == 10 && dst > 0 => Some([Rule::decode(&p[..5])?, Rule::decode(&p[5..])?]),
                _ => return Err(E::Rule),
            };
            let p = Profile { id, raw, diff, dst, transitions, offsets, tail };
            if let Some(ts) = &p.transitions {
                let os = p.offsets.as_ref().ok_or(E::Profile)?;
                if ts.is_empty() || os.is_empty() || os.len() > 16 { return Err(E::Profile); }
                for &t in ts.iter() {
                    let total = (t & 15) as usize; let daylight = ((t as u64 >> 4) & 15) as usize;
                    if total >= os.len() || daylight >= os.len() { return Err(E::Profile); }
                }
                for mode in [OffsetMode::Utc, OffsetMode::Standard, OffsetMode::Wall] {
                    if ts.windows(2).any(|w| p.key(w[0], mode) >= p.key(w[1], mode)) { return Err(E::Order); }
                }
            } else if p.offsets.is_some() || p.tail.is_some() { return Err(E::Profile); }
            zones.push(p);
        }
        let mut aliases: Vec<(String, String)> = Vec::new();
        for _ in 0..r.count(8)? {
            let id = r.text()?; let target = r.text()?;
            if id.is_empty() || target.is_empty() || aliases.last().is_some_and(|p| p.0 >= id) { return Err(E::Order); }
            aliases.push((id, target));
        }
        if r.at != bytes.len() { return Err(E::TrailingBytes); }
        Ok(Self { version, zones, aliases })
    }
}

impl<'a> LegacyZone<'a> {
    pub fn id(self) -> &'a str { &self.profile.id }
    pub fn raw_offset(self) -> i32 { self.profile.raw.wrapping_add(self.profile.diff) }
    pub fn dst_savings(self) -> i32 { self.profile.dst }
    pub fn offsets(self, millis: i64, mode: OffsetMode) -> ZoneOffsets {
        let p = self.profile;
        let base = ZoneOffsets { raw: self.raw_offset(), dst: 0 };
        let Some(ts) = &p.transitions else { return base; };
        // ZoneInfo subtracts rawOffsetDiff before finding a signed packed key.
        let q = millis.wrapping_sub(i64::from(p.diff));
        let index = ts.binary_search_by_key(&q, |&t| p.key(t, mode));
        let index = match index { Ok(i) => i, Err(0) => return base, Err(i) if i == ts.len() => {
            if let Some(rules) = p.tail {
                let u = if mode == OffsetMode::Utc { q } else { q.wrapping_sub(i64::from(p.raw)) };
                let raw = self.raw_offset();
                let mut dst = tail_total(u, raw, p.dst, rules).wrapping_sub(p.raw);
                // JDK's additional wall-fold correction selects standard time.
                if mode == OffsetMode::Wall && dst > 0 && tail_total(u.wrapping_sub(i64::from(dst)), raw, p.dst, rules) == raw { dst = 0; }
                return ZoneOffsets { raw, dst };
            }
            ts.len() - 1
        }, Err(i) => i - 1 };
        let t = ts[index]; let os = p.offsets.as_ref().expect("validated offset table");
        let total = os[(t & 15) as usize].wrapping_add(p.diff);
        let dst_index = ((t as u64 >> 4) & 15) as usize;
        let dst = if dst_index == 0 { 0 } else { os[dst_index] };
        ZoneOffsets { raw: total.wrapping_sub(dst), dst }
    }
}
impl Profile {
    fn key(&self, t: i64, mode: OffsetMode) -> i64 {
        let mut key = t >> 12;
        if mode != OffsetMode::Utc {
            let os = self.offsets.as_ref().expect("validated offset table");
            key = key.wrapping_add(i64::from(os[(t & 15) as usize]));
            let d = ((t as u64 >> 4) & 15) as usize;
            if mode == OffsetMode::Standard && d != 0 { key = key.wrapping_sub(i64::from(os[d])); }
        }
        key
    }
}
impl Rule {
    fn decode(p: &[i32]) -> Result<Self, LegacyZoneDecodeError> {
        let r = Self { month: p[0], day: p[1], weekday: p[2], time: p[3], mode: p[4] };
        let max = [31,28,31,30,31,30,31,31,30,31,30,31];
        if !(0..12).contains(&r.month) || !(0..=86_400_000).contains(&r.time) || !(0..=2).contains(&r.mode)
            || !(-7..=7).contains(&r.weekday) || r.day == 0
            || (r.weekday > 0 && !(-5..=5).contains(&r.day))
            || (r.weekday <= 0 && (r.day == i32::MIN || r.day.abs() > max[r.month as usize]))
            || (r.weekday == 0 && r.day < 0) { return Err(LegacyZoneDecodeError::Rule); }
        Ok(r)
    }
    fn transition(self, year: i64, raw: i32, dst: i32, end: bool) -> i128 {
        let first = civil_days(year, i64::from(self.month) + 1, 1);
        let weekday = |day: i128| (day + 4).rem_euclid(7) + 1; // 1970-01-01 Thursday=5
        let wanted = i128::from(self.weekday.abs());
        let day = if self.weekday == 0 { first + i128::from(self.day - 1) }
        else if self.weekday > 0 {
            if self.day > 0 { first + (wanted - weekday(first)).rem_euclid(7) + i128::from(self.day - 1) * 7 }
            else {
                let last = civil_days(year, i64::from(self.month) + 2, 1) - 1;
                last - (weekday(last) - wanted).rem_euclid(7) + i128::from(self.day + 1) * 7
            }
        } else {
            let anchor = first + i128::from(self.day.abs() - 1);
            if self.day > 0 { anchor + (wanted - weekday(anchor)).rem_euclid(7) }
            else { anchor - (weekday(anchor) - wanted).rem_euclid(7) }
        };
        let mut time = i128::from(self.time);
        if self.mode != 2 { time -= i128::from(raw); }
        if end && self.mode == 0 { time -= i128::from(dst); }
        day * 86_400_000 + time
    }
}
fn tail_total(millis: i64, raw: i32, dst: i32, rules: [Rule; 2]) -> i32 {
    let local = millis.wrapping_add(i64::from(raw));
    let year = civil_year(i128::from(local).div_euclid(86_400_000));
    // SimpleTimeZone's default startYear is 0. Here the tail is only reached
    // after the last (2037-era) table entry, so its Gregorian branch applies.
    let start = rules[0].transition(year, raw, dst, false);
    let end = rules[1].transition(year, raw, dst, true);
    let u = i128::from(millis);
    let active = if start <= end { u >= start && u < end }
        else if u < end { u >= rules[0].transition(year - 1, raw, dst, false) }
        else { u >= start && u < rules[1].transition(year + 1, raw, dst, true) };
    if active { raw.wrapping_add(dst) } else { raw }
}

// Proleptic Gregorian arithmetic, including a normalized December+1 month.
fn civil_days(mut year: i64, month: i64, day: i64) -> i128 {
    year += (month - 1).div_euclid(12);
    let month = (month - 1).rem_euclid(12) + 1;
    let y = i128::from(year) - i128::from(month <= 2);
    let era = y.div_euclid(400); let yoe = y - era * 400;
    let m = i128::from(month) + if month > 2 { -3 } else { 9 };
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + i128::from(day) - 1 - 719468
}
fn civil_year(days: i128) -> i64 {
    let z = days + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    (y + i128::from(mp >= 10)) as i64
}
struct Reader<'a> { bytes: &'a [u8], at: usize }
impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], LegacyZoneDecodeError> {
        let end = self.at.checked_add(n).ok_or(LegacyZoneDecodeError::Truncated)?;
        let bytes = self.bytes.get(self.at..end).ok_or(LegacyZoneDecodeError::Truncated)?;
        self.at = end; Ok(bytes)
    }
    fn i32(&mut self) -> Result<i32, LegacyZoneDecodeError> { Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap())) }
    fn count(&mut self, min: usize) -> Result<usize, LegacyZoneDecodeError> {
        let n = usize::try_from(self.i32()?).map_err(|_| LegacyZoneDecodeError::Count)?;
        if n > (self.bytes.len() - self.at) / min { return Err(LegacyZoneDecodeError::Truncated); } Ok(n)
    }
    fn text(&mut self) -> Result<String, LegacyZoneDecodeError> { let n = self.count(1)?; String::from_utf8(self.take(n)?.to_vec()).map_err(|_| LegacyZoneDecodeError::Text) }
    fn ints(&mut self) -> Result<Option<Box<[i32]>>, LegacyZoneDecodeError> {
        let n = self.i32()?; if n == -1 { return Ok(None); }
        let n = usize::try_from(n).map_err(|_| LegacyZoneDecodeError::Count)?;
        if n > (self.bytes.len()-self.at)/4 { return Err(LegacyZoneDecodeError::Truncated); }
        let mut v = Vec::with_capacity(n); for _ in 0..n { v.push(self.i32()?); } Ok(Some(v.into_boxed_slice()))
    }
    fn longs(&mut self) -> Result<Option<Box<[i64]>>, LegacyZoneDecodeError> {
        let n = self.i32()?; if n == -1 { return Ok(None); }
        let n = usize::try_from(n).map_err(|_| LegacyZoneDecodeError::Count)?;
        if n > (self.bytes.len()-self.at)/8 { return Err(LegacyZoneDecodeError::Truncated); }
        let mut v = Vec::with_capacity(n); for _ in 0..n { v.push(i64::from_be_bytes(self.take(8)?.try_into().unwrap())); } Ok(Some(v.into_boxed_slice()))
    }
}
