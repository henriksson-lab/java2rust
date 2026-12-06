// forName and isSupported share raw-unit validation, but unknown valid names
// become false only for isSupported. Neither shares String's checked exception.
fn java_charset_lookup_result<N: JavaCharsetNameInput>(
    name: N,
) -> Result<Result<java_charset_runtime::Charset, java_charset_runtime::LookupError>, JavaException>
{
    let name = name
        .java_charset_name_text()
        .ok_or_else(|| JavaException::new("IllegalArgumentException", "Null charset name"))?;
    let result = java_charset_runtime::lookup_units(name.units());
    if result == Err(java_charset_runtime::LookupError::IllegalName) {
        // This name adapter currently owns a UTF16 value rather than the
        // caller's String header. Keep its explicit constructor provenance;
        // reconstructing text here does not prove original-input identity.
        return Err(JavaException::from_illegal_charset_name(
            __JAVA_CHARSET_NAME_MESSAGE__,
        ));
    }
    Ok(result)
}
pub fn java_charset_for_name_result<N: JavaCharsetNameInput>(
    name: N,
) -> Result<JavaNioCharsetCharset, JavaException> {
    // Retain the original name separately: exception text includes raw UTF16.
    let text = name
        .java_charset_name_text()
        .map(|value| value.into_owned());
    match java_charset_lookup_result(name)? {
        Ok(profile) => Ok(JavaNioCharsetCharset::from_canonical(
            profile.name(),
            profile.can_encode(),
        )),
        Err(java_charset_runtime::LookupError::UnsupportedName) => {
            let name: std::borrow::Cow<'_, JavaUtf16> =
                std::borrow::Cow::Owned(text.expect("lookup checked null name"));
            Err(JavaException::new(
                "java.nio.charset.UnsupportedCharsetException",
                __JAVA_CHARSET_NAME_MESSAGE__,
            ))
        }
        Err(java_charset_runtime::LookupError::IllegalName) => {
            unreachable!("lookup translates illegal-name exceptions")
        }
    }
}
pub fn java_charset_is_supported_result<N: JavaCharsetNameInput>(
    name: N,
) -> Result<bool, JavaException> {
    Ok(java_charset_lookup_result(name)?.is_ok())
}
impl JavaNioCharsetCharset {
    pub fn for_name<N: JavaCharsetNameInput>(name: N) -> Result<Self, JavaException> {
        java_charset_for_name_result(name)
    }
    pub fn is_supported<N: JavaCharsetNameInput>(name: N) -> Result<bool, JavaException> {
        java_charset_is_supported_result(name)
    }
}
