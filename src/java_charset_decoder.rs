struct JavaCharsetDecoderState {
    lifecycle: JavaCoderState,
    malformed: JavaCodingErrorAction,
    unmappable: JavaCodingErrorAction,
    replacement: JavaString,
    kernel: JavaBuiltinDecoderKernel,
}
struct JavaCharsetDecoderObject {
    profile: JavaBuiltinCoderProfile,
    origin: JavaSyncCharset,
    state: std::sync::Mutex<JavaCharsetDecoderState>,
}
#[derive(Clone)]
pub struct JavaLocalCharsetDecoder(std::sync::Arc<JavaCharsetDecoderObject>);
#[derive(Clone)]
pub struct JavaSyncCharsetDecoder(std::sync::Arc<JavaCharsetDecoderObject>);
impl From<JavaSyncCharsetDecoder> for JavaLocalCharsetDecoder {
    fn from(value: JavaSyncCharsetDecoder) -> Self {
        Self(value.0)
    }
}
impl JavaCharsetDecoderObject {
    fn new(profile: JavaBuiltinCoderProfile) -> Self {
        Self {
            profile,
            origin: JavaSyncCharset::from_builtin(profile.descriptor()),
            state: std::sync::Mutex::new(JavaCharsetDecoderState {
                lifecycle: JavaCoderState::Reset,
                malformed: JavaCodingErrorAction::REPORT,
                unmappable: JavaCodingErrorAction::REPORT,
                replacement: JavaString::intern_literal("\u{fffd}"),
                kernel: JavaBuiltinDecoderKernel::new(profile),
            }),
        }
    }
    fn average(&self) -> f32 {
        if self.profile.is_utf16() {
            0.5
        } else {
            1.0
        }
    }
    fn maximum(&self) -> f32 {
        1.0
    }
    fn replace_with(&self, replacement: Option<JavaString>) -> Result<(), JavaException> {
        let replacement = replacement.ok_or_else(|| {
            java_coder_argument_error("java.lang.IllegalArgumentException", "Null replacement")
        })?;
        java_coder_replacement_length(
            JavaTextView::java_text_view(&replacement).units().len(),
            self.maximum(),
        )?;
        self.state.lock().expect("decoder state").replacement = replacement.clone();
        self.impl_replace_with(replacement)
    }
    fn decode(
        &self,
        input: Option<&JavaNioByteBuffer>,
        output: Option<&CharBuffer>,
        end: bool,
    ) -> Result<JavaCoderResult, JavaException> {
        self.state
            .lock()
            .expect("decoder state")
            .lifecycle
            .enter(end)?;
        loop {
            let mut result = self.decode_loop(input, output).map_err(java_coder_loop_error)?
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
            if action == JavaCodingErrorAction::REPORT {
                return Ok(result);
            }
            if action == JavaCodingErrorAction::REPLACE {
                let units = JavaTextView::java_text_view(&replacement);
                let output = output.ok_or_else(|| {
                    java_coder_null(
                        "Cannot invoke \"java.nio.CharBuffer.remaining()\" because \"out\" is null",
                    )
                })?;
                if output.remaining() < units.units().len() as i32 {
                    return Ok(JavaCoderResult::OVERFLOW);
                }
                for unit in units.units() {
                    output.put_char(JavaCodeUnit(*unit))?;
                }
            }
            let input = input.ok_or_else(|| {
                java_coder_null(
                    "Cannot invoke \"java.nio.ByteBuffer.position()\" because \"in\" is null",
                )
            })?;
            input.set_position(input.position() + result.length()?)?;
        }
    }
    fn flush(&self, output: Option<&CharBuffer>) -> Result<JavaCoderResult, JavaException> {
        let state = self.state.lock().expect("decoder state").lifecycle;
        if state == JavaCoderState::Flushed {
            return Ok(JavaCoderResult::UNDERFLOW);
        }
        if state != JavaCoderState::End {
            return Err(java_coder_state_error(state, JavaCoderState::Flushed));
        }
        let result = self.impl_flush(output)?.ok_or_else(|| java_coder_null("Cannot invoke \"java.nio.charset.CoderResult.isUnderflow()\" because \"cr\" is null"))?;
        if result.is_underflow() {
            self.state.lock().expect("decoder state").lifecycle = JavaCoderState::Flushed;
        }
        Ok(result)
    }
    fn reset(&self) -> Result<(), JavaException> {
        self.impl_reset()?;
        self.state.lock().expect("decoder state").lifecycle = JavaCoderState::Reset;
        Ok(())
    }
    fn decode_buffer(
        &self,
        input: Option<&JavaNioByteBuffer>,
    ) -> Result<CharBuffer, JavaException> {
        let input = input.ok_or_else(|| {
            java_coder_null(
                "Cannot invoke \"java.nio.ByteBuffer.remaining()\" because \"in\" is null",
            )
        })?;
        let mut capacity = (input.remaining() as f32 * self.average()) as i32;
        let mut output = CharBuffer::allocate(capacity)?;
        if capacity == 0 && !input.has_remaining() {
            return Ok(output);
        }
        self.reset()?;
        loop {
            let result = if input.has_remaining() {
                self.decode(Some(input), Some(&output), true)?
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
impl JavaCharsetDecoderCallbacks for JavaCharsetDecoderObject {
    fn decode_loop(
        &self,
        input: Option<&JavaNioByteBuffer>,
        output: Option<&CharBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException> {
        java_builtin_decode_loop(
            self.profile,
            &mut self.state.lock().expect("decoder state").kernel,
            input,
            output,
        )
        .map(Some)
    }
    fn impl_flush(&self, _: Option<&CharBuffer>) -> Result<Option<JavaCoderResult>, JavaException> {
        Ok(Some(JavaCoderResult::UNDERFLOW))
    }
    fn impl_reset(&self) -> Result<(), JavaException> {
        self.state.lock().expect("decoder state").kernel =
            JavaBuiltinDecoderKernel::new(self.profile);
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
    ($view:ident, $charset:ty, $origin:expr) => {
        impl $view {
            pub fn charset(&self) -> Option<$charset> {
                Some(($origin)(self.0.origin.clone()))
            }
            pub fn average_chars_per_byte(&self) -> f32 {
                self.0.average()
            }
            pub fn max_chars_per_byte(&self) -> f32 {
                self.0.maximum()
            }
            pub fn replacement(&self) -> Option<JavaString> {
                Some(
                    self.0
                        .state
                        .lock()
                        .expect("decoder state")
                        .replacement
                        .clone(),
                )
            }
            pub fn replace_with(&self, value: Option<JavaString>) -> Result<Self, JavaException> {
                self.0.replace_with(value)?;
                Ok(self.clone())
            }
            pub fn malformed_input_action(
                &self,
            ) -> Result<Option<JavaCodingErrorAction>, JavaException> {
                Ok(Some(self.0.state.lock().expect("decoder state").malformed))
            }
            pub fn unmappable_character_action(
                &self,
            ) -> Result<Option<JavaCodingErrorAction>, JavaException> {
                Ok(Some(self.0.state.lock().expect("decoder state").unmappable))
            }
            pub fn on_malformed_input(
                &self,
                action: Option<JavaCodingErrorAction>,
            ) -> Result<Self, JavaException> {
                let action = java_coder_action(action)?;
                self.0.state.lock().expect("decoder state").malformed = action;
                self.0.impl_on_malformed_input(action)?;
                Ok(self.clone())
            }
            pub fn on_unmappable_character(
                &self,
                action: Option<JavaCodingErrorAction>,
            ) -> Result<Self, JavaException> {
                let action = java_coder_action(action)?;
                self.0.state.lock().expect("decoder state").unmappable = action;
                self.0.impl_on_unmappable_character(action)?;
                Ok(self.clone())
            }
            pub fn reset(&self) -> Result<Self, JavaException> {
                self.0.reset()?;
                Ok(self.clone())
            }
            pub fn decode(
                &self,
                input: Option<&JavaNioByteBuffer>,
                output: Option<&CharBuffer>,
                end: bool,
            ) -> Result<JavaCoderResult, JavaException> {
                self.0.decode(input, output, end)
            }
            pub fn flush(
                &self,
                output: Option<&CharBuffer>,
            ) -> Result<JavaCoderResult, JavaException> {
                self.0.flush(output)
            }
            pub fn decode_buffer(
                &self,
                input: Option<&JavaNioByteBuffer>,
            ) -> Result<CharBuffer, JavaException> {
                self.0.decode_buffer(input)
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
                std::sync::Arc::ptr_eq(&self.0, &other.0)
            }
            pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
                other.is_some_and(|other| self.java_identity_eq(other))
            }
            pub fn java_object_hash_code(&self) -> i32 {
                java_system_identity_hash_code(Some(self))
            }
            pub fn java_original_class_name(&self) -> &'static str {
                self.0.profile.decoder_class()
            }
            pub fn java_original_class_parents(&self) -> &'static [&'static str] {
                if self.0.profile.is_utf16() {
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
        impl JavaReferenceIdentity for $view {
            fn java_reference_identity(&self) -> *const () {
                std::sync::Arc::as_ptr(&self.0) as *const ()
            }
        }
    };
}
java_charset_decoder_view!(
    JavaLocalCharsetDecoder,
    JavaLocalCharset,
    JavaLocalCharset::from
);
java_charset_decoder_view!(JavaSyncCharsetDecoder, JavaSyncCharset, |value| value);
pub fn java_builtin_charset_new_sync_decoder(
    profile: JavaBuiltinCoderProfile,
) -> Result<JavaSyncCharsetDecoder, JavaException> {
    Ok(JavaSyncCharsetDecoder(std::sync::Arc::new(
        JavaCharsetDecoderObject::new(profile),
    )))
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
