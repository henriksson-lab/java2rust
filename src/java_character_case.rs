fn java_character_case_point(point: i32, ranges: &[(i32, i32, i32)]) -> i32 {
    let index = ranges.partition_point(|&(_, end, _)| end < point);
    match ranges.get(index) {
        Some(&(start, _, delta)) if start <= point => point + delta,
        _ => point,
    }
}

pub fn java_character_upper_point(point: i32) -> i32 {
    java_character_case_point(point, JAVA_CHARACTER_UPPER_RANGES)
}

pub fn java_character_lower_point(point: i32) -> i32 {
    java_character_case_point(point, JAVA_CHARACTER_LOWER_RANGES)
}

pub fn java_character_upper_unit(unit: JavaCodeUnit) -> JavaCodeUnit {
    JavaCodeUnit::narrow_i32(java_character_upper_point(unit.widen_i32()))
}

pub fn java_character_lower_unit(unit: JavaCodeUnit) -> JavaCodeUnit {
    JavaCodeUnit::narrow_i32(java_character_lower_point(unit.widen_i32()))
}
