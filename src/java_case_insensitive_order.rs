fn java_simple_case_fold(point: u32) -> u32 {
    let index = JAVA_SIMPLE_CASE_FOLD.partition_point(|(_, end, _)| *end < point);
    match JAVA_SIMPLE_CASE_FOLD.get(index) {
        Some(&(start, _, delta)) if start <= point => (point as i32 + delta) as u32,
        _ => point,
    }
}

// Preserve matching UTF16 prefixes, including a high surrogate at the end of
// one operand. Only a differing unit needs its surrounding surrogate pair.
pub fn java_case_insensitive_string_difference<L: JavaTextView, R: JavaTextView>(
    left: &L,
    right: &R,
) -> i32 {
    fn including(units: &[u16], index: usize) -> (u32, usize) {
        let unit = units[index];
        let pair =
            |high: u16, low: u16| 0x10000 + ((high as u32 - 0xd800) << 10) + low as u32 - 0xdc00;
        if (0xdc00..=0xdfff).contains(&unit)
            && index > 0
            && (0xd800..=0xdbff).contains(&units[index - 1])
        {
            (pair(units[index - 1], unit), 0)
        } else if (0xd800..=0xdbff).contains(&unit)
            && index + 1 < units.len()
            && (0xdc00..=0xdfff).contains(&units[index + 1])
        {
            (pair(unit, units[index + 1]), 1)
        } else {
            (unit as u32, 0)
        }
    }
    let left = left.java_text_view();
    let right = right.java_text_view();
    let (left, right) = (left.units(), right.units());
    // The JDK's compact Latin1/mixed representation compares char units.
    // Supplementary decoding belongs to its UTF16/UTF16 path only.
    if left.iter().all(|&unit| unit <= 0xff) || right.iter().all(|&unit| unit <= 0xff) {
        for (&a, &b) in left.iter().zip(right) {
            let difference =
                java_simple_case_fold(a as u32) as i32 - java_simple_case_fold(b as u32) as i32;
            if difference != 0 {
                return difference;
            }
        }
        return left.len() as i32 - right.len() as i32;
    }
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        let (a, b) = (left[i] as u32, right[j] as u32);
        if a != b && java_simple_case_fold(a) != java_simple_case_fold(b) {
            let (a, advance_left) = including(left, i);
            let (b, advance_right) = including(right, j);
            let difference = java_simple_case_fold(a) as i32 - java_simple_case_fold(b) as i32;
            if difference != 0 {
                return difference;
            }
            i += advance_left;
            j += advance_right;
        }
        i += 1;
        j += 1;
    }
    left.len() as i32 - right.len() as i32
}

// String.CASE_INSENSITIVE_ORDER shares the exact comparison kernel.
pub fn java_case_insensitive_string_cmp<L: JavaTextView, R: JavaTextView>(
    left: &L,
    right: &R,
) -> std::cmp::Ordering {
    java_case_insensitive_string_difference(left, right).cmp(&0)
}
