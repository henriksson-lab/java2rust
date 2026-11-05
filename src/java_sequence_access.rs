// Checked Java CharSequence capability. Source operations may throw or return
// null; this interface deliberately does not require infallible text snapshots.
pub trait JavaSequenceAccess: JavaReferenceIdentity + 'static {
    type Slice: JavaSequenceAccess;
    fn java_sequence_length_result(&self) -> Result<i32, JavaException>;
    fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException>;
    fn java_sequence_sub_sequence_result(
        &self,
        start: i32,
        end: i32,
    ) -> Result<Option<Self::Slice>, JavaException>;
    fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException>;
    fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any>;
    /// Compiler-owned Object origin, including lazy interface capabilities.
    /// This hook must not invoke Java code. External providers may omit it.
    fn java_sequence_erased_reference(&self) -> Option<Box<dyn std::any::Any>> { None }
}

// A source owner's allocation layout and its erased sequence view are distinct.
// In particular Arc<Mutex<Owner<T>>> may be used locally with non-Send T. Each
// view supplies slices in its own capability domain, retaining source handles.
pub trait JavaSequenceProvider<C: JavaSequenceAccess>: JavaReferenceIdentity + 'static {
    fn java_provider_length_result(&self) -> Result<i32, JavaException>;
    fn java_provider_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException>;
    fn java_provider_sub_sequence_result(
        &self,
        start: i32,
        end: i32,
    ) -> Result<Option<C>, JavaException>;
    fn java_provider_text_result(&self) -> Result<Option<JavaString>, JavaException>;
    fn java_provider_original_reference(&self) -> Box<dyn std::any::Any>;
    fn java_provider_erased_reference(&self) -> Option<Box<dyn std::any::Any>> { None }
}

struct JavaSequenceProviderAdapter<T, C> {
    source: T,
    view: std::marker::PhantomData<fn() -> C>,
}
impl<T: JavaReferenceIdentity, C> JavaReferenceIdentity for JavaSequenceProviderAdapter<T, C> {
    fn java_reference_identity(&self) -> *const () {
        self.source.java_reference_identity()
    }
}
impl<T, C> JavaSequenceAccess for JavaSequenceProviderAdapter<T, C>
where
    T: JavaSequenceProvider<C>,
    C: JavaSequenceAccess,
{
    type Slice = C;
    fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
        self.source.java_provider_length_result()
    }
    fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        self.source.java_provider_char_at_result(index)
    }
    fn java_sequence_sub_sequence_result(
        &self,
        start: i32,
        end: i32,
    ) -> Result<Option<C>, JavaException> {
        self.source.java_provider_sub_sequence_result(start, end)
    }
    fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
        self.source.java_provider_text_result()
    }
    fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> {
        self.source.java_provider_original_reference()
    }
    fn java_sequence_erased_reference(&self) -> Option<Box<dyn std::any::Any>> {
        self.source.java_provider_erased_reference()
    }
}

// The existing CharSequence is a native-only value. Keep its infallible native
// views separate from source-capable carriers, which only expose checked calls.
impl JavaSequenceAccess for CharSequence {
    type Slice = CharSequence;
    fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
        Ok(self.length())
    }
    fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        self.char_at_result(index)
    }
    fn java_sequence_sub_sequence_result(
        &self,
        start: i32,
        end: i32,
    ) -> Result<Option<Self::Slice>, JavaException> {
        self.sub_sequence_result(start, end).map(Some)
    }
    fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
        Ok(Some(self.to_string()))
    }
    fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> {
        if let Some(value) = self.as_string_builder() {
            Box::new(value.clone())
        } else if let Some(value) = self.as_string_buffer() {
            Box::new(value.clone())
        } else if let Some(value) = self.as_char_buffer() {
            Box::new(value.clone())
        } else {
            Box::new(self.as_string().expect("native sequence variant").clone())
        }
    }
}

#[derive(Clone)]
pub enum JavaSequenceCarrier<S> {
    Native(CharSequence),
    Source(S),
}
pub type JavaLocalCharSequence = JavaSequenceCarrier<JavaLocalSequenceSource>;
pub type JavaSyncCharSequence = JavaSequenceCarrier<JavaSyncSequenceSource>;

#[derive(Clone)]
pub struct JavaLocalSequenceSource(
    std::rc::Rc<dyn JavaSequenceAccess<Slice = JavaLocalCharSequence>>,
);
#[derive(Clone)]
pub struct JavaSyncSequenceSource(
    std::sync::Arc<dyn JavaSequenceAccess<Slice = JavaSyncCharSequence> + ::std::marker::Send + ::std::marker::Sync>,
);

macro_rules! java_sequence_source_dispatch {
    ($provider:ty, $slice:ty) => {
        impl JavaReferenceIdentity for $provider {
            fn java_reference_identity(&self) -> *const () {
                self.0.as_ref().java_reference_identity()
            }
        }
        impl JavaSequenceAccess for $provider {
            type Slice = $slice;
            fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
                self.0.java_sequence_length_result()
            }
            fn java_sequence_char_at_result(
                &self,
                index: i32,
            ) -> Result<JavaCodeUnit, JavaException> {
                self.0.java_sequence_char_at_result(index)
            }
            fn java_sequence_sub_sequence_result(
                &self,
                start: i32,
                end: i32,
            ) -> Result<Option<Self::Slice>, JavaException> {
                self.0.java_sequence_sub_sequence_result(start, end)
            }
            fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
                self.0.java_sequence_text_result()
            }
            fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> {
                self.0.java_sequence_original_reference()
            }
            fn java_sequence_erased_reference(&self) -> Option<Box<dyn std::any::Any>> {
                self.0.java_sequence_erased_reference()
            }
        }
    };
}
java_sequence_source_dispatch!(JavaLocalSequenceSource, JavaLocalCharSequence);
java_sequence_source_dispatch!(JavaSyncSequenceSource, JavaSyncCharSequence);

impl JavaLocalCharSequence {
    pub fn from_provider<T: JavaSequenceProvider<Self>>(source: T) -> Self {
        Self::from_source(JavaSequenceProviderAdapter::<T, Self> {
            source,
            view: std::marker::PhantomData,
        })
    }
    pub fn from_source<T: JavaSequenceAccess<Slice = Self>>(source: T) -> Self {
        Self::Source(JavaLocalSequenceSource(std::rc::Rc::new(source)))
    }
}
impl JavaSyncCharSequence {
    pub fn from_synchronized_provider<T: JavaSequenceProvider<Self> + ::std::marker::Send + ::std::marker::Sync>(
        source: T,
    ) -> Self {
        Self::from_synchronized_source(JavaSequenceProviderAdapter::<T, Self> {
            source,
            view: std::marker::PhantomData,
        })
    }
    pub fn from_synchronized_source<T: JavaSequenceAccess<Slice = Self> + ::std::marker::Send + ::std::marker::Sync>(
        source: T,
    ) -> Self {
        Self::Source(JavaSyncSequenceSource(std::sync::Arc::new(source)))
    }
}
impl<S> JavaSequenceCarrier<S> {
    pub fn from_native<T: Into<CharSequence>>(value: T) -> Self {
        Self::Native(value.into())
    }
    pub fn as_string(&self) -> Option<&JavaString> {
        match self { Self::Native(value) => value.as_string(), Self::Source(_) => None }
    }
    pub fn as_string_builder(&self) -> Option<&StringBuilder> {
        match self { Self::Native(value) => value.as_string_builder(), Self::Source(_) => None }
    }
    pub fn as_string_buffer(&self) -> Option<&StringBuffer> {
        match self { Self::Native(value) => value.as_string_buffer(), Self::Source(_) => None }
    }
    pub fn as_char_buffer(&self) -> Option<&CharBuffer> {
        match self { Self::Native(value) => value.as_char_buffer(), Self::Source(_) => None }
    }
    pub fn is_string(&self) -> bool { self.as_string().is_some() }
    pub fn is_string_builder(&self) -> bool { self.as_string_builder().is_some() }
    pub fn is_string_buffer(&self) -> bool { self.as_string_buffer().is_some() }
    pub fn is_char_buffer(&self) -> bool { self.as_char_buffer().is_some() }
}
impl<S> From<CharSequence> for JavaSequenceCarrier<S> {
    fn from(value: CharSequence) -> Self {
        Self::Native(value)
    }
}

macro_rules! java_native_sequence_into_carrier {
    ($($native:ty),*) => {$(
        impl<S> From<$native> for JavaSequenceCarrier<S> {
            fn from(value: $native) -> Self { Self::from_native(value) }
        }
    )*};
}
java_native_sequence_into_carrier!(JavaString, StringBuilder, StringBuffer, CharBuffer);

// Erasing a synchronized capability into a local slot keeps the original Arc.
// It never rebuilds the source payload, and no inverse Rc-to-Arc conversion is
// offered. Slice results undergo the same one-way capability erasure.
#[derive(Clone)]
struct JavaSyncSequenceAsLocal(JavaSyncCharSequence);
impl JavaReferenceIdentity for JavaSyncSequenceAsLocal {
    fn java_reference_identity(&self) -> *const () {
        self.0.java_reference_identity()
    }
}
impl JavaSequenceAccess for JavaSyncSequenceAsLocal {
    type Slice = JavaLocalCharSequence;
    fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
        self.0.java_sequence_length_result()
    }
    fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        self.0.java_sequence_char_at_result(index)
    }
    fn java_sequence_sub_sequence_result(
        &self,
        start: i32,
        end: i32,
    ) -> Result<Option<Self::Slice>, JavaException> {
        self.0
            .java_sequence_sub_sequence_result(start, end)
            .map(|value| value.map(Into::into))
    }
    fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
        self.0.java_sequence_text_result()
    }
    fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> {
        self.0.java_sequence_original_reference()
    }
    fn java_sequence_erased_reference(&self) -> Option<Box<dyn std::any::Any>> {
        self.0.java_sequence_erased_reference()
    }
}
impl From<JavaSyncCharSequence> for JavaLocalCharSequence {
    fn from(value: JavaSyncCharSequence) -> Self {
        match value {
            JavaSequenceCarrier::Native(value) => Self::Native(value),
            source @ JavaSequenceCarrier::Source(_) => {
                Self::from_source(JavaSyncSequenceAsLocal(source))
            }
        }
    }
}
impl<S> Default for JavaSequenceCarrier<S> {
    fn default() -> Self {
        Self::Native(CharSequence::default())
    }
}
impl<S: JavaReferenceIdentity> JavaReferenceIdentity for JavaSequenceCarrier<S> {
    fn java_reference_identity(&self) -> *const () {
        match self {
            Self::Native(value) => value.java_reference_identity(),
            Self::Source(value) => value.java_reference_identity(),
        }
    }
}
impl<S: JavaReferenceIdentity> std::fmt::Debug for JavaSequenceCarrier<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("CharSequence")
            .field(&self.java_reference_identity())
            .finish()
    }
}
impl<S> JavaSequenceAccess for JavaSequenceCarrier<S>
where
    S: JavaSequenceAccess<Slice = Self>,
{
    type Slice = Self;
    fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
        match self {
            Self::Native(value) => value.java_sequence_length_result(),
            Self::Source(value) => value.java_sequence_length_result(),
        }
    }
    fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        match self {
            Self::Native(value) => value.java_sequence_char_at_result(index),
            Self::Source(value) => value.java_sequence_char_at_result(index),
        }
    }
    fn java_sequence_sub_sequence_result(
        &self,
        start: i32,
        end: i32,
    ) -> Result<Option<Self::Slice>, JavaException> {
        match self {
            Self::Native(value) => value
                .java_sequence_sub_sequence_result(start, end)
                .map(|value| value.map(Self::Native)),
            Self::Source(value) => value.java_sequence_sub_sequence_result(start, end),
        }
    }
    fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
        match self {
            Self::Native(value) => value.java_sequence_text_result(),
            Self::Source(value) => value.java_sequence_text_result(),
        }
    }
    fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> {
        match self {
            Self::Native(value) => value.java_sequence_original_reference(),
            Self::Source(value) => value.java_sequence_original_reference(),
        }
    }
    fn java_sequence_erased_reference(&self) -> Option<Box<dyn std::any::Any>> {
        match self {
            Self::Native(value) => value.java_sequence_erased_reference(),
            Self::Source(value) => value.java_sequence_erased_reference(),
        }
    }
}

fn java_sequence_region_length<I: JavaSequenceAccess>(input: &I) -> Result<usize, JavaException> {
    input
        .java_sequence_length_result()
        .map(|length| length as usize)
}
fn java_sequence_append_range<I: JavaSequenceAccess>(
    input: &I,
    output: &mut Vec<u16>,
    start: usize,
    end: usize,
) -> Result<(), JavaException> {
    for index in start..end {
        output.push(input.java_sequence_char_at_result(index as i32)?.as_u16());
    }
    Ok(())
}
fn java_sequence_capture_text<I: JavaSequenceAccess>(
    input: &I,
    start: usize,
    end: usize,
) -> Result<Option<JavaString>, JavaException> {
    let slice = input.java_sequence_sub_sequence_result(start as i32, end as i32)?
        .ok_or_else(|| JavaException::new("NullPointerException", "Cannot invoke \"java.lang.CharSequence.toString()\" because the return value of \"java.util.regex.Matcher.getSubSequence(int, int)\" is null"))?;
    slice.java_sequence_text_result()
}
