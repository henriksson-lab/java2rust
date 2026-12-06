// Owning native Charset operation views. This is a runtime foundation, not a
// SOURCE export permission, Object-membership proof, codec or factory provider.
// Installation requires the lossless JavaString ABI. Checked emitted adapters
// must retain the actual original header and read its certified Charset base.

pub trait JavaCharsetAccess: JavaReferenceIdentity + 'static {
    fn charset_name(&self) -> JavaString;
    fn charset_class(&self) -> JavaClass<()>;
    fn charset_original_reference(&self) -> std::boxed::Box<dyn std::any::Any>;
    fn charset_original_reference_borrow(&self) -> &dyn std::any::Any;
}

impl JavaCharsetAccess for JavaNioCharsetCharset {
    fn charset_name(&self) -> JavaString {
        self.name()
    }
    fn charset_class(&self) -> JavaClass<()> {
        self.get_class()
    }
    fn charset_original_reference(&self) -> std::boxed::Box<dyn std::any::Any> {
        std::boxed::Box::new(*self)
    }
    fn charset_original_reference_borrow(&self) -> &dyn std::any::Any {
        self
    }
}

#[derive(Clone)]
enum JavaLocalCharsetInner {
    Builtin(JavaNioCharsetCharset),
    Local(std::rc::Rc<dyn JavaCharsetAccess>),
    Synchronized(std::sync::Arc<dyn JavaCharsetAccess + ::std::marker::Send + ::std::marker::Sync>),
}

#[derive(Clone)]
enum JavaSyncCharsetInner {
    Builtin(JavaNioCharsetCharset),
    Source(std::sync::Arc<dyn JavaCharsetAccess + ::std::marker::Send + ::std::marker::Sync>),
}

// The wrappers are deliberately Clone-only. A SOURCE provider is an owning
// reference; copying its mutable payload or inferring a builtin from its name
// would destroy Java state/identity and select the wrong executable operations.
#[derive(Clone)]
pub struct JavaLocalCharset(JavaLocalCharsetInner);

#[derive(Clone)]
pub struct JavaSyncCharset(JavaSyncCharsetInner);

impl JavaLocalCharset {
    pub const fn from_builtin(value: JavaNioCharsetCharset) -> Self {
        Self(JavaLocalCharsetInner::Builtin(value))
    }
    pub fn from_source<T: JavaCharsetAccess>(source: T) -> Self {
        Self(JavaLocalCharsetInner::Local(std::rc::Rc::new(source)))
    }
    fn access(&self) -> &dyn JavaCharsetAccess {
        match &self.0 {
            JavaLocalCharsetInner::Builtin(value) => value,
            JavaLocalCharsetInner::Local(source) => source.as_ref(),
            JavaLocalCharsetInner::Synchronized(source) => source.as_ref(),
        }
    }
    pub fn builtin_descriptor(&self) -> Option<JavaNioCharsetCharset> {
        match &self.0 {
            JavaLocalCharsetInner::Builtin(value) => Some(*value),
            JavaLocalCharsetInner::Local(_) | JavaLocalCharsetInner::Synchronized(_) => None,
        }
    }
}

impl JavaSyncCharset {
    pub const fn from_builtin(value: JavaNioCharsetCharset) -> Self {
        Self(JavaSyncCharsetInner::Builtin(value))
    }
    pub fn from_source<T: JavaCharsetAccess + ::std::marker::Send + ::std::marker::Sync>(
        source: T,
    ) -> Self {
        Self(JavaSyncCharsetInner::Source(std::sync::Arc::new(source)))
    }
    fn access(&self) -> &dyn JavaCharsetAccess {
        match &self.0 {
            JavaSyncCharsetInner::Builtin(value) => value,
            JavaSyncCharsetInner::Source(source) => source.as_ref(),
        }
    }
    pub fn builtin_descriptor(&self) -> Option<JavaNioCharsetCharset> {
        match &self.0 {
            JavaSyncCharsetInner::Builtin(value) => Some(*value),
            JavaSyncCharsetInner::Source(_) => None,
        }
    }
}

impl From<JavaSyncCharset> for JavaLocalCharset {
    fn from(value: JavaSyncCharset) -> Self {
        match value.0 {
            JavaSyncCharsetInner::Builtin(value) => Self::from_builtin(value),
            JavaSyncCharsetInner::Source(source) => {
                Self(JavaLocalCharsetInner::Synchronized(source))
            }
        }
    }
}

macro_rules! java_charset_reference_view {
    ($view:ty) => {
        impl From<JavaNioCharsetCharset> for $view {
            fn from(value: JavaNioCharsetCharset) -> Self {
                Self::from_builtin(value)
            }
        }
        impl JavaReferenceIdentity for $view {
            fn java_reference_identity(&self) -> *const () {
                self.access().java_reference_identity()
            }
        }
        impl JavaCharsetAccess for $view {
            fn charset_name(&self) -> JavaString {
                self.access().charset_name()
            }
            fn charset_class(&self) -> JavaClass<()> {
                self.access().charset_class()
            }
            fn charset_original_reference(&self) -> std::boxed::Box<dyn std::any::Any> {
                self.access().charset_original_reference()
            }
            fn charset_original_reference_borrow(&self) -> &dyn std::any::Any {
                self.access().charset_original_reference_borrow()
            }
        }
        impl $view {
            pub fn name(&self) -> JavaString {
                self.charset_name()
            }
            pub fn to_string(&self) -> JavaString {
                self.charset_name()
            }
            /// Final Charset.equals for operands already proved to be Charset
            /// values. This does not classify an arbitrary Object as Charset.
            pub fn java_equals<T: JavaCharsetAccess + ?Sized>(&self, other: &T) -> bool {
                self.charset_name().java_equals(&other.charset_name())
            }
            pub fn java_hash(&self) -> i32 {
                self.charset_name().java_hash()
            }
            pub fn java_identity_eq<T: JavaCharsetAccess + ?Sized>(&self, other: &T) -> bool {
                self.java_reference_identity() == other.java_reference_identity()
            }
        }
        impl PartialEq for $view {
            fn eq(&self, other: &Self) -> bool {
                self.java_equals(other)
            }
        }
        impl Eq for $view {}
        impl std::hash::Hash for $view {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                std::hash::Hash::hash(&self.java_hash(), state);
            }
        }
        impl std::fmt::Debug for $view {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                // Formatting must not execute a provider operation.
                formatter
                    .debug_struct(stringify!($view))
                    .finish_non_exhaustive()
            }
        }
    };
}
java_charset_reference_view!(JavaLocalCharset);
java_charset_reference_view!(JavaSyncCharset);

// No Default, SOURCE-name lookup, local-to-sync promotion, factory fallback,
// JavaObjectEquals or JavaMapKey implementation is granted by this foundation.
// Complete Object membership and checked emitted SOURCE adapters are separate.
