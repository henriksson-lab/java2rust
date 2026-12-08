// Shared native coder state. Only the six certified StandardCharsets factory
// producers may select these kernels; this enum is not a name/provider lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaBuiltinCoderProfile {
    UsAscii,
    Iso8859_1,
    Utf8,
    Utf16,
    Utf16Be,
    Utf16Le,
}
impl JavaBuiltinCoderProfile {
    fn descriptor(self) -> JavaNioCharsetCharset {
        JavaNioCharsetCharset::new(match self {
            Self::UsAscii => "US-ASCII",
            Self::Iso8859_1 => "ISO-8859-1",
            Self::Utf8 => "UTF-8",
            Self::Utf16 => "UTF-16",
            Self::Utf16Be => "UTF-16BE",
            Self::Utf16Le => "UTF-16LE",
        })
    }
    fn encoder_class(self) -> &'static str {
        match self {
            Self::UsAscii => "sun.nio.cs.US_ASCII$Encoder",
            Self::Iso8859_1 => "sun.nio.cs.ISO_8859_1$Encoder",
            Self::Utf8 => "sun.nio.cs.UTF_8$Encoder",
            Self::Utf16 => "sun.nio.cs.UTF_16$Encoder",
            Self::Utf16Be => "sun.nio.cs.UTF_16BE$Encoder",
            Self::Utf16Le => "sun.nio.cs.UTF_16LE$Encoder",
        }
    }
    fn decoder_class(self) -> &'static str {
        match self {
            Self::UsAscii => "sun.nio.cs.US_ASCII$Decoder",
            Self::Iso8859_1 => "sun.nio.cs.ISO_8859_1$Decoder",
            Self::Utf8 => "sun.nio.cs.UTF_8$Decoder",
            Self::Utf16 => "sun.nio.cs.UTF_16$Decoder",
            Self::Utf16Be => "sun.nio.cs.UTF_16BE$Decoder",
            Self::Utf16Le => "sun.nio.cs.UTF_16LE$Decoder",
        }
    }
    fn is_utf16(self) -> bool {
        matches!(self, Self::Utf16 | Self::Utf16Be | Self::Utf16Le)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JavaCoderState {
    Reset,
    Coding,
    End,
    Flushed,
}
impl JavaCoderState {
    fn name(self) -> &'static str {
        match self {
            Self::Reset => "RESET",
            Self::Coding => "CODING",
            Self::End => "CODING_END",
            Self::Flushed => "FLUSHED",
        }
    }
    fn enter(&mut self, end: bool) -> Result<(), JavaException> {
        let next = if end { Self::End } else { Self::Coding };
        if !matches!(*self, Self::Reset | Self::Coding) && !(end && *self == Self::End) {
            return Err(java_coder_state_error(*self, next));
        }
        *self = next;
        Ok(())
    }
}
fn java_coder_state_error(current: JavaCoderState, next: JavaCoderState) -> JavaException {
    java_coder_argument_error(
        "java.lang.IllegalStateException",
        &format!(
            "Current state = {}, new state = {}",
            current.name(),
            next.name()
        ),
    )
}
fn java_coder_argument_error(class: &'static str, text: &str) -> JavaException {
    JavaException::from_constructor(
        class,
        Some(JavaString::from_units(text.encode_utf16().collect())),
        None,
    )
}
fn java_coder_null(text: &str) -> JavaException {
    java_coder_argument_error("java.lang.NullPointerException", text)
}
fn java_coder_loop_error(error: JavaException) -> JavaException {
    if error.is_instance(&["java.lang.RuntimeException"]) {
        match error.to_string_result() {
            Ok(text) => JavaException::from_initialized_cause_constructor(
                "java.nio.charset.CoderMalfunctionError",
                text,
                Some(error),
            ),
            Err(thrown) => thrown,
        }
    } else {
        error
    }
}
fn java_coder_action(
    action: Option<JavaCodingErrorAction>,
) -> Result<JavaCodingErrorAction, JavaException> {
    action.ok_or_else(|| {
        java_coder_argument_error("java.lang.IllegalArgumentException", "Null action")
    })
}
fn java_coder_replacement_length(length: usize, maximum: f32) -> Result<(), JavaException> {
    if length == 0 {
        return Err(java_coder_argument_error(
            "java.lang.IllegalArgumentException",
            "Empty replacement",
        ));
    }
    if length as f32 > maximum {
        return Err(java_coder_argument_error(
            "java.lang.IllegalArgumentException",
            "Replacement too long",
        ));
    }
    Ok(())
}
fn java_coder_malformed(length: i32) -> JavaCoderResult {
    JavaCoderResult::malformed_for_length(length).expect("positive native malformed length")
}
fn java_coder_unmappable(length: i32) -> JavaCoderResult {
    JavaCoderResult::unmappable_for_length(length).expect("positive native unmappable length")
}
// All callback methods are required. No optional capability or successful
// placeholder can turn a future SOURCE owner into an executable coder.
// These protocols own buffer headers; implementations must release payload/base
// loans before invoking compiled Java hooks. No SOURCE adapter is installed here.
pub trait JavaCharsetEncoderCallbacks {
    fn encode_loop(
        &self,
        input: Option<&CharBuffer>,
        output: Option<&JavaNioByteBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException>;
    fn impl_flush(
        &self,
        output: Option<&JavaNioByteBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException>;
    fn impl_reset(&self) -> Result<(), JavaException>;
    fn impl_replace_with(
        &self,
        replacement: std::sync::Arc<std::sync::Mutex<Vec<i8>>>,
    ) -> Result<(), JavaException>;
    fn impl_on_malformed_input(&self, action: JavaCodingErrorAction) -> Result<(), JavaException>;
    fn impl_on_unmappable_character(
        &self,
        action: JavaCodingErrorAction,
    ) -> Result<(), JavaException>;
    fn is_legal_replacement(
        &self,
        replacement: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
    ) -> Result<bool, JavaException>;
}
pub trait JavaCharsetDecoderCallbacks {
    fn decode_loop(
        &self,
        input: Option<&JavaNioByteBuffer>,
        output: Option<&CharBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException>;
    fn impl_flush(
        &self,
        output: Option<&CharBuffer>,
    ) -> Result<Option<JavaCoderResult>, JavaException>;
    fn impl_reset(&self) -> Result<(), JavaException>;
    fn impl_replace_with(&self, replacement: JavaString) -> Result<(), JavaException>;
    fn impl_on_malformed_input(&self, action: JavaCodingErrorAction) -> Result<(), JavaException>;
    fn impl_on_unmappable_character(
        &self,
        action: JavaCodingErrorAction,
    ) -> Result<(), JavaException>;
}
