//! Bounded stateless prefix graphs with exact terminal error consumption.

pub(crate) struct Table {
    bytes: &'static [u8],
    nodes: usize,
    root: usize,
    mappings: usize,
}
const NEED: u32 = 0x400000;
const ERROR: u32 = 0x80000000;
const ROW_BYTES: usize = 257 * 4;
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
impl Table {
    fn new(bytes: &'static [u8]) -> Self {
        assert_eq!(&bytes[..4], b"EUC1");
        let nodes = word(bytes, 4) as usize;
        let root = word(bytes, 8) as usize;
        let mappings = word(bytes, 12) as usize;
        assert!(root < nodes);
        assert_eq!(bytes.len(), 16 + nodes * ROW_BYTES + mappings * 12);
        for node in 0..nodes {
            for slot in 0..257 {
                let action = word(bytes, 16 + node * ROW_BYTES + slot * 4);
                if action & ERROR == 0 && action & NEED != 0 {
                    assert!(slot > 0 && ((action & 0x1fffff) as usize) < node);
                } else if action == 0 {
                    assert!(node == root && slot == 0);
                } else {
                    assert!((1..=4).contains(&((action >> 24) & 63)));
                    if action & ERROR == 0 {
                        assert!(action & 0x1fffff <= 0x10ffff);
                    }
                }
            }
        }
        let mut previous = None;
        for index in 0..mappings {
            let offset = 16 + nodes * ROW_BYTES + index * 12;
            let key = word(bytes, offset);
            assert!(key <= 0x10ffff && !(0xd800..=0xdfff).contains(&key));
            assert!(previous.is_none_or(|old| old < key));
            assert!((1..=4).contains(&word(bytes, offset + 4)));
            previous = Some(key);
        }
        Self {
            bytes,
            nodes,
            root,
            mappings,
        }
    }
    fn encoded(&self, point: u32) -> Option<&'static [u8]> {
        let (mut start, mut end) = (0, self.mappings);
        while start < end {
            let middle = start + (end - start) / 2;
            let offset = 16 + self.nodes * ROW_BYTES + middle * 12;
            match word(self.bytes, offset).cmp(&point) {
                std::cmp::Ordering::Less => start = middle + 1,
                std::cmp::Ordering::Greater => end = middle,
                std::cmp::Ordering::Equal => {
                    let length = word(self.bytes, offset + 4) as usize;
                    return Some(&self.bytes[offset + 8..offset + 8 + length]);
                }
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
            if let Some(encoded) = self.encoded(point) {
                // The stored word is little endian; its low bytes are the
                // encoded sequence in reverse network order.
                bytes.extend(encoded.iter().rev().copied());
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

    /// Internal EUC-JP candidate probe, with incomplete tokens unconsumed.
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
            let mut node = self.root;
            let mut cursor = position;
            let action = loop {
                let row = 16 + node * ROW_BYTES;
                if cursor == bytes.len() {
                    if probe {
                        return crate::japanese_auto::Probe {
                            consumed: position,
                            error: false,
                            units,
                        };
                    }
                    break word(self.bytes, row);
                }
                let action = word(self.bytes, row + (1 + bytes[cursor] as usize) * 4);
                cursor += 1;
                assert!(cursor - position <= 4);
                if action & ERROR != 0 || action & NEED == 0 {
                    break action;
                }
                node = (action & 0x1fffff) as usize;
            };
            if probe && action & ERROR != 0 {
                return crate::japanese_auto::Probe {
                    consumed: position,
                    error: true,
                    units,
                };
            }
            let consumed = ((action >> 24) & 63) as usize;
            assert!((1..=4).contains(&consumed) && position + consumed <= bytes.len());
            if action & ERROR != 0 {
                units.extend_from_slice(replacement);
            } else {
                let point = action & 0x1fffff;
                if point <= 0xffff {
                    units.push(point as u16);
                } else {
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
        ($($name:literal),* $(,)?) => { [$(($name,include_bytes!(concat!("../data/euc/",$name,".euc")).as_slice())),*] };
    }
    tables![
        "EUC-JP",
        "x-euc-jp-linux",
        "x-eucJP-Open",
        "x-IBM29626C",
        "x-IBM33722",
        "x-IBM964",
        "x-EUC-TW"
    ]
    .into_iter()
    .map(|(name, bytes)| (name, Table::new(bytes)))
}
