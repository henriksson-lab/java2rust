// Owning java.lang.Character references are distinct from primitive Java chars.
// The enclosing runtime supplies the existing lossless JavaCodeUnit leaf.
#[derive(Clone, Debug)]
pub struct JavaBoxedCharacter(std::sync::Arc<JavaCodeUnit>);

impl JavaBoxedCharacter {
    /// Explicit Java constructors always create a fresh object, including ASCII.
    pub fn new(value: JavaCodeUnit) -> Self {
        Self(std::sync::Arc::new(value))
    }

    /// Pinned JDK 19 Character.valueOf/implicit-boxing cache.
    pub fn value_of(value: JavaCodeUnit) -> Self {
        if value.as_u16() < 128 {
            static CACHE: std::sync::OnceLock<[std::sync::Arc<JavaCodeUnit>; 128]> =
                std::sync::OnceLock::new();
            let cache = CACHE.get_or_init(|| {
                std::array::from_fn(|index| {
                    std::sync::Arc::new(JavaCodeUnit::from_u16(index as u16))
                })
            });
            Self(cache[usize::from(value.as_u16())].clone())
        } else {
            Self::new(value)
        }
    }

    /// Unboxing copies a primitive value; it does not create another reference.
    pub fn primitive_value(&self) -> JavaCodeUnit {
        *self.0
    }

    pub fn char_value(&self) -> JavaCodeUnit {
        self.primitive_value()
    }

    pub fn java_identity_eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn java_original_reference(&self) -> Self {
        self.clone()
    }

    pub fn java_sync_original_reference(&self) -> Self {
        self.clone()
    }

    pub fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.0).cast()
    }

    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        other.is_some_and(|other| self.primitive_value() == other.primitive_value())
    }

    pub fn java_object_hash_code(&self) -> i32 {
        self.primitive_value().widen_i32()
    }

    /// The Object bridge creates the fresh Java String at invocation time.
    /// A surrogate is still one UTF-16 unit, never a replacement scalar.
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
        vec![self.primitive_value().as_u16()]
    }

    pub fn java_original_class_name(&self) -> &'static str {
        "java.lang.Character"
    }

    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        &[
            "java.lang.Object",
            "java.io.Serializable",
            "java.lang.Comparable",
            "java.lang.constant.Constable",
        ]
    }
}

// Rust collections use Java value equality, as for the existing numeric
// wrappers. Java reference operators use the independent original identity.
impl PartialEq for JavaBoxedCharacter {
    fn eq(&self, other: &Self) -> bool {
        self.java_object_equals(Some(other))
    }
}

impl Eq for JavaBoxedCharacter {}

impl std::hash::Hash for JavaBoxedCharacter {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.java_object_hash_code(), state);
    }
}
