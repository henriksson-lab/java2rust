// Native JavaNioCharsetCharset and named String overloads share the snapshot kernel while
// retaining their own lookup/null/error contracts.
impl JavaStringCharsetInput for JavaNioCharsetCharset {
    fn java_string_charset_profile(&self) -> Result<java_charset_runtime::Charset, JavaException> {
        Ok(java_charset_runtime::lookup(self.java_codec_name()).expect("native canonical charset"))
    }
}
impl JavaStringCharsetInput for &JavaNioCharsetCharset {
    fn java_string_charset_profile(&self) -> Result<java_charset_runtime::Charset, JavaException> {
        <JavaNioCharsetCharset as JavaStringCharsetInput>::java_string_charset_profile(*self)
    }
}
impl JavaStringCharsetInput for Option<JavaNioCharsetCharset> {
    fn java_string_charset_profile(&self) -> Result<java_charset_runtime::Charset, JavaException> {
        self.as_ref()
            .ok_or_else(java_charset_null_argument)?
            .java_string_charset_profile()
    }
}
impl JavaStringCharsetInput for Option<&JavaNioCharsetCharset> {
    fn java_string_charset_profile(&self) -> Result<java_charset_runtime::Charset, JavaException> {
        self.as_ref()
            .ok_or_else(java_charset_null_argument)?
            .java_string_charset_profile()
    }
}
impl JavaStringCharsetInput for &Option<JavaNioCharsetCharset> {
    fn java_string_charset_profile(&self) -> Result<java_charset_runtime::Charset, JavaException> {
        self.as_ref()
            .ok_or_else(java_charset_null_argument)?
            .java_string_charset_profile()
    }
}
