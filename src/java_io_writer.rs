pub trait JavaWriterTextInput {
    fn java_writer_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>>;
}
impl<T: JavaTextView + ?Sized> JavaWriterTextInput for T {
    fn java_writer_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>> {
        Some(self.java_text_view())
    }
}
impl<T: JavaTextView> JavaWriterTextInput for Option<T> {
    fn java_writer_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>> {
        self.as_ref().map(JavaTextView::java_text_view)
    }
}
impl<T: JavaTextView> JavaWriterTextInput for &Option<T> {
    fn java_writer_text(&self) -> Option<std::borrow::Cow<'_, JavaUtf16>> {
        self.as_ref().map(JavaTextView::java_text_view)
    }
}
fn java_writer_required_text<T: JavaWriterTextInput + ?Sized>(
    value: &T,
) -> Result<std::borrow::Cow<'_, JavaUtf16>, JavaException> {
    value
        .java_writer_text()
        .ok_or_else(|| JavaException::from_constructor("NullPointerException", None, None))
}
fn java_writer_nullable_string<T: JavaWriterTextInput + ?Sized>(
    value: &T,
) -> std::borrow::Cow<'_, JavaUtf16> {
    value
        .java_writer_text()
        .unwrap_or_else(|| std::borrow::Cow::Owned(JavaUtf16::from_scalar("null")))
}
fn java_writer_checked_range(
    text: &JavaUtf16,
    offset: i32,
    length: i32,
    class: &'static str,
) -> Result<JavaUtf16, JavaException> {
    let error = || JavaException::new(class, "Writer character range out of bounds");
    if offset < 0 || length < 0 {
        return Err(error());
    }
    let end = offset.checked_add(length).ok_or_else(error)?;
    text.substring(offset, end).map_err(|_| error())
}

// java2rust-writer-encoder-factory-needed
// This common carrier has no dependency on the charset codebook crate.
pub trait JavaWriterEncoder: std::fmt::Debug + Send {
    fn encode_into(&mut self, input: &[u16], output: &mut [u8], end: bool) -> JavaUtf8EncodeStep;
    fn finish_into(&mut self, output: &mut [u8]) -> JavaUtf8EncodeStep;
    fn max_bytes_per_char(&self) -> f32;
}

pub trait JavaWriterCharsetInput {
    fn java_writer_encoder(self) -> Result<Box<dyn JavaWriterEncoder>, JavaException>;
}

#[derive(Debug, Default)]
struct JavaDefaultWriterEncoder {
    final_input: bool,
    finished: bool,
}
impl JavaWriterEncoder for JavaDefaultWriterEncoder {
    fn encode_into(&mut self, input: &[u16], output: &mut [u8], end: bool) -> JavaUtf8EncodeStep {
        assert!(!self.finished, "encoding after final flush");
        let step = java_utf8_encode_into(input, output, end);
        self.final_input = end && step.status == JavaUtf8EncodeStatus::Underflow;
        step
    }
    fn finish_into(&mut self, _output: &mut [u8]) -> JavaUtf8EncodeStep {
        assert!(self.final_input, "flush before final input underflow");
        self.finished = true;
        JavaUtf8EncodeStep {
            consumed: 0,
            produced: 0,
            status: JavaUtf8EncodeStatus::Underflow,
        }
    }
    fn max_bytes_per_char(&self) -> f32 {
        JAVA_UTF8_MAX_BYTES_PER_CHAR
    }
}

#[derive(Debug)]
struct JavaOutputWriterState {
    encoder: Box<dyn JavaWriterEncoder>,
    bytes: Vec<u8>,
    position: usize,
    limit: usize,
    leftover: Option<u16>,
    closed: bool,
}
impl JavaOutputWriterState {
    fn new(encoder: Box<dyn JavaWriterEncoder>) -> Self {
        Self {
            encoder,
            bytes: vec![0; 512],
            position: 0,
            limit: 512,
            leftover: None,
            closed: false,
        }
    }
    fn ensure_open(&self) -> Result<(), JavaException> {
        if self.closed {
            Err(JavaException::new("IOException", "Stream closed"))
        } else {
            Ok(())
        }
    }
    fn encode(&mut self, input: &[u16], end: bool) -> JavaUtf8EncodeStep {
        let step = self
            .encoder
            .encode_into(input, &mut self.bytes[self.position..self.limit], end);
        self.position += step.produced;
        step
    }
    fn drain(&mut self, stream: &OutputStream) -> Result<(), JavaException> {
        // ByteBuffer.flip precedes the sink call. On an exception it remains
        // flipped; a later write must not append to a fictitious cleared buffer.
        self.limit = self.position;
        self.position = 0;
        if self.limit > 0 {
            stream.write_bytes(&self.bytes[..self.limit])?;
        }
        self.limit = self.bytes.len();
        Ok(())
    }
    fn grow(&mut self, remaining: usize, stream: &OutputStream) -> Result<(), JavaException> {
        let requested = (remaining as i32)
            .wrapping_mul(self.encoder.max_bytes_per_char().round() as i32)
            .min(8192);
        if requested > self.bytes.len() as i32 {
            self.drain(stream)?;
            self.bytes = vec![0; requested as usize];
            self.position = 0;
            self.limit = self.bytes.len();
        }
        Ok(())
    }
    fn flush_leftover(
        &mut self,
        input: &mut &[u16],
        end: bool,
        stream: &OutputStream,
    ) -> Result<(), JavaException> {
        if self.leftover.is_none() && !end {
            return Ok(());
        }
        let mut pair = [0; 2];
        let mut length = 0;
        if let Some(unit) = self.leftover {
            pair[0] = unit;
            length = 1;
        }
        if let Some((&unit, rest)) = input.split_first() {
            pair[length] = unit;
            length += 1;
            *input = rest;
        }
        let mut read = 0;
        loop {
            let step = self.encode(&pair[read..length], end);
            read += step.consumed;
            if step.status == JavaUtf8EncodeStatus::Overflow {
                self.drain(stream)?;
                continue;
            }
            if read < length {
                self.leftover = Some(pair[read]);
                if let Some((&next, rest)) = input.split_first() {
                    pair[0] = pair[read];
                    pair[1] = next;
                    length = 2;
                    read = 0;
                    *input = rest;
                    continue;
                }
                return Ok(());
            }
            self.leftover = None;
            return Ok(());
        }
    }
    fn write(&mut self, mut input: &[u16], stream: &OutputStream) -> Result<(), JavaException> {
        self.ensure_open()?;
        self.flush_leftover(&mut input, false, stream)?;
        self.grow(input.len(), stream)?;
        while !input.is_empty() {
            let step = self.encode(input, false);
            input = &input[step.consumed..];
            if step.status == JavaUtf8EncodeStatus::Overflow {
                self.drain(stream)?;
            } else {
                if let Some(&last) = input.first() {
                    assert_eq!(input.len(), 1, "encoder underflow retained multiple units");
                    self.leftover = Some(last);
                }
                break;
            }
        }
        Ok(())
    }
    fn close(&mut self, stream: &OutputStream) -> Result<(), JavaException> {
        if self.closed {
            return Ok(());
        }
        let result = (|| {
            self.flush_leftover(&mut &[][..], true, stream)?;
            loop {
                let step = self
                    .encoder
                    .finish_into(&mut self.bytes[self.position..self.limit]);
                self.position += step.produced;
                if step.status == JavaUtf8EncodeStatus::Underflow {
                    break;
                }
                self.drain(stream)?;
            }
            if self.position > 0 {
                self.drain(stream)?;
            }
            let flush = stream.flush();
            let close = stream.close();
            close.and(flush)
        })();
        // JDK lockedClose marks the writer closed even when implClose throws.
        self.closed = true;
        result
    }
}

#[derive(Clone, Debug)]
pub struct OutputStreamWriter {
    stream: OutputStream,
    encoder: std::sync::Arc<std::sync::Mutex<JavaOutputWriterState>>,
}
impl Default for OutputStreamWriter {
    fn default() -> Self {
        Self::from_stream(OutputStream::default())
    }
}
impl OutputStreamWriter {
    fn from_stream(stream: OutputStream) -> Self {
        Self::from_encoder(stream, Box::<JavaDefaultWriterEncoder>::default())
    }
    fn from_encoder(stream: OutputStream, encoder: Box<dyn JavaWriterEncoder>) -> Self {
        Self {
            stream,
            encoder: std::sync::Arc::new(std::sync::Mutex::new(JavaOutputWriterState::new(
                encoder,
            ))),
        }
    }
    pub fn new<S: JavaIntoOutputStream>(stream: S) -> Result<Self, JavaException> {
        Ok(Self::from_stream(stream.into_output_stream_result()?))
    }
    pub fn new_1<S: JavaIntoOutputStream>(stream: S) -> Result<Self, JavaException> {
        Self::new(stream)
    }
    pub fn new_2<S: JavaIntoOutputStream, C: JavaWriterCharsetInput>(
        stream: S,
        charset: C,
    ) -> Result<Self, JavaException> {
        let stream = stream.into_output_stream_result()?;
        let encoder = charset.java_writer_encoder()?;
        Ok(Self::from_encoder(stream, encoder))
    }
    pub fn write<T: JavaWriterTextInput>(&self, value: T) -> Result<(), JavaException> {
        let text = java_writer_required_text(&value)?;
        self.encoder
            .lock()
            .expect("Java writer mutex poisoned")
            .write(text.units(), &self.stream)
    }
    pub fn write_chars<T: JavaWriterTextInput>(&self, value: T) -> Result<(), JavaException> {
        self.write(value)
    }
    pub fn write_string_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        let text = java_writer_required_text(&value)?;
        self.write(java_writer_checked_range(
            &text,
            offset,
            length,
            "StringIndexOutOfBoundsException",
        )?)
    }
    pub fn write_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        let mut state = self.encoder.lock().expect("Java writer mutex poisoned");
        state.ensure_open()?;
        let text = java_writer_char_range(value, offset, length)?;
        state.write(text.units(), &self.stream)
    }
    pub fn write_int(&self, value: i32) -> Result<(), JavaException> {
        self.write(JavaUtf16::from_units(vec![value as u16]))
    }
    fn drain_bytes(&self) -> Result<(), JavaException> {
        let mut state = self.encoder.lock().expect("Java writer mutex poisoned");
        state.ensure_open()?;
        if state.position > 0 {
            state.drain(&self.stream)?;
        }
        Ok(())
    }
    pub fn flush(&self) -> Result<(), JavaException> {
        self.drain_bytes()?;
        self.stream.flush()
    }
    pub fn close(&self) -> Result<(), JavaException> {
        self.encoder
            .lock()
            .expect("Java writer mutex poisoned")
            .close(&self.stream)
    }
}
impl PartialEq for OutputStreamWriter {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.encoder, &other.encoder)
    }
}
impl Eq for OutputStreamWriter {}
impl std::hash::Hash for OutputStreamWriter {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::sync::Arc::as_ptr(&self.encoder).hash(state);
    }
}

#[derive(Clone, Debug, Default)]
pub struct StringWriter {
    value: std::sync::Arc<std::sync::Mutex<JavaUtf16>>,
}

impl StringWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write<S: JavaWriterTextInput>(&self, value: S) -> Result<(), JavaException> {
        let text = java_writer_nullable_string(&value);
        self.value
            .lock()
            .expect("Java StringWriter mutex poisoned")
            .push_text(&text);
        Ok(())
    }

    pub fn write_chars<T: JavaWriterTextInput>(&self, value: T) -> Result<(), JavaException> {
        let text = java_writer_required_text(&value)?;
        self.write(text.into_owned())
    }

    pub fn write_string_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        let text = java_writer_nullable_string(&value);
        self.write(java_writer_checked_range(
            &text,
            offset,
            length,
            "IndexOutOfBoundsException",
        )?)
    }

    pub fn write_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        self.write(java_writer_char_range(value, offset, length)?)
    }

    pub fn write_int(&self, value: i32) -> Result<(), JavaException> {
        self.write(JavaUtf16::from_units(vec![value as u16]))
    }
    pub fn flush(&self) -> Result<(), JavaException> {
        Ok(())
    }
    pub fn close(&self) -> Result<(), JavaException> {
        Ok(())
    }
    pub fn to_string(&self) -> JavaString {
        JavaString::from_payload(
            self.value
                .lock()
                .expect("Java StringWriter mutex poisoned")
                .clone(),
        )
    }
}

impl PartialEq for StringWriter {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.value, &other.value)
    }
}

impl Eq for StringWriter {}

impl std::hash::Hash for StringWriter {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::sync::Arc::as_ptr(&self.value).hash(state);
    }
}

impl std::fmt::Display for StringWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        java_native_format_text(f, &self.to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Writer {
    OutputStream(OutputStreamWriter),
    String(StringWriter),
    Buffered(BufferedWriter),
    Print(JavaIoPrintWriter),
}
impl Default for Writer {
    fn default() -> Self {
        Self::OutputStream(OutputStreamWriter::default())
    }
}
impl Writer {
    /// Retain the Java String header across native Writer/PrintWriter dispatch.
    /// Generic text/char inputs are value snapshots and use the other methods.
    pub fn write_java_string(&self, text: &JavaPrintWriterText) -> Result<(), JavaException> {
        match self { Self::Print(writer) => writer.write_java_string_result(text), _ => self.write(text) }
    }
    pub fn write_java_string_range(&self, text: &JavaPrintWriterText, offset: i32, length: i32) -> Result<(), JavaException> {
        match self { Self::Print(writer) => writer.write_string_range_result(text, offset, length),
            _ => self.write_string_3(text, offset, length) }
    }

    pub fn write_int(&self, value: i32) -> Result<(), JavaException> {
        match self {
            Self::OutputStream(w) => w.write_int(value),
            Self::String(w) => w.write_int(value),
            Self::Buffered(w) => w.write_int(value),
            Self::Print(w) => w.write_int_result(value),
        }
    }
    pub fn write<T: JavaWriterTextInput>(&self, value: T) -> Result<(), JavaException> {
        match self {
            Self::OutputStream(w) => w.write(value),
            Self::String(w) => w.write(value),
            Self::Buffered(w) => w.write(value),
            Self::Print(w) => w.write_text_result(value),
        }
    }
    pub fn write_chars<T: JavaWriterTextInput>(&self, value: T) -> Result<(), JavaException> {
        match self {
            Self::OutputStream(w) => w.write_chars(value),
            Self::String(w) => w.write_chars(value),
            Self::Buffered(w) => w.write_chars(value),
            Self::Print(w) => w.write_chars_result(value),
        }
    }
    pub fn write_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        match self {
            Self::OutputStream(w) => w.write_3(value, offset, length),
            Self::String(w) => w.write_3(value, offset, length),
            Self::Buffered(w) => w.write_3(value, offset, length),
            Self::Print(w) => w.write_chars_range_result(value, offset, length),
        }
    }
    pub fn write_string_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        match self {
            Self::OutputStream(w) => w.write_string_3(value, offset, length),
            Self::String(w) => w.write_string_3(value, offset, length),
            Self::Buffered(w) => w.write_string_3(value, offset, length),
            Self::Print(w) => w.write_text_range_result(value, offset, length),
        }
    }
    pub fn flush(&self) -> Result<(), JavaException> {
        match self {
            Self::OutputStream(w) => w.flush(),
            Self::String(w) => w.flush(),
            Self::Buffered(w) => w.flush(),
            Self::Print(w) => w.flush_result(),
        }
    }
    pub fn close(&self) -> Result<(), JavaException> {
        match self {
            Self::OutputStream(w) => w.close(),
            Self::String(w) => w.close(),
            Self::Buffered(w) => w.close(),
            Self::Print(w) => w.close_result(),
        }
    }
}
impl From<OutputStreamWriter> for Writer {
    fn from(w: OutputStreamWriter) -> Self {
        Self::OutputStream(w)
    }
}
impl From<StringWriter> for Writer {
    fn from(w: StringWriter) -> Self {
        Self::String(w)
    }
}
impl From<JavaIoPrintWriter> for Writer {
    fn from(writer: JavaIoPrintWriter) -> Self { Self::Print(writer) }
}
impl From<BufferedWriter> for Writer {
    fn from(w: BufferedWriter) -> Self {
        Self::Buffered(w)
    }
}
impl std::fmt::Display for Writer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::String(w) => std::fmt::Display::fmt(w, f),
            _ => write!(f, "java.io.Writer@0"),
        }
    }
}
pub trait JavaIntoWriter {
    fn into_java_writer(self) -> Result<Writer, JavaException>;
}
impl JavaIntoWriter for Writer {
    fn into_java_writer(self) -> Result<Writer, JavaException> {
        Ok(self)
    }
}
impl JavaIntoWriter for OutputStreamWriter {
    fn into_java_writer(self) -> Result<Writer, JavaException> {
        Ok(self.into())
    }
}
impl JavaIntoWriter for StringWriter {
    fn into_java_writer(self) -> Result<Writer, JavaException> {
        Ok(self.into())
    }
}
impl JavaIntoWriter for JavaIoPrintWriter {
    fn into_java_writer(self) -> Result<Writer, JavaException> { Ok(self.into()) }
}
impl JavaIntoWriter for BufferedWriter {
    fn into_java_writer(self) -> Result<Writer, JavaException> {
        Ok(self.into())
    }
}
impl<T: JavaIntoWriter> JavaIntoWriter for Option<T> {
    fn into_java_writer(self) -> Result<Writer, JavaException> {
        self.ok_or_else(|| JavaException::from_constructor("NullPointerException", None, None))?
            .into_java_writer()
    }
}
impl<T: JavaIntoWriter + Clone> JavaIntoWriter for &T {
    fn into_java_writer(self) -> Result<Writer, JavaException> {
        (*self).clone().into_java_writer()
    }
}

#[derive(Debug)]
struct JavaBufferedWriterState {
    writer: Writer,
    chars: Vec<u16>,
    capacity: usize,
    closed: bool,
}
impl JavaBufferedWriterState {
    fn ensure_open(&self) -> Result<(), JavaException> {
        if self.closed {
            Err(JavaException::new("IOException", "Stream closed"))
        } else {
            Ok(())
        }
    }
    fn drain(&mut self) -> Result<(), JavaException> {
        if !self.chars.is_empty() {
            self.writer
                .write_chars(JavaUtf16::from_units(self.chars.clone()))?;
            self.chars.clear();
        }
        Ok(())
    }
    fn write(&mut self, mut units: &[u16], array: bool) -> Result<(), JavaException> {
        self.ensure_open()?;
        if array && units.len() >= self.capacity {
            self.drain()?;
            return self
                .writer
                .write_chars(JavaUtf16::from_units(units.to_vec()));
        }
        while !units.is_empty() {
            if self.chars.len() >= self.capacity {
                self.drain()?;
            }
            let count = units.len().min(self.capacity - self.chars.len());
            self.chars.extend_from_slice(&units[..count]);
            units = &units[count..];
            if self.chars.len() >= self.capacity {
                self.drain()?;
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct BufferedWriter {
    state: std::sync::Arc<std::sync::Mutex<JavaBufferedWriterState>>,
}
impl Default for BufferedWriter {
    fn default() -> Self {
        Self::new_1(Writer::default()).expect("native default writer")
    }
}
impl BufferedWriter {
    pub fn new<W: JavaIntoWriter>(writer: W, capacity: i32) -> Result<Self, JavaException> {
        let writer = writer.into_java_writer()?;
        if capacity <= 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                "Buffer size <= 0",
            ));
        }
        Ok(Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(JavaBufferedWriterState {
                writer,
                chars: Vec::new(),
                capacity: capacity as usize,
                closed: false,
            })),
        })
    }
    pub fn new_1<W: JavaIntoWriter>(writer: W) -> Result<Self, JavaException> {
        Self::new(writer, 8192)
    }
    pub fn write<T: JavaWriterTextInput>(&self, value: T) -> Result<(), JavaException> {
        let text = java_writer_required_text(&value)?;
        self.state
            .lock()
            .expect("Java buffered writer mutex poisoned")
            .write(text.units(), false)
    }
    pub fn write_chars<T: JavaWriterTextInput>(&self, value: T) -> Result<(), JavaException> {
        let text = java_writer_required_text(&value)?;
        self.state
            .lock()
            .expect("Java buffered writer mutex poisoned")
            .write(text.units(), true)
    }
    pub fn write_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        let mut state = self
            .state
            .lock()
            .expect("Java buffered writer mutex poisoned");
        state.ensure_open()?;
        let text = java_writer_required_text(&value)?;
        let range = java_writer_checked_range(&text, offset, length, "IndexOutOfBoundsException")?;
        state.write(range.units(), true)
    }
    pub fn write_string_3<T: JavaWriterTextInput>(
        &self,
        value: T,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        let mut state = self
            .state
            .lock()
            .expect("Java buffered writer mutex poisoned");
        state.ensure_open()?;
        // JDK String overload computes the signed end and enters no copy for
        // a nonpositive/wrapped interval, without dereferencing the String.
        if offset.wrapping_add(length) <= offset {
            return Ok(());
        }
        let text = java_writer_required_text(&value)?;
        let end = offset.wrapping_add(length);
        let mut cursor = offset;
        while cursor < end {
            // String.getChars validates one copy at a time. Earlier chunks may
            // already have reached the delegate when a later range is invalid.
            let available = (state.capacity - state.chars.len()) as i32;
            let count = available.min(end.wrapping_sub(cursor));
            let range = java_writer_checked_range(
                &text, cursor, count, "StringIndexOutOfBoundsException",
            )?;
            state.chars.extend_from_slice(range.units());
            cursor = cursor.wrapping_add(count);
            if state.chars.len() >= state.capacity {
                state.drain()?;
            }
        }
        Ok(())
    }
    pub fn write_int(&self, value: i32) -> Result<(), JavaException> {
        let mut state = self
            .state
            .lock()
            .expect("Java buffered writer mutex poisoned");
        state.ensure_open()?;
        if state.chars.len() >= state.capacity {
            state.drain()?;
        }
        state.chars.push(value as u16);
        Ok(())
    }
    pub fn flush(&self) -> Result<(), JavaException> {
        let mut state = self
            .state
            .lock()
            .expect("Java buffered writer mutex poisoned");
        state.ensure_open()?;
        state.drain()?;
        state.writer.flush()
    }
    pub fn close(&self) -> Result<(), JavaException> {
        let mut state = self
            .state
            .lock()
            .expect("Java buffered writer mutex poisoned");
        if state.closed {
            return Ok(());
        }
        let flush = state.drain();
        let close = state.writer.close();
        state.closed = true;
        match (flush, close) {
            (Err(mut primary), Err(close)) => {
                primary.add_suppressed(close);
                Err(primary)
            }
            (Err(primary), Ok(())) => Err(primary),
            (Ok(()), result) => result,
        }
    }
}
impl PartialEq for BufferedWriter {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.state, &other.state)
    }
}
impl Eq for BufferedWriter {}
impl std::hash::Hash for BufferedWriter {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::sync::Arc::as_ptr(&self.state).hash(state);
    }
}

fn java_writer_char_range<T: JavaWriterTextInput>(
    value: T,
    offset: i32,
    length: i32,
) -> Result<JavaUtf16, JavaException> {
    let bounds_error = || {
        JavaException::new(
            "IndexOutOfBoundsException",
            "Writer character range out of bounds",
        )
    };
    if offset < 0 || length < 0 {
        return Err(bounds_error());
    }
    let end = offset.checked_add(length).ok_or_else(bounds_error)?;
    java_writer_required_text(&value)?
        .substring(offset, end)
        .map_err(|_| bounds_error())
}
