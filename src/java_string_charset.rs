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

pub trait JavaStringCharsetInput {
    fn java_string_charset_profile(&self) -> Result<java_charset_runtime::Charset, JavaException>;
}
impl<T: JavaCharsetNameInput> JavaStringCharsetInput for T {
    fn java_string_charset_profile(&self) -> Result<java_charset_runtime::Charset, JavaException> {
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
    let profile = charset.java_string_charset_profile()?;
    match profile.encode(value.java_text_view().units()) {
        Ok(bytes) => Ok(std::sync::Arc::new(std::sync::Mutex::new(
            bytes.into_iter().map(|byte| byte as i8).collect(),
        ))),
        Err(java_charset_runtime::CodecError::NoEncoder(_)) => Err(
            JavaException::from_constructor("UnsupportedOperationException", None, None),
        ),
        Err(java_charset_runtime::CodecError::ProfileUnavailable(name)) => {
            panic!("registered charset snapshot profile is unavailable: {name}")
        }
    }
}
