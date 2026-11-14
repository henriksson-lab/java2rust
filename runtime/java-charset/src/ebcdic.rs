//! Two-mode EBCDIC snapshots, preserving shift/error/replacement state.
const ERROR: u32 = 0x80000000;
const HAS_UNIT: u32 = 0x10000;
const DOUBLE: u32 = 0x20000;
const SINGLES: usize = 8;
const PAIRS: usize = SINGLES + 2 * 256 * 4;
const MAPPINGS: usize = PAIRS + 65536 * 4;
pub(crate) struct Table {
    bytes: &'static [u8],
    mappings: usize,
}
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
impl Table {
    fn new(bytes: &'static [u8]) -> Self {
        assert_eq!(&bytes[..4], b"EBC1");
        let mappings = word(bytes, 4) as usize;
        assert_eq!(bytes.len(), MAPPINGS + mappings * 8);
        for offset in (SINGLES..MAPPINGS).step_by(4) {
            let action = word(bytes, offset);
            assert!((1..=2).contains(&((action >> 24) & 63)));
            assert!(action & ERROR == 0 || action & HAS_UNIT == 0);
        }
        let mut previous = None;
        for index in 0..mappings {
            let key = word(bytes, MAPPINGS + index * 8);
            assert!(key <= 65535 && !(0xd800..=0xdfff).contains(&key));
            assert!(previous.is_none_or(|old| old < key));
            assert!(matches!(word(bytes, MAPPINGS + index * 8 + 4) >> 16, 1 | 2));
            previous = Some(key);
        }
        Self { bytes, mappings }
    }
    fn mapping(&self, unit: u16) -> Option<u32> {
        let (mut start, mut end) = (0, self.mappings);
        while start < end {
            let middle = start + (end - start) / 2;
            let offset = MAPPINGS + middle * 8;
            match word(self.bytes, offset).cmp(&(unit as u32)) {
                std::cmp::Ordering::Less => start = middle + 1,
                std::cmp::Ordering::Greater => end = middle,
                std::cmp::Ordering::Equal => return Some(word(self.bytes, offset + 4)),
            }
        }
        None
    }
    pub(crate) fn encode(&self, units: &[u16], replacement: &[u8]) -> Vec<u8> {
        let mut db = false;
        let mut bytes = self.encode_chunk(units, replacement, &mut db);
        Self::finish_encoding(&mut db, &mut bytes);
        bytes
    }
    pub(crate) fn encode_chunk(&self, units: &[u16], replacement: &[u8], db: &mut bool) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(units.len());
        let mut position = 0;
        while position < units.len() {
            let unit = units[position];
            position += 1;
            let value = if (0xd800..=0xdfff).contains(&unit) {
                if unit <= 0xdbff
                    && position < units.len()
                    && (0xdc00..=0xdfff).contains(&units[position])
                {
                    position += 1;
                }
                None
            } else {
                self.mapping(unit)
            };
            let Some(value) = value else {
                // Java replacement inserts raw bytes in the current mode.
                bytes.extend_from_slice(replacement);
                continue;
            };
            let target = value >> 16 == 2;
            if *db != target {
                bytes.push(if target { 14 } else { 15 });
            }
            if target {
                bytes.push((value >> 8) as u8);
            }
            bytes.push(value as u8);
            *db = target;
        }
        bytes
    }
    pub(crate) fn finish_encoding(db: &mut bool, bytes: &mut Vec<u8>) {
        if *db {
            bytes.push(15);
            *db = false;
        }
    }
    pub(crate) fn decode(&self, bytes: &[u8], replacement: &[u16]) -> Vec<u16> {
        let mut units = Vec::with_capacity(bytes.len());
        let mut db = false;
        let mut position = 0;
        while position < bytes.len() {
            let action = if db && position + 1 < bytes.len() {
                word(
                    self.bytes,
                    PAIRS + (((bytes[position] as usize) << 8) | bytes[position + 1] as usize) * 4,
                )
            } else {
                word(
                    self.bytes,
                    SINGLES + ((usize::from(db) * 256) + bytes[position] as usize) * 4,
                )
            };
            let consumed = ((action >> 24) & 63) as usize;
            assert!((1..=2).contains(&consumed) && position + consumed <= bytes.len());
            if action & ERROR != 0 {
                units.extend_from_slice(replacement);
            } else if action & HAS_UNIT != 0 {
                units.push(action as u16);
            }
            db = action & DOUBLE != 0;
            position += consumed;
        }
        units
    }
}
pub(crate) fn profiles() -> impl Iterator<Item = (&'static str, Table)> {
    macro_rules! tables {
        ($($name:literal),* $(,)?) => { [$(($name,include_bytes!(concat!("../data/ebcdic/",$name,".ebc")).as_slice())),*] };
    }
    tables![
        "x-IBM1364",
        "x-IBM930",
        "x-IBM933",
        "x-IBM935",
        "x-IBM937",
        "x-IBM939"
    ]
    .into_iter()
    .map(|(name, bytes)| (name, Table::new(bytes)))
}
