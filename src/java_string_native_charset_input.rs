// The current builtin descriptor and named String overloads share the snapshot
// kernel while retaining their own lookup/null/error contracts. This descriptor
// implementation grants no profile resolution to a compiled SOURCE carrier.
impl JavaStringCharsetInput for JavaNioCharsetCharset {
    type Resolved = java_charset_runtime::Charset;

    fn java_string_charset_resolve(&self) -> Result<Self::Resolved, JavaException> {
        Ok(java_charset_runtime::lookup(self.java_codec_name()).expect("native canonical charset"))
    }
}
impl JavaStringCharsetInput for &JavaNioCharsetCharset {
    type Resolved = java_charset_runtime::Charset;

    fn java_string_charset_resolve(&self) -> Result<Self::Resolved, JavaException> {
        <JavaNioCharsetCharset as JavaStringCharsetInput>::java_string_charset_resolve(*self)
    }
}
impl JavaStringCharsetInput for Option<JavaNioCharsetCharset> {
    type Resolved = java_charset_runtime::Charset;

    fn java_string_charset_resolve(&self) -> Result<Self::Resolved, JavaException> {
        self.as_ref()
            .ok_or_else(java_charset_null_argument)?
            .java_string_charset_resolve()
    }
}
impl JavaStringCharsetInput for Option<&JavaNioCharsetCharset> {
    type Resolved = java_charset_runtime::Charset;

    fn java_string_charset_resolve(&self) -> Result<Self::Resolved, JavaException> {
        self.as_ref()
            .ok_or_else(java_charset_null_argument)?
            .java_string_charset_resolve()
    }
}
impl JavaStringCharsetInput for &Option<JavaNioCharsetCharset> {
    type Resolved = java_charset_runtime::Charset;

    fn java_string_charset_resolve(&self) -> Result<Self::Resolved, JavaException> {
        self.as_ref()
            .ok_or_else(java_charset_null_argument)?
            .java_string_charset_resolve()
    }
}

// java2rust-retained-charset-factory-input
// Installed only with selected lossless String and emitted Charset factories.
type JavaStringRetainedByteArray = std::sync::Arc<std::sync::Mutex<Vec<i8>>>;

macro_rules! java_string_get_bytes_factory_inputs {
    ($charset:ty) => {
        impl JavaStringGetBytesCharsetInput for $charset {
            fn java_string_get_encoded_bytes<V: JavaTextView>(
                &self,
                value: V,
            ) -> Result<JavaStringRetainedByteArray, JavaException> {
                java_string_get_bytes_with_charset_factories_result(value, Some(self))
            }
        }

        impl JavaStringGetBytesCharsetInput for &$charset {
            fn java_string_get_encoded_bytes<V: JavaTextView>(
                &self,
                value: V,
            ) -> Result<JavaStringRetainedByteArray, JavaException> {
                java_string_get_bytes_with_charset_factories_result(value, Some(*self))
            }
        }

        impl JavaStringGetBytesCharsetInput for Option<$charset> {
            fn java_string_get_encoded_bytes<V: JavaTextView>(
                &self,
                value: V,
            ) -> Result<JavaStringRetainedByteArray, JavaException> {
                java_string_get_bytes_with_charset_factories_result(value, self.as_ref())
            }
        }

        impl JavaStringGetBytesCharsetInput for &Option<$charset> {
            fn java_string_get_encoded_bytes<V: JavaTextView>(
                &self,
                value: V,
            ) -> Result<JavaStringRetainedByteArray, JavaException> {
                java_string_get_bytes_with_charset_factories_result(value, self.as_ref())
            }
        }

        impl JavaStringGetBytesCharsetInput for Option<&$charset> {
            fn java_string_get_encoded_bytes<V: JavaTextView>(
                &self,
                value: V,
            ) -> Result<JavaStringRetainedByteArray, JavaException> {
                java_string_get_bytes_with_charset_factories_result(value, *self)
            }
        }

        impl JavaStringGetBytesCharsetInput for Option<&&$charset> {
            fn java_string_get_encoded_bytes<V: JavaTextView>(
                &self,
                value: V,
            ) -> Result<JavaStringRetainedByteArray, JavaException> {
                java_string_get_bytes_with_charset_factories_result(value, self.copied())
            }
        }
    };
}
java_string_get_bytes_factory_inputs!(JavaLocalCharsetWithFactories);
java_string_get_bytes_factory_inputs!(JavaSyncCharsetWithFactories);

fn java_string_factory_charset<C: Clone + Into<JavaLocalCharsetWithFactories>>(
    charset: Option<&C>,
) -> Result<JavaLocalCharsetWithFactories, JavaException> {
    charset
        .cloned()
        .map(Into::into)
        .ok_or_else(java_charset_null_argument)
}

fn java_string_coding_result(
    result: Result<JavaCoderResult, JavaException>,
) -> Result<(), JavaException> {
    let completed = result.and_then(|result| {
        if result.is_underflow() {
            Ok(())
        } else {
            result.throw_exception()
        }
    });
    match completed {
        Err(error) if error.is_instance(&["java.nio.charset.CharacterCodingException"]) => Err(
            JavaException::from_cause_constructor_result("java.lang.Error", Some(error))?,
        ),
        other => other,
    }
}

fn java_string_coder_capacity(length: usize, maximum_expansion: f32) -> i32 {
    // String.scale computes in double with the coder's original float ratio.
    (length as f64 * f64::from(maximum_expansion)) as i32
}

pub fn java_string_get_bytes_with_charset_factories_result<
    V: JavaTextView,
    C: Clone + Into<JavaLocalCharsetWithFactories>,
>(
    value: V,
    charset: Option<&C>,
) -> Result<JavaStringRetainedByteArray, JavaException> {
    let charset = java_string_factory_charset(charset)?;
    if let Some(descriptor) = charset.builtin_descriptor() {
        let resolved = descriptor.java_string_charset_resolve()?;
        return java_string_encode_resolved_bytes(&resolved, value.java_text_view().units());
    }
    let encoder = charset.new_encoder_checked().expect("compiled SOURCE Charset factory")?
        .ok_or_else(|| JavaException::new(
            "NullPointerException",
            "Cannot invoke \"java.nio.charset.CharsetEncoder.maxBytesPerChar()\" because \"ce\" is null",
        ))?;
    let units = value.java_text_view();
    let capacity = java_string_coder_capacity(units.units().len(), encoder.max_bytes_per_char());
    let bytes = java_register_sync_array_class(
        std::sync::Arc::new(std::sync::Mutex::new(vec![0; capacity as usize])),
        "[B",
    );
    if units.units().is_empty() {
        return Ok(bytes);
    }
    encoder.on_malformed_input(Some(JavaCodingErrorAction::REPLACE))?;
    encoder.on_unmappable_character(Some(JavaCodingErrorAction::REPLACE))?;
    let input = CharBuffer::allocate(units.units().len() as i32)?;
    for &unit in units.units() {
        input.put_char(JavaCodeUnit(unit))?;
    }
    input.flip();
    let output = JavaNioByteBuffer::wrap(Some(&bytes))?;
    java_string_coding_result(encoder.encode(Some(&input), Some(&output), true))?;
    java_string_coding_result(encoder.flush(Some(&output)))?;
    let written = output.position();
    if written == capacity {
        // A callback may have published the exact array from the ByteBuffer.
        // JDK19 safeTrim returns it directly when there is no SecurityManager.
        return Ok(bytes);
    }
    let trimmed =
        bytes.lock().expect("Java byte array mutex poisoned")[..written as usize].to_vec();
    Ok(java_register_sync_array_class(
        std::sync::Arc::new(std::sync::Mutex::new(trimmed)),
        "[B",
    ))
}

pub fn java_string_from_retained_byte_array_with_charset_factories_result<
    C: Clone + Into<JavaLocalCharsetWithFactories>,
>(
    array: Option<&JavaStringRetainedByteArray>,
    charset: Option<&C>,
) -> Result<JavaUtf16, JavaException> {
    // The whole-array overload reads bytes.length before checking charset.
    let length = java_string_byte_array_length(&array)?;
    let charset = java_string_factory_charset(charset)?;
    let array = array.expect("validated nonnull original byte array");
    java_string_decode_retained_byte_range(array, 0..length, &charset)
}

pub fn java_string_from_retained_byte_array_range_with_charset_factories_result<
    C: Clone + Into<JavaLocalCharsetWithFactories>,
>(
    array: Option<&JavaStringRetainedByteArray>,
    offset: i32,
    count: i32,
    charset: Option<&C>,
) -> Result<JavaUtf16, JavaException> {
    // In the range overload charset null checking precedes array access.
    let charset = java_string_factory_charset(charset)?;
    let range = java_string_array_range(array.java_arrays_length(), offset, count, "bytes")?;
    let array = array.expect("validated nonnull original byte array");
    java_string_decode_retained_byte_range(array, range, &charset)
}

fn java_string_decode_retained_byte_range(
    array: &JavaStringRetainedByteArray,
    range: std::ops::Range<usize>,
    charset: &JavaLocalCharsetWithFactories,
) -> Result<JavaUtf16, JavaException> {
    if range.is_empty() {
        return Ok(JavaUtf16::from_units(Vec::new()));
    }
    if let Some(descriptor) = charset.builtin_descriptor() {
        return descriptor
            .java_string_charset_resolve()?
            .java_string_decode(array, range)
            .map(JavaUtf16::from_units);
    }
    let decoder = charset.new_decoder_checked().expect("compiled SOURCE Charset factory")?
        .ok_or_else(|| JavaException::new(
            "NullPointerException",
            "Cannot invoke \"java.nio.charset.CharsetDecoder.maxCharsPerByte()\" because \"cd\" is null",
        ))?;
    let capacity = java_string_coder_capacity(range.len(), decoder.max_chars_per_byte());
    decoder.on_malformed_input(Some(JavaCodingErrorAction::REPLACE))?;
    decoder.on_unmappable_character(Some(JavaCodingErrorAction::REPLACE))?;
    let output = CharBuffer::allocate(capacity)?;
    // Acquire the exact original array and range after factory/action hooks.
    // The buffer holds the array header; neither setup nor the driver's
    // callbacks run with a storage loan held by this helper.
    let input = JavaNioByteBuffer::wrap_range(Some(array), range.start as i32, range.len() as i32)?;
    java_string_coding_result(decoder.decode(Some(&input), Some(&output), true))?;
    java_string_coding_result(decoder.flush(Some(&output)))?;
    // The original output buffer can escape a callback. Read its produced
    // prefix without changing the escaped object's cursor or limit.
    let produced = output.duplicate().flip();
    Ok(JavaTextView::java_text_view(&produced).into_owned())
}
