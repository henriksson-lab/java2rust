#[derive(Clone, Copy)]
enum Order {
    Big,
    Little,
}

#[derive(Clone, Copy)]
pub(crate) enum Profile {
    Utf8,
    Cesu8,
    Utf16 {
        little: bool,
        mark: bool,
        detect: bool,
    },
    Utf32 {
        little: bool,
        mark: bool,
        detect: bool,
    },
}

pub(crate) fn profile(name: &str) -> Option<Profile> {
    Some(match name {
        "UTF-8" => Profile::Utf8,
        "CESU-8" => Profile::Cesu8,
        "UTF-16" => Profile::Utf16 {
            little: false,
            mark: true,
            detect: true,
        },
        "UTF-16BE" => Profile::Utf16 {
            little: false,
            mark: false,
            detect: false,
        },
        "UTF-16LE" => Profile::Utf16 {
            little: true,
            mark: false,
            detect: false,
        },
        "x-UTF-16LE-BOM" => Profile::Utf16 {
            little: true,
            mark: true,
            detect: true,
        },
        "UTF-32" => Profile::Utf32 {
            little: false,
            mark: false,
            detect: true,
        },
        "UTF-32BE" => Profile::Utf32 {
            little: false,
            mark: false,
            detect: false,
        },
        "UTF-32LE" => Profile::Utf32 {
            little: true,
            mark: false,
            detect: false,
        },
        "X-UTF-32BE-BOM" => Profile::Utf32 {
            little: false,
            mark: true,
            detect: false,
        },
        "X-UTF-32LE-BOM" => Profile::Utf32 {
            little: true,
            mark: true,
            detect: false,
        },
        _ => return None,
    })
}

fn put16(value: u16, order: Order, bytes: &mut Vec<u8>) {
    bytes.extend_from_slice(&match order {
        Order::Big => value.to_be_bytes(),
        Order::Little => value.to_le_bytes(),
    });
}
fn put32(value: u32, order: Order, bytes: &mut Vec<u8>) {
    bytes.extend_from_slice(&match order {
        Order::Big => value.to_be_bytes(),
        Order::Little => value.to_le_bytes(),
    });
}
fn get16(bytes: &[u8], order: Order) -> u16 {
    match order {
        Order::Big => u16::from_be_bytes([bytes[0], bytes[1]]),
        Order::Little => u16::from_le_bytes([bytes[0], bytes[1]]),
    }
}
fn get32(bytes: &[u8], order: Order) -> u32 {
    let bytes = [bytes[0], bytes[1], bytes[2], bytes[3]];
    match order {
        Order::Big => u32::from_be_bytes(bytes),
        Order::Little => u32::from_le_bytes(bytes),
    }
}
fn point(point: u32, units: &mut Vec<u16>) {
    if point <= 0xffff {
        units.push(point as u16);
    } else {
        let value = point - 0x10000;
        units.push(0xd800 | (value >> 10) as u16);
        units.push(0xdc00 | (value & 1023) as u16);
    }
}

impl Profile {
    pub(crate) fn encode(self, units: &[u16]) -> Vec<u8> {
        if units.is_empty() {
            return Vec::new();
        }
        match self {
            Self::Utf8 => {
                // The translator's existing writer/String output encoder is
                // the same Java UTF-8 replacement authority.
                let mut encoder = crate::text::JavaUtf8Encoder::default();
                let mut bytes = encoder.encode(units);
                bytes.extend(encoder.finish());
                bytes
            }
            Self::Cesu8 => {
                let mut bytes = Vec::new();
                let mut position = 0;
                while position < units.len() {
                    let unit = units[position];
                    position += 1;
                    let count = if (0xd800..=0xdbff).contains(&unit)
                        && position < units.len()
                        && (0xdc00..=0xdfff).contains(&units[position])
                    {
                        2
                    } else if (0xd800..=0xdfff).contains(&unit) {
                        bytes.push(b'?');
                        continue;
                    } else {
                        1
                    };
                    for index in 0..count {
                        let unit = if index == 0 {
                            unit
                        } else {
                            let next = units[position];
                            position += 1;
                            next
                        };
                        if unit < 0x80 {
                            bytes.push(unit as u8);
                        } else if unit < 0x800 {
                            bytes.extend([0xc0 | (unit >> 6) as u8, 0x80 | (unit & 63) as u8]);
                        } else {
                            bytes.extend([
                                0xe0 | (unit >> 12) as u8,
                                0x80 | ((unit >> 6) & 63) as u8,
                                0x80 | (unit & 63) as u8,
                            ]);
                        }
                    }
                }
                bytes
            }
            Self::Utf16 { little, mark, .. } => {
                let order = if little { Order::Little } else { Order::Big };
                let mut bytes = Vec::new();
                if mark {
                    put16(0xfeff, order, &mut bytes);
                }
                for scalar in char::decode_utf16(units.iter().copied()) {
                    let scalar = scalar.unwrap_or('\u{fffd}');
                    for unit in scalar.encode_utf16(&mut [0; 2]) {
                        put16(*unit, order, &mut bytes);
                    }
                }
                bytes
            }
            Self::Utf32 { little, mark, .. } => {
                let order = if little { Order::Little } else { Order::Big };
                let mut bytes = Vec::new();
                if mark {
                    put32(0xfeff, order, &mut bytes);
                }
                for scalar in char::decode_utf16(units.iter().copied()) {
                    put32(scalar.unwrap_or('\u{fffd}') as u32, order, &mut bytes);
                }
                bytes
            }
        }
    }

    pub(crate) fn decode(self, bytes: &[u8]) -> Vec<u16> {
        match self {
            Self::Utf8 => decode_utf8(bytes, false),
            Self::Cesu8 => decode_utf8(bytes, true),
            Self::Utf16 { little, detect, .. } => {
                let mut order = if little { Order::Little } else { Order::Big };
                let mut position = 0;
                if detect && bytes.len() >= 2 {
                    match bytes[..2] {
                        [0xfe, 0xff] => {
                            order = Order::Big;
                            position = 2;
                        }
                        [0xff, 0xfe] => {
                            order = Order::Little;
                            position = 2;
                        }
                        _ => {}
                    }
                }
                let mut units = Vec::new();
                while position + 1 < bytes.len() {
                    let unit = get16(&bytes[position..], order);
                    position += 2;
                    if (0xd800..=0xdbff).contains(&unit) {
                        if position + 1 >= bytes.len() {
                            units.push(0xfffd);
                            position = bytes.len();
                            break;
                        }
                        let low = get16(&bytes[position..], order);
                        position += 2;
                        if (0xdc00..=0xdfff).contains(&low) {
                            units.extend([unit, low]);
                        } else {
                            units.push(0xfffd);
                        }
                    } else if (0xdc00..=0xdfff).contains(&unit) {
                        units.push(0xfffd);
                    } else {
                        units.push(unit);
                    }
                }
                if position < bytes.len() {
                    units.push(0xfffd);
                }
                units
            }
            Self::Utf32 { little, detect, .. } => {
                let mut order = if little { Order::Little } else { Order::Big };
                let mut position = 0;
                if bytes.len() >= 4 {
                    match bytes[..4] {
                        [0, 0, 0xfe, 0xff] if detect || !little => {
                            order = Order::Big;
                            position = 4;
                        }
                        [0xff, 0xfe, 0, 0] if detect || little => {
                            order = Order::Little;
                            position = 4;
                        }
                        _ => {}
                    }
                }
                let mut units = Vec::new();
                while position + 3 < bytes.len() {
                    let value = get32(&bytes[position..], order);
                    position += 4;
                    // The pinned JDK UTF-32 decoder permits BMP surrogate
                    // units. Scalar-only Rust decoding would change results.
                    if value <= 0x10ffff {
                        point(value, &mut units);
                    } else {
                        units.push(0xfffd);
                    }
                }
                if position < bytes.len() {
                    units.push(0xfffd);
                }
                units
            }
        }
    }
}

fn continuation(byte: u8) -> bool {
    byte & 0xc0 == 0x80
}

fn decode_utf8(bytes: &[u8], cesu: bool) -> Vec<u16> {
    let mut units = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let lead = bytes[position];
        if lead < 0x80 {
            units.push(lead as u16);
            position += 1;
            continue;
        }
        let width = match lead {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 if !cesu => 4,
            _ => 0,
        };
        if width == 0 || position + 1 >= bytes.len() {
            units.push(0xfffd);
            position += 1;
            continue;
        }
        let second = bytes[position + 1];
        if !continuation(second)
            || (lead == 0xe0 && second < 0xa0)
            || (lead == 0xf0 && second < 0x90)
            || (lead == 0xf4 && second > 0x8f)
        {
            units.push(0xfffd);
            position += 1;
            continue;
        }
        let mut consumed = 2;
        while consumed < width
            && position + consumed < bytes.len()
            && continuation(bytes[position + consumed])
        {
            consumed += 1;
        }
        if consumed < width {
            units.push(0xfffd);
            position += consumed;
            continue;
        }
        let mut value = (lead & (0x7f >> width)) as u32;
        for index in 1..width {
            value = (value << 6) | (bytes[position + index] & 63) as u32;
        }
        if !cesu && (0xd800..=0xdfff).contains(&value) {
            units.push(0xfffd);
        } else {
            point(value, &mut units);
        }
        position += width;
    }
    units
}
