use std::sync::OnceLock;

static BYTES: &[u8] = include_bytes!("../data/jdk19-case.bin");

#[derive(Clone, Copy, Debug)]
pub(crate) struct Units(&'static [u8]);
impl Units {
    pub fn to_vec(self) -> Vec<u16> {
        self.0
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect()
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ints(&'static [u8]);
impl Ints {
    pub fn len(self) -> usize {
        self.0.len() / 4
    }
    pub fn get(self, index: usize) -> i32 {
        let bytes = &self.0[index * 4..index * 4 + 4];
        i32::from_le_bytes(bytes.try_into().unwrap())
    }
}
#[derive(Debug)]
pub(crate) struct Mapping {
    pub point: u32,
    pub lower: Units,
    pub upper: Units,
}
#[derive(Debug)]
pub(crate) struct Properties {
    pub start: u32,
    pub end: u32,
    pub flags: u32,
}
#[derive(Debug)]
pub(crate) struct Conditional {
    pub point: u32,
    pub language: &'static str,
    pub condition: i32,
    pub lower: Units,
    pub upper: Units,
}
#[derive(Debug)]
pub(crate) struct Compact {
    indices: Ints,
    values: Ints,
}
impl Compact {
    pub fn get(&self, point: u16) -> i32 {
        let offset = (self.indices.get(point as usize >> 7) as u32 & 0xffff) as usize;
        self.values.get(offset + (point as usize & 127))
    }
}
#[derive(Debug)]
pub(crate) struct Dictionary {
    pub categories: Ints,
    pub columns: Compact,
    pub supplementary_columns: Ints,
    pub num_columns: usize,
    pub num_column_groups: usize,
    pub table: Ints,
    pub row_index: Ints,
    pub row_flags: Ints,
    pub row_flags_index: Ints,
    pub row_shifts: Ints,
}
#[derive(Debug)]
pub(crate) struct WordProfile {
    pub hash: &'static str,
    pub num_categories: usize,
    pub categories: Compact,
    pub supplementary_categories: Ints,
    pub states: Ints,
    pub backwards: Ints,
    pub ends: Ints,
    pub lookahead: Ints,
    pub dictionary: Option<Dictionary>,
}
#[derive(Debug)]
pub(crate) struct Tables {
    pub mappings: Vec<Mapping>,
    pub properties: Vec<Properties>,
    pub conditional: Vec<Conditional>,
    pub words: Vec<WordProfile>,
    pub locales: Vec<(&'static str, &'static str)>,
}

struct Reader {
    bytes: &'static [u8],
    offset: usize,
}
impl Reader {
    fn new(bytes: &'static [u8]) -> Self {
        Self { bytes, offset: 0 }
    }
    fn take(&mut self, count: usize) -> &'static [u8] {
        let end = self
            .offset
            .checked_add(count)
            .expect("case data offset overflow");
        let out = self
            .bytes
            .get(self.offset..end)
            .expect("truncated pinned case data");
        self.offset = end;
        out
    }
    fn int(&mut self) -> i32 {
        i32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn count(&mut self) -> usize {
        usize::try_from(self.int()).expect("negative case data length")
    }
    fn units(&mut self) -> Units {
        let n = self.count();
        Units(self.take(n.checked_mul(2).unwrap()))
    }
    fn ints(&mut self) -> Ints {
        let n = self.count();
        Ints(self.take(n.checked_mul(4).unwrap()))
    }
    fn text(&mut self) -> &'static str {
        let n = self.count();
        std::str::from_utf8(self.take(n)).unwrap()
    }
    fn compact(&mut self) -> Compact {
        Compact {
            indices: self.ints(),
            values: self.ints(),
        }
    }
    fn finished(&self) {
        assert_eq!(self.offset, self.bytes.len(), "unconsumed pinned case data");
    }
}

impl Tables {
    fn parse() -> Self {
        let mut reader = Reader::new(BYTES);
        assert_eq!(reader.take(8), b"J2CASE02");
        let mappings: Vec<_> = (0..reader.count())
            .map(|_| Mapping {
                point: reader.int() as u32,
                lower: reader.units(),
                upper: reader.units(),
            })
            .collect();
        assert!(mappings.windows(2).all(|p| p[0].point < p[1].point));
        let properties: Vec<_> = (0..reader.count())
            .map(|_| Properties {
                start: reader.int() as u32,
                end: reader.int() as u32,
                flags: reader.int() as u32,
            })
            .collect();
        assert!(properties.iter().all(|p| p.start <= p.end));
        assert!(properties.windows(2).all(|p| p[0].end < p[1].start));
        let conditional = (0..reader.count())
            .map(|_| Conditional {
                point: reader.int() as u32,
                language: reader.text(),
                condition: reader.int(),
                lower: reader.units(),
                upper: reader.units(),
            })
            .collect();
        let mut words = Vec::new();
        for _ in 0..reader.count() {
            let hash = reader.text();
            let length = reader.count();
            let mut word = Reader::new(reader.take(length));
            let num_categories = word.count();
            let categories = word.compact();
            let supplementary_categories = word.ints();
            let states = word.ints();
            let backwards = word.ints();
            let ends = word.ints();
            let lookahead = word.ints();
            let dictionary = if word.int() == 0 {
                None
            } else {
                Some(Dictionary {
                    categories: word.ints(),
                    columns: word.compact(),
                    supplementary_columns: word.ints(),
                    num_columns: word.count(),
                    num_column_groups: word.count(),
                    table: word.ints(),
                    row_index: word.ints(),
                    row_flags: word.ints(),
                    row_flags_index: word.ints(),
                    row_shifts: word.ints(),
                })
            };
            word.finished();
            assert_eq!(states.len(), ends.len() * num_categories);
            assert_eq!(lookahead.len(), ends.len());
            words.push(WordProfile {
                hash,
                num_categories,
                categories,
                supplementary_categories,
                states,
                backwards,
                ends,
                lookahead,
                dictionary,
            });
        }
        let locales = (0..reader.count())
            .map(|_| (reader.text(), reader.text()))
            .collect();
        reader.finished();
        Self {
            mappings,
            properties,
            conditional,
            words,
            locales,
        }
    }
    pub fn flags(&self, point: u32) -> u32 {
        let index = self.properties.partition_point(|p| p.start <= point);
        index
            .checked_sub(1)
            .and_then(|i| self.properties.get(i))
            .filter(|p| point <= p.end)
            .map_or(0, |p| p.flags)
    }
    pub fn word_for_exact_tag(&self, tag: &str) -> Option<&WordProfile> {
        let hash = self.locales.iter().find(|(locale, _)| *locale == tag)?.1;
        self.words.iter().find(|p| p.hash == hash)
    }
}

pub(crate) fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(Tables::parse)
}

pub(crate) fn supplementary_value(values: Ints, point: u32) -> i32 {
    let mut low = 0;
    let mut high = values.len();
    while low < high {
        let middle = low + (high - low) / 2;
        if (values.get(middle) as u32 >> 8) <= point {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    let value = values.get(
        low.checked_sub(1)
            .expect("missing supplementary case category"),
    ) & 255;
    if value == 255 { -1 } else { value }
}
