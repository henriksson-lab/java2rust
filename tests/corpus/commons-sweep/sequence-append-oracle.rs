// Independent implementing caller matching SequenceAppendOracle.Sequence.
// Sink storage, dispatch, encoding, checked append and subsequence operations
// all use the emitted production runtime.
#[derive(Clone)]
struct AppendSequence(std::rc::Rc<AppendSequenceState>);
struct AppendSequenceState {
    value: JavaString,
    trace: StringBuilder,
    mode: i32,
    sink: Appendable,
}
impl JavaReferenceIdentity for AppendSequence {
    fn java_reference_identity(&self) -> *const () { std::rc::Rc::as_ptr(&self.0).cast() }
}
impl JavaSequenceAccess for AppendSequence {
    type Slice = JavaLocalCharSequence;
    fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
        self.0.trace.append("L");
        Ok(self.0.value.len())
    }
    fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        self.0.trace.append("C").append(index);
        if self.0.mode == 1 && index == 1 { return Err(JavaException::new("IllegalStateException", "read")); }
        if self.0.mode == 5 && index == 0 { self.0.sink.java_append_character(JavaCodeUnit(33))?; }
        java_string_char_at_result(&self.0.value, index)
    }
    fn java_sequence_sub_sequence_result(&self, start: i32, end: i32) -> Result<Option<Self::Slice>, JavaException> {
        self.0.trace.append("S").append(start).append(end);
        if self.0.mode == 4 { return Ok(None); }
        Ok(Some(JavaLocalCharSequence::from_native(java_string_substring_result(&self.0.value, start, end)?)))
    }
    fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
        self.0.trace.append("T");
        if self.0.mode == 2 { return Ok(None); }
        if self.0.mode == 3 { return Err(JavaException::new("IllegalArgumentException", "text")); }
        Ok(Some(self.0.value.clone()))
    }
    fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> { Box::new(self.clone()) }
}
fn scalar(value: &impl JavaTextView) -> String { String::from_utf16(value.java_text_view().units()).unwrap() }
fn main() {
    for kind in ["builder", "buffer", "writer", "print"] {
        for mode in 0..=5 {
            for range in [false, true] {
                let bytes = ByteArrayOutputStream::new();
                let sink: Appendable = match kind {
                    "builder" => StringBuilder::new_1("p").into(),
                    "buffer" => StringBuffer::new_1("p").into(),
                    "writer" => StringWriter::new().into(),
                    _ => PrintStream::new(bytes.clone()).into(),
                };
                if kind == "writer" || kind == "print" { sink.java_append_character(JavaCodeUnit(112)).unwrap(); }
                let value = AppendSequence(std::rc::Rc::new(AppendSequenceState {
                    value: JavaString::fresh("abc"), trace: StringBuilder::new(), mode, sink: sink.clone(),
                }));
                let carrier = JavaLocalCharSequence::from_source(value.clone());
                let result = if range { sink.java_append_range(Some(carrier), 1, 3) }
                    else { sink.java_append_sequence(Some(carrier)) };
                let status = match &result { Ok(_) => "ok", Err(error) => error.class_name().rsplit('.').next().unwrap() };
                let text = match &sink {
                    JavaAppendableCarrier::StringBuilder(value) => scalar(&value.to_string()),
                    JavaAppendableCarrier::StringBuffer(value) => scalar(&value.to_string()),
                    JavaAppendableCarrier::Writer(Writer::String(value)) => scalar(&value.to_string()),
                    JavaAppendableCarrier::PrintStream(_) => bytes.to_string_1("UTF-8").unwrap(),
                    _ => unreachable!(),
                };
                println!("{kind}:{mode}:{range}:{status}:{text}:{}", scalar(&value.0.trace.to_string()));
            }
        }
    }
}
