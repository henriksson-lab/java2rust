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

// Argument validation/lookup is separate from conversion. A consumer can
// validate nulls and ranges, or finish an empty decode, before any future
// SOURCE factory callback is invoked. Resolving a SOURCE reference must not
// obtain an executable builtin profile from that object's name.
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
        Ok(self.decode(&bytes).expect("registered charset decoder snapshot"))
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

pub fn java_string_get_bytes_result<V: JavaTextView, C: JavaStringCharsetInput>(
    value: V,
    charset: C,
) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> {
    let resolved = charset.java_string_charset_resolve()?;
    let bytes = resolved.java_string_encode(value.java_text_view().units())?;
    Ok(std::sync::Arc::new(std::sync::Mutex::new(
        bytes.into_iter().map(|byte| byte as i8).collect(),
    )))
}
