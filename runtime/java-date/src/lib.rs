//! Exact available-locale observations from the pinned JDK 19 provider profile.
//!
//! This is a data decoder, not a SimpleDateFormat implementation. Locale lookup
//! accepts only exported exact keys: it supplies no language fallback, locale
//! extension interpretation, runtime default selection or timezone rule engine.
//! The separate `legacy_zone` module supplies pinned immutable offset rules;
//! it does not select defaults or admit Java timezone implementations.
pub mod legacy_zone;
pub mod format_profile;

use std::sync::OnceLock;

const MAGIC: &[u8; 8] = b"JDATE001";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Magic,
    Truncated,
    InvalidIndex,
    InvalidText,
    LocaleOrder,
    TrailingBytes,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid Java date observations: {self:?}")
    }
}
impl std::error::Error for DecodeError {}

/// The array shapes and their order are the original DateFormatSymbols arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum SymbolKind {
    Months = 0,
    ShortMonths = 1,
    Weekdays = 2,
    ShortWeekdays = 3,
    Eras = 4,
    AmPm = 5,
}

/// All original columns are retained. SDF name parsing uses columns 1 through 4;
/// generic names are data only and are not automatically parse alternatives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum ZoneField {
    Id = 0,
    StandardLong = 1,
    StandardShort = 2,
    DaylightLong = 3,
    DaylightShort = 4,
    GenericLong = 5,
    GenericShort = 6,
}

struct LocaleEntry {
    tag: String,
    key: String,
    calendar: String,
    zero_digit: u16,
    symbols: [Box<[u32]>; 6],
    zone_table: u32,
}

/// Immutable indexed UTF-16 data. No native/JVM object identity is implied.
pub struct DateData {
    strings: Vec<Box<[u16]>>,
    rows: Vec<[u32; 7]>,
    tables: Vec<Box<[u32]>>,
    locales: Vec<LocaleEntry>,
}

#[derive(Clone, Copy)]
pub struct LocaleProfile<'a> {
    data: &'a DateData,
    entry: &'a LocaleEntry,
}

#[derive(Clone, Copy)]
pub struct ZoneRow<'a> {
    data: &'a DateData,
    row: &'a [u32; 7],
}

impl DateData {
    pub fn bundled() -> &'static Self {
        static DATA: OnceLock<DateData> = OnceLock::new();
        DATA.get_or_init(|| Self::decode(include_bytes!("../data/date-data.bin"))
            .expect("producer-owned Java date data must decode"))
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(8)? != MAGIC {
            return Err(DecodeError::Magic);
        }
        let mut strings = Vec::new();
        for _ in 0..reader.count(4)? {
            let count = reader.count(2)?;
            let raw = reader.take(count * 2)?;
            strings.push(raw.chunks_exact(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>().into_boxed_slice());
        }
        let mut rows = Vec::new();
        for _ in 0..reader.count(28)? {
            let mut row = [0; 7];
            for cell in &mut row {
                *cell = reader.index(strings.len())?;
            }
            rows.push(row);
        }
        let mut tables = Vec::new();
        for _ in 0..reader.count(4)? {
            let mut table = Vec::new();
            for _ in 0..reader.count(4)? {
                table.push(reader.index(rows.len())?);
            }
            tables.push(table.into_boxed_slice());
        }
        let mut locales: Vec<LocaleEntry> = Vec::new();
        // Each locale contains tag, original key, calendar, zero, six lengths, table.
        for _ in 0..reader.count(42)? {
            let tag_index = reader.index(strings.len())?;
            let key_index = reader.index(strings.len())?;
            let kind_index = reader.index(strings.len())?;
            let tag = String::from_utf16(&strings[tag_index as usize]).map_err(|_| DecodeError::InvalidText)?;
            let key = String::from_utf16(&strings[key_index as usize]).map_err(|_| DecodeError::InvalidText)?;
            let calendar = String::from_utf16(&strings[kind_index as usize]).map_err(|_| DecodeError::InvalidText)?;
            if tag.is_empty() || !tag.is_ascii() || calendar.is_empty() || !calendar.is_ascii() {
                return Err(DecodeError::InvalidText);
            }
            if locales.last().is_some_and(|last| (last.tag.as_str(), last.key.as_str()) >= (tag.as_str(), key.as_str())) {
                return Err(DecodeError::LocaleOrder);
            }
            let raw_zero = reader.take(2)?;
            let zero_digit = u16::from_be_bytes([raw_zero[0], raw_zero[1]]);
            let mut symbols: [Box<[u32]>; 6] = std::array::from_fn(|_| Box::default());
            for group in &mut symbols {
                let mut items = Vec::new();
                for _ in 0..reader.count(4)? {
                    items.push(reader.index(strings.len())?);
                }
                *group = items.into_boxed_slice();
            }
            let zone_table = reader.index(tables.len())?;
            if locales.iter().any(|entry| entry.key == key) {
                return Err(DecodeError::LocaleOrder);
            }
            locales.push(LocaleEntry { tag, key, calendar, zero_digit, symbols, zone_table });
        }
        if reader.at != bytes.len() {
            return Err(DecodeError::TrailingBytes);
        }
        Ok(Self { strings, rows, tables, locales })
    }

    pub fn exact_locale(&self, tag: &str) -> Option<LocaleProfile<'_>> {
        let first = self.locales.partition_point(|entry| entry.tag.as_str() < tag);
        let entry = self.locales.get(first)?;
        if entry.tag != tag || self.locales.get(first + 1).is_some_and(|next| next.tag == tag) {
            return None;
        }
        Some(LocaleProfile { data: self, entry })
    }

    /// The original Locale.toString() key disambiguates legacy locales whose
    /// language tags coincide (no_NO_NY and nn_NO both report nn-NO).
    pub fn exact_java_locale_key(&self, key: &str) -> Option<LocaleProfile<'_>> {
        self.locales.iter().find(|entry| entry.key == key).map(|entry| LocaleProfile { data: self, entry })
    }

    pub fn locales(&self) -> impl ExactSizeIterator<Item = LocaleProfile<'_>> {
        self.locales.iter().map(|entry| LocaleProfile { data: self, entry })
    }

    pub fn string_count(&self) -> usize { self.strings.len() }
    pub fn zone_row_count(&self) -> usize { self.rows.len() }
    pub fn zone_table_count(&self) -> usize { self.tables.len() }
}

impl<'a> LocaleProfile<'a> {
    pub fn tag(self) -> &'a str { &self.entry.tag }
    pub fn java_locale_key(self) -> &'a str { &self.entry.key }
    pub fn calendar_kind(self) -> &'a str { &self.entry.calendar }
    pub fn zero_digit(self) -> u16 { self.entry.zero_digit }
    pub fn symbols(self, kind: SymbolKind) -> impl ExactSizeIterator<Item = &'a [u16]> {
        self.entry.symbols[kind as usize].iter().map(|&index| self.data.strings[index as usize].as_ref())
    }
    pub fn symbol(self, kind: SymbolKind, index: usize) -> Option<&'a [u16]> {
        self.entry.symbols[kind as usize].get(index).map(|&n| self.data.strings[n as usize].as_ref())
    }
    pub fn zone_table_index(self) -> usize { self.entry.zone_table as usize }
    pub fn zone_rows(self) -> impl ExactSizeIterator<Item = ZoneRow<'a>> {
        self.data.tables[self.entry.zone_table as usize].iter()
            .map(|&index| ZoneRow { data: self.data, row: &self.data.rows[index as usize] })
    }
}

impl<'a> ZoneRow<'a> {
    pub fn field(self, field: ZoneField) -> &'a [u16] { &self.data.strings[self.row[field as usize] as usize] }
    pub fn fields(self) -> impl ExactSizeIterator<Item = &'a [u16]> {
        self.row.iter().map(|&index| self.data.strings[index as usize].as_ref())
    }
}

struct Reader<'a> { bytes: &'a [u8], at: usize }
impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.at.checked_add(count).ok_or(DecodeError::Truncated)?;
        let result = self.bytes.get(self.at..end).ok_or(DecodeError::Truncated)?;
        self.at = end;
        Ok(result)
    }
    fn integer(&mut self) -> Result<u32, DecodeError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
    fn count(&mut self, minimum_item_bytes: usize) -> Result<usize, DecodeError> {
        let count = self.integer()? as usize;
        if count > (self.bytes.len() - self.at) / minimum_item_bytes {
            return Err(DecodeError::Truncated);
        }
        Ok(count)
    }
    fn index(&mut self, length: usize) -> Result<u32, DecodeError> {
        let index = self.integer()?;
        if index as usize >= length { Err(DecodeError::InvalidIndex) } else { Ok(index) }
    }
}
