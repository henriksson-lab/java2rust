pub(crate) struct JavaCharsetDecoderBase<C> {
    origin: std::sync::Mutex<Option<C>>,
    driver: JavaCharsetDecoderDriver,
}

pub(crate) struct JavaCharsetDecoderDriver {
    state: std::sync::Mutex<JavaCharsetDecoderState>,
}

struct JavaCharsetDecoderState {
    lifecycle: JavaCoderState,
    average: f32,
    maximum: f32,
    malformed: Option<JavaCodingErrorAction>,
    unmappable: Option<JavaCodingErrorAction>,
    replacement: Option<JavaString>,
}

// The handle can outlive a SOURCE payload loan or a throwing super call.
#[derive(Clone)]
pub(crate) struct JavaLocalCharsetDecoderBase(
    std::rc::Rc<JavaCharsetDecoderBase<JavaLocalCharset>>,
);
#[derive(Clone)]
pub(crate) struct JavaSyncCharsetDecoderBase(
    std::sync::Arc<JavaCharsetDecoderBase<JavaSyncCharset>>,
);
impl JavaLocalCharsetDecoderBase {
    pub(crate) fn reserve() -> Self {
        Self(std::rc::Rc::new(
            <JavaCharsetDecoderBase<JavaLocalCharset>>::reserved(),
        ))
    }
}

impl std::ops::Deref for JavaLocalCharsetDecoderBase {
    type Target = JavaCharsetDecoderBase<JavaLocalCharset>;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}
impl JavaSyncCharsetDecoderBase {
    pub(crate) fn reserve() -> Self {
        Self(std::sync::Arc::new(
            <JavaCharsetDecoderBase<JavaSyncCharset>>::reserved(),
        ))
    }
}

impl std::ops::Deref for JavaSyncCharsetDecoderBase {
    type Target = JavaCharsetDecoderBase<JavaSyncCharset>;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}

impl<C: Clone> JavaCharsetDecoderBase<C> {
    fn reserved() -> Self {
        Self {
            origin: std::sync::Mutex::new(None),
            driver: JavaCharsetDecoderDriver {
                state: std::sync::Mutex::new(JavaCharsetDecoderState {
                    lifecycle: JavaCoderState::Reset,
                    average: 0.0,
                    maximum: 0.0,
                    malformed: None,
                    unmappable: None,
                    replacement: None,
                }),
            },
        }
    }

    pub(crate) fn initialize_super(
        &self,
        origin: Option<C>,
        average: f32,
        maximum: f32,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<(), JavaException> {
        let replacement = JavaString::intern_literal("\u{fffd}");
        {
            let mut state = self.state.lock().expect("decoder state");
            state.lifecycle = JavaCoderState::Reset;
            state.malformed = Some(JavaCodingErrorAction::REPORT);
            state.unmappable = Some(JavaCodingErrorAction::REPORT);
        }
        *self.origin.lock().expect("decoder origin") = origin;
        java_coder_validate_ratios(average, maximum, "averageCharsPerByte", "maxCharsPerByte")?;
        {
            let mut state = self.state.lock().expect("decoder state");
            state.replacement = Some(replacement.clone());
            state.average = average;
            state.maximum = maximum;
        }
        self.replace_with(Some(replacement), callbacks)
    }

    pub(crate) fn charset(&self) -> Option<C> {
        self.origin.lock().expect("decoder origin").clone()
    }
}

impl<C> std::ops::Deref for JavaCharsetDecoderBase<C> {
    type Target = JavaCharsetDecoderDriver;

    fn deref(&self) -> &Self::Target {
        &self.driver
    }
}

impl JavaCharsetDecoderDriver {
    pub(crate) fn average_chars_per_byte(&self) -> f32 {
        self.state.lock().expect("decoder state").average
    }
    pub(crate) fn max_chars_per_byte(&self) -> f32 {
        self.state.lock().expect("decoder state").maximum
    }
    pub(crate) fn replacement(&self) -> Option<JavaString> {
        self.state
            .lock()
            .expect("decoder state")
            .replacement
            .clone()
    }
    pub(crate) fn malformed_input_action(&self) -> Option<JavaCodingErrorAction> {
        self.state.lock().expect("decoder state").malformed
    }
    pub(crate) fn unmappable_character_action(&self) -> Option<JavaCodingErrorAction> {
        self.state.lock().expect("decoder state").unmappable
    }
    pub(crate) fn on_malformed_input(
        &self,
        action: Option<JavaCodingErrorAction>,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<(), JavaException> {
        let action = java_coder_action(action)?;
        self.state.lock().expect("decoder state").malformed = Some(action);
        callbacks.impl_on_malformed_input(action)
    }
    pub(crate) fn on_unmappable_character(
        &self,
        action: Option<JavaCodingErrorAction>,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<(), JavaException> {
        let action = java_coder_action(action)?;
        self.state.lock().expect("decoder state").unmappable = Some(action);
        callbacks.impl_on_unmappable_character(action)
    }
    pub(crate) fn replace_with(
        &self,
        replacement: Option<JavaString>,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<(), JavaException> {
        let replacement = replacement.ok_or_else(|| {
            java_coder_argument_error("java.lang.IllegalArgumentException", "Null replacement")
        })?;
        java_coder_replacement_length(
            JavaTextView::java_text_view(&replacement).units().len(),
            self.max_chars_per_byte(),
        )?;
        self.state.lock().expect("decoder state").replacement = Some(replacement.clone());
        callbacks.impl_replace_with(replacement)
    }
    pub(crate) fn decode(
        &self,
        input: Option<&JavaNioByteBuffer>,
        output: Option<&CharBuffer>,
        end: bool,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<JavaCoderResult, JavaException> {
        self.state
            .lock()
            .expect("decoder state")
            .lifecycle
            .enter(end)?;
        loop {
            let mut result = callbacks.decode_loop(input, output).map_err(java_coder_loop_error)?
                .ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.charset.CoderResult.isOverflow()\" because \"cr\" is null"))?;
            if result.is_overflow() {
                return Ok(result);
            }
            if result.is_underflow() {
                if !end {
                    return Ok(result);
                }
                let remaining = input.ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.ByteBuffer.hasRemaining()\" because \"in\" is null"))?.remaining();
                if remaining == 0 {
                    return Ok(result);
                }
                result = java_coder_malformed(remaining);
            }
            let (action, replacement) = {
                let state = self.state.lock().expect("decoder state");
                (
                    if result.is_malformed() {
                        state.malformed
                    } else {
                        state.unmappable
                    },
                    state.replacement.clone(),
                )
            };
            if action == Some(JavaCodingErrorAction::REPORT) {
                return Ok(result);
            }
            if action == Some(JavaCodingErrorAction::REPLACE) {
                let output = output.ok_or_else(|| {
                    java_coder_null(
                        "Cannot invoke \"java.nio.CharBuffer.remaining()\" because \"out\" is null",
                    )
                })?;
                let remaining = output.remaining();
                let replacement = replacement.ok_or_else(|| {
                    java_coder_null(
                        "Cannot invoke \"String.length()\" because \"this.replacement\" is null",
                    )
                })?;
                let units = JavaTextView::java_text_view(&replacement);
                if remaining < units.units().len() as i32 {
                    return Ok(JavaCoderResult::OVERFLOW);
                }
                for unit in units.units() {
                    output.put_char(JavaCodeUnit(*unit))?;
                }
            }
            if action == Some(JavaCodingErrorAction::IGNORE)
                || action == Some(JavaCodingErrorAction::REPLACE)
            {
                let input = input.ok_or_else(|| {
                    java_coder_null(
                        "Cannot invoke \"java.nio.ByteBuffer.position()\" because \"in\" is null",
                    )
                })?;
                input.set_position(input.position().wrapping_add(result.length()?))?;
            }
        }
    }
    pub(crate) fn flush(
        &self,
        output: Option<&CharBuffer>,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<JavaCoderResult, JavaException> {
        let state = self.state.lock().expect("decoder state").lifecycle;
        if state == JavaCoderState::Flushed {
            return Ok(JavaCoderResult::UNDERFLOW);
        }
        if state != JavaCoderState::End {
            return Err(java_coder_state_error(state, JavaCoderState::Flushed));
        }
        let result = callbacks.impl_flush(output)?.ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.charset.CoderResult.isUnderflow()\" because \"cr\" is null"))?;
        if result.is_underflow() {
            self.state.lock().expect("decoder state").lifecycle = JavaCoderState::Flushed;
        }
        Ok(result)
    }
    pub(crate) fn reset(
        &self,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<(), JavaException> {
        callbacks.impl_reset()?;
        self.state.lock().expect("decoder state").lifecycle = JavaCoderState::Reset;
        Ok(())
    }
    pub(crate) fn decode_buffer(
        &self,
        input: Option<&JavaNioByteBuffer>,
        callbacks: &dyn JavaCharsetDecoderCallbacks,
    ) -> Result<CharBuffer, JavaException> {
        let input = input.ok_or_else(|| {
            java_coder_null(
                "Cannot invoke \"java.nio.ByteBuffer.remaining()\" because \"in\" is null",
            )
        })?;
        let mut capacity = (input.remaining() as f32 * self.average_chars_per_byte()) as i32;
        let mut output = CharBuffer::allocate(capacity)?;
        if capacity == 0 && !input.has_remaining() {
            return Ok(output);
        }
        self.reset(callbacks)?;
        loop {
            let result = if input.has_remaining() {
                self.decode(Some(input), Some(&output), true, callbacks)?
            } else {
                JavaCoderResult::UNDERFLOW
            };
            let result = if result.is_underflow() {
                self.flush(Some(&output), callbacks)?
            } else {
                result
            };
            if result.is_underflow() {
                output.flip();
                return Ok(output);
            }
            if result.is_overflow() {
                capacity = capacity.wrapping_mul(2).wrapping_add(1);
                let next = CharBuffer::allocate(capacity)?;
                output.flip();
                while output.has_remaining() {
                    next.put_char(output.get()?)?;
                }
                output = next;
            } else {
                result.throw_exception()?;
            }
        }
    }
}
struct JavaCharsetDecoderObject {
    profile: JavaBuiltinCoderProfile,
    base: JavaCharsetDecoderBase<JavaSyncCharset>,
    kernel: std::sync::Mutex<JavaBuiltinDecoderKernel>,
}
trait JavaCharsetDecoderSourceOwner: JavaCharsetDecoderCallbacks + JavaReferenceIdentity {
    fn original_reference(&self) -> &dyn std::any::Any;
}
impl<H: JavaCharsetDecoderCallbacks + JavaReferenceIdentity + 'static> JavaCharsetDecoderSourceOwner
    for H
{
    fn original_reference(&self) -> &dyn std::any::Any {
        self
    }
}

#[derive(Clone)]
enum JavaLocalCharsetDecoderInner {
    Synchronized(JavaSyncCharsetDecoder),
    Source(
        JavaSourceCoder<
            std::rc::Rc<dyn JavaCharsetDecoderSourceOwner>,
            JavaLocalCharsetDecoderBase,
        >,
        JavaWeakLocalCharsetDecoder,
    ),
}
#[derive(Clone)]
enum JavaSyncCharsetDecoderInner {
    Builtin(std::sync::Arc<JavaCharsetDecoderObject>),
    Source(
        JavaSourceCoder<
            std::sync::Arc<
                dyn JavaCharsetDecoderSourceOwner + ::std::marker::Send + ::std::marker::Sync,
            >,
            JavaSyncCharsetDecoderBase,
        >,
        JavaWeakSyncCharsetDecoder,
    ),
}

#[derive(Clone)]
pub struct JavaLocalCharsetDecoder(JavaLocalCharsetDecoderInner);
#[derive(Clone)]
pub struct JavaSyncCharsetDecoder(JavaSyncCharsetDecoderInner);

#[derive(Clone)]
pub(crate) struct JavaWeakLocalCharsetDecoder(JavaWeakLocalCharsetDecoderInner);
#[derive(Clone)]
enum JavaWeakLocalCharsetDecoderInner {
    Synchronized(JavaWeakSyncCharsetDecoder),
    Source(std::rc::Rc<dyn Fn() -> Option<JavaLocalCharsetDecoder>>),
}
#[derive(Clone)]
pub(crate) struct JavaWeakSyncCharsetDecoder(JavaWeakSyncCharsetDecoderInner);
#[derive(Clone)]
enum JavaWeakSyncCharsetDecoderInner {
    Builtin(std::sync::Weak<JavaCharsetDecoderObject>),
    Source(
        std::sync::Arc<
            dyn Fn() -> Option<JavaSyncCharsetDecoder> + ::std::marker::Send + ::std::marker::Sync,
        >,
    ),
}

impl JavaWeakLocalCharsetDecoder {
    pub(crate) fn upgrade(&self) -> Option<JavaLocalCharsetDecoder> {
        match &self.0 {
            JavaWeakLocalCharsetDecoderInner::Synchronized(decoder) => {
                decoder.upgrade().map(Into::into)
            }
            JavaWeakLocalCharsetDecoderInner::Source(upgrade) => upgrade(),
        }
    }
}

impl JavaWeakSyncCharsetDecoder {
    pub(crate) fn upgrade(&self) -> Option<JavaSyncCharsetDecoder> {
        match &self.0 {
            JavaWeakSyncCharsetDecoderInner::Builtin(decoder) => decoder
                .upgrade()
                .map(JavaSyncCharsetDecoderInner::Builtin)
                .map(JavaSyncCharsetDecoder),
            JavaWeakSyncCharsetDecoderInner::Source(upgrade) => upgrade(),
        }
    }
}

impl From<JavaSyncCharsetDecoder> for JavaLocalCharsetDecoder {
    fn from(value: JavaSyncCharsetDecoder) -> Self {
        Self(JavaLocalCharsetDecoderInner::Synchronized(value))
    }
}

impl JavaLocalCharsetDecoder {
    pub(crate) fn from_source<T: 'static>(
        owner: std::rc::Rc<std::cell::RefCell<T>>,
        base: JavaLocalCharsetDecoderBase,
        class: JavaSourceCoderClass,
    ) -> Self
    where
        std::rc::Rc<std::cell::RefCell<T>>: JavaCharsetDecoderCallbacks,
    {
        let weak_owner = std::rc::Rc::downgrade(&owner);
        let weak_base = std::rc::Rc::downgrade(&base.0);
        // The lifetime of the Java object is governed by its actual header.
        // An erased operation view can disappear while a SOURCE alias lives.
        let weak = JavaWeakLocalCharsetDecoder(JavaWeakLocalCharsetDecoderInner::Source(
            std::rc::Rc::new(move || {
                Some(Self::from_source(
                    weak_owner.upgrade()?,
                    JavaLocalCharsetDecoderBase(
                        weak_base
                            .upgrade()
                            .expect("live SOURCE decoder retains its base"),
                    ),
                    class,
                ))
            }),
        ));
        Self(JavaLocalCharsetDecoderInner::Source(
            JavaSourceCoder {
                owner: std::rc::Rc::new(owner),
                base,
                class,
            },
            weak,
        ))
    }

    pub(crate) fn downgrade(&self) -> JavaWeakLocalCharsetDecoder {
        match &self.0 {
            JavaLocalCharsetDecoderInner::Synchronized(value) => JavaWeakLocalCharsetDecoder(
                JavaWeakLocalCharsetDecoderInner::Synchronized(value.downgrade()),
            ),
            JavaLocalCharsetDecoderInner::Source(_, weak) => weak.clone(),
        }
    }

    pub fn charset(&self) -> Option<JavaLocalCharset> {
        match &self.0 {
            JavaLocalCharsetDecoderInner::Synchronized(value) => value.charset().map(Into::into),
            JavaLocalCharsetDecoderInner::Source(source, _) => source.base.charset(),
        }
    }

    fn driver(&self) -> (&JavaCharsetDecoderDriver, &dyn JavaCharsetDecoderCallbacks) {
        match &self.0 {
            JavaLocalCharsetDecoderInner::Synchronized(value) => value.driver(),
            JavaLocalCharsetDecoderInner::Source(source, _) => {
                (&source.base, source.owner.as_ref())
            }
        }
    }

    fn builtin(&self) -> Option<&std::sync::Arc<JavaCharsetDecoderObject>> {
        match &self.0 {
            JavaLocalCharsetDecoderInner::Synchronized(value) => value.builtin(),
            JavaLocalCharsetDecoderInner::Source(_, _) => None,
        }
    }

    fn source_class(&self) -> Option<JavaSourceCoderClass> {
        match &self.0 {
            JavaLocalCharsetDecoderInner::Synchronized(value) => value.source_class(),
            JavaLocalCharsetDecoderInner::Source(source, _) => Some(source.class),
        }
    }

    pub(crate) fn source_original_reference_borrow(&self) -> Option<&dyn std::any::Any> {
        match &self.0 {
            JavaLocalCharsetDecoderInner::Synchronized(value) => {
                value.source_original_reference_borrow()
            }
            JavaLocalCharsetDecoderInner::Source(source, _) => {
                Some(source.owner.original_reference())
            }
        }
    }
}

impl JavaSyncCharsetDecoder {
    pub(crate) fn from_source<T: Send + 'static>(
        owner: std::sync::Arc<std::sync::Mutex<T>>,
        base: JavaSyncCharsetDecoderBase,
        class: JavaSourceCoderClass,
    ) -> Self
    where
        std::sync::Arc<std::sync::Mutex<T>>: JavaCharsetDecoderCallbacks,
    {
        let weak_owner = std::sync::Arc::downgrade(&owner);
        let weak_base = std::sync::Arc::downgrade(&base.0);
        let weak = JavaWeakSyncCharsetDecoder(JavaWeakSyncCharsetDecoderInner::Source(
            std::sync::Arc::new(move || {
                Some(Self::from_source(
                    weak_owner.upgrade()?,
                    JavaSyncCharsetDecoderBase(
                        weak_base
                            .upgrade()
                            .expect("live SOURCE decoder retains its base"),
                    ),
                    class,
                ))
            }),
        ));
        Self(JavaSyncCharsetDecoderInner::Source(
            JavaSourceCoder {
                owner: std::sync::Arc::new(owner),
                base,
                class,
            },
            weak,
        ))
    }

    pub(crate) fn downgrade(&self) -> JavaWeakSyncCharsetDecoder {
        match &self.0 {
            JavaSyncCharsetDecoderInner::Builtin(value) => JavaWeakSyncCharsetDecoder(
                JavaWeakSyncCharsetDecoderInner::Builtin(std::sync::Arc::downgrade(value)),
            ),
            JavaSyncCharsetDecoderInner::Source(_, weak) => weak.clone(),
        }
    }

    pub fn charset(&self) -> Option<JavaSyncCharset> {
        match &self.0 {
            JavaSyncCharsetDecoderInner::Builtin(value) => value.base.charset(),
            JavaSyncCharsetDecoderInner::Source(source, _) => source.base.charset(),
        }
    }

    fn driver(&self) -> (&JavaCharsetDecoderDriver, &dyn JavaCharsetDecoderCallbacks) {
        match &self.0 {
            JavaSyncCharsetDecoderInner::Builtin(value) => (&value.base, value.as_ref()),
            JavaSyncCharsetDecoderInner::Source(source, _) => (&source.base, source.owner.as_ref()),
        }
    }

    fn builtin(&self) -> Option<&std::sync::Arc<JavaCharsetDecoderObject>> {
        match &self.0 {
            JavaSyncCharsetDecoderInner::Builtin(value) => Some(value),
            JavaSyncCharsetDecoderInner::Source(_, _) => None,
        }
    }

    fn source_class(&self) -> Option<JavaSourceCoderClass> {
        match &self.0 {
            JavaSyncCharsetDecoderInner::Builtin(_) => None,
            JavaSyncCharsetDecoderInner::Source(source, _) => Some(source.class),
        }
    }

    pub(crate) fn source_original_reference_borrow(&self) -> Option<&dyn std::any::Any> {
        match &self.0 {
            JavaSyncCharsetDecoderInner::Builtin(_) => None,
            JavaSyncCharsetDecoderInner::Source(source, _) => {
                Some(source.owner.original_reference())
            }
        }
    }
}

impl JavaReferenceIdentity for JavaLocalCharsetDecoder {
    fn java_reference_identity(&self) -> *const () {
        match &self.0 {
            JavaLocalCharsetDecoderInner::Synchronized(value) => value.java_reference_identity(),
            JavaLocalCharsetDecoderInner::Source(source, _) => {
                source.owner.as_ref().java_reference_identity()
            }
        }
    }
}
impl JavaReferenceIdentity for JavaSyncCharsetDecoder {
    fn java_reference_identity(&self) -> *const () {
        match &self.0 {
            JavaSyncCharsetDecoderInner::Builtin(value) => std::sync::Arc::as_ptr(value).cast(),
            JavaSyncCharsetDecoderInner::Source(source, _) => {
                source.owner.as_ref().java_reference_identity()
            }
        }
    }
}

impl JavaCharsetDecoderObject {
    fn new(profile: JavaBuiltinCoderProfile) -> Self {
        Self {
            profile,
            base: JavaCharsetDecoderBase {
                origin: std::sync::Mutex::new(Some(JavaSyncCharset::from_builtin(
                    profile.descriptor(),
                ))),
                driver: JavaCharsetDecoderDriver {
                    state: std::sync::Mutex::new(JavaCharsetDecoderState {
                        lifecycle: JavaCoderState::Reset,
                        average: if profile.is_utf16() { 0.5 } else { 1.0 },
                        maximum: 1.0,
                        malformed: Some(JavaCodingErrorAction::REPORT),
                        unmappable: Some(JavaCodingErrorAction::REPORT),
                        replacement: Some(JavaString::intern_literal("\u{fffd}")),
                    }),
                },
            },
            kernel: std::sync::Mutex::new(JavaBuiltinDecoderKernel::new(profile)),
        }
    }
}
impl JavaCharsetDecoderCallbacks for JavaCharsetDecoderObject {
    fn decode_loop(
        &self,
        input: Option<&JavaNioByteBuffer>,
        output: Option<&CharBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException> {
        java_builtin_decode_loop(
            self.profile,
            &mut self.kernel.lock().expect("decoder kernel"),
            input,
            output,
        )
        .map(Some)
    }
    fn impl_flush(&self, _: Option<&CharBuffer>) -> Result<Option<JavaCoderResult>, JavaException> {
        Ok(Some(JavaCoderResult::UNDERFLOW))
    }
    fn impl_reset(&self) -> Result<(), JavaException> {
        *self.kernel.lock().expect("decoder kernel") = JavaBuiltinDecoderKernel::new(self.profile);
        Ok(())
    }
    fn impl_replace_with(&self, _: JavaString) -> Result<(), JavaException> {
        Ok(())
    }
    fn impl_on_malformed_input(&self, _: JavaCodingErrorAction) -> Result<(), JavaException> {
        Ok(())
    }
    fn impl_on_unmappable_character(&self, _: JavaCodingErrorAction) -> Result<(), JavaException> {
        Ok(())
    }
}
macro_rules! java_charset_decoder_view {
    ($view:ident, $charset:ty) => {
        impl $view {
            pub fn average_chars_per_byte(&self) -> f32 {
                self.driver().0.average_chars_per_byte()
            }
            pub fn max_chars_per_byte(&self) -> f32 {
                self.driver().0.max_chars_per_byte()
            }
            pub fn replacement(&self) -> Option<JavaString> {
                self.driver().0.replacement()
            }
            pub fn replace_with(&self, value: Option<JavaString>) -> Result<Self, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.replace_with(value, callbacks)?;
                Ok(self.clone())
            }
            pub fn malformed_input_action(
                &self,
            ) -> Result<Option<JavaCodingErrorAction>, JavaException> {
                Ok(self.driver().0.malformed_input_action())
            }
            pub fn unmappable_character_action(
                &self,
            ) -> Result<Option<JavaCodingErrorAction>, JavaException> {
                Ok(self.driver().0.unmappable_character_action())
            }
            pub fn on_malformed_input(
                &self,
                action: Option<JavaCodingErrorAction>,
            ) -> Result<Self, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.on_malformed_input(action, callbacks)?;
                Ok(self.clone())
            }
            pub fn on_unmappable_character(
                &self,
                action: Option<JavaCodingErrorAction>,
            ) -> Result<Self, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.on_unmappable_character(action, callbacks)?;
                Ok(self.clone())
            }
            pub fn reset(&self) -> Result<Self, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.reset(callbacks)?;
                Ok(self.clone())
            }
            pub fn decode(
                &self,
                input: Option<&JavaNioByteBuffer>,
                output: Option<&CharBuffer>,
                end: bool,
            ) -> Result<JavaCoderResult, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.decode(input, output, end, callbacks)
            }
            pub fn flush(
                &self,
                output: Option<&CharBuffer>,
            ) -> Result<JavaCoderResult, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.flush(output, callbacks)
            }
            pub fn decode_buffer(
                &self,
                input: Option<&JavaNioByteBuffer>,
            ) -> Result<CharBuffer, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.decode_buffer(input, callbacks)
            }
            pub fn is_auto_detecting(&self) -> Result<bool, JavaException> {
                Ok(false)
            }
            pub fn is_charset_detected(&self) -> Result<bool, JavaException> {
                Err(JavaException::from_constructor(
                    "java.lang.UnsupportedOperationException",
                    None,
                    None,
                ))
            }
            pub fn detected_charset(&self) -> Result<Option<$charset>, JavaException> {
                Err(JavaException::from_constructor(
                    "java.lang.UnsupportedOperationException",
                    None,
                    None,
                ))
            }
            pub fn java_original_reference(&self) -> Self {
                self.clone()
            }
            pub fn java_identity_eq(&self, other: &Self) -> bool {
                self.java_reference_identity() == other.java_reference_identity()
            }
            pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
                other.is_some_and(|other| self.java_identity_eq(other))
            }
            pub fn java_object_hash_code(&self) -> i32 {
                java_system_identity_hash_code(Some(self))
            }
            pub fn java_original_class_name(&self) -> &'static str {
                if let Some(source) = self.source_class() {
                    source.binary_name
                } else {
                    self.builtin()
                        .expect("builtin decoder")
                        .profile
                        .decoder_class()
                }
            }
            pub fn java_original_class_parents(&self) -> &'static [&'static str] {
                if let Some(source) = self.source_class() {
                    return source.parents;
                }
                if self.builtin().expect("builtin decoder").profile.is_utf16() {
                    &[
                        "sun.nio.cs.UnicodeDecoder",
                        "java.nio.charset.CharsetDecoder",
                        "java.lang.Object",
                    ]
                } else {
                    &["java.nio.charset.CharsetDecoder", "java.lang.Object"]
                }
            }
            pub fn get_class(&self) -> JavaClass<()> {
                JavaClass::literal(self.java_original_class_name())
            }
            pub fn java_object_to_string(&self) -> JavaString {
                JavaString::from_units(self.java_object_to_string_utf16())
            }
            pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
                format!(
                    "{}@{:x}",
                    self.java_original_class_name(),
                    self.java_object_hash_code() as u32
                )
                .encode_utf16()
                .collect()
            }
        }
    };
}
java_charset_decoder_view!(JavaLocalCharsetDecoder, JavaLocalCharset);
java_charset_decoder_view!(JavaSyncCharsetDecoder, JavaSyncCharset);
pub fn java_builtin_charset_new_sync_decoder(
    profile: JavaBuiltinCoderProfile,
) -> Result<JavaSyncCharsetDecoder, JavaException> {
    java_charset_decoder_base_ensure_initialized()?;
    Ok(JavaSyncCharsetDecoder(
        JavaSyncCharsetDecoderInner::Builtin(std::sync::Arc::new(JavaCharsetDecoderObject::new(
            profile,
        ))),
    ))
}
pub fn java_builtin_charset_new_decoder(
    profile: JavaBuiltinCoderProfile,
) -> Result<JavaLocalCharsetDecoder, JavaException> {
    java_builtin_charset_new_sync_decoder(profile).map(JavaLocalCharsetDecoder::from)
}

impl JavaSyncCharsetDecoder {
    pub fn java_sync_original_reference(&self) -> Self {
        self.clone()
    }
}
