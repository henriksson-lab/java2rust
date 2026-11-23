// Finite native Writer/PrintStream adapter. SOURCE virtual writer admission
// needs its own owning operation adapter; this type does not manufacture one.
type JavaPrintWriterText = __JAVA_PRINT_WRITER_TEXT__;

fn java_print_writer_literal(text: &'static str) -> JavaPrintWriterText {
    __JAVA_PRINT_WRITER_LITERAL__
}
fn java_print_writer_from_managed(value: JavaString) -> JavaPrintWriterText {
    __JAVA_PRINT_WRITER_FROM_MANAGED__
}
fn java_print_writer_from_units(units: Vec<u16>) -> JavaPrintWriterText {
    __JAVA_PRINT_WRITER_FROM_UNITS__
}
fn java_print_writer_line_separator() -> JavaPrintWriterText {
    static TEXT: std::sync::OnceLock<JavaPrintWriterText> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| __JAVA_PRINT_WRITER_LINE_SEPARATOR__).clone()
}

// Writer.lock retains the actual delegate object. Separate wrappers over the
// same writer must coordinate, including when their callbacks reenter them.
fn java_print_writer_delegate_monitor(writer: &Writer) -> std::sync::Arc<JavaMonitor> {
    static MONITORS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<usize, std::sync::Weak<JavaMonitor>>>> = std::sync::OnceLock::new();
    let identity = writer.java_reference_identity() as usize;
    let mut monitors = MONITORS.get_or_init(Default::default).lock().unwrap_or_else(|error| error.into_inner());
    if let Some(monitor) = monitors.get(&identity).and_then(std::sync::Weak::upgrade) { return monitor; }
    if monitors.len() > 1024 { monitors.retain(|_, monitor| monitor.strong_count() != 0); }
    let monitor = std::sync::Arc::new(JavaMonitor::new());
    monitors.insert(identity, std::sync::Arc::downgrade(&monitor));
    monitor
}

#[derive(Clone)]
struct JavaNativePrintWriterDelegate {
    writer: Writer,
    monitor: std::sync::Arc<JavaMonitor>,
    print_stream: Option<PrintStream>,
}
impl java_print_writer_core::JavaPrintWriterDelegate for JavaNativePrintWriterDelegate {
    type Text = JavaPrintWriterText;
    type Error = JavaException;
    fn with_lock<R>(&self, action: impl FnOnce() -> R) -> R {
        let _guard = self.monitor.enter(); action()
    }
    fn literal_text(&self, text: &'static str) -> Self::Text { java_print_writer_literal(text) }
    fn write_string_range(&self, text: &Self::Text, offset: i32, length: i32) -> Result<(), JavaException> {
        self.writer.write_java_string_range(text, offset, length)
    }
    fn write_string_whole(&self, text: &Self::Text) -> Result<(), JavaException> { self.writer.write_java_string(text) }
    fn text_len(&self, text: &Self::Text) -> i32 { __JAVA_PRINT_WRITER_LENGTH__ }
    fn flush(&self) -> Result<(), JavaException> { self.writer.flush() }
    fn close(&self) -> Result<(), JavaException> { self.writer.close() }
    fn nested_print_writer_error(&self) -> Option<Result<bool, JavaException>> {
        match &self.writer { Writer::Print(writer) => Some(writer.check_error_result()), _ => None }
    }
    fn print_stream_error(&self) -> Option<Result<bool, JavaException>> {
        self.print_stream.as_ref().map(|stream| Ok(stream.check_error()))
    }
    fn classify(&self, error: &JavaException) -> java_print_writer_core::JavaPrintWriterFailureKind {
        use java_print_writer_core::JavaPrintWriterFailureKind;
        if error.is_instance(&["java.io.InterruptedIOException"]) { JavaPrintWriterFailureKind::Interrupted }
        else if error.is_instance(&["java.io.IOException"]) { JavaPrintWriterFailureKind::Io }
        else { JavaPrintWriterFailureKind::Propagate }
    }
    fn interrupt_current_thread(&self) { java_io_interrupt_current_thread(); }
    fn closed_error(&self) -> JavaException { JavaException::new("IOException", "Stream closed") }
    fn null_out_error(&self) -> JavaException {
        JavaException::new("NullPointerException", "Cannot invoke \"java.io.Writer.flush()\" because \"this.out\" is null")
    }
}

#[derive(Clone, Default)]
pub struct JavaIoPrintWriter {
    original: Option<java_print_writer_core::JavaPrintWriterCore<JavaNativePrintWriterDelegate>>,
}
impl JavaIoPrintWriter {
    fn state(&self) -> &java_print_writer_core::JavaPrintWriterCore<JavaNativePrintWriterDelegate> {
        self.original.as_ref().expect("unsupported unborn native PrintWriter")
    }
    fn from_delegate(writer: Writer, print_stream: Option<PrintStream>, auto_flush: bool) -> Self {
        let monitor = java_print_writer_delegate_monitor(&writer);
        let delegate = JavaNativePrintWriterDelegate { writer, monitor, print_stream };
        Self { original: Some(java_print_writer_core::JavaPrintWriterCore::new(
            delegate, auto_flush, java_print_writer_line_separator())) }
    }
    pub fn from_writer_result(writer: Option<Writer>, auto_flush: bool) -> Result<Self, JavaException> {
        let writer = writer.ok_or_else(|| JavaException::new("NullPointerException",
            "Cannot invoke \"Object.getClass()\" because \"writer\" is null"))?;
        Ok(Self::from_delegate(writer, None, auto_flush))
    }
    pub fn from_output_stream_result(stream: Option<OutputStream>, auto_flush: bool) -> Result<Self, JavaException> {
        let stream = stream.ok_or_else(|| JavaException::from_constructor("NullPointerException", None, None))?;
        let print_stream = stream.original_print_stream();
        let writer = BufferedWriter::new(OutputStreamWriter::from_stream(stream), 8192)?;
        Ok(Self::from_delegate(writer.into(), print_stream, auto_flush))
    }
    pub fn java_reference_identity(&self) -> *const () { self.state().identity() }
    pub fn java_original_reference(&self) -> Self { let _ = self.state(); self.clone() }
    pub fn java_sync_original_reference(&self) -> Self { self.java_original_reference() }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        let state = self.state(); other.is_some_and(|other| state.same_reference(other.state()))
    }
    pub fn java_object_hash_code(&self) -> i32 { self.java_reference_identity() as usize as i32 }
    pub fn java_original_class_name(&self) -> &'static str { let _ = self.state(); "java.io.PrintWriter" }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        let _ = self.state();
        &["java.lang.Object", "java.io.Writer", "java.lang.Appendable", "java.io.Closeable", "java.io.Flushable", "java.lang.AutoCloseable"]
    }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
        format!("java.io.PrintWriter@{:x}", self.java_object_hash_code() as u32).encode_utf16().collect()
    }
    pub fn write_java_string_result(&self, text: &JavaPrintWriterText) -> Result<(), JavaException> {
        self.state().write_string_range(text, 0, text.java_text_length())
    }
    pub fn write_text_result<T: JavaWriterTextInput>(&self, text: T) -> Result<(), JavaException> {
        let text = java_writer_required_text(&text)?;
        self.write_java_string_result(&java_print_writer_from_units(text.units().to_vec()))
    }
    pub fn write_chars_result<T: JavaWriterTextInput>(&self, text: T) -> Result<(), JavaException> {
        // The inherited whole-array overload evaluates array.length before
        // entering PrintWriter.write(char[],off,len), even on a closed PW.
        let text = java_writer_required_text(&text)?.into_owned();
        self.state().write_delegate(|delegate| delegate.writer.write_chars(text))
    }
    pub fn write_text_range_result<T: JavaWriterTextInput>(&self, text: T, offset: i32, length: i32) -> Result<(), JavaException> {
        self.state().write_delegate(|delegate| delegate.writer.write_string_3(text, offset, length))
    }
    pub fn write_chars_range_result<T: JavaWriterTextInput>(&self, text: T, offset: i32, length: i32) -> Result<(), JavaException> {
        self.state().write_delegate(|delegate| delegate.writer.write_3(text, offset, length))
    }
    pub fn write_int_result(&self, value: i32) -> Result<(), JavaException> {
        self.state().write_delegate(|delegate| delegate.writer.write_int(value))
    }
    pub fn print_string_result(&self, text: Option<JavaPrintWriterText>) -> Result<(), JavaException> {
        self.state().print_string(text.as_ref())
    }
    pub fn println_string_result(&self, text: Option<JavaPrintWriterText>) -> Result<(), JavaException> {
        self.state().println_string(text.as_ref())
    }
    pub fn println_object_with_result<F>(&self, convert: F) -> Result<(), JavaException>
    where F: FnOnce() -> Result<Option<JavaPrintWriterText>, JavaException> {
        self.state().println_object(convert)
    }
    pub fn write_string_range_result(&self, text: &JavaPrintWriterText, offset: i32, length: i32) -> Result<(), JavaException> {
        self.state().write_string_range(text, offset, length)
    }
    pub fn new_line_result(&self) -> Result<(), JavaException> { self.state().new_line() }
    pub fn flush_result(&self) -> Result<(), JavaException> { self.state().flush() }
    pub fn close_result(&self) -> Result<(), JavaException> { self.state().close() }
    pub fn check_error_result(&self) -> Result<bool, JavaException> { self.state().check_error() }
    pub fn set_error(&self) { self.state().set_error(); }
    pub fn clear_error(&self) { self.state().clear_error(); }
    pub fn flush(&self) { self.flush_result().unwrap_or_else(|error| std::panic::panic_any(error)); }
    pub fn close(&self) { self.close_result().unwrap_or_else(|error| std::panic::panic_any(error)); }
    pub fn check_error(&self) -> bool { self.check_error_result().unwrap_or_else(|error| std::panic::panic_any(error)) }
}
impl std::fmt::Debug for JavaIoPrintWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.original { Some(state) => f.debug_tuple("PrintWriter").field(&state.identity()).finish(), None => f.write_str("PrintWriter(unborn)") }
    }
}
impl PartialEq for JavaIoPrintWriter { fn eq(&self, other: &Self) -> bool { self.java_object_equals(Some(other)) } }
impl Eq for JavaIoPrintWriter {}
impl std::hash::Hash for JavaIoPrintWriter {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) { std::hash::Hash::hash(&self.java_reference_identity(), state); }
}

impl std::fmt::Display for JavaIoPrintWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&format!("java.io.PrintWriter@{:x}", self.java_object_hash_code() as u32))
    }
}
