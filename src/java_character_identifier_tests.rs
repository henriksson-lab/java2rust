use crate::java_text::{JavaCodeUnit, java_character_is_java_identifier_part_char};
use sha2::{Digest, Sha256};

#[test]
fn jdk19_char_identifier_part_matches_all_prepared_oracle_units() {
    let oracle = include_bytes!("../runtime/java-character/data/jdk19-identifier-part-char.bin");
    assert_eq!(
        format!("{:x}", Sha256::digest(oracle)),
        "4139375572c911fc60e56a047ae250dfa8540c30494730a7133f5c479e491fe4"
    );
    let mut members = 0;
    for unit in 0..=u16::MAX {
        let index = unit as usize;
        let expected = oracle[index >> 3] & (1 << (index & 7)) != 0;
        let actual = java_character_is_java_identifier_part_char(JavaCodeUnit::from_u16(unit));
        assert_eq!(actual, expected, "JDK19 char unit U+{unit:04X}");
        members += usize::from(actual);
    }
    assert_eq!(members, 50889);
}

#[test]
fn jdk19_char_identifier_part_keeps_ignorable_controls_and_surrogate_units() {
    for unit in [
        b'A' as u16,
        b'9' as u16,
        b'$' as u16,
        b'_' as u16,
        0x0000,
        0x0008,
        0x000e,
        0x001b,
        0x007f,
        0x009f,
        0x0300,
        0x203f,
        0x20ac,
        0x2160,
        0x200c,
    ] {
        assert!(
            java_character_is_java_identifier_part_char(JavaCodeUnit::from_u16(unit)),
            "U+{unit:04X}"
        );
    }
    for unit in [
        b'-' as u16,
        b'@' as u16,
        b'?' as u16,
        0x0009,
        0x000d,
        0x001c,
        0x00a0,
        0x00b2,
        0xd800,
        0xdbff,
        0xdc00,
        0xdfff,
    ] {
        assert!(
            !java_character_is_java_identifier_part_char(JavaCodeUnit::from_u16(unit)),
            "U+{unit:04X}"
        );
    }
}
