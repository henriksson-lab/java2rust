// Complete native original-reference operations on retained Charset descriptors.
// Metadata below describes finite compiled profiles; no class loading follows.
impl JavaNioCharsetCharset {
    /// The actual compiled provider class of this retained builtin object.
    /// This is metadata access, not class loading or constructor permission.
    pub fn get_class(&self) -> JavaClass<()> {
        JavaClass::literal(self.java_original_class_name())
    }
    pub fn java_original_reference(&self) -> Self {
        *self
    }
    pub fn java_sync_original_reference(&self) -> Self {
        *self
    }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        other.is_some_and(|other| self.java_codec_name() == other.java_codec_name())
    }
    pub fn java_object_hash_code(&self) -> i32 {
        self.java_codec_name()
            .encode_utf16()
            .fold(0_i32, |hash, unit| {
                hash.wrapping_mul(31).wrapping_add(i32::from(unit))
            })
    }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
        self.java_codec_name().encode_utf16().collect()
    }
    pub fn java_object_to_string(&self) -> JavaLogicalString {
        __JAVA_CHARSET_ORIGINAL_TEXT_VALUE__
    }
    pub fn java_original_class_name(&self) -> &'static str {
        java_native_charset_original_class_metadata(self.java_codec_name()).0
    }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        java_native_charset_original_class_metadata(self.java_codec_name()).1
    }
}
