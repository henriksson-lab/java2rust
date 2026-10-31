// java2rust-runtime-bundle: java-charset
// The source caller retains the array root before evaluating later arguments.
// Reading bytes here snapshots its contents only after argument evaluation.
fn java_string_byte_array_length<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
) -> Result<usize, JavaException> {
    array.java_arrays_length().ok_or_else(|| {
        JavaException::new(
            "NullPointerException",
            "Cannot read the array length because \"bytes\" is null".to_string(),
        )
    })
}

fn java_string_decode_byte_range<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
    range: std::ops::Range<usize>,
    profile: java_charset_runtime::Charset,
) -> JavaUtf16 {
    let bytes = range
        .map(|index| array.java_arrays_element(index) as u8)
        .collect::<Vec<_>>();
    JavaUtf16::from_units(
        profile
            .decode(&bytes)
            .expect("registered charset decoder snapshot"),
    )
}

pub fn java_string_from_byte_array_result<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
) -> Result<JavaUtf16, JavaException> {
    let length = java_string_byte_array_length(array)?;
    Ok(java_string_decode_byte_range(
        array,
        0..length,
        java_charset_runtime::lookup("UTF-8").expect("pinned default charset"),
    ))
}

pub fn java_string_from_byte_array_range_result<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
    offset: i32,
    count: i32,
) -> Result<JavaUtf16, JavaException> {
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "bytes")?;
    Ok(java_string_decode_byte_range(
        array,
        range,
        java_charset_runtime::lookup("UTF-8").expect("pinned default charset"),
    ))
}

pub fn java_string_from_byte_array_with_charset_result<
    A: JavaArrayReadInput<i8> + ?Sized,
    C: JavaStringCharsetInput + ?Sized,
>(
    array: &A,
    charset: &C,
) -> Result<JavaUtf16, JavaException> {
    // Whole-array Java overloads forward bytes.length before validating the
    // encoding, unlike their range counterparts.
    let length = java_string_byte_array_length(array)?;
    let profile = charset.java_string_charset_profile()?;
    Ok(java_string_decode_byte_range(array, 0..length, profile))
}

pub fn java_string_from_byte_array_range_with_charset_result<
    A: JavaArrayReadInput<i8> + ?Sized,
    C: JavaStringCharsetInput + ?Sized,
>(
    array: &A,
    offset: i32,
    count: i32,
    charset: &C,
) -> Result<JavaUtf16, JavaException> {
    let profile = charset.java_string_charset_profile()?;
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "bytes")?;
    Ok(java_string_decode_byte_range(array, range, profile))
}
