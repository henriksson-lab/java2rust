//! Immutable observations for the selected fixed-pattern formatter.
//!
//! Text is UTF16, including unpaired units. Exact lookup supplies no locale
//! fallback/extension interpretation. Japanese era rows are selection inputs;
//! callers still need their initialization clock, timezone and era policy.
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Magic,
    Truncated,
    InvalidCount,
    InvalidBoolean,
    LocaleOrder,
    DuplicateLocaleKey,
    YearNameOrder,
    EraOrder,
    InvalidEraDate,
    TrailingBytes,
}
impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid fixed-format observations: {self:?}")
    }
}
impl std::error::Error for DecodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmbiguousLocaleTag;

#[derive(Debug, PartialEq, Eq)]
pub struct FormatProfile {
    pub language_tag: Vec<u16>,
    pub java_locale_key: Vec<u16>,
    pub calendar_kind: Vec<u16>,
    pub calendar_class: Vec<u16>,
    pub number_class: Vec<u16>,
    pub parse_integer_only: bool,
    pub grouping_used: bool,
    pub positive_prefix: Vec<u16>,
    pub positive_suffix: Vec<u16>,
    pub negative_prefix: Vec<u16>,
    pub negative_suffix: Vec<u16>,
    pub exponent_separator: Vec<u16>,
    pub nan: Vec<u16>,
    pub infinity: Vec<u16>,
    pub minus_sign: u16,
    /// `None` preserves the original Calendar.getDisplayNames null result.
    pub year_long_names: Option<Vec<(Vec<u16>, i32)>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct JapaneseEraInput {
    /// JDK JapaneseImperialCalendar index; synthetic BeforeMeiji occupies0.
    pub index: i32,
    pub name: Vec<u16>,
    pub abbreviation: Vec<u16>,
    /// Era.getSince(null), before timezone adjustment for local-time eras.
    pub since_millis: i64,
    pub local_time: bool,
    /// Original sinceDate: year, month(1-based), day, hour, minute, second, millis.
    pub since_date: [i32; 7],
}

#[derive(Debug)]
pub struct FormatProfileData {
    profiles: Vec<FormatProfile>,
    japanese_eras: Vec<JapaneseEraInput>,
}

impl FormatProfileData {
    pub fn bundled() -> &'static Self {
        static DATA: OnceLock<FormatProfileData> = OnceLock::new();
        DATA.get_or_init(|| Self::decode(include_bytes!("../data/format-profile-data.bin"))
            .expect("producer-owned fixed-format data must decode"))
    }

    pub fn profiles(&self) -> &[FormatProfile] { &self.profiles }
    pub fn japanese_eras(&self) -> &[JapaneseEraInput] { &self.japanese_eras }

    pub fn by_java_key(&self, key: &[u16]) -> Option<&FormatProfile> {
        self.profiles.iter().find(|profile| profile.java_locale_key == key)
    }

    pub fn by_language_tag(&self, tag: &[u16]) -> Result<Option<&FormatProfile>, AmbiguousLocaleTag> {
        let mut matches = self.profiles.iter().filter(|profile| profile.language_tag == tag);
        let first = matches.next();
        if matches.next().is_some() { Err(AmbiguousLocaleTag) } else { Ok(first) }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(4)? != b"FPF2" { return Err(DecodeError::Magic); }
        let count = reader.count(42)?;
        let mut profiles: Vec<FormatProfile> = Vec::with_capacity(count);
        let mut keys = BTreeSet::new();
        for _ in 0..count {
            let language_tag = reader.text()?;
            let java_locale_key = reader.text()?;
            if let Some(previous) = profiles.last() {
                if (&previous.language_tag, &previous.java_locale_key) >= (&language_tag, &java_locale_key) {
                    return Err(DecodeError::LocaleOrder);
                }
            }
            if !keys.insert(java_locale_key.clone()) { return Err(DecodeError::DuplicateLocaleKey); }
            let calendar_kind = reader.text()?;
            let calendar_class = reader.text()?;
            let number_class = reader.text()?;
            let parse_integer_only = reader.boolean()?;
            let grouping_used = reader.boolean()?;
            let positive_prefix = reader.text()?;
            let positive_suffix = reader.text()?;
            let negative_prefix = reader.text()?;
            let negative_suffix = reader.text()?;
            let exponent_separator = reader.text()?;
            let nan = reader.text()?;
            let infinity = reader.text()?;
            let minus_sign = u16::from_be_bytes(reader.take(2)?.try_into().unwrap());
            let year_long_names = match reader.i32()? {
                -1 => None,
                count if count >= 0 => {
                    let count = reader.checked_count(count, 8)?;
                    let mut names: Vec<(Vec<u16>, i32)> = Vec::with_capacity(count);
                    for _ in 0..count {
                        let name = reader.text()?;
                        let year = reader.i32()?;
                        if names.last().is_some_and(|previous| previous.0 >= name) {
                            return Err(DecodeError::YearNameOrder);
                        }
                        names.push((name, year));
                    }
                    Some(names)
                }
                _ => return Err(DecodeError::InvalidCount),
            };
            profiles.push(FormatProfile { language_tag, java_locale_key, calendar_kind, calendar_class,
                number_class, parse_integer_only, grouping_used, positive_prefix, positive_suffix,
                negative_prefix, negative_suffix, exponent_separator, nan, infinity, minus_sign, year_long_names });
        }
        let count = reader.count(49)?;
        let mut japanese_eras: Vec<JapaneseEraInput> = Vec::with_capacity(count);
        for offset in 0..count {
            let index = reader.i32()?;
            let name = reader.text()?;
            let abbreviation = reader.text()?;
            let since_millis = i64::from_be_bytes(reader.take(8)?.try_into().unwrap());
            let local_time = reader.boolean()?;
            let mut since_date = [0; 7];
            for value in &mut since_date { *value = reader.i32()?; }
            if index as i64 != offset as i64 + 1 || japanese_eras.last().is_some_and(|era| era.since_millis >= since_millis) {
                return Err(DecodeError::EraOrder);
            }
            let [_, month, day, hour, minute, second, millis] = since_date;
            if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(0..=23).contains(&hour)
                || !(0..=59).contains(&minute) || !(0..=59).contains(&second) || !(0..=999).contains(&millis) {
                return Err(DecodeError::InvalidEraDate);
            }
            japanese_eras.push(JapaneseEraInput { index, name, abbreviation, since_millis, local_time, since_date });
        }
        if reader.at != bytes.len() { return Err(DecodeError::TrailingBytes); }
        Ok(Self { profiles, japanese_eras })
    }
}

struct Reader<'a> { bytes: &'a [u8], at: usize }
impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], DecodeError> {
        let end = self.at.checked_add(count).ok_or(DecodeError::Truncated)?;
        let value = self.bytes.get(self.at..end).ok_or(DecodeError::Truncated)?;
        self.at = end;
        Ok(value)
    }
    fn i32(&mut self) -> Result<i32, DecodeError> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn checked_count(&self, count: i32, width: usize) -> Result<usize, DecodeError> {
        let count = usize::try_from(count).map_err(|_| DecodeError::InvalidCount)?;
        if count > (self.bytes.len() - self.at) / width { return Err(DecodeError::Truncated); }
        Ok(count)
    }
    fn count(&mut self, width: usize) -> Result<usize, DecodeError> {
        let value = self.i32()?;
        self.checked_count(value, width)
    }
    fn boolean(&mut self) -> Result<bool, DecodeError> {
        match self.take(1)?[0] { 0 => Ok(false), 1 => Ok(true), _ => Err(DecodeError::InvalidBoolean) }
    }
    fn text(&mut self) -> Result<Vec<u16>, DecodeError> {
        let count = self.count(2)?;
        Ok(self.take(count * 2)?.chunks_exact(2).map(|unit| u16::from_be_bytes([unit[0], unit[1]])).collect())
    }
}
