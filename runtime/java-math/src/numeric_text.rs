/// Shared Character.digit(char, 10) boundary for Java numeric constructors.
/// Java consumes UTF-16 chars here: supplementary digits are surrogate pairs,
/// not one accepted decimal digit.
pub fn java_numeric_decimal_digit(character: u16) -> Option<u8> {
    const ZEROS: &[u32] = &[
        0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66,
        0x0ce6, 0x0d66, 0x0de6, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946,
        0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0,
        0xa9f0, 0xaa50, 0xabf0, 0xff10,
    ];
    let code = character as u32;
    ZEROS.iter().find_map(|zero| {
        code.checked_sub(*zero)
            .filter(|value| *value < 10)
            .map(|value| value as u8)
    })
}

/// Character.digit(char, int): one UTF-16 unit, never an int code point.
/// Decimal digits and ASCII/fullwidth Latin letters share Java's radix rule.
pub fn java_numeric_digit_char(character: u16, radix: i32) -> i32 {
    if !(2..=36).contains(&radix) {
        return -1;
    }
    let digit = java_numeric_decimal_digit(character)
        .map(i32::from)
        .or_else(|| match character {
            0x0041..=0x005a => Some(i32::from(character - 0x0041) + 10),
            0x0061..=0x007a => Some(i32::from(character - 0x0061) + 10),
            0xff21..=0xff3a => Some(i32::from(character - 0xff21) + 10),
            0xff41..=0xff5a => Some(i32::from(character - 0xff41) + 10),
            _ => None,
        });
    digit.filter(|value| *value < radix).unwrap_or(-1)
}
