// String construction snapshots an array after every argument has been
// evaluated. The array reference can be null, borrowed, local or synchronized.
pub fn java_string_array_range(
    length: Option<usize>,
    offset: i32,
    count: i32,
    parameter: &str,
) -> Result<std::ops::Range<usize>, JavaException> {
    let length = length.ok_or_else(|| {
        JavaException::new(
            "NullPointerException",
            format!("Cannot read the array length because \"{parameter}\" is null"),
        )
    })?;
    if offset < 0
        || count < 0
        || offset as usize > length
        || count as usize > length - offset as usize
    {
        return Err(JavaException::new(
            "StringIndexOutOfBoundsException",
            format!("Range [{offset}, {offset} + {count}) out of bounds for length {length}"),
        ));
    }
    Ok(offset as usize..offset as usize + count as usize)
}

pub fn java_string_from_char_array_result<A: JavaArrayReadInput<JavaCodeUnit> + ?Sized>(
    array: &A,
) -> Result<JavaUtf16, JavaException> {
    let length = array.java_arrays_length().ok_or_else(|| {
        JavaException::new(
            "NullPointerException",
            "Cannot read the array length because \"value\" is null".to_string(),
        )
    })?;
    java_string_from_char_array_range_result(array, 0, length as i32)
}

pub fn java_string_from_char_array_range_result<A: JavaArrayReadInput<JavaCodeUnit> + ?Sized>(
    array: &A,
    offset: i32,
    count: i32,
) -> Result<JavaUtf16, JavaException> {
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "value")?;
    Ok(JavaUtf16::from_units(
        range
            .map(|index| array.java_arrays_element(index).0)
            .collect(),
    ))
}

pub fn java_string_from_code_point_range_result<A: JavaArrayReadInput<i32> + ?Sized>(
    array: &A,
    offset: i32,
    count: i32,
) -> Result<JavaUtf16, JavaException> {
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "codePoints")?;
    let mut units = Vec::with_capacity(range.len());
    for index in range {
        let point = array.java_arrays_element(index);
        if !(0..=0x10ffff).contains(&point) {
            return Err(JavaException::new(
                "IllegalArgumentException",
                point.to_string(),
            ));
        }
        // Java permits surrogate values as BMP code points here. Rust char
        // validation would reject them and lose an observable UTF-16 unit.
        if point <= 0xffff {
            units.push(point as u16);
        } else {
            let value = point as u32 - 0x10000;
            units.push(0xd800 | (value >> 10) as u16);
            units.push(0xdc00 | (value & 0x3ff) as u16);
        }
    }
    Ok(JavaUtf16::from_units(units))
}

pub fn java_string_from_high_byte_array_result<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
    high: i32,
) -> Result<JavaUtf16, JavaException> {
    let length = array.java_arrays_length().ok_or_else(|| {
        JavaException::new(
            "NullPointerException",
            "Cannot read the array length because \"ascii\" is null".to_string(),
        )
    })?;
    java_string_from_high_byte_array_range_result(array, high, 0, length as i32)
}

pub fn java_string_from_high_byte_array_range_result<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
    high: i32,
    offset: i32,
    count: i32,
) -> Result<JavaUtf16, JavaException> {
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "ascii")?;
    Ok(JavaUtf16::from_units(
        range
            .map(|index| ((high as u16) << 8) | array.java_arrays_element(index) as u8 as u16)
            .collect(),
    ))
}
