// Owning native Charset operation views require the lossless JavaString ABI.
// Access adapters retain the actual original header and its certified Charset
// base. Compiled factories additionally require the executable methods below.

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

// A final Charset name belongs to the actual original reference. The private
// projection supplies name-based Object operations across compiled classes.
#[derive(Clone)]
struct JavaCanonicalCharsetName(JavaString);

fn java_erased_charset_name(mut value: &dyn std::any::Any) -> Option<JavaString> {
    loop {
        if let Some(header) = value.downcast_ref::<JavaErasedValue>() {
            if let Some(name) = header.source_interface_projection::<JavaCanonicalCharsetName>() {
                return Some(name.0);
            }
            value = header.as_any();
        } else if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {
            if let Some(name) = header.source_interface_projection::<JavaCanonicalCharsetName>() {
                return Some(name.0);
            }
            value = header.as_any();
        } else if let Some(builtin) = value.downcast_ref::<JavaNioCharsetCharset>() {
            return Some(builtin.charset_name());
        } else {
            value = java_erased_reference_transport_inner(value)?;
        }
    }
}

impl JavaCanonicalObjectEquals for JavaCanonicalCharsetName {
    fn java_canonical_object_equals_result(
        &self,
        other: Option<&JavaErasedValue>,
    ) -> Result<bool, JavaException> {
        let Some(other) = other else {
            return Ok(false);
        };
        if let Some(name) = java_erased_charset_name(other) {
            return Ok(self.0.java_equals(&name));
        }
        let class = other
            .java_runtime_class()
            .or_else(|| java_erased_any_class_known(other.as_any()));
        if let Some(class) = class {
            if !java_runtime_class_is_assignable("java.nio.charset.Charset", &class.get_name())? {
                return Ok(false);
            }
        }
        panic!("unsupported native Charset equals: original operand has no verified Charset name");
    }
}

impl JavaCanonicalObjectHash for JavaCanonicalCharsetName {
    fn java_canonical_object_hash_result(&self) -> Result<i32, JavaException> {
        Ok(self.0.java_hash())
    }
}

impl JavaCanonicalObjectString for JavaCanonicalCharsetName {
    fn java_canonical_object_string_result(
        &self,
    ) -> Result<Option<JavaLogicalString>, JavaException> {
        Ok(Some(self.0.clone()))
    }
}

fn java_source_charset_to_object<T: JavaCharsetAccess>(original: T) -> JavaErasedValue {
    let class = original.charset_class();
    let name = JavaCanonicalCharsetName(original.charset_name());
    let equals = name.clone();
    let hash = name.clone();
    let text = name.clone();
    JavaErasedValue::from_unprojected_source_reference(original)
        .with_java_runtime_class(class)
        .with_source_interface_projection(move || name.clone())
        .with_java_canonical_object_equals_projection(move || {
            Box::new(equals.clone()) as Box<dyn JavaCanonicalObjectEquals>
        })
        .with_java_canonical_object_hash_projection(move || {
            Box::new(hash.clone()) as Box<dyn JavaCanonicalObjectHash>
        })
        .with_java_canonical_object_string_projection(move || {
            Box::new(text.clone()) as Box<dyn JavaCanonicalObjectString>
        })
}

fn java_sync_source_charset_to_object<T>(original: T) -> JavaSyncErasedReference
where
    T: JavaCharsetAccess + Send + Sync,
{
    let class = original.charset_class();
    let name = JavaCanonicalCharsetName(original.charset_name());
    let equals = name.clone();
    let hash = name.clone();
    let text = name.clone();
    JavaSyncErasedReference::from_unprojected_source_reference(original)
        .with_java_runtime_class(class)
        .with_source_interface_projection(move || name.clone())
        .with_java_canonical_object_equals_projection(move || {
            Box::new(equals.clone()) as Box<dyn JavaCanonicalObjectEquals>
        })
        .with_java_canonical_object_hash_projection(move || {
            Box::new(hash.clone()) as Box<dyn JavaCanonicalObjectHash>
        })
        .with_java_canonical_object_string_projection(move || {
            Box::new(text.clone()) as Box<dyn JavaCanonicalObjectString>
        })
}

// Only an emitted owning factory adapter can grant these executable methods.
// The original header supplies the Access projection in either domain.
pub(crate) trait JavaLocalCharsetFactory: JavaCharsetAccess {
    fn charset_original_object(&self) -> JavaErasedValue;
    fn charset_new_encoder(&self) -> Result<Option<JavaLocalCharsetEncoder>, JavaException>;
    fn charset_new_decoder(&self) -> Result<Option<JavaLocalCharsetDecoder>, JavaException>;
}

pub(crate) trait JavaSyncCharsetFactory: JavaCharsetAccess + Send + Sync {
    fn charset_original_sync_object(&self) -> JavaSyncErasedReference;
    fn charset_new_encoder(&self) -> Result<Option<JavaSyncCharsetEncoder>, JavaException>;
    fn charset_new_decoder(&self) -> Result<Option<JavaSyncCharsetDecoder>, JavaException>;
}

#[derive(Clone)]
enum JavaLocalCharsetWithFactoriesInner {
    Builtin(JavaNioCharsetCharset),
    Source(std::rc::Rc<dyn JavaLocalCharsetFactory>),
    Synchronized(JavaSyncCharsetWithFactories),
}

#[derive(Clone)]
enum JavaSyncCharsetWithFactoriesInner {
    Builtin(JavaNioCharsetCharset),
    Source(std::sync::Arc<dyn JavaSyncCharsetFactory>),
}

#[derive(Clone)]
pub struct JavaLocalCharsetWithFactories(JavaLocalCharsetWithFactoriesInner);

#[derive(Clone)]
pub struct JavaSyncCharsetWithFactories(JavaSyncCharsetWithFactoriesInner);

fn java_incremental_charset_profile(
    charset: JavaNioCharsetCharset,
) -> Option<JavaBuiltinCoderProfile> {
    use JavaBuiltinCoderProfile as Profile;
    use JavaNioCharsetStandardCharsets as Standard;
    [
        (Standard::US_ASCII, Profile::UsAscii),
        (Standard::ISO_8859_1, Profile::Iso8859_1),
        (Standard::UTF_8, Profile::Utf8),
        (Standard::UTF_16, Profile::Utf16),
        (Standard::UTF_16BE, Profile::Utf16Be),
        (Standard::UTF_16LE, Profile::Utf16Le),
    ]
    .into_iter()
    .find_map(|(known, profile)| charset.java_identity_eq(&known).then_some(profile))
}

impl JavaLocalCharsetWithFactories {
    pub fn from_builtin(value: JavaNioCharsetCharset) -> Self {
        Self(JavaLocalCharsetWithFactoriesInner::Builtin(value))
    }

    pub(crate) fn from_source<T: JavaLocalCharsetFactory>(source: T) -> Self {
        Self(JavaLocalCharsetWithFactoriesInner::Source(
            std::rc::Rc::new(source),
        ))
    }

    fn access(&self) -> &dyn JavaCharsetAccess {
        match &self.0 {
            JavaLocalCharsetWithFactoriesInner::Builtin(value) => value,
            JavaLocalCharsetWithFactoriesInner::Source(source) => source.as_ref(),
            JavaLocalCharsetWithFactoriesInner::Synchronized(source) => source.access(),
        }
    }

    pub fn builtin_descriptor(&self) -> Option<JavaNioCharsetCharset> {
        match &self.0 {
            JavaLocalCharsetWithFactoriesInner::Builtin(value) => Some(*value),
            JavaLocalCharsetWithFactoriesInner::Source(_) => None,
            JavaLocalCharsetWithFactoriesInner::Synchronized(source) => source.builtin_descriptor(),
        }
    }

    pub fn as_access(&self) -> JavaLocalCharset {
        JavaLocalCharset::from(self.clone())
    }

    pub(crate) fn charset_erased_reference(
        &self,
        builtin: fn(JavaNioCharsetCharset) -> JavaErasedValue,
    ) -> JavaErasedValue {
        match &self.0 {
            JavaLocalCharsetWithFactoriesInner::Builtin(value) => builtin(*value),
            JavaLocalCharsetWithFactoriesInner::Source(source) => source.charset_original_object(),
            JavaLocalCharsetWithFactoriesInner::Synchronized(source) => {
                source.charset_erased_reference(builtin)
            }
        }
    }

    // The outer option is native incremental-kernel availability for builtin
    // descriptors. Only the inner option carries an original Java null result.
    pub(crate) fn new_encoder_checked(
        &self,
    ) -> Option<Result<Option<JavaLocalCharsetEncoder>, JavaException>> {
        match &self.0 {
            JavaLocalCharsetWithFactoriesInner::Builtin(value) => {
                java_incremental_charset_profile(*value)
                    .map(|profile| java_builtin_charset_new_encoder(profile).map(Some))
            }
            JavaLocalCharsetWithFactoriesInner::Source(source) => {
                Some(source.charset_new_encoder())
            }
            JavaLocalCharsetWithFactoriesInner::Synchronized(source) => source
                .new_encoder_checked()
                .map(|result| result.map(|value| value.map(JavaLocalCharsetEncoder::from))),
        }
    }

    pub(crate) fn new_decoder_checked(
        &self,
    ) -> Option<Result<Option<JavaLocalCharsetDecoder>, JavaException>> {
        match &self.0 {
            JavaLocalCharsetWithFactoriesInner::Builtin(value) => {
                java_incremental_charset_profile(*value)
                    .map(|profile| java_builtin_charset_new_decoder(profile).map(Some))
            }
            JavaLocalCharsetWithFactoriesInner::Source(source) => {
                Some(source.charset_new_decoder())
            }
            JavaLocalCharsetWithFactoriesInner::Synchronized(source) => source
                .new_decoder_checked()
                .map(|result| result.map(|value| value.map(JavaLocalCharsetDecoder::from))),
        }
    }
}

impl JavaSyncCharsetWithFactories {
    pub fn from_builtin(value: JavaNioCharsetCharset) -> Self {
        Self(JavaSyncCharsetWithFactoriesInner::Builtin(value))
    }

    pub(crate) fn from_source<T: JavaSyncCharsetFactory>(source: T) -> Self {
        Self(JavaSyncCharsetWithFactoriesInner::Source(
            std::sync::Arc::new(source),
        ))
    }

    fn access(&self) -> &dyn JavaCharsetAccess {
        match &self.0 {
            JavaSyncCharsetWithFactoriesInner::Builtin(value) => value,
            JavaSyncCharsetWithFactoriesInner::Source(source) => source.as_ref(),
        }
    }

    pub fn builtin_descriptor(&self) -> Option<JavaNioCharsetCharset> {
        match &self.0 {
            JavaSyncCharsetWithFactoriesInner::Builtin(value) => Some(*value),
            JavaSyncCharsetWithFactoriesInner::Source(_) => None,
        }
    }

    pub fn as_access(&self) -> JavaSyncCharset {
        JavaSyncCharset::from(self.clone())
    }

    pub(crate) fn charset_erased_reference(
        &self,
        builtin: fn(JavaNioCharsetCharset) -> JavaErasedValue,
    ) -> JavaErasedValue {
        match &self.0 {
            JavaSyncCharsetWithFactoriesInner::Builtin(value) => builtin(*value),
            JavaSyncCharsetWithFactoriesInner::Source(source) => {
                source.charset_original_sync_object().local_view()
            }
        }
    }

    pub(crate) fn charset_sync_erased_reference(
        &self,
        builtin: fn(JavaNioCharsetCharset) -> JavaSyncErasedReference,
    ) -> JavaSyncErasedReference {
        match &self.0 {
            JavaSyncCharsetWithFactoriesInner::Builtin(value) => builtin(*value),
            JavaSyncCharsetWithFactoriesInner::Source(source) => {
                source.charset_original_sync_object()
            }
        }
    }

    pub(crate) fn new_encoder_checked(
        &self,
    ) -> Option<Result<Option<JavaSyncCharsetEncoder>, JavaException>> {
        match &self.0 {
            JavaSyncCharsetWithFactoriesInner::Builtin(value) => {
                java_incremental_charset_profile(*value)
                    .map(|profile| java_builtin_charset_new_sync_encoder(profile).map(Some))
            }
            JavaSyncCharsetWithFactoriesInner::Source(source) => Some(source.charset_new_encoder()),
        }
    }

    pub(crate) fn new_decoder_checked(
        &self,
    ) -> Option<Result<Option<JavaSyncCharsetDecoder>, JavaException>> {
        match &self.0 {
            JavaSyncCharsetWithFactoriesInner::Builtin(value) => {
                java_incremental_charset_profile(*value)
                    .map(|profile| java_builtin_charset_new_sync_decoder(profile).map(Some))
            }
            JavaSyncCharsetWithFactoriesInner::Source(source) => Some(source.charset_new_decoder()),
        }
    }
}

impl From<JavaSyncCharsetWithFactories> for JavaLocalCharsetWithFactories {
    fn from(value: JavaSyncCharsetWithFactories) -> Self {
        Self(JavaLocalCharsetWithFactoriesInner::Synchronized(value))
    }
}

impl From<JavaLocalCharsetWithFactories> for JavaLocalCharset {
    fn from(value: JavaLocalCharsetWithFactories) -> Self {
        match value.0 {
            JavaLocalCharsetWithFactoriesInner::Builtin(value) => Self::from_builtin(value),
            JavaLocalCharsetWithFactoriesInner::Source(source) => {
                Self(JavaLocalCharsetInner::Local(source))
            }
            JavaLocalCharsetWithFactoriesInner::Synchronized(source) => Self::from(source),
        }
    }
}

impl From<JavaSyncCharsetWithFactories> for JavaSyncCharset {
    fn from(value: JavaSyncCharsetWithFactories) -> Self {
        match value.0 {
            JavaSyncCharsetWithFactoriesInner::Builtin(value) => Self::from_builtin(value),
            JavaSyncCharsetWithFactoriesInner::Source(source) => {
                Self(JavaSyncCharsetInner::Source(source))
            }
        }
    }
}

impl From<JavaSyncCharsetWithFactories> for JavaLocalCharset {
    fn from(value: JavaSyncCharsetWithFactories) -> Self {
        Self::from(JavaSyncCharset::from(value))
    }
}

java_charset_reference_view!(JavaLocalCharsetWithFactories);
java_charset_reference_view!(JavaSyncCharsetWithFactories);

// No Default, SOURCE-name lookup, local-to-sync promotion, factory fallback,
// JavaObjectEquals or JavaMapKey implementation is granted by this foundation.
// Complete Object membership and checked emitted SOURCE adapters are separate.
