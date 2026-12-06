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

fn java_string_decode_byte_range<
    A: JavaArrayReadInput<i8> + ?Sized,
    C: JavaResolvedStringCharset + ?Sized,
>(
    array: &A,
    range: std::ops::Range<usize>,
    charset: &C,
) -> Result<JavaUtf16, JavaException> {
    // Charset validation and range checking belong to the caller. Java's
    // empty decode path returns before acquiring a SOURCE decoder, so do not
    // invoke even the deferred conversion operation for a valid empty range.
    if range.is_empty() {
        return Ok(JavaUtf16::from_units(Vec::new()));
    }
    // Keep the original argument and validated range intact. A future SOURCE
    // implementation must acquire/configure its decoder before reading bytes:
    // those callbacks can mutate an alias of this very array. Do not impose a
    // pre-callback snapshot or hold an array loan across the conversion.
    charset.java_string_decode(array, range).map(JavaUtf16::from_units)
}

pub fn java_string_from_byte_array_result<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
) -> Result<JavaUtf16, JavaException> {
    let length = java_string_byte_array_length(array)?;
    java_string_decode_byte_range(
        array,
        0..length,
        &java_charset_runtime::lookup("UTF-8").expect("pinned default charset"),
    )
}

pub fn java_string_from_byte_array_range_result<A: JavaArrayReadInput<i8> + ?Sized>(
    array: &A,
    offset: i32,
    count: i32,
) -> Result<JavaUtf16, JavaException> {
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "bytes")?;
    java_string_decode_byte_range(
        array,
        range,
        &java_charset_runtime::lookup("UTF-8").expect("pinned default charset"),
    )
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
    let resolved = charset.java_string_charset_resolve()?;
    java_string_decode_byte_range(array, 0..length, &resolved)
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
    // Resolution validates the argument but executes no factory. Keep it
    // before bounds checks; defer the actual decoder until after both checks
    // and the zero-count return in java_string_decode_byte_range.
    let resolved = charset.java_string_charset_resolve()?;
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "bytes")?;
    java_string_decode_byte_range(array, range, &resolved)
}
