// Native immutable CoderResult references. The private Rust discriminant is
// implementation state; the Java class is not an enum and has no public ctor.
#[derive(Clone, Copy, Debug)]
enum JavaCoderResultKind { Underflow, Overflow, Malformed, Unmappable }

#[derive(Debug)]
struct JavaCoderResultObject { kind: JavaCoderResultKind, length: i32 }

static JAVA_CODER_UNDERFLOW: JavaCoderResultObject = JavaCoderResultObject {
    kind: JavaCoderResultKind::Underflow, length: 0,
};
static JAVA_CODER_OVERFLOW: JavaCoderResultObject = JavaCoderResultObject {
    kind: JavaCoderResultKind::Overflow, length: 0,
};
static JAVA_CODER_MALFORMED_FOUR: [JavaCoderResultObject; 4] = [
    JavaCoderResultObject { kind: JavaCoderResultKind::Malformed, length: 1 },
    JavaCoderResultObject { kind: JavaCoderResultKind::Malformed, length: 2 },
    JavaCoderResultObject { kind: JavaCoderResultKind::Malformed, length: 3 },
    JavaCoderResultObject { kind: JavaCoderResultKind::Malformed, length: 4 },
];
static JAVA_CODER_UNMAPPABLE_FOUR: [JavaCoderResultObject; 4] = [
    JavaCoderResultObject { kind: JavaCoderResultKind::Unmappable, length: 1 },
    JavaCoderResultObject { kind: JavaCoderResultKind::Unmappable, length: 2 },
    JavaCoderResultObject { kind: JavaCoderResultKind::Unmappable, length: 3 },
    JavaCoderResultObject { kind: JavaCoderResultKind::Unmappable, length: 4 },
];

#[derive(Clone, Copy, Debug)]
pub struct JavaCoderResult { object: &'static JavaCoderResultObject }

impl JavaCoderResult {
    pub const UNDERFLOW: Self = Self { object: &JAVA_CODER_UNDERFLOW };
    pub const OVERFLOW: Self = Self { object: &JAVA_CODER_OVERFLOW };

    fn error(length: i32, malformed: bool) -> Result<Self, JavaException> {
        if length <= 0 {
            return Err(JavaException::from_constructor("java.lang.IllegalArgumentException",
                Some(JavaString::intern_literal("Non-positive length")), None));
        }
        if length <= 4 {
            return Ok(Self { object: if malformed { &JAVA_CODER_MALFORMED_FOUR[(length - 1) as usize] }
                else { &JAVA_CODER_UNMAPPABLE_FOUR[(length - 1) as usize] } });
        }
        // JDK19 retains a strong per-kind cache above the four eager entries.
        // Pooling a fixed-size header never allocates `length` bytes.
        static OBJECTS: std::sync::OnceLock<std::sync::Mutex<
            std::collections::HashMap<(bool, i32), &'static JavaCoderResultObject>,
        >> = std::sync::OnceLock::new();
        let mut objects = OBJECTS.get_or_init(Default::default).lock()
            .expect("Java CoderResult object pool poisoned");
        let object = *objects.entry((malformed, length)).or_insert_with(|| {
            Box::leak(Box::new(JavaCoderResultObject {
                kind: if malformed { JavaCoderResultKind::Malformed } else { JavaCoderResultKind::Unmappable },
                length,
            }))
        });
        Ok(Self { object })
    }
    pub fn malformed_for_length(length: i32) -> Result<Self, JavaException> { Self::error(length, true) }
    pub fn unmappable_for_length(length: i32) -> Result<Self, JavaException> { Self::error(length, false) }
    pub fn is_underflow(&self) -> bool { matches!(self.object.kind, JavaCoderResultKind::Underflow) }
    pub fn is_overflow(&self) -> bool { matches!(self.object.kind, JavaCoderResultKind::Overflow) }
    pub fn is_error(&self) -> bool { self.is_malformed() || self.is_unmappable() }
    pub fn is_malformed(&self) -> bool { matches!(self.object.kind, JavaCoderResultKind::Malformed) }
    pub fn is_unmappable(&self) -> bool { matches!(self.object.kind, JavaCoderResultKind::Unmappable) }
    pub fn length(&self) -> Result<i32, JavaException> {
        if self.is_error() { Ok(self.object.length) } else {
            Err(JavaException::from_constructor("java.lang.UnsupportedOperationException", None, None))
        }
    }
    fn kind_name(&self) -> &'static str {
        match self.object.kind {
            JavaCoderResultKind::Underflow => "UNDERFLOW", JavaCoderResultKind::Overflow => "OVERFLOW",
            JavaCoderResultKind::Malformed => "MALFORMED", JavaCoderResultKind::Unmappable => "UNMAPPABLE",
        }
    }
    pub fn to_java_string(&self) -> JavaString {
        if self.is_error() {
            JavaString::from_units(format!("{}[{}]", self.kind_name(), self.object.length).encode_utf16().collect())
        } else { JavaString::intern_literal(self.kind_name()) }
    }
    pub fn throw_exception(&self) -> Result<(), JavaException> {
        Err(match self.object.kind {
            JavaCoderResultKind::Underflow => JavaException::from_constructor("java.nio.BufferUnderflowException", None, None),
            JavaCoderResultKind::Overflow => JavaException::from_constructor("java.nio.BufferOverflowException", None, None),
            JavaCoderResultKind::Malformed => JavaException::from_malformed_input(self.object.length),
            JavaCoderResultKind::Unmappable => JavaException::from_unmappable_character(self.object.length),
        })
    }
    pub fn java_original_reference(&self) -> Self { *self }
    pub fn java_sync_original_reference(&self) -> Self { *self }
    pub fn java_identity_eq(&self, other: &Self) -> bool { self == other }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool { other.is_some_and(|other| self == other) }
    pub fn java_object_hash_code(&self) -> i32 { java_system_identity_hash_code(Some(self)) }
    pub fn java_object_to_string(&self) -> JavaString { self.to_java_string() }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
        JavaTextView::java_text_view(&self.to_java_string()).units().to_vec()
    }
    pub fn java_original_class_name(&self) -> &'static str { "java.nio.charset.CoderResult" }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] { &["java.lang.Object"] }
    pub fn get_class(&self) -> JavaClass<()> { JavaClass::literal(self.java_original_class_name()) }
}
impl JavaReferenceIdentity for JavaCoderResult {
    fn java_reference_identity(&self) -> *const () { self.object as *const JavaCoderResultObject as *const () }
}
impl PartialEq for JavaCoderResult {
    fn eq(&self, other: &Self) -> bool { std::ptr::eq(self.object, other.object) }
}
impl Eq for JavaCoderResult {}
impl std::hash::Hash for JavaCoderResult {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&(self.java_reference_identity() as usize), state);
    }
}
impl std::fmt::Display for JavaCoderResult {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_error() { write!(out, "{}[{}]", self.kind_name(), self.object.length) }
        else { out.write_str(self.kind_name()) }
    }
}
impl JavaAppendValue for JavaCoderResult {
    fn into_java_append_string(self) -> JavaUtf16 { JavaTextView::java_text_view(&self.to_java_string()).into_owned() }
}
impl JavaAppendValue for &JavaCoderResult {
    fn into_java_append_string(self) -> JavaUtf16 { JavaTextView::java_text_view(&self.to_java_string()).into_owned() }
}
