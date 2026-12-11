fn java_character_in_ranges(point: i32, ranges: &[(i32, i32)]) -> bool {
    let index = ranges.partition_point(|&(_, end)| end < point);
    ranges.get(index).is_some_and(|&(start, _)| start <= point)
}

pub fn java_character_is_letter_point(point: i32) -> bool {
    java_character_in_ranges(point, JAVA_CHARACTER_LETTER_RANGES)
}

pub fn java_character_is_digit_point(point: i32) -> bool {
    if let Ok(unit) = u16::try_from(point) {
        return java_numeric_decimal_digit(unit).is_some();
    }
    java_character_in_ranges(point, JAVA_CHARACTER_SUPPLEMENTARY_DIGIT_RANGES)
}

pub fn java_character_is_letter_unit(unit: JavaCodeUnit) -> bool {
    java_character_is_letter_point(unit.widen_i32())
}

pub fn java_character_is_digit_unit(unit: JavaCodeUnit) -> bool {
    java_numeric_decimal_digit(unit.as_u16()).is_some()
}
