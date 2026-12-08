// Native CodingErrorAction references. These objects are neither Java enums nor
// user-constructible values; copying this immutable handle retains identity.
#[derive(Debug)]
struct JavaCodingErrorActionObject { name: &'static str }
static JAVA_CODING_REPORT: JavaCodingErrorActionObject = JavaCodingErrorActionObject { name: "REPORT" };
static JAVA_CODING_REPLACE: JavaCodingErrorActionObject = JavaCodingErrorActionObject { name: "REPLACE" };
static JAVA_CODING_IGNORE: JavaCodingErrorActionObject = JavaCodingErrorActionObject { name: "IGNORE" };

#[derive(Clone, Copy, Debug)]
pub struct JavaCodingErrorAction { object: &'static JavaCodingErrorActionObject }

impl JavaCodingErrorAction {
    pub const REPORT: Self = Self { object: &JAVA_CODING_REPORT };
    pub const REPLACE: Self = Self { object: &JAVA_CODING_REPLACE };
    pub const IGNORE: Self = Self { object: &JAVA_CODING_IGNORE };
    pub fn to_java_string(&self) -> JavaString { JavaString::intern_literal(self.object.name) }
    pub fn java_original_reference(&self) -> Self { *self }
    pub fn java_sync_original_reference(&self) -> Self { *self }
    pub fn java_identity_eq(&self, other: &Self) -> bool { self == other }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool { other.is_some_and(|other| self == other) }
    pub fn java_object_hash_code(&self) -> i32 { java_system_identity_hash_code(Some(self)) }
    pub fn java_object_to_string(&self) -> JavaString { self.to_java_string() }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> { self.object.name.encode_utf16().collect() }
    pub fn java_original_class_name(&self) -> &'static str { "java.nio.charset.CodingErrorAction" }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] { &["java.lang.Object"] }
    pub fn get_class(&self) -> JavaClass<()> { JavaClass::literal(self.java_original_class_name()) }
}
impl JavaReferenceIdentity for JavaCodingErrorAction {
    fn java_reference_identity(&self) -> *const () { self.object as *const JavaCodingErrorActionObject as *const () }
}
impl PartialEq for JavaCodingErrorAction {
    fn eq(&self, other: &Self) -> bool { std::ptr::eq(self.object, other.object) }
}
impl Eq for JavaCodingErrorAction {}
impl std::hash::Hash for JavaCodingErrorAction {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&(self.java_reference_identity() as usize), state);
    }
}
impl std::fmt::Display for JavaCodingErrorAction {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { out.write_str(self.object.name) }
}
impl JavaAppendValue for JavaCodingErrorAction {
    fn into_java_append_string(self) -> JavaUtf16 { JavaTextView::java_text_view(&self.to_java_string()).into_owned() }
}
impl JavaAppendValue for &JavaCodingErrorAction {
    fn into_java_append_string(self) -> JavaUtf16 { JavaTextView::java_text_view(&self.to_java_string()).into_owned() }
}
