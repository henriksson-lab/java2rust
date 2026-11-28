use crate::{Address, IpLiteralPolicy, hex_digit};

/// Raw JDK19 decimal parsing: the last of one to four fields fills all
/// remaining bytes. Leading zeroes do not select octal.
pub(crate) fn numeric_v4(input: &[u16], policy: IpLiteralPolicy) -> Option<[u8; 4]> {
    if input.is_empty() || input.len() > 15 {
        return None;
    }
    let mut output = [0; 4];
    let mut field = 0usize;
    let mut value = 0u64;
    let mut empty = true;
    for &unit in input {
        if unit == b'.' as u16 {
            if empty || value > 255 || field == 3 {
                return None;
            }
            output[field] = value as u8;
            field += 1;
            value = 0;
            empty = true;
        } else {
            let digit = hex_digit(unit, policy).filter(|&digit| digit < 10)?;
            value = value * 10 + u64::from(digit);
            empty = false;
        }
    }
    if empty || value >= (1u64 << ((4 - field) * 8)) {
        return None;
    }
    for (index, byte) in output.iter_mut().enumerate().skip(field) {
        *byte = (value >> ((3 - index) * 8)) as u8;
    }
    Some(output)
}

/// JDK19 literal validation differs from Rust Ipv6Addr: leading zeroes have
/// no hextet count limit, dotted octets may have zeroes, and zones are opaque.
pub(crate) fn valid_v6(input: &[u16], policy: IpLiteralPolicy) -> bool {
    numeric_v6(input, policy).is_some()
}

/// Raw syntax/bytes only. Scope existence and mapped-address scope rejection
/// belong to InetAddress routing, not URL construction.
pub(crate) fn numeric_v6(input: &[u16], policy: IpLiteralPolicy) -> Option<Address> {
    if input.len() < 2 {
        return None;
    }
    let end = match input.iter().position(|&unit| unit == b'%' as u16) {
        Some(at) if at + 1 == input.len() => return None,
        Some(at) => at,
        None => input.len(),
    };
    if end < 2 {
        return None;
    }
    let mut i = 0;
    if input[0] == b':' as u16 {
        if input.get(1) != Some(&(b':' as u16)) {
            return None;
        }
        i = 1;
    }
    let mut output = [0u8; 16];
    let mut token = i;
    let mut bytes = 0usize;
    let mut compression = None;
    let mut saw = false;
    let mut value = 0u32;
    while i < end {
        let unit = input[i];
        i += 1;
        if let Some(digit) = hex_digit(unit, policy) {
            value = (value << 4) | u32::from(digit);
            if value > 0xffff {
                return None;
            }
            saw = true;
            continue;
        }
        if unit == b':' as u16 {
            token = i;
            if !saw {
                if compression.is_some() {
                    return None;
                }
                compression = Some(bytes);
                continue;
            }
            if i == end || bytes + 2 > 16 {
                return None;
            }
            output[bytes] = (value >> 8) as u8;
            output[bytes + 1] = value as u8;
            bytes += 2;
            saw = false;
            value = 0;
            continue;
        }
        if unit == b'.' as u16 && bytes + 4 <= 16 {
            let tail = &input[token..end];
            if tail.iter().filter(|&&unit| unit == b'.' as u16).count() != 3 {
                return None;
            }
            output[bytes..bytes + 4].copy_from_slice(&numeric_v4(tail, policy)?);
            bytes += 4;
            saw = false;
            break;
        }
        return None;
    }
    if saw {
        if bytes + 2 > 16 {
            return None;
        }
        output[bytes] = (value >> 8) as u8;
        output[bytes + 1] = value as u8;
        bytes += 2;
    }
    if let Some(at) = compression {
        if bytes == 16 {
            return None;
        }
        let tail = bytes - at;
        output.copy_within(at..bytes, 16 - tail);
        output[at..16 - tail].fill(0);
    } else if bytes != 16 {
        return None;
    }
    if output[..10] == [0; 10] && output[10..12] == [255; 2] {
        Some(Address::V4(output[12..].try_into().unwrap()))
    } else {
        Some(Address::V6(output))
    }
}

fn ascii_digit(unit: u16, radix: u32) -> Option<u32> {
    let value = match unit {
        0x30..=0x39 => u32::from(unit - 0x30),
        0x41..=0x46 => u32::from(unit - 0x41 + 10),
        0x61..=0x66 => u32::from(unit - 0x61 + 10),
        _ => return None,
    };
    (value < radix).then_some(value)
}

/// The JDK guard asks whether BSD parsing could reinterpret a failed decimal
/// literal; it does not provide an address or authorize hostname resolution.
pub(crate) fn bsd_parsable_v4(input: &[u16]) -> bool {
    let Some((&first, rest)) = input.split_first() else {
        return false;
    };
    let last = rest.last().copied().unwrap_or(first);
    if ascii_digit(first, 10).is_none() || ascii_digit(last, 16).is_none() {
        return false;
    }
    let mut cursor = 0;
    let mut field = 0;
    while cursor < input.len() {
        let mut value = -1;
        for radix in [16, 8, 10] {
            value = bsd_field(input, &mut cursor, field, radix);
            if value >= 0 {
                field += 1;
                break;
            }
            if value == -2 {
                return false;
            }
        }
        if value < 0 {
            return false;
        }
    }
    true
}

// Mirror parseV4FieldBsd's cursor and sentinel behavior, including wrapping
// Java long accumulation. Only the -1 sentinel rewinds to the field start.
fn bsd_field(input: &[u16], cursor: &mut usize, field: usize, radix: u32) -> i64 {
    let start = *cursor;
    let remaining = input.len() - *cursor;
    let prefix = match radix {
        16 => {
            if remaining < 2 {
                false
            } else {
                let first = input[*cursor];
                let next = input[*cursor + 1];
                *cursor += 2;
                first == b'0' as u16 && matches!(next, 0x78 | 0x58)
            }
        }
        8 => {
            if remaining < 2 {
                false
            } else {
                let first = input[*cursor];
                let next = input[*cursor + 1];
                *cursor += 2;
                let matched = first == b'0' as u16 && next != b'.' as u16;
                if matched {
                    *cursor = start + 1;
                }
                matched
            }
        }
        10 => remaining != 0,
        _ => unreachable!(),
    };
    let mut value = if prefix { 0i64 } else { -1 };
    let mut digits = 0;
    let mut dot = false;
    while *cursor < input.len() && value != -1 && !dot {
        let unit = input[*cursor];
        *cursor += 1;
        if unit == b'.' as u16 {
            dot = true;
            if field == 3 || digits == 0 || value > 255 {
                return -2;
            }
        } else if let Some(digit) = ascii_digit(unit, radix) {
            digits += 1;
            value = value
                .wrapping_mul(i64::from(radix))
                .wrapping_add(i64::from(digit));
        } else {
            return -2;
        }
    }
    if value == -1 {
        *cursor = start;
    } else if !dot {
        // field is bounded by the three-dot check above.
        let limit = (1i64 << ((4 - field) * 8)) - 1;
        if value > limit {
            return -2;
        }
    }
    value
}
