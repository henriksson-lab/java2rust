use crate::{IpLiteralPolicy, hex_digit};

/// JDK19 literal validation differs from Rust Ipv6Addr: leading zeroes have
/// no hextet count limit, dotted octets may have zeroes, and zones are opaque.
pub(crate) fn valid_v6(input: &[u16], policy: IpLiteralPolicy) -> bool {
    if input.len() < 2 {
        return false;
    }
    let end = match input.iter().position(|&u| u == b'%' as u16) {
        Some(at) if at + 1 == input.len() => return false,
        Some(at) => at,
        None => input.len(),
    };
    if end < 2 {
        return false;
    }
    let mut i = 0;
    if input[0] == b':' as u16 {
        if input.get(1) != Some(&(b':' as u16)) {
            return false;
        }
        i = 1;
    }
    let mut token = i;
    let mut bytes = 0usize;
    let mut compression = false;
    let mut saw = false;
    let mut value = 0u32;
    while i < end {
        let u = input[i];
        i += 1;
        if let Some(digit) = hex_digit(u, policy) {
            value = (value << 4) | u32::from(digit);
            if value > 0xffff {
                return false;
            }
            saw = true;
            continue;
        }
        if u == b':' as u16 {
            token = i;
            if !saw {
                if compression {
                    return false;
                }
                compression = true;
                continue;
            }
            if i == end || bytes + 2 > 16 {
                return false;
            }
            bytes += 2;
            saw = false;
            value = 0;
            continue;
        }
        if u == b'.' as u16 && bytes + 4 <= 16 {
            let tail = &input[token..end];
            if tail.is_empty() || tail.len() > 15 {
                return false;
            }
            let mut octets = 0usize;
            let mut count = 0;
            let mut n = 0u32;
            for &u in tail {
                if u == b'.' as u16 {
                    if count == 0 || n > 255 {
                        return false;
                    }
                    octets += 1;
                    count = 0;
                    n = 0;
                } else if let Some(d) = hex_digit(u, policy).filter(|&d| d < 10) {
                    n = n * 10 + u32::from(d);
                    if n > 255 {
                        return false;
                    }
                    count += 1;
                } else {
                    return false;
                }
            }
            if octets != 3 || count == 0 || n > 255 {
                return false;
            }
            bytes += 4;
            saw = false;
            break;
        }
        return false;
    }
    if saw {
        bytes += 2;
    }
    if compression { bytes < 16 } else { bytes == 16 }
}
