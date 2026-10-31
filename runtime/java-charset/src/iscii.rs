//! Learned ISCII snapshot context with explicit terminal output.
const HEADER: usize = 16;
const ROW_BYTES: usize = 4 + 256 * 12;
pub(crate) struct Table {
    bytes: &'static [u8],
    outputs: Vec<(usize, usize)>,
    encoded: usize,
    mappings: usize,
}
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
impl Table {
    fn new(bytes: &'static [u8]) -> Self {
        assert_eq!(&bytes[..4], b"ISC1");
        let states = word(bytes, 4) as usize;
        let count = word(bytes, 8) as usize;
        let mappings = word(bytes, 12) as usize;
        assert!(states > 0 && count > 0);
        let mut cursor = HEADER + states * ROW_BYTES;
        let mut outputs = Vec::with_capacity(count);
        for _ in 0..count {
            let length = word(bytes, cursor) as usize;
            cursor += 4;
            outputs.push((cursor, length));
            for index in 0..length {
                assert!(word(bytes, cursor + index * 4) <= 65535);
            }
            cursor += length * 4;
        }
        assert_eq!(bytes.len(), cursor + mappings * 8);
        for state in 0..states {
            let row = HEADER + state * ROW_BYTES;
            assert!((word(bytes, row) as usize) < count);
            for next in 0..256 {
                let offset = row + 4 + next * 12;
                assert!((word(bytes, offset) as usize) < states);
                assert!((word(bytes, offset + 4) as usize) < count);
                let report = word(bytes, offset + 8);
                assert!(report & 3 <= 2 && report >> 8 <= 1);
            }
        }
        let mut previous = None;
        for index in 0..mappings {
            let offset = cursor + index * 8;
            let key = word(bytes, offset);
            assert!(key <= 65535 && !(0xd800..=0xdfff).contains(&key));
            assert!(previous.is_none_or(|old| old < key));
            assert!(matches!(word(bytes, offset + 4) >> 16, 1 | 2));
            previous = Some(key);
        }
        Self {
            bytes,
            outputs,
            encoded: cursor,
            mappings,
        }
    }
    fn append(&self, out: &mut Vec<u16>, id: usize) {
        let (offset, length) = self.outputs[id];
        for index in 0..length {
            out.push(word(self.bytes, offset + index * 4) as u16);
        }
    }
    fn mapping(&self, unit: u16) -> Option<u32> {
        let (mut start, mut end) = (0, self.mappings);
        while start < end {
            let middle = start + (end - start) / 2;
            let offset = self.encoded + middle * 8;
            match word(self.bytes, offset).cmp(&(unit as u32)) {
                std::cmp::Ordering::Less => start = middle + 1,
                std::cmp::Ordering::Greater => end = middle,
                std::cmp::Ordering::Equal => return Some(word(self.bytes, offset + 4)),
            }
        }
        None
    }
    pub(crate) fn encode(&self, units: &[u16], replacement: &[u8]) -> Vec<u8> {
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
            if let Some(value) = value {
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
    pub(crate) fn decode(&self, bytes: &[u8]) -> Vec<u16> {
        let mut units = Vec::with_capacity(bytes.len());
        let mut state = 0;
        for &byte in bytes {
            let offset = HEADER + state * ROW_BYTES + 4 + byte as usize * 12;
            self.append(&mut units, word(self.bytes, offset + 4) as usize);
            state = word(self.bytes, offset) as usize;
        }
        self.append(
            &mut units,
            word(self.bytes, HEADER + state * ROW_BYTES) as usize,
        );
        units
    }
}
pub(crate) fn profile() -> Table {
    Table::new(include_bytes!("../data/iscii/ISCII91.isc"))
}
