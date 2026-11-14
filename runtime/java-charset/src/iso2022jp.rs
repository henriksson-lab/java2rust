//! Japanese ISO2022 snapshots with explicit current/saved decoder modes.
const ERROR: u32 = 0x80000000;
const HAS: u32 = 0x10000;
const SHIFT: u32 = 0x100000;
const NEED: u32 = 0x400000;
const ROW_INDEX: usize = 24;
const UNMAPPED: usize = 44;
const MALFORMED: usize = 64;
const SINGLES: usize = 84;
const PAIRS: usize = SINGLES + 5 * 256 * 4;
const ESCAPES: usize = PAIRS + 2 * 65536 * 4;
const NODE_BYTES: usize = 257 * 4;
const ESC: [&[u8]; 5] = [b"\x1b(B", b"\x1b(J", b"\x1b(I", b"\x1b$B", b"\x1b$(D"];
pub(crate) struct Table {
    bytes: &'static [u8],
    root: usize,
    encoded: usize,
}
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
impl Table {
    fn new(bytes: &'static [u8]) -> Self {
        assert_eq!(&bytes[..4], b"JJP1");
        let dec = word(bytes, 4);
        let enc = word(bytes, 8);
        let nodes = word(bytes, 12) as usize;
        let root = word(bytes, 16) as usize;
        let rows = word(bytes, 20) as usize;
        let encoded = ESCAPES + nodes * NODE_BYTES;
        assert!(dec & 15 == 15 && enc & 1 != 0 && root < nodes);
        assert_eq!(bytes.len(), encoded + rows * 65536 * 4);
        let valid_encoder = |value: u32| {
            let target = value >> 24;
            assert!(target < 5 && enc & (1 << target) != 0);
            assert!(matches!((value >> 16) & 255, 1 | 2));
        };
        for mode in 0..5 {
            let index = word(bytes, ROW_INDEX + mode * 4);
            if enc & (1 << mode) == 0 {
                assert_eq!(index, u32::MAX);
            } else {
                assert!((index as usize) < rows);
                valid_encoder(word(bytes, UNMAPPED + mode * 4));
                valid_encoder(word(bytes, MALFORMED + mode * 4));
            }
        }
        for offset in (encoded..bytes.len()).step_by(4) {
            valid_encoder(word(bytes, offset));
        }
        for node in 0..nodes {
            for slot in 0..257 {
                let action = word(bytes, ESCAPES + node * NODE_BYTES + slot * 4);
                if action & ERROR == 0 && action & NEED != 0 {
                    assert!(slot > 0 && ((action & 65535) as usize) < node);
                } else {
                    assert!((1..=4).contains(&((action >> 24) & 63)));
                    if action & ERROR == 0 {
                        let target = (action >> 16) & 7;
                        assert!(action & SHIFT != 0 && target < 5 && dec & (1 << target) != 0);
                    }
                }
            }
        }
        Self {
            bytes,
            root,
            encoded,
        }
    }
    fn emit(bytes: &mut Vec<u8>, mode: &mut usize, value: u32) {
        let target = (value >> 24) as usize;
        if target != *mode {
            bytes.extend_from_slice(ESC[target]);
        }
        if (value >> 16) & 255 == 2 {
            bytes.push((value >> 8) as u8);
        }
        bytes.push(value as u8);
        *mode = target;
    }
    pub(crate) fn encode(&self, units: &[u16]) -> Vec<u8> {
        let mut mode = 0;
        let mut bytes = self.encode_chunk(units, &mut mode);
        Self::finish_encoding(&mut mode, &mut bytes);
        bytes
    }
    pub(crate) fn encoding_atom(&self, units: &[u16], mode: usize) -> (Vec<u8>, usize, usize) {
        let mut target = mode;
        let bytes = self.encode_chunk(units, &mut target);
        let prefix = if target != mode { ESC[target].len() } else { 0 };
        (bytes, prefix, target)
    }

    pub(crate) fn encode_chunk(&self, units: &[u16], mode: &mut usize) -> Vec<u8> {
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
                    word(self.bytes, UNMAPPED + *mode * 4)
                } else {
                    word(self.bytes, MALFORMED + *mode * 4)
                }
            } else {
                let row = word(self.bytes, ROW_INDEX + *mode * 4) as usize;
                word(self.bytes, self.encoded + (row * 65536 + unit as usize) * 4)
            };
            Self::emit(&mut bytes, mode, value);
        }
        bytes
    }
    pub(crate) fn finish_encoding(mode: &mut usize, bytes: &mut Vec<u8>) {
        if *mode != 0 {
            bytes.extend_from_slice(ESC[0]);
            *mode = 0;
        }
    }
    pub(crate) fn decode(&self, bytes: &[u8], replacement: &[u16]) -> Vec<u16> {
        self.decode_snapshot_or_probe(bytes, replacement, false)
            .units
    }

    /// Internal ISO-2022-JP candidate probe, starting in ASCII mode.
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
        let (mut mode, mut saved, mut position) = (0, 0, 0);
        while position < bytes.len() {
            let first = bytes[position] as usize;
            if first == 14 {
                saved = mode;
                mode = 2;
                position += 1;
                continue;
            }
            if first == 15 {
                mode = saved;
                position += 1;
                continue;
            }
            let action = if first == 27 {
                let mut node = self.root;
                let mut cursor = position + 1;
                let action = loop {
                    let row = ESCAPES + node * NODE_BYTES;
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
                    let value = word(self.bytes, row + (1 + bytes[cursor] as usize) * 4);
                    cursor += 1;
                    assert!(cursor - position <= 4);
                    if value & ERROR != 0 || value & NEED == 0 {
                        break value;
                    }
                    node = (value & 65535) as usize;
                };
                if action & ERROR == 0 {
                    mode = ((action >> 16) & 7) as usize;
                }
                action
            } else if mode >= 3 && position + 1 < bytes.len() {
                word(
                    self.bytes,
                    PAIRS
                        + (((mode - 3) * 65536) + (first << 8) + bytes[position + 1] as usize) * 4,
                )
            } else {
                if probe && mode >= 3 && first < 128 {
                    return crate::japanese_auto::Probe {
                        consumed: position,
                        error: false,
                        units,
                    };
                }
                word(self.bytes, SINGLES + (mode * 256 + first) * 4)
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
            } else if first != 27 && action & HAS != 0 {
                units.push(action as u16);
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
        ($($name:literal),* $(,)?) => { [$(($name,include_bytes!(concat!("../data/iso2022jp/",$name,".jjp")).as_slice())),*] };
    }
    tables![
        "ISO-2022-JP",
        "ISO-2022-JP-2",
        "x-windows-50220",
        "x-windows-50221",
        "x-windows-iso2022jp"
    ]
    .into_iter()
    .map(|(name, bytes)| (name, Table::new(bytes)))
}
