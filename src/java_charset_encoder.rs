// Owning builtin encoder headers. Local/synchronized views share one original
// allocation, cursor state and origin; cloning never clones a Java coder.
struct JavaCharsetEncoderState {
    lifecycle: JavaCoderState,
    malformed: JavaCodingErrorAction,
    unmappable: JavaCodingErrorAction,
    replacement: std::sync::Arc<std::sync::Mutex<Vec<i8>>>,
    kernel: JavaBuiltinEncoderKernel,
}
struct JavaCharsetEncoderObject {
    profile: JavaBuiltinCoderProfile,
    origin: JavaSyncCharset,
    state: std::sync::Mutex<JavaCharsetEncoderState>,
}
#[derive(Clone)]
pub struct JavaLocalCharsetEncoder(std::sync::Arc<JavaCharsetEncoderObject>);
#[derive(Clone)]
pub struct JavaSyncCharsetEncoder(std::sync::Arc<JavaCharsetEncoderObject>);
impl From<JavaSyncCharsetEncoder> for JavaLocalCharsetEncoder {
    fn from(value: JavaSyncCharsetEncoder) -> Self {
        Self(value.0)
    }
}
impl JavaCharsetEncoderObject {
    fn new(profile: JavaBuiltinCoderProfile) -> Self {
        let replacement: Vec<i8> = match profile {
            JavaBuiltinCoderProfile::Utf16 | JavaBuiltinCoderProfile::Utf16Be => vec![-1, -3],
            JavaBuiltinCoderProfile::Utf16Le => vec![-3, -1],
            _ => vec![63],
        };
        Self {
            profile,
            origin: JavaSyncCharset::from_builtin(profile.descriptor()),
            state: std::sync::Mutex::new(JavaCharsetEncoderState {
                lifecycle: JavaCoderState::Reset,
                malformed: JavaCodingErrorAction::REPORT,
                unmappable: JavaCodingErrorAction::REPORT,
                replacement: std::sync::Arc::new(std::sync::Mutex::new(replacement)),
                kernel: JavaBuiltinEncoderKernel::new(profile),
            }),
        }
    }
    fn average(&self) -> f32 {
        match self.profile {
            JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1 => 1.0,
            JavaBuiltinCoderProfile::Utf8 => f32::from_bits(0x3f8ccccd),
            _ => 2.0,
        }
    }
    fn maximum(&self) -> f32 {
        match self.profile {
            JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1 => 1.0,
            JavaBuiltinCoderProfile::Utf8 => 3.0,
            JavaBuiltinCoderProfile::Utf16 => 4.0,
            _ => 2.0,
        }
    }
    fn replacement(&self) -> std::sync::Arc<std::sync::Mutex<Vec<i8>>> {
        let value = self
            .state
            .lock()
            .expect("encoder state")
            .replacement
            .clone();
        let copied = value.lock().expect("encoder replacement").clone();
        std::sync::Arc::new(std::sync::Mutex::new(copied))
    }
    fn replace_with(
        &self,
        value: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
    ) -> Result<(), JavaException> {
        let value = value.ok_or_else(|| {
            java_coder_argument_error("java.lang.IllegalArgumentException", "Null replacement")
        })?;
        java_coder_replacement_length(
            value.lock().expect("encoder replacement argument").len(),
            self.maximum(),
        )?;
        if !JavaCharsetEncoderCallbacks::is_legal_replacement(self, Some(value))? {
            return Err(java_coder_argument_error(
                "java.lang.IllegalArgumentException",
                "Illegal replacement",
            ));
        }
        // Copy after the virtual legality operation, assign before the hook.
        let replacement = std::sync::Arc::new(std::sync::Mutex::new(
            value.lock().expect("encoder replacement argument").clone(),
        ));
        self.state.lock().expect("encoder state").replacement = replacement.clone();
        self.impl_replace_with(replacement)
    }
    fn encode(
        &self,
        input: Option<&CharBuffer>,
        output: Option<&JavaNioByteBuffer>,
        end: bool,
    ) -> Result<JavaCoderResult, JavaException> {
        self.state
            .lock()
            .expect("encoder state")
            .lifecycle
            .enter(end)?;
        loop {
            let mut result = self.encode_loop(input, output).map_err(java_coder_loop_error)?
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
            if action == JavaCodingErrorAction::REPORT {
                return Ok(result);
            }
            if action == JavaCodingErrorAction::REPLACE {
                let bytes = replacement.lock().expect("encoder replacement").clone();
                let output = output.ok_or_else(|| {
                    java_coder_null(
                        "Cannot invoke \"java.nio.ByteBuffer.remaining()\" because \"out\" is null",
                    )
                })?;
                if output.remaining() < bytes.len() as i32 {
                    return Ok(JavaCoderResult::OVERFLOW);
                }
                for byte in bytes {
                    output.put(byte)?;
                }
            }
            let input = input.ok_or_else(|| {
                java_coder_null(
                    "Cannot invoke \"java.nio.CharBuffer.position()\" because \"in\" is null",
                )
            })?;
            input.set_position(input.position() + result.length()?)?;
        }
    }
    fn flush(&self, output: Option<&JavaNioByteBuffer>) -> Result<JavaCoderResult, JavaException> {
        let state = self.state.lock().expect("encoder state").lifecycle;
        if state == JavaCoderState::Flushed {
            return Ok(JavaCoderResult::UNDERFLOW);
        }
        if state != JavaCoderState::End {
            return Err(java_coder_state_error(state, JavaCoderState::Flushed));
        }
        let result = self.impl_flush(output)?.ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.charset.CoderResult.isUnderflow()\" because \"cr\" is null"))?;
        if result.is_underflow() {
            self.state.lock().expect("encoder state").lifecycle = JavaCoderState::Flushed;
        }
        Ok(result)
    }
    fn reset(&self) -> Result<(), JavaException> {
        self.impl_reset()?;
        self.state.lock().expect("encoder state").lifecycle = JavaCoderState::Reset;
        Ok(())
    }
    fn encode_buffer(
        &self,
        input: Option<&CharBuffer>,
    ) -> Result<JavaNioByteBuffer, JavaException> {
        let input = input.ok_or_else(|| {
            java_coder_null(
                "Cannot invoke \"java.nio.CharBuffer.remaining()\" because \"in\" is null",
            )
        })?;
        let mut capacity = (input.remaining() as f32 * self.average()) as i32;
        let mut output = JavaNioByteBuffer::allocate(capacity)?;
        if capacity == 0 && !input.has_remaining() {
            return Ok(output);
        }
        self.reset()?;
        loop {
            let result = if input.has_remaining() {
                self.encode(Some(input), Some(&output), true)?
            } else {
                JavaCoderResult::UNDERFLOW
            };
            let result = if result.is_underflow() {
                self.flush(Some(&output))?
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
    fn can_encode_buffer(&self, input: Option<&CharBuffer>) -> Result<bool, JavaException> {
        let state = self.state.lock().expect("encoder state").lifecycle;
        if state == JavaCoderState::Flushed {
            self.reset()?;
        } else if state != JavaCoderState::Reset {
            return Err(java_coder_state_error(state, JavaCoderState::Coding));
        }
        let (malformed, unmappable) = {
            let mut state = self.state.lock().expect("encoder state");
            let saved = (state.malformed, state.unmappable);
            state.malformed = JavaCodingErrorAction::REPORT;
            state.unmappable = JavaCodingErrorAction::REPORT;
            saved
        };
        let result = self.encode_buffer(input);
        {
            let mut state = self.state.lock().expect("encoder state");
            state.malformed = malformed;
            state.unmappable = unmappable;
        }
        self.reset()?;
        match result {
            Ok(_) => Ok(true),
            Err(error) if error.is_instance(&["java.nio.charset.CharacterCodingException"]) => {
                Ok(false)
            }
            Err(error) => Err(error),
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
            &mut self.state.lock().expect("encoder state").kernel,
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
        self.state.lock().expect("encoder state").kernel =
            JavaBuiltinEncoderKernel::new(self.profile);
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
            .decode(Some(&input), Some(&output), true)?
            .is_error())
    }
}
macro_rules! java_charset_encoder_view {
    ($view:ident, $charset:ty, $origin:expr) => {
        impl $view {
            pub fn charset(&self) -> Option<$charset> { Some(($origin)(self.0.origin.clone())) }
            pub fn average_bytes_per_char(&self) -> f32 { self.0.average() }
            pub fn max_bytes_per_char(&self) -> f32 { self.0.maximum() }
            pub fn replacement(&self) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> { Ok(self.0.replacement()) }
            pub fn replace_with(&self, value: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>) -> Result<Self, JavaException> { self.0.replace_with(value)?; Ok(self.clone()) }
            pub fn malformed_input_action(&self) -> Result<Option<JavaCodingErrorAction>, JavaException> { Ok(Some(self.0.state.lock().expect("encoder state").malformed)) }
            pub fn unmappable_character_action(&self) -> Result<Option<JavaCodingErrorAction>, JavaException> { Ok(Some(self.0.state.lock().expect("encoder state").unmappable)) }
            pub fn on_malformed_input(&self, action: Option<JavaCodingErrorAction>) -> Result<Self, JavaException> {
                let action = java_coder_action(action)?; self.0.state.lock().expect("encoder state").malformed = action; self.0.impl_on_malformed_input(action)?; Ok(self.clone())
            }
            pub fn on_unmappable_character(&self, action: Option<JavaCodingErrorAction>) -> Result<Self, JavaException> {
                let action = java_coder_action(action)?; self.0.state.lock().expect("encoder state").unmappable = action; self.0.impl_on_unmappable_character(action)?; Ok(self.clone())
            }
            pub fn reset(&self) -> Result<Self, JavaException> { self.0.reset()?; Ok(self.clone()) }
            pub fn encode(&self, input: Option<&CharBuffer>, output: Option<&JavaNioByteBuffer>, end: bool) -> Result<JavaCoderResult, JavaException> { self.0.encode(input, output, end) }
            pub fn flush(&self, output: Option<&JavaNioByteBuffer>) -> Result<JavaCoderResult, JavaException> { self.0.flush(output) }
            pub fn encode_buffer(&self, input: Option<&CharBuffer>) -> Result<JavaNioByteBuffer, JavaException> { self.0.encode_buffer(input) }
            pub fn is_legal_replacement(&self, value: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>) -> Result<bool, JavaException> { self.0.is_legal_replacement(value) }
            pub fn can_encode_buffer(&self, input: Option<&CharBuffer>) -> Result<bool, JavaException> { self.0.can_encode_buffer(input) }
            pub fn can_encode_sequence<I: JavaSequenceAccess + ?Sized>(&self, value: Option<&I>) -> Result<bool, JavaException> {
                let value = value.ok_or_else(|| java_coder_null("Cannot invoke \"java.lang.CharSequence.toString()\" because \"cs\" is null"))?;
                // Inspect the retained original, including a synchronized
                // sequence viewed locally. This must not call Java text code.
                let original = value.java_sequence_original_reference();
                if let Some(buffer) = original.downcast_ref::<CharBuffer>() {
                    return self.0.can_encode_buffer(Some(&buffer.duplicate()));
                }
                // JDK prepares the text before entering private canEncode's
                // lifecycle checks. A SOURCE toString may throw or return null.
                let text = value.java_sequence_text_result()?.ok_or_else(|| java_coder_null("Cannot invoke \"java.lang.CharSequence.length()\" because \"csq\" is null"))?;
                let units = JavaTextView::java_text_view(&text);
                let buffer = CharBuffer::allocate(units.units().len() as i32)?;
                for unit in units.units() { buffer.put_char(JavaCodeUnit(*unit))?; }
                buffer.flip();
                self.0.can_encode_buffer(Some(&buffer))
            }
            pub fn can_encode_char(&self, value: JavaCodeUnit) -> Result<bool, JavaException> {
                // The concrete mandatory encoders override canEncode(char), so
                // this query does not mutate the lifecycle of the encoder.
                let unit = value.as_u16();
                Ok(match self.0.profile { JavaBuiltinCoderProfile::UsAscii => unit < 128, JavaBuiltinCoderProfile::Iso8859_1 => unit < 256, _ => !(0xd800..=0xdfff).contains(&unit) })
            }
            pub fn java_original_reference(&self) -> Self { self.clone() }
            pub fn java_identity_eq(&self, other: &Self) -> bool { std::sync::Arc::ptr_eq(&self.0, &other.0) }
            pub fn java_object_equals(&self, other: Option<&Self>) -> bool { other.is_some_and(|other| self.java_identity_eq(other)) }
            pub fn java_object_hash_code(&self) -> i32 { java_system_identity_hash_code(Some(self)) }
            pub fn java_original_class_name(&self) -> &'static str { self.0.profile.encoder_class() }
            pub fn java_original_class_parents(&self) -> &'static [&'static str] { if self.0.profile.is_utf16() { &["sun.nio.cs.UnicodeEncoder", "java.nio.charset.CharsetEncoder", "java.lang.Object"] } else { &["java.nio.charset.CharsetEncoder", "java.lang.Object"] } }
            pub fn get_class(&self) -> JavaClass<()> { JavaClass::literal(self.java_original_class_name()) }
            pub fn java_object_to_string(&self) -> JavaString { JavaString::from_units(self.java_object_to_string_utf16()) }
            pub fn java_object_to_string_utf16(&self) -> Vec<u16> { format!("{}@{:x}", self.java_original_class_name(), self.java_object_hash_code() as u32).encode_utf16().collect() }
        }
        impl JavaReferenceIdentity for $view { fn java_reference_identity(&self) -> *const () { std::sync::Arc::as_ptr(&self.0) as *const () } }
    }
}
java_charset_encoder_view!(
    JavaLocalCharsetEncoder,
    JavaLocalCharset,
    JavaLocalCharset::from
);
java_charset_encoder_view!(JavaSyncCharsetEncoder, JavaSyncCharset, |value| value);
pub fn java_builtin_charset_new_sync_encoder(
    profile: JavaBuiltinCoderProfile,
) -> Result<JavaSyncCharsetEncoder, JavaException> {
    Ok(JavaSyncCharsetEncoder(std::sync::Arc::new(
        JavaCharsetEncoderObject::new(profile),
    )))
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
