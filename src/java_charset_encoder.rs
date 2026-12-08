pub(crate) trait JavaEncoderCharsetDomain: Clone {
    type FactoryReady: Clone;
    type Decoder: JavaLegalityDecoder;

    fn factory_access(factory: &Self::FactoryReady) -> Self;
    fn new_decoder(
        factory: &Self::FactoryReady,
    ) -> Option<Result<Option<Self::Decoder>, JavaException>>;
}

pub(crate) trait JavaLegalityDecoder: Sized {
    type Weak: Clone;

    fn upgrade_for_legality(weak: &Self::Weak) -> Option<Self>;
    fn downgrade_for_legality(&self) -> Self::Weak;
    fn reset_for_legality(&self) -> Result<(), JavaException>;
    fn configure_for_legality(&self) -> Result<(), JavaException>;
    fn check_replacement(&self, input: &JavaNioByteBuffer) -> Result<bool, JavaException>;
}

macro_rules! java_encoder_legality_domain {
    ($charset:ty, $factory:ty, $decoder:ty, $weak:ty) => {
        impl JavaEncoderCharsetDomain for $charset {
            type FactoryReady = $factory;
            type Decoder = $decoder;

            fn factory_access(factory: &Self::FactoryReady) -> Self {
                factory.as_access()
            }

            fn new_decoder(
                factory: &Self::FactoryReady,
            ) -> Option<Result<Option<Self::Decoder>, JavaException>> {
                factory.new_decoder_checked()
            }
        }

        impl JavaLegalityDecoder for $decoder {
            type Weak = $weak;

            fn upgrade_for_legality(weak: &Self::Weak) -> Option<Self> {
                weak.upgrade()
            }

            fn downgrade_for_legality(&self) -> Self::Weak {
                self.downgrade()
            }

            fn reset_for_legality(&self) -> Result<(), JavaException> {
                self.reset().map(|_| ())
            }

            fn configure_for_legality(&self) -> Result<(), JavaException> {
                self.on_malformed_input(Some(JavaCodingErrorAction::REPORT))?;
                self.on_unmappable_character(Some(JavaCodingErrorAction::REPORT))?;
                Ok(())
            }

            fn check_replacement(&self, input: &JavaNioByteBuffer) -> Result<bool, JavaException> {
                let capacity = (input.remaining() as f32 * self.max_chars_per_byte()) as i32;
                let output = CharBuffer::allocate(capacity)?;
                Ok(!self.decode(Some(input), Some(&output), true)?.is_error())
            }
        }
    };
}
java_encoder_legality_domain!(
    JavaLocalCharset,
    JavaLocalCharsetWithFactories,
    JavaLocalCharsetDecoder,
    JavaWeakLocalCharsetDecoder
);
java_encoder_legality_domain!(
    JavaSyncCharset,
    JavaSyncCharsetWithFactories,
    JavaSyncCharsetDecoder,
    JavaWeakSyncCharsetDecoder
);

enum JavaCharsetEncoderOrigin<C: JavaEncoderCharsetDomain> {
    AccessOnly(Option<C>),
    FactoryReady(Option<C::FactoryReady>),
}

pub(crate) struct JavaCharsetEncoderBase<C: JavaEncoderCharsetDomain> {
    origin: std::sync::Mutex<JavaCharsetEncoderOrigin<C>>,
    cached_decoder: std::sync::Mutex<Option<<C::Decoder as JavaLegalityDecoder>::Weak>>,
    driver: JavaCharsetEncoderDriver,
}

pub(crate) struct JavaCharsetEncoderDriver {
    state: std::sync::Mutex<JavaCharsetEncoderState>,
}

struct JavaCharsetEncoderState {
    lifecycle: JavaCoderState,
    average: f32,
    maximum: f32,
    malformed: Option<JavaCodingErrorAction>,
    unmappable: Option<JavaCodingErrorAction>,
    replacement: Option<std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
}

// A SOURCE payload stores one of these base handles. Cloning the handle keeps
// the same state and lets an owning companion release its SOURCE payload loan.
#[derive(Clone)]
pub(crate) struct JavaLocalCharsetEncoderBase(
    std::rc::Rc<JavaCharsetEncoderBase<JavaLocalCharset>>,
);
#[derive(Clone)]
pub(crate) struct JavaSyncCharsetEncoderBase(
    std::sync::Arc<JavaCharsetEncoderBase<JavaSyncCharset>>,
);
impl JavaLocalCharsetEncoderBase {
    pub(crate) fn reserve() -> Self {
        Self(std::rc::Rc::new(
            <JavaCharsetEncoderBase<JavaLocalCharset>>::reserved(),
        ))
    }
}

impl std::ops::Deref for JavaLocalCharsetEncoderBase {
    type Target = JavaCharsetEncoderBase<JavaLocalCharset>;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}
impl JavaSyncCharsetEncoderBase {
    pub(crate) fn reserve() -> Self {
        Self(std::sync::Arc::new(
            <JavaCharsetEncoderBase<JavaSyncCharset>>::reserved(),
        ))
    }
}

impl std::ops::Deref for JavaSyncCharsetEncoderBase {
    type Target = JavaCharsetEncoderBase<JavaSyncCharset>;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}

impl<C: JavaEncoderCharsetDomain> JavaCharsetEncoderBase<C> {
    fn reserved() -> Self {
        Self {
            origin: std::sync::Mutex::new(JavaCharsetEncoderOrigin::AccessOnly(None)),
            cached_decoder: std::sync::Mutex::new(None),
            driver: JavaCharsetEncoderDriver {
                state: std::sync::Mutex::new(JavaCharsetEncoderState {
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
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        let replacement = Self::initial_replacement();
        self.initialize_super_with_replacement(
            origin,
            average,
            maximum,
            Some(&replacement),
            callbacks,
        )
    }

    pub(crate) fn initialize_super_with_replacement(
        &self,
        origin: Option<C>,
        average: f32,
        maximum: f32,
        replacement: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        self.initialize_super_with_origin(
            JavaCharsetEncoderOrigin::AccessOnly(origin),
            average,
            maximum,
            replacement,
            callbacks,
        )
    }

    pub(crate) fn initialize_super_factory_ready(
        &self,
        origin: Option<C::FactoryReady>,
        average: f32,
        maximum: f32,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        let replacement = Self::initial_replacement();
        self.initialize_super_with_replacement_factory_ready(
            origin,
            average,
            maximum,
            Some(&replacement),
            callbacks,
        )
    }

    pub(crate) fn initialize_super_with_replacement_factory_ready(
        &self,
        origin: Option<C::FactoryReady>,
        average: f32,
        maximum: f32,
        replacement: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        self.initialize_super_with_origin(
            JavaCharsetEncoderOrigin::FactoryReady(origin),
            average,
            maximum,
            replacement,
            callbacks,
        )
    }

    fn initial_replacement() -> std::sync::Arc<std::sync::Mutex<Vec<i8>>> {
        java_register_sync_array_class(
            std::sync::Arc::new(std::sync::Mutex::new(vec![b'?' as i8])),
            "[B",
        )
    }

    fn initialize_super_with_origin(
        &self,
        origin: JavaCharsetEncoderOrigin<C>,
        average: f32,
        maximum: f32,
        replacement: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        {
            let mut state = self.state.lock().expect("encoder state");
            state.lifecycle = JavaCoderState::Reset;
            state.malformed = Some(JavaCodingErrorAction::REPORT);
            state.unmappable = Some(JavaCodingErrorAction::REPORT);
        }
        *self.cached_decoder.lock().expect("encoder decoder cache") = None;
        *self.origin.lock().expect("encoder origin") = origin;
        java_coder_validate_ratios(average, maximum, "averageBytesPerChar", "maxBytesPerChar")?;
        {
            let mut state = self.state.lock().expect("encoder state");
            // The virtual legality check observes the caller's original
            // replacement through the base before replaceWith copies it.
            state.replacement = replacement.cloned();
            state.average = average;
            state.maximum = maximum;
        }
        self.replace_with(replacement, callbacks)
    }

    pub(crate) fn charset(&self) -> Option<C> {
        match &*self.origin.lock().expect("encoder origin") {
            JavaCharsetEncoderOrigin::AccessOnly(origin) => origin.clone(),
            JavaCharsetEncoderOrigin::FactoryReady(origin) => {
                origin.as_ref().map(C::factory_access)
            }
        }
    }

    /// Exact nonvirtual CharsetEncoder.isLegalReplacement implementation.
    /// The compiler must prove a factory-ready constructor origin before
    /// selecting this operation, including when a SOURCE override calls super.
    pub(crate) fn is_legal_replacement_default(
        &self,
        replacement: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
    ) -> Result<bool, JavaException> {
        let cached = self
            .cached_decoder
            .lock()
            .expect("encoder decoder cache")
            .clone();
        let decoder = if let Some(decoder) =
            cached.as_ref().and_then(C::Decoder::upgrade_for_legality)
        {
            decoder.reset_for_legality()?;
            decoder
        } else {
            let factory = {
                let origin = self.origin.lock().expect("encoder origin");
                match &*origin {
                    JavaCharsetEncoderOrigin::FactoryReady(factory) => factory.clone(),
                    JavaCharsetEncoderOrigin::AccessOnly(_) => {
                        panic!("unsupported native CharsetEncoder legality: originating Charset factory capability was not proved")
                    }
                }
            }
            .ok_or_else(|| {
                java_coder_null("Cannot invoke \"java.nio.charset.Charset.newDecoder()\" because the return value of \"java.nio.charset.CharsetEncoder.charset()\" is null")
            })?;
            let decoder = C::new_decoder(&factory)
                .expect("unsupported native CharsetEncoder legality: originating Charset has no admitted incremental decoder factory")?
                .ok_or_else(|| {
                    java_coder_null("Cannot invoke \"java.nio.charset.CharsetDecoder.onMalformedInput(java.nio.charset.CodingErrorAction)\" because \"dec\" is null")
                })?;
            decoder.configure_for_legality()?;
            let weak = decoder.downgrade_for_legality();
            *self.cached_decoder.lock().expect("encoder decoder cache") = Some(weak);
            decoder
        };
        // JDK performs the factory/configuration or cached reset before
        // wrapping replacement (including its null check). It never flushes.
        let input = JavaNioByteBuffer::wrap(replacement)?;
        decoder.check_replacement(&input)
    }
}

impl<C: JavaEncoderCharsetDomain> std::ops::Deref for JavaCharsetEncoderBase<C> {
    type Target = JavaCharsetEncoderDriver;

    fn deref(&self) -> &Self::Target {
        &self.driver
    }
}

impl JavaCharsetEncoderDriver {
    pub(crate) fn average_bytes_per_char(&self) -> f32 {
        self.state.lock().expect("encoder state").average
    }
    pub(crate) fn max_bytes_per_char(&self) -> f32 {
        self.state.lock().expect("encoder state").maximum
    }
    pub(crate) fn malformed_input_action(&self) -> Option<JavaCodingErrorAction> {
        self.state.lock().expect("encoder state").malformed
    }
    pub(crate) fn unmappable_character_action(&self) -> Option<JavaCodingErrorAction> {
        self.state.lock().expect("encoder state").unmappable
    }
    pub(crate) fn on_malformed_input(
        &self,
        action: Option<JavaCodingErrorAction>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        let action = java_coder_action(action)?;
        self.state.lock().expect("encoder state").malformed = Some(action);
        callbacks.impl_on_malformed_input(action)
    }
    pub(crate) fn on_unmappable_character(
        &self,
        action: Option<JavaCodingErrorAction>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        let action = java_coder_action(action)?;
        self.state.lock().expect("encoder state").unmappable = Some(action);
        callbacks.impl_on_unmappable_character(action)
    }
    pub(crate) fn replacement(
        &self,
    ) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> {
        let value = self
            .state
            .lock()
            .expect("encoder state")
            .replacement
            .clone()
            .ok_or_else(|| {
                java_coder_null("Cannot read the array length because \"this.replacement\" is null")
            })?;
        let copied = value.lock().expect("encoder replacement").clone();
        Ok(java_register_sync_array_class(
            std::sync::Arc::new(std::sync::Mutex::new(copied)),
            "[B",
        ))
    }
    pub(crate) fn replace_with(
        &self,
        value: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        let value = value.ok_or_else(|| {
            java_coder_argument_error("java.lang.IllegalArgumentException", "Null replacement")
        })?;
        java_coder_replacement_length(
            value.lock().expect("encoder replacement argument").len(),
            self.max_bytes_per_char(),
        )?;
        if !callbacks.is_legal_replacement(Some(value))? {
            return Err(java_coder_argument_error(
                "java.lang.IllegalArgumentException",
                "Illegal replacement",
            ));
        }
        // Copy after the virtual legality operation, assign before the hook.
        let bytes = value.lock().expect("encoder replacement argument").clone();
        let replacement =
            java_register_sync_array_class(std::sync::Arc::new(std::sync::Mutex::new(bytes)), "[B");
        self.state.lock().expect("encoder state").replacement = Some(replacement.clone());
        callbacks.impl_replace_with(replacement)
    }
    pub(crate) fn encode(
        &self,
        input: Option<&CharBuffer>,
        output: Option<&JavaNioByteBuffer>,
        end: bool,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<JavaCoderResult, JavaException> {
        self.state
            .lock()
            .expect("encoder state")
            .lifecycle
            .enter(end)?;
        loop {
            let mut result = callbacks.encode_loop(input, output).map_err(java_coder_loop_error)?
                .ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.charset.CoderResult.isOverflow()\" because \"cr\" is null"))?;
            if result.is_overflow() {
                return Ok(result);
            }
            if result.is_underflow() {
                if !end {
                    return Ok(result);
                }
                let remaining = input.ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.CharBuffer.hasRemaining()\" because \"in\" is null"))?.remaining();
                if remaining == 0 {
                    return Ok(result);
                }
                result = java_coder_malformed(remaining);
            }
            let (action, replacement) = {
                let state = self.state.lock().expect("encoder state");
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
                        "Cannot invoke \"java.nio.ByteBuffer.remaining()\" because \"out\" is null",
                    )
                })?;
                let remaining = output.remaining();
                let replacement = replacement.ok_or_else(|| {
                    java_coder_null(
                        "Cannot read the array length because \"this.replacement\" is null",
                    )
                })?;
                let bytes = replacement.lock().expect("encoder replacement").clone();
                if remaining < bytes.len() as i32 {
                    return Ok(JavaCoderResult::OVERFLOW);
                }
                for byte in bytes {
                    output.put(byte)?;
                }
            }
            if action == Some(JavaCodingErrorAction::IGNORE)
                || action == Some(JavaCodingErrorAction::REPLACE)
            {
                let input = input.ok_or_else(|| {
                    java_coder_null(
                        "Cannot invoke \"java.nio.CharBuffer.position()\" because \"in\" is null",
                    )
                })?;
                input.set_position(input.position().wrapping_add(result.length()?))?;
            }
        }
    }
    pub(crate) fn flush(
        &self,
        output: Option<&JavaNioByteBuffer>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<JavaCoderResult, JavaException> {
        let state = self.state.lock().expect("encoder state").lifecycle;
        if state == JavaCoderState::Flushed {
            return Ok(JavaCoderResult::UNDERFLOW);
        }
        if state != JavaCoderState::End {
            return Err(java_coder_state_error(state, JavaCoderState::Flushed));
        }
        let result = callbacks.impl_flush(output)?.ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.charset.CoderResult.isUnderflow()\" because \"cr\" is null"))?;
        if result.is_underflow() {
            self.state.lock().expect("encoder state").lifecycle = JavaCoderState::Flushed;
        }
        Ok(result)
    }
    pub(crate) fn reset(
        &self,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<(), JavaException> {
        callbacks.impl_reset()?;
        self.state.lock().expect("encoder state").lifecycle = JavaCoderState::Reset;
        Ok(())
    }
    pub(crate) fn encode_buffer(
        &self,
        input: Option<&CharBuffer>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<JavaNioByteBuffer, JavaException> {
        let input = input.ok_or_else(|| {
            java_coder_null(
                "Cannot invoke \"java.nio.CharBuffer.remaining()\" because \"in\" is null",
            )
        })?;
        let mut capacity = (input.remaining() as f32 * self.average_bytes_per_char()) as i32;
        let mut output = JavaNioByteBuffer::allocate(capacity)?;
        if capacity == 0 && !input.has_remaining() {
            return Ok(output);
        }
        self.reset(callbacks)?;
        loop {
            let result = if input.has_remaining() {
                self.encode(Some(input), Some(&output), true, callbacks)?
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
                let next = JavaNioByteBuffer::allocate(capacity)?;
                output.flip();
                while output.has_remaining() {
                    next.put(output.get()?)?;
                }
                output = next;
            } else {
                result.throw_exception()?;
            }
        }
    }
    pub(crate) fn can_encode_buffer(
        &self,
        input: Option<&CharBuffer>,
        callbacks: &dyn JavaCharsetEncoderCallbacks,
    ) -> Result<bool, JavaException> {
        let state = self.state.lock().expect("encoder state").lifecycle;
        if state == JavaCoderState::Flushed {
            self.reset(callbacks)?;
        } else if state != JavaCoderState::Reset {
            return Err(java_coder_state_error(state, JavaCoderState::Coding));
        }
        let (malformed, unmappable) = {
            let state = self.state.lock().expect("encoder state");
            (state.malformed, state.unmappable)
        };
        let result = (|| {
            self.on_malformed_input(Some(JavaCodingErrorAction::REPORT), callbacks)?;
            self.on_unmappable_character(Some(JavaCodingErrorAction::REPORT), callbacks)?;
            self.encode_buffer(input, callbacks)
        })();
        // These are Java finally actions. If one throws, it replaces the pending
        // result and stops the remaining cleanup, just as in the original.
        self.on_malformed_input(malformed, callbacks)?;
        self.on_unmappable_character(unmappable, callbacks)?;
        self.reset(callbacks)?;
        match result {
            Ok(_) => Ok(true),
            Err(error) if error.is_instance(&["java.nio.charset.CharacterCodingException"]) => {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }
}
// The six builtin coders keep their kernel state separate from Java's
// superclass driver. Calling a kernel never enters an emitted SOURCE body.
struct JavaCharsetEncoderObject {
    profile: JavaBuiltinCoderProfile,
    base: JavaCharsetEncoderBase<JavaSyncCharset>,
    kernel: std::sync::Mutex<JavaBuiltinEncoderKernel>,
}
trait JavaCharsetEncoderSourceOwner: JavaCharsetEncoderCallbacks + JavaReferenceIdentity {
    fn original_reference(&self) -> &dyn std::any::Any;
}
impl<H: JavaCharsetEncoderCallbacks + JavaReferenceIdentity + 'static> JavaCharsetEncoderSourceOwner
    for H
{
    fn original_reference(&self) -> &dyn std::any::Any {
        self
    }
}

#[derive(Clone)]
enum JavaLocalCharsetEncoderInner {
    Synchronized(JavaSyncCharsetEncoder),
    Source(
        JavaSourceCoder<
            std::rc::Rc<dyn JavaCharsetEncoderSourceOwner>,
            JavaLocalCharsetEncoderBase,
        >,
    ),
}
#[derive(Clone)]
enum JavaSyncCharsetEncoderInner {
    Builtin(std::sync::Arc<JavaCharsetEncoderObject>),
    Source(
        JavaSourceCoder<
            std::sync::Arc<
                dyn JavaCharsetEncoderSourceOwner + ::std::marker::Send + ::std::marker::Sync,
            >,
            JavaSyncCharsetEncoderBase,
        >,
    ),
}

#[derive(Clone)]
pub struct JavaLocalCharsetEncoder(JavaLocalCharsetEncoderInner);
#[derive(Clone)]
pub struct JavaSyncCharsetEncoder(JavaSyncCharsetEncoderInner);

impl From<JavaSyncCharsetEncoder> for JavaLocalCharsetEncoder {
    fn from(value: JavaSyncCharsetEncoder) -> Self {
        Self(JavaLocalCharsetEncoderInner::Synchronized(value))
    }
}

impl JavaLocalCharsetEncoder {
    pub(crate) fn from_source<T: 'static>(
        owner: std::rc::Rc<std::cell::RefCell<T>>,
        base: JavaLocalCharsetEncoderBase,
        class: JavaSourceCoderClass,
    ) -> Self
    where
        std::rc::Rc<std::cell::RefCell<T>>: JavaCharsetEncoderCallbacks,
    {
        Self(JavaLocalCharsetEncoderInner::Source(JavaSourceCoder {
            owner: std::rc::Rc::new(owner),
            base,
            class,
        }))
    }

    pub fn charset(&self) -> Option<JavaLocalCharset> {
        match &self.0 {
            JavaLocalCharsetEncoderInner::Synchronized(value) => value.charset().map(Into::into),
            JavaLocalCharsetEncoderInner::Source(source) => source.base.charset(),
        }
    }

    fn driver(&self) -> (&JavaCharsetEncoderDriver, &dyn JavaCharsetEncoderCallbacks) {
        match &self.0 {
            JavaLocalCharsetEncoderInner::Synchronized(value) => value.driver(),
            JavaLocalCharsetEncoderInner::Source(source) => (&source.base, source.owner.as_ref()),
        }
    }

    fn builtin(&self) -> Option<&std::sync::Arc<JavaCharsetEncoderObject>> {
        match &self.0 {
            JavaLocalCharsetEncoderInner::Synchronized(value) => value.builtin(),
            JavaLocalCharsetEncoderInner::Source(_) => None,
        }
    }

    fn source_class(&self) -> Option<JavaSourceCoderClass> {
        match &self.0 {
            JavaLocalCharsetEncoderInner::Synchronized(value) => value.source_class(),
            JavaLocalCharsetEncoderInner::Source(source) => Some(source.class),
        }
    }

    pub(crate) fn source_original_reference_borrow(&self) -> Option<&dyn std::any::Any> {
        match &self.0 {
            JavaLocalCharsetEncoderInner::Synchronized(value) => {
                value.source_original_reference_borrow()
            }
            JavaLocalCharsetEncoderInner::Source(source) => Some(source.owner.original_reference()),
        }
    }
}

impl JavaSyncCharsetEncoder {
    pub(crate) fn from_source<T: Send + 'static>(
        owner: std::sync::Arc<std::sync::Mutex<T>>,
        base: JavaSyncCharsetEncoderBase,
        class: JavaSourceCoderClass,
    ) -> Self
    where
        std::sync::Arc<std::sync::Mutex<T>>: JavaCharsetEncoderCallbacks,
    {
        Self(JavaSyncCharsetEncoderInner::Source(JavaSourceCoder {
            owner: std::sync::Arc::new(owner),
            base,
            class,
        }))
    }

    pub fn charset(&self) -> Option<JavaSyncCharset> {
        match &self.0 {
            JavaSyncCharsetEncoderInner::Builtin(value) => value.base.charset(),
            JavaSyncCharsetEncoderInner::Source(source) => source.base.charset(),
        }
    }

    fn driver(&self) -> (&JavaCharsetEncoderDriver, &dyn JavaCharsetEncoderCallbacks) {
        match &self.0 {
            JavaSyncCharsetEncoderInner::Builtin(value) => (&value.base, value.as_ref()),
            JavaSyncCharsetEncoderInner::Source(source) => (&source.base, source.owner.as_ref()),
        }
    }

    fn builtin(&self) -> Option<&std::sync::Arc<JavaCharsetEncoderObject>> {
        match &self.0 {
            JavaSyncCharsetEncoderInner::Builtin(value) => Some(value),
            JavaSyncCharsetEncoderInner::Source(_) => None,
        }
    }

    fn source_class(&self) -> Option<JavaSourceCoderClass> {
        match &self.0 {
            JavaSyncCharsetEncoderInner::Builtin(_) => None,
            JavaSyncCharsetEncoderInner::Source(source) => Some(source.class),
        }
    }

    pub(crate) fn source_original_reference_borrow(&self) -> Option<&dyn std::any::Any> {
        match &self.0 {
            JavaSyncCharsetEncoderInner::Builtin(_) => None,
            JavaSyncCharsetEncoderInner::Source(source) => Some(source.owner.original_reference()),
        }
    }
}

impl JavaReferenceIdentity for JavaLocalCharsetEncoder {
    fn java_reference_identity(&self) -> *const () {
        match &self.0 {
            JavaLocalCharsetEncoderInner::Synchronized(value) => value.java_reference_identity(),
            JavaLocalCharsetEncoderInner::Source(source) => {
                source.owner.as_ref().java_reference_identity()
            }
        }
    }
}
impl JavaReferenceIdentity for JavaSyncCharsetEncoder {
    fn java_reference_identity(&self) -> *const () {
        match &self.0 {
            JavaSyncCharsetEncoderInner::Builtin(value) => std::sync::Arc::as_ptr(value).cast(),
            JavaSyncCharsetEncoderInner::Source(source) => {
                source.owner.as_ref().java_reference_identity()
            }
        }
    }
}

impl JavaCharsetEncoderObject {
    fn new(profile: JavaBuiltinCoderProfile) -> Self {
        let replacement = match profile {
            JavaBuiltinCoderProfile::Utf16 | JavaBuiltinCoderProfile::Utf16Be => vec![-1, -3],
            JavaBuiltinCoderProfile::Utf16Le => vec![-3, -1],
            _ => vec![63],
        };
        let average = match profile {
            JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1 => 1.0,
            JavaBuiltinCoderProfile::Utf8 => f32::from_bits(0x3f8ccccd),
            _ => 2.0,
        };
        let maximum = match profile {
            JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1 => 1.0,
            JavaBuiltinCoderProfile::Utf8 => 3.0,
            JavaBuiltinCoderProfile::Utf16 => 4.0,
            _ => 2.0,
        };
        Self {
            profile,
            base: JavaCharsetEncoderBase {
                origin: std::sync::Mutex::new(JavaCharsetEncoderOrigin::AccessOnly(Some(
                    JavaSyncCharset::from_builtin(profile.descriptor()),
                ))),
                cached_decoder: std::sync::Mutex::new(None),
                driver: JavaCharsetEncoderDriver {
                    state: std::sync::Mutex::new(JavaCharsetEncoderState {
                        lifecycle: JavaCoderState::Reset,
                        average,
                        maximum,
                        malformed: Some(JavaCodingErrorAction::REPORT),
                        unmappable: Some(JavaCodingErrorAction::REPORT),
                        replacement: Some(java_register_sync_array_class(
                            std::sync::Arc::new(std::sync::Mutex::new(replacement)),
                            "[B",
                        )),
                    }),
                },
            },
            kernel: std::sync::Mutex::new(JavaBuiltinEncoderKernel::new(profile)),
        }
    }
}
impl JavaCharsetEncoderCallbacks for JavaCharsetEncoderObject {
    fn encode_loop(
        &self,
        input: Option<&CharBuffer>,
        output: Option<&JavaNioByteBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException> {
        java_builtin_encode_loop(
            self.profile,
            &mut self.kernel.lock().expect("encoder kernel"),
            input,
            output,
        )
        .map(Some)
    }
    // These are the executable JDK superclass defaults. Reset additionally
    // restores each builtin Unicode encoder's BOM session state.
    fn impl_flush(
        &self,
        _: Option<&JavaNioByteBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException> {
        Ok(Some(JavaCoderResult::UNDERFLOW))
    }
    fn impl_reset(&self) -> Result<(), JavaException> {
        *self.kernel.lock().expect("encoder kernel") = JavaBuiltinEncoderKernel::new(self.profile);
        Ok(())
    }
    fn impl_replace_with(
        &self,
        _: std::sync::Arc<std::sync::Mutex<Vec<i8>>>,
    ) -> Result<(), JavaException> {
        Ok(())
    }
    fn impl_on_malformed_input(&self, _: JavaCodingErrorAction) -> Result<(), JavaException> {
        Ok(())
    }
    fn impl_on_unmappable_character(&self, _: JavaCodingErrorAction) -> Result<(), JavaException> {
        Ok(())
    }
    fn is_legal_replacement(
        &self,
        replacement: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
    ) -> Result<bool, JavaException> {
        // ISO_8859_1.Encoder overrides this method with unconditional true.
        if self.profile == JavaBuiltinCoderProfile::Iso8859_1 {
            return Ok(true);
        }
        let replacement = replacement.ok_or_else(|| {
            java_coder_null(if self.profile.is_utf16() {
                "Cannot read the array length because \"array\" is null"
            } else {
                "Cannot read the array length because \"repl\" is null"
            })
        })?;
        let input = JavaNioByteBuffer::wrap(Some(replacement))?;
        let output = CharBuffer::allocate(input.remaining())?;
        let decoder = JavaCharsetDecoderObject::new(self.profile);
        Ok(!decoder
            .base
            .decode(Some(&input), Some(&output), true, &decoder)?
            .is_error())
    }
}
macro_rules! java_charset_encoder_view {
    ($view:ident) => {
        impl $view {
            pub fn average_bytes_per_char(&self) -> f32 { self.driver().0.average_bytes_per_char() }
            pub fn max_bytes_per_char(&self) -> f32 { self.driver().0.max_bytes_per_char() }
            pub fn replacement(&self) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> { self.driver().0.replacement() }
            pub fn replace_with(&self, value: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>) -> Result<Self, JavaException> { let (driver, callbacks) = self.driver(); driver.replace_with(value, callbacks)?; Ok(self.clone()) }
            pub fn malformed_input_action(&self) -> Result<Option<JavaCodingErrorAction>, JavaException> { Ok(self.driver().0.malformed_input_action()) }
            pub fn unmappable_character_action(&self) -> Result<Option<JavaCodingErrorAction>, JavaException> { Ok(self.driver().0.unmappable_character_action()) }
            pub fn on_malformed_input(&self, action: Option<JavaCodingErrorAction>) -> Result<Self, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.on_malformed_input(action, callbacks)?; Ok(self.clone())
            }
            pub fn on_unmappable_character(&self, action: Option<JavaCodingErrorAction>) -> Result<Self, JavaException> {
                let (driver, callbacks) = self.driver();
                driver.on_unmappable_character(action, callbacks)?; Ok(self.clone())
            }
            pub fn reset(&self) -> Result<Self, JavaException> { let (driver, callbacks) = self.driver(); driver.reset(callbacks)?; Ok(self.clone()) }
            pub fn encode(&self, input: Option<&CharBuffer>, output: Option<&JavaNioByteBuffer>, end: bool) -> Result<JavaCoderResult, JavaException> { let (driver, callbacks) = self.driver(); driver.encode(input, output, end, callbacks) }
            pub fn flush(&self, output: Option<&JavaNioByteBuffer>) -> Result<JavaCoderResult, JavaException> { let (driver, callbacks) = self.driver(); driver.flush(output, callbacks) }
            pub fn encode_buffer(&self, input: Option<&CharBuffer>) -> Result<JavaNioByteBuffer, JavaException> { let (driver, callbacks) = self.driver(); driver.encode_buffer(input, callbacks) }
            pub fn is_legal_replacement(&self, value: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>) -> Result<bool, JavaException> { self.driver().1.is_legal_replacement(value) }
            pub fn can_encode_buffer(&self, input: Option<&CharBuffer>) -> Result<bool, JavaException> { let (driver, callbacks) = self.driver(); driver.can_encode_buffer(input, callbacks) }
            pub fn can_encode_sequence<I: JavaSequenceAccess + ?Sized>(&self, value: Option<&I>) -> Result<bool, JavaException> {
                let value = value.ok_or_else(|| java_coder_null("Cannot invoke \"java.lang.CharSequence.toString()\" because \"cs\" is null"))?;
                // Inspect the retained original, including a synchronized
                // sequence viewed locally. This must not call Java text code.
                let original = value.java_sequence_original_reference();
                if let Some(buffer) = original.downcast_ref::<CharBuffer>() {
                    return self.can_encode_buffer(Some(&buffer.duplicate()));
                }
                // JDK prepares the text before entering private canEncode's
                // lifecycle checks. A SOURCE toString may throw or return null.
                let text = value.java_sequence_text_result()?.ok_or_else(|| java_coder_null("Cannot invoke \"java.lang.CharSequence.length()\" because \"csq\" is null"))?;
                let units = JavaTextView::java_text_view(&text);
                let buffer = CharBuffer::allocate(units.units().len() as i32)?;
                for unit in units.units() { buffer.put_char(JavaCodeUnit(*unit))?; }
                buffer.flip();
                self.can_encode_buffer(Some(&buffer))
            }
            pub fn can_encode_char(&self, value: JavaCodeUnit) -> Result<bool, JavaException> {
                if let Some(builtin) = self.builtin() {
                    let unit = value.as_u16();
                    return Ok(match builtin.profile {
                        JavaBuiltinCoderProfile::UsAscii => unit < 128,
                        JavaBuiltinCoderProfile::Iso8859_1 => unit < 256,
                        _ => !(0xd800..=0xdfff).contains(&unit),
                    });
                }
                // SOURCE admission proves the JDK declaration is inherited.
                let buffer = CharBuffer::allocate(1)?;
                buffer.put_char(value)?;
                buffer.flip();
                self.can_encode_buffer(Some(&buffer))
            }
            pub fn java_original_reference(&self) -> Self { self.clone() }
            pub fn java_identity_eq(&self, other: &Self) -> bool { self.java_reference_identity() == other.java_reference_identity() }
            pub fn java_object_equals(&self, other: Option<&Self>) -> bool { other.is_some_and(|other| self.java_identity_eq(other)) }
            pub fn java_object_hash_code(&self) -> i32 { java_system_identity_hash_code(Some(self)) }
            pub fn java_original_class_name(&self) -> &'static str {
                if let Some(source) = self.source_class() {
                    source.binary_name
                } else {
                    self.builtin().expect("builtin encoder").profile.encoder_class()
                }
            }
            pub fn java_original_class_parents(&self) -> &'static [&'static str] {
                if let Some(source) = self.source_class() {
                    return source.parents;
                }
                if self.builtin().expect("builtin encoder").profile.is_utf16() {
                    &["sun.nio.cs.UnicodeEncoder", "java.nio.charset.CharsetEncoder", "java.lang.Object"]
                } else {
                    &["java.nio.charset.CharsetEncoder", "java.lang.Object"]
                }
            }
            pub fn get_class(&self) -> JavaClass<()> { JavaClass::literal(self.java_original_class_name()) }
            pub fn java_object_to_string(&self) -> JavaString { JavaString::from_units(self.java_object_to_string_utf16()) }
            pub fn java_object_to_string_utf16(&self) -> Vec<u16> { format!("{}@{:x}", self.java_original_class_name(), self.java_object_hash_code() as u32).encode_utf16().collect() }
        }
    }
}
java_charset_encoder_view!(JavaLocalCharsetEncoder);
java_charset_encoder_view!(JavaSyncCharsetEncoder);
pub fn java_builtin_charset_new_sync_encoder(
    profile: JavaBuiltinCoderProfile,
) -> Result<JavaSyncCharsetEncoder, JavaException> {
    java_charset_encoder_base_ensure_initialized()?;
    Ok(JavaSyncCharsetEncoder(
        JavaSyncCharsetEncoderInner::Builtin(std::sync::Arc::new(JavaCharsetEncoderObject::new(
            profile,
        ))),
    ))
}
pub fn java_builtin_charset_new_encoder(
    profile: JavaBuiltinCoderProfile,
) -> Result<JavaLocalCharsetEncoder, JavaException> {
    java_builtin_charset_new_sync_encoder(profile).map(JavaLocalCharsetEncoder::from)
}

impl JavaSyncCharsetEncoder {
    pub fn java_sync_original_reference(&self) -> Self {
        self.clone()
    }
}
