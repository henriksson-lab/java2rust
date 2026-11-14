//! Korean/Chinese ISO2022 snapshots with observed post-error decoder state.
const ERROR: u32 = 0x80000000;
const HAS: u32 = 0x10000;
const NEED: u32 = 0x400000;
const SINGLES: usize = 28;
const PAIRS: usize = SINGLES + 4 * 256 * 8;
const ESCAPES: usize = PAIRS + 2 * 65536 * 8;
const NODE_BYTES: usize = 257 * 8;
pub(crate) struct Table {
    bytes: &'static [u8],
    root: usize,
    encoded: usize,
    can_encode: bool,
    primary: u8,
}
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
fn packed(bytes: &[u8], offset: usize) -> (u32, u32) {
    (word(bytes, offset), word(bytes, offset + 4))
}
impl Table {
    fn new(bytes: &'static [u8]) -> Self {
        assert_eq!(&bytes[..4], b"ICK2");
        let states = if word(bytes, 4) != 0 { 2 } else { 4 };
        let can_encode = word(bytes, 8) != 0;
        let nodes = word(bytes, 12) as usize;
        let root = word(bytes, 16) as usize;
        let primary = word(bytes, 24) as u8;
        assert!(root < nodes && matches!(primary, 65 | 67 | 71));
        let encoded = ESCAPES + nodes * NODE_BYTES;
        assert_eq!(
            bytes.len(),
            encoded + if can_encode { 65536 * 4 } else { 0 }
        );
        let valid = |action: u32, next: u32, limit: u32| {
            assert!((1..=limit).contains(&((action >> 24) & 63)));
            assert!(next < states);
        };
        for state in 0..states {
            for byte in 0..256 {
                if byte != 27 {
                    let (action, next) =
                        packed(bytes, SINGLES + ((state as usize) * 256 + byte) * 8);
                    valid(action, next, 1);
                }
            }
        }
        for plane in 0..states / 2 {
            for pair in 0..65536 {
                if matches!(pair >> 8, 14 | 15 | 27) {
                    continue;
                }
                let (action, next) = packed(bytes, PAIRS + ((plane as usize) * 65536 + pair) * 8);
                valid(action, next, 2);
            }
        }
        for node in 0..nodes {
            for slot in 0..257 {
                let (action, map) = packed(bytes, ESCAPES + node * NODE_BYTES + slot * 8);
                if action & ERROR == 0 && action & NEED != 0 {
                    assert!(slot > 0 && ((action & 65535) as usize) < node);
                } else {
                    for state in 0..states {
                        valid(action, (map >> (state * 2)) & 3, 4);
                    }
                }
            }
        }
        if can_encode {
            for unit in 0..65536 {
                let value = word(bytes, encoded + unit * 4);
                if value != 0 {
                    let kind = value >> 24;
                    assert!(kind <= 3 && ((value >> 16) & 255) == if kind == 0 { 1 } else { 2 });
                }
            }
        }
        Self {
            bytes,
            root,
            encoded,
            can_encode,
            primary,
        }
    }
    pub(crate) fn can_encode(&self) -> bool {
        self.can_encode
    }
    pub(crate) fn encode(&self, units: &[u16], replacement: &[u8]) -> Vec<u8> {
        self.encode_chunk(units, replacement, &mut false, &mut 0)
    }
    pub(crate) fn encode_chunk(
        &self,
        units: &[u16],
        replacement: &[u8],
        shift: &mut bool,
        flags: &mut u8,
    ) -> Vec<u8> {
        assert!(self.can_encode);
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
                0
            } else {
                word(self.bytes, self.encoded + unit as usize * 4)
            };
            if value == 0 {
                bytes.extend_from_slice(replacement);
                continue;
            }
            let kind = value >> 24;
            if kind == 0 {
                if *shift {
                    bytes.push(15);
                    *shift = false;
                }
                bytes.push(value as u8);
                if unit == 10 {
                    *flags = 0;
                }
            } else {
                let bit = 1 << (kind - 1);
                if *flags & bit == 0 {
                    if kind == 1 {
                        bytes.extend_from_slice(&[27, 36, 41, self.primary]);
                    } else {
                        bytes.extend_from_slice(if kind == 2 { b"\x1b$*H" } else { b"\x1b$+I" });
                    }
                    *flags |= bit;
                }
                if kind == 1 {
                    if !*shift {
                        bytes.push(14);
                        *shift = true;
                    }
                } else {
                    bytes.extend([27, if kind == 2 { 78 } else { 79 }]);
                }
                bytes.extend([(value >> 8) as u8, value as u8]);
            }
        }
        bytes
    }
    pub(crate) fn decode(&self, bytes: &[u8], replacement: &[u16]) -> Vec<u16> {
        let mut units = Vec::with_capacity(bytes.len());
        let mut state = 0usize;
        let mut position = 0;
        while position < bytes.len() {
            let first = bytes[position] as usize;
            let (action, next) = if first == 27 {
                let mut node = self.root;
                let mut cursor = position + 1;
                let (action, map) = loop {
                    let row = ESCAPES + node * NODE_BYTES;
                    if cursor == bytes.len() {
                        break packed(self.bytes, row);
                    }
                    let (action, map) = packed(self.bytes, row + (1 + bytes[cursor] as usize) * 8);
                    cursor += 1;
                    assert!(cursor - position <= 4);
                    if action & ERROR != 0 || action & NEED == 0 {
                        break (action, map);
                    }
                    node = (action & 65535) as usize;
                };
                (action, (map >> (state * 2)) & 3)
            } else if state & 1 != 0 && !matches!(first, 14 | 15) && position + 1 < bytes.len() {
                packed(
                    self.bytes,
                    PAIRS
                        + (((state >> 1) * 65536) + (first << 8) + bytes[position + 1] as usize)
                            * 8,
                )
            } else {
                packed(self.bytes, SINGLES + (state * 256 + first) * 8)
            };
            let consumed = ((action >> 24) & 63) as usize;
            assert!((1..=4).contains(&consumed) && position + consumed <= bytes.len());
            if action & ERROR != 0 {
                units.extend_from_slice(replacement);
            } else if action & HAS != 0 {
                units.push(action as u16);
            }
            state = next as usize;
            position += consumed;
        }
        units
    }
}
pub(crate) fn profiles() -> impl Iterator<Item = (&'static str, Table)> {
    macro_rules! tables {($($name:literal),* $(,)?)=>{[$(($name,include_bytes!(concat!("../data/iso2022cnkr/",$name,".ick")).as_slice())),*]};}
    tables![
        "ISO-2022-KR",
        "ISO-2022-CN",
        "x-ISO-2022-CN-CNS",
        "x-ISO-2022-CN-GB"
    ]
    .into_iter()
    .map(|(name, bytes)| (name, Table::new(bytes)))
}
