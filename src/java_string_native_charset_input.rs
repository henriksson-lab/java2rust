// The current builtin descriptor and named String overloads share the snapshot
// kernel while retaining their own lookup/null/error contracts. This descriptor
// implementation grants no profile resolution to a future SOURCE carrier.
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
