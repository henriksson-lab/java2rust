// Native builtin Charset objects. A codec profile is conversion metadata;
// the descriptor allocation below is the Java object's reference identity.
#[derive(Debug)]
struct JavaCharsetObject {
    canonical_name: &'static str,
    can_encode: bool,
}
static JAVA_CHARSET_ASCII: JavaCharsetObject = JavaCharsetObject {
    canonical_name: "US-ASCII",
    can_encode: true,
};
static JAVA_CHARSET_LATIN1: JavaCharsetObject = JavaCharsetObject {
    canonical_name: "ISO-8859-1",
    can_encode: true,
};
static JAVA_CHARSET_UTF8: JavaCharsetObject = JavaCharsetObject {
    canonical_name: "UTF-8",
    can_encode: true,
};
static JAVA_CHARSET_UTF16BE: JavaCharsetObject = JavaCharsetObject {
    canonical_name: "UTF-16BE",
    can_encode: true,
};
static JAVA_CHARSET_UTF16LE: JavaCharsetObject = JavaCharsetObject {
    canonical_name: "UTF-16LE",
    can_encode: true,
};
static JAVA_CHARSET_UTF16: JavaCharsetObject = JavaCharsetObject {
    canonical_name: "UTF-16",
    can_encode: true,
};

#[derive(Clone, Copy, Debug)]
pub struct JavaNioCharsetCharset {
    object: &'static JavaCharsetObject,
}
impl JavaNioCharsetCharset {
    // Only the six Java StandardCharsets constants use this const constructor.
    pub const fn new(name: &'static str) -> Self {
        let object = match name.as_bytes() {
            b"US-ASCII" => &JAVA_CHARSET_ASCII,
            b"ISO-8859-1" => &JAVA_CHARSET_LATIN1,
            b"UTF-8" => &JAVA_CHARSET_UTF8,
            b"UTF-16BE" => &JAVA_CHARSET_UTF16BE,
            b"UTF-16LE" => &JAVA_CHARSET_UTF16LE,
            b"UTF-16" => &JAVA_CHARSET_UTF16,
            _ => panic!("only StandardCharsets use the constant constructor"),
        };
        Self { object }
    }
    pub(crate) fn from_canonical(name: &'static str, can_encode: bool) -> Self {
        match name {
            "US-ASCII" | "ISO-8859-1" | "UTF-8" | "UTF-16BE" | "UTF-16LE" | "UTF-16" => {
                Self::new(name)
            }
            _ => {
                static OBJECTS: std::sync::OnceLock<
                    std::sync::Mutex<
                        std::collections::HashMap<&'static str, &'static JavaCharsetObject>,
                    >,
                > = std::sync::OnceLock::new();
                let mut objects = OBJECTS
                    .get_or_init(Default::default)
                    .lock()
                    .expect("Java Charset object pool poisoned");
                let object = *objects.entry(name).or_insert_with(|| {
                    Box::leak(Box::new(JavaCharsetObject {
                        canonical_name: name,
                        can_encode,
                    }))
                });
                Self { object }
            }
        }
    }
    pub fn default_charset() -> Self {
        Self::new("UTF-8")
    }
    pub fn name(&self) -> __JAVA_CHARSET_TEXT__ {
        __JAVA_CHARSET_NAME_VALUE__
    }
    pub fn to_string(&self) -> __JAVA_CHARSET_TEXT__ {
        self.name()
    }
    pub fn can_encode(&self) -> bool {
        self.object.can_encode
    }
    pub fn java_codec_name(&self) -> &'static str {
        self.object.canonical_name
    }
    pub fn java_identity_eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.object, other.object)
    }
}
impl Default for JavaNioCharsetCharset {
    fn default() -> Self {
        Self::default_charset()
    }
}
impl PartialEq for JavaNioCharsetCharset {
    fn eq(&self, other: &Self) -> bool {
        self.object.canonical_name == other.object.canonical_name
    }
}
impl Eq for JavaNioCharsetCharset {}
impl std::hash::Hash for JavaNioCharsetCharset {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(self.object.canonical_name, state);
    }
}
impl std::fmt::Display for JavaNioCharsetCharset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.object.canonical_name)
    }
}
impl JavaAppendValue for JavaNioCharsetCharset {
    fn into_java_append_string(self) -> JavaUtf16 {
        JavaTextView::java_text_view(&self.name()).into_owned()
    }
}
impl JavaAppendValue for &JavaNioCharsetCharset {
    fn into_java_append_string(self) -> JavaUtf16 {
        JavaTextView::java_text_view(&self.name()).into_owned()
    }
}
impl JavaReferenceIdentity for JavaNioCharsetCharset {
    fn java_reference_identity(&self) -> *const () {
        self.object as *const JavaCharsetObject as *const ()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct JavaNioCharsetStandardCharsets;
pub type StandardCharsets = JavaNioCharsetStandardCharsets;
impl JavaNioCharsetStandardCharsets {
    pub const US_ASCII: JavaNioCharsetCharset = JavaNioCharsetCharset::new("US-ASCII");
    pub const ISO_8859_1: JavaNioCharsetCharset = JavaNioCharsetCharset::new("ISO-8859-1");
    pub const UTF_8: JavaNioCharsetCharset = JavaNioCharsetCharset::new("UTF-8");
    pub const UTF_16BE: JavaNioCharsetCharset = JavaNioCharsetCharset::new("UTF-16BE");
    pub const UTF_16LE: JavaNioCharsetCharset = JavaNioCharsetCharset::new("UTF-16LE");
    pub const UTF_16: JavaNioCharsetCharset = JavaNioCharsetCharset::new("UTF-16");
}

#[cfg(test)]
mod java_native_charset_append_tests {
    use super::*;

    #[test]
    fn charset_append_preserves_canonical_names_and_nullable_object_semantics() {
        for name in ["US-ASCII", "ISO-8859-1", "UTF-8", "UTF-16BE", "UTF-16LE", "UTF-16"] {
            let charset = JavaNioCharsetCharset::new(name);
            let expected = JavaUtf16::from_scalar(name);
            assert_eq!(charset.into_java_append_string(), expected);
            assert_eq!((&charset).into_java_append_string(), expected);
            assert_eq!(Some(charset).into_java_append_string(), expected);
            assert_eq!((&Some(charset)).into_java_append_string(), expected);
            assert_eq!(Some(&charset).into_java_append_string(), expected);
        }
        let provider = JavaNioCharsetCharset::from_canonical("windows-1252", true);
        assert_eq!(provider.into_java_append_string(), JavaUtf16::from_scalar("windows-1252"));
        assert_eq!(Option::<JavaNioCharsetCharset>::None.into_java_append_string(), JavaUtf16::from_scalar("null"));
        assert_eq!((&Option::<JavaNioCharsetCharset>::None).into_java_append_string(), JavaUtf16::from_scalar("null"));
        assert_eq!(Option::<&JavaNioCharsetCharset>::None.into_java_append_string(), JavaUtf16::from_scalar("null"));
    }
}
