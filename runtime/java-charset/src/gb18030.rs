//! Pinned independent encoder/decoder ranges and observed malformed grammar.
const NEED: u32 = 0x400000;
const ERROR: u32 = 0x80000000;
const SINGLES: usize = 24;
const PAIRS: usize = SINGLES + 256 * 4;
const THIRDS: usize = PAIRS + 65536 * 4;
const SUFFIXES: usize = THIRDS + 256 * 4;
const SHORTS: usize = SUFFIXES + 65536 * 4;

pub(crate) struct Table {
    bytes: &'static [u8],
    shorts: usize,
    decoded: usize,
    decoder_ranges: usize,
    encoded: usize,
    encoder_ranges: usize,
}
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
fn quad(mut pointer: u32) -> [u8; 4] {
    assert!(pointer < 1587600);
    let last = 0x30 + (pointer % 10) as u8;
    pointer /= 10;
    let third = 0x81 + (pointer % 126) as u8;
    pointer /= 126;
    [
        0x81 + (pointer / 10) as u8,
        0x30 + (pointer % 10) as u8,
        third,
        last,
    ]
}
impl Table {
    fn new(bytes: &'static [u8]) -> Self {
        assert_eq!(&bytes[..4], b"GBR1");
        let shorts = word(bytes, 4) as usize;
        let decoder_ranges = word(bytes, 8) as usize;
        let encoder_ranges = word(bytes, 12) as usize;
        let decoded = SHORTS + shorts * 12;
        let encoded = decoded + decoder_ranges * 12;
        assert_eq!(bytes.len(), encoded + encoder_ranges * 12);
        let mut previous = None;
        for i in 0..shorts {
            let offset = SHORTS + i * 12;
            let key = word(bytes, offset);
            assert!(key <= 0x10ffff && !(0xd800..=0xdfff).contains(&key));
            assert!(previous.is_none_or(|old| old < key));
            assert!(matches!(word(bytes, offset + 4), 1 | 2));
            previous = Some(key);
        }
        for (offset, count, decoder) in [
            (decoded, decoder_ranges, true),
            (encoded, encoder_ranges, false),
        ] {
            let mut previous_end = 0;
            for index in 0..count {
                let row = offset + index * 12;
                let (start, end, value) =
                    (word(bytes, row), word(bytes, row + 4), word(bytes, row + 8));
                assert!(start >= previous_end && end > start);
                if decoder {
                    assert_eq!(start, previous_end);
                    assert!(end <= 1587600);
                } else {
                    assert!(end <= 0x110000 && value + end - start <= 1587600);
                }
                previous_end = end;
            }
            if decoder {
                assert_eq!(previous_end, 1587600);
            }
        }
        for index in 0..65536 {
            if word(bytes, PAIRS + index * 4) == NEED {
                assert!(
                    (0x81..=0xfe).contains(&(index >> 8)) && (0x30..=0x39).contains(&(index & 255))
                );
            }
            if word(bytes, SUFFIXES + index * 4) == NEED {
                assert!(
                    (0x81..=0xfe).contains(&(index >> 8)) && (0x30..=0x39).contains(&(index & 255))
                );
            }
        }
        Self {
            bytes,
            shorts,
            decoded,
            decoder_ranges,
            encoded,
            encoder_ranges,
        }
    }
    fn range(&self, offset: usize, count: usize, key: u32) -> Option<u32> {
        let (mut start, mut end) = (0, count);
        while start < end {
            let middle = start + (end - start) / 2;
            let row = offset + middle * 12;
            if key < word(self.bytes, row) {
                end = middle;
            } else if key >= word(self.bytes, row + 4) {
                start = middle + 1;
            } else {
                let value = word(self.bytes, row + 8);
                return Some(if value & ERROR != 0 {
                    value
                } else {
                    value + key - word(self.bytes, row)
                });
            }
        }
        None
    }
    fn short(&self, key: u32) -> Option<(usize, u32)> {
        let (mut start, mut end) = (0, self.shorts);
        while start < end {
            let middle = start + (end - start) / 2;
            let row = SHORTS + middle * 12;
            match word(self.bytes, row).cmp(&key) {
                std::cmp::Ordering::Less => start = middle + 1,
                std::cmp::Ordering::Greater => end = middle,
                std::cmp::Ordering::Equal => {
                    return Some((
                        word(self.bytes, row + 4) as usize,
                        word(self.bytes, row + 8),
                    ));
                }
            }
        }
        None
    }
    pub(crate) fn encode(&self, units: &[u16], replacement: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(units.len());
        for scalar in char::decode_utf16(units.iter().copied()) {
            let Ok(scalar) = scalar else {
                bytes.extend_from_slice(replacement);
                continue;
            };
            let point = scalar as u32;
            if let Some((length, value)) = self.short(point) {
                bytes.extend_from_slice(&value.to_be_bytes()[4 - length..]);
            } else if let Some(pointer) = self.range(self.encoded, self.encoder_ranges, point) {
                bytes.extend_from_slice(&quad(pointer));
            } else {
                bytes.extend_from_slice(replacement);
            }
        }
        bytes
    }
    pub(crate) fn decode(&self, bytes: &[u8], replacement: &[u16]) -> Vec<u16> {
        let mut units = Vec::with_capacity(bytes.len());
        let mut position = 0;
        while position < bytes.len() {
            let remaining = bytes.len() - position;
            let mut action = if remaining == 1 {
                word(self.bytes, SINGLES + bytes[position] as usize * 4)
            } else {
                word(
                    self.bytes,
                    PAIRS + (((bytes[position] as usize) << 8) | bytes[position + 1] as usize) * 4,
                )
            };
            if action == NEED {
                if remaining == 2 {
                    action = word(self.bytes, 16);
                } else {
                    action = word(self.bytes, THIRDS + bytes[position + 2] as usize * 4);
                    if action == NEED {
                        if remaining == 3 {
                            action = word(self.bytes, 20);
                        } else {
                            action = word(
                                self.bytes,
                                SUFFIXES
                                    + (((bytes[position + 2] as usize) << 8)
                                        | bytes[position + 3] as usize)
                                        * 4,
                            );
                            if action == NEED {
                                let pointer = (((bytes[position] as u32 - 0x81) * 10
                                    + bytes[position + 1] as u32
                                    - 0x30)
                                    * 126
                                    + bytes[position + 2] as u32
                                    - 0x81)
                                    * 10
                                    + bytes[position + 3] as u32
                                    - 0x30;
                                let value = self
                                    .range(self.decoded, self.decoder_ranges, pointer)
                                    .unwrap();
                                action = if value & ERROR != 0 {
                                    value
                                } else {
                                    (4 << 24) | value
                                };
                            }
                        }
                    }
                }
            }
            let consumed = ((action >> 24) & 63) as usize;
            assert!((1..=4).contains(&consumed) && consumed <= remaining);
            if action & ERROR != 0 {
                units.extend_from_slice(replacement);
            } else {
                let point = action & 0x1fffff;
                if point <= 65535 {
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
        units
    }
}
pub(crate) fn profile() -> Table {
    Table::new(include_bytes!("../data/gb18030/GB18030.gbr"))
}
