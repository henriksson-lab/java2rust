//! Public-JDK-derived stateless token tables, including malformed lengths.
//! This snapshot engine does not stand in for a streaming codec lifecycle.

pub(crate) struct Table {
    bytes: &'static [u8],
    rows: usize,
    mappings: usize,
    sequences: usize,
    sequence_count: usize,
    combinations: usize,
    combination_count: usize,
}

const SINGLES: usize = 12;
const PREFIXES: usize = SINGLES + 256 * 4;
const ROWS: usize = PREFIXES + 256 * 4;

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

impl Table {
    fn new(bytes: &'static [u8]) -> Self {
        assert!(
            matches!(&bytes[..4], b"JDB1" | b"JDB2" | b"JDB3"),
            "generated double-byte table format"
        );
        let rows = word(bytes, 4) as usize;
        let mappings = word(bytes, 8) as usize;
        let end = ROWS + rows * 1024 + mappings * 8;
        let (sequences, sequence_count, combinations, combination_count) = if &bytes[..4] == b"JDB3"
        {
            let count = word(bytes, end) as usize;
            let sequences = end + 4;
            let combinations = sequences + count * 8 + 4;
            let combined_count = word(bytes, combinations - 4) as usize;
            assert_eq!(bytes.len(), combinations + combined_count * 8);
            (sequences, count, combinations, combined_count)
        } else {
            assert_eq!(bytes.len(), end);
            (end, 0, end, 0)
        };
        let table = Self {
            bytes,
            rows,
            mappings,
            sequences,
            sequence_count,
            combinations,
            combination_count,
        };
        let mut previous = None;
        for index in 0..mappings {
            let (unit, value) = table.mapping(index);
            assert!(unit <= 0x10ffff && !(0xd800..=0xdfff).contains(&unit));
            if &bytes[..4] == b"JDB1" {
                assert!(unit <= 65535);
            }
            assert!(previous.is_none_or(|old| old < unit));
            assert!(matches!(value >> 16, 1 | 2));
            previous = Some(unit);
        }
        for first in 0..256 {
            let prefix = word(bytes, PREFIXES + first * 4);
            if prefix & 0x80000000 == 0 {
                assert!((prefix as usize) < rows);
            }
        }
        for index in 0..sequence_count {
            for offset in [0, 4] {
                let unit = word(bytes, sequences + index * 8 + offset);
                assert!(unit <= 65535 && !(0xd800..=0xdfff).contains(&unit));
            }
        }
        let mut previous = None;
        for index in 0..combination_count {
            let offset = combinations + index * 8;
            let key = word(bytes, offset);
            assert!(previous.is_none_or(|old| old < key));
            assert!(matches!(word(bytes, offset + 4) >> 16, 1 | 2));
            for unit in [key >> 16, key & 65535] {
                assert!(!(0xd800..=0xdfff).contains(&unit));
            }
            previous = Some(key);
        }
        table
    }

    fn mapping(&self, index: usize) -> (u32, u32) {
        let offset = ROWS + self.rows * 1024 + index * 8;
        (word(self.bytes, offset), word(self.bytes, offset + 4))
    }

    fn encoded(&self, unit: u32) -> Option<u32> {
        self.find(ROWS + self.rows * 1024, self.mappings, unit)
    }

    fn find(&self, offset: usize, count: usize, unit: u32) -> Option<u32> {
        let mut start = 0;
        let mut end = count;
        while start < end {
            let middle = start + (end - start) / 2;
            let key = word(self.bytes, offset + middle * 8);
            match key.cmp(&unit) {
                std::cmp::Ordering::Equal => {
                    return Some(word(self.bytes, offset + middle * 8 + 4));
                }
                std::cmp::Ordering::Less => start = middle + 1,
                std::cmp::Ordering::Greater => end = middle,
            }
        }
        None
    }

    pub(crate) fn encode(&self, units: &[u16], replacement: &[u8]) -> Vec<u8> {
        self.encode_chunk(units, replacement, &mut None, true)
    }

    pub(crate) fn combination_prefix(&self, unit: u16) -> bool {
        let key = (unit as u32) << 16;
        let (mut start, mut end) = (0, self.combination_count);
        while start < end {
            let middle = start + (end - start) / 2;
            if word(self.bytes, self.combinations + middle * 8) < key {
                start = middle + 1;
            } else {
                end = middle;
            }
        }
        start < self.combination_count
            && word(self.bytes, self.combinations + start * 8) >> 16 == unit as u32
    }

    pub(crate) fn combination_bytes(&self, first: u16, second: u16) -> Option<Vec<u8>> {
        let value = self.find(
            self.combinations,
            self.combination_count,
            ((first as u32) << 16) | second as u32,
        )?;
        let mut bytes = Vec::with_capacity(2);
        if value >> 16 == 2 {
            bytes.push((value >> 8) as u8);
        }
        bytes.push(value as u8);
        Some(bytes)
    }

    pub(crate) fn encode_chunk(
        &self,
        units: &[u16],
        replacement: &[u8],
        pending: &mut Option<u16>,
        end: bool,
    ) -> Vec<u8> {
        let mut input = Vec::with_capacity(units.len() + 1);
        input.extend(pending.take());
        input.extend_from_slice(units);
        let units = input.as_slice();
        let mut bytes = Vec::with_capacity(units.len());
        let mut position = 0;
        while position < units.len() {
            let unit = units[position];
            if !end
                && position + 1 == units.len()
                && ((0xd800..=0xdbff).contains(&unit) || self.combination_prefix(unit))
            {
                *pending = Some(unit);
                break;
            }
            position += 1;
            if position < units.len() {
                let key = ((unit as u32) << 16) | units[position] as u32;
                if let Some(value) = self.find(self.combinations, self.combination_count, key) {
                    if value >> 16 == 2 {
                        bytes.push((value >> 8) as u8);
                    }
                    bytes.push(value as u8);
                    position += 1;
                    continue;
                }
            }
            let mut point = unit as u32;
            if (0xd800..=0xdfff).contains(&unit) {
                if unit <= 0xdbff
                    && position < units.len()
                    && (0xdc00..=0xdfff).contains(&units[position])
                {
                    point = 0x10000
                        + (((unit as u32 - 0xd800) << 10) | (units[position] as u32 - 0xdc00));
                    position += 1;
                } else {
                    bytes.extend_from_slice(replacement);
                    continue;
                }
            }
            if let Some(value) = self.encoded(point) {
                if value >> 16 == 2 {
                    bytes.push((value >> 8) as u8);
                }
                bytes.push(value as u8);
            } else {
                bytes.extend_from_slice(replacement);
            }
        }
        bytes
    }

    pub(crate) fn decode(&self, bytes: &[u8], replacement: &[u16]) -> Vec<u16> {
        self.decode_snapshot_or_probe(bytes, replacement, false)
            .units
    }

    /// Internal Shift_JIS candidate probe: REPORT with endOfInput=false.
    /// This does not expose a reusable CharsetDecoder lifecycle.
    pub(crate) fn japanese_probe(&self, bytes: &[u8]) -> crate::japanese_auto::Probe {
        self.decode_snapshot_or_probe(bytes, &[], true)
    }

    fn decode_snapshot_or_probe(
        &self,
        bytes: &[u8],
        replacement: &[u16],
        probe: bool,
    ) -> crate::japanese_auto::Probe {
        let mut units = Vec::with_capacity(bytes.len());
        let mut position = 0;
        while position < bytes.len() {
            let first = bytes[position] as usize;
            let action = if position + 1 == bytes.len() {
                word(self.bytes, SINGLES + first * 4)
            } else {
                let prefix = word(self.bytes, PREFIXES + first * 4);
                if prefix & 0x80000000 != 0 {
                    prefix & 0x7fffffff
                } else {
                    word(
                        self.bytes,
                        ROWS + prefix as usize * 1024 + bytes[position + 1] as usize * 4,
                    )
                }
            };
            if probe && action & 0x80000000 != 0 {
                return crate::japanese_auto::Probe {
                    consumed: position,
                    error: position + 1 != bytes.len(),
                    units,
                };
            }
            let consumed = ((action >> 24) & 63) as usize;
            assert!((1..=2).contains(&consumed) && position + consumed <= bytes.len());
            if action & 0x80000000 != 0 {
                units.extend_from_slice(replacement);
            } else if action & 0x800000 != 0 {
                let index = (action & 0x1fffff) as usize;
                assert!(index < self.sequence_count);
                units.extend([
                    word(self.bytes, self.sequences + index * 8) as u16,
                    word(self.bytes, self.sequences + index * 8 + 4) as u16,
                ]);
            } else {
                let point = action & 0x1fffff;
                if point <= 0xffff {
                    units.push(point as u16);
                } else {
                    assert!(point <= 0x10ffff);
                    let value = point - 0x10000;
                    units.extend([
                        0xd800 | (value >> 10) as u16,
                        0xdc00 | (value & 1023) as u16,
                    ]);
                }
            }
            position += consumed;
        }
        crate::japanese_auto::Probe {
            consumed: position,
            error: false,
            units,
        }
    }
}

pub(crate) fn profiles() -> impl Iterator<Item = (&'static str, Table)> {
    macro_rules! tables {
        ($folder:literal; $($name:literal),* $(,)?) => { [$(($name, include_bytes!(concat!("../data/", $folder, "/", $name, ".jdb")).as_slice())),*] };
    }
    tables!["double-byte";
        "Big5",
        "EUC-KR",
        "GB2312",
        "GBK",
        "JIS_X0212-1990",
        "Shift_JIS",
        "windows-31j",
        "x-Big5-Solaris",
        "x-IBM1381",
        "x-IBM1383",
        "x-IBM300",
        "x-IBM834",
        "x-IBM942",
        "x-IBM942C",
        "x-IBM943",
        "x-IBM943C",
        "x-IBM948",
        "x-IBM949",
        "x-IBM949C",
        "x-IBM950",
        "x-IBM970",
        "x-JIS0208",
        "x-Johab",
        "x-mswin-936",
        "x-PCK",
        "x-windows-949",
        "x-windows-950",
    ]
    .into_iter()
    .chain(tables!["hkscs"; "Big5-HKSCS", "x-Big5-HKSCS-2001", "x-MS950-HKSCS", "x-MS950-HKSCS-XP"])
    .chain(tables!["jis"; "x-MS932_0213", "x-SJIS_0213"])
    .map(|(name, bytes)| (name, Table::new(bytes)))
}
