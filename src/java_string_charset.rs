// java2rust-runtime-bundle: java-charset
// Names preserve raw UTF-16 units; a null name is distinct from an illegal or
// unsupported name. The source call planner owns receiver/argument evaluation.
pub trait JavaCharsetNameInput {
    fn java_charset_name_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>>;
}
impl<T: JavaTextView + ?Sized> JavaCharsetNameInput for T {
    fn java_charset_name_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>> {
        Some(self.java_text_view())
    }
}
impl<T: JavaTextView> JavaCharsetNameInput for Option<T> {
    fn java_charset_name_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>> {
        self.as_ref().map(JavaTextView::java_text_view)
    }
}
impl<T: JavaTextView> JavaCharsetNameInput for &Option<T> {
    fn java_charset_name_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>> {
        self.as_ref().map(JavaTextView::java_text_view)
    }
}

pub fn java_charset_null_argument() -> JavaException {
    JavaException::from_constructor("NullPointerException", None, None)
}

// Argument validation/lookup is separate from conversion. The descriptor
// protocol chooses a snapshot profile. Compiled SOURCE conversion has its
// own typed input and can finish empty decode before invoking a factory.
pub trait JavaStringCharsetInput {
    type Resolved: JavaResolvedStringCharset;
    fn java_string_charset_resolve(&self) -> Result<Self::Resolved, JavaException>;
}

pub trait JavaResolvedStringCharset {
    fn java_string_encode(&self, input: &[u16]) -> Result<Vec<u8>, JavaException>;
    // Keep the original array/range available until the implementation chooses
    // its actual input-read point. A SOURCE factory or decoder configuration
    // may mutate that array before decoding; an eager consumer snapshot would
    // hide those writes. Consumers validate the range before this operation.
    fn java_string_decode<A: JavaArrayReadInput<i8> + ?Sized>(
        &self,
        array: &A,
        range: std::ops::Range<usize>,
    ) -> Result<Vec<u16>, JavaException>;
}

impl JavaResolvedStringCharset for java_charset_runtime::Charset {
    fn java_string_encode(&self, input: &[u16]) -> Result<Vec<u8>, JavaException> {
        match self.encode(input) {
            Ok(bytes) => Ok(bytes),
            Err(java_charset_runtime::CodecError::NoEncoder(_)) => Err(
                JavaException::from_constructor("UnsupportedOperationException", None, None),
            ),
            Err(java_charset_runtime::CodecError::ProfileUnavailable(name)) => {
                panic!("registered charset snapshot profile is unavailable: {name}")
            }
        }
    }

    fn java_string_decode<A: JavaArrayReadInput<i8> + ?Sized>(
        &self,
        array: &A,
        range: std::ops::Range<usize>,
    ) -> Result<Vec<u16>, JavaException> {
        let bytes = range
            .map(|index| array.java_arrays_element(index) as u8)
            .collect::<Vec<_>>();
        Ok(self
            .decode(&bytes)
            .expect("registered charset decoder snapshot"))
    }
}
impl<T: JavaCharsetNameInput> JavaStringCharsetInput for T {
    type Resolved = java_charset_runtime::Charset;

    fn java_string_charset_resolve(&self) -> Result<Self::Resolved, JavaException> {
        let name = self
            .java_charset_name_text()
            .ok_or_else(java_charset_null_argument)?;
        java_charset_runtime::lookup_units(name.units()).map_err(|_| {
            JavaException::new(
                "UnsupportedEncodingException",
                __JAVA_CHARSET_NAME_MESSAGE__,
            )
        })
    }
}

/// The getBytes transport admits both snapshot descriptors/names and proved
/// compiled factories. The general snapshot input trait remains unchanged for
/// consumers such as writer construction and indirect decode.
pub trait JavaStringGetBytesCharsetInput {
    fn java_string_get_encoded_bytes<V: JavaTextView>(
        &self,
        value: V,
    ) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException>;
}

impl<C: JavaStringCharsetInput> JavaStringGetBytesCharsetInput for C {
    fn java_string_get_encoded_bytes<V: JavaTextView>(
        &self,
        value: V,
    ) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> {
        let resolved = self.java_string_charset_resolve()?;
        java_string_encode_resolved_bytes(&resolved, value.java_text_view().units())
    }
}

pub fn java_string_get_bytes_result<V: JavaTextView, C: JavaStringGetBytesCharsetInput>(
    value: V,
    charset: C,
) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> {
    charset.java_string_get_encoded_bytes(value)
}

fn java_string_encode_resolved_bytes<C: JavaResolvedStringCharset + ?Sized>(
    charset: &C,
    input: &[u16],
) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> {
    let bytes = charset.java_string_encode(input)?;
    Ok(std::sync::Arc::new(std::sync::Mutex::new(
        bytes.into_iter().map(|byte| byte as i8).collect(),
    )))
}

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
