// Real source operations corresponding to BuilderAppendStorageOracle.Sequence.
// No builder operation or backing/count algorithm is implemented by this caller.
#[derive(Clone)]
struct StorageSequence(std::rc::Rc<StorageSequenceState>);
struct StorageSequenceState {
    value: JavaString, sink: Appendable, action: i32, fail: i32, trace: StringBuilder,
}
impl JavaReferenceIdentity for StorageSequence {
    fn java_reference_identity(&self) -> *const () { std::rc::Rc::as_ptr(&self.0).cast() }
}
impl JavaSequenceAccess for StorageSequence {
    type Slice = JavaLocalCharSequence;
    fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
        self.0.trace.append("L"); Ok(self.0.value.len())
    }
    fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        self.0.trace.append("C").append(index);
        if index == self.0.fail { return Err(JavaException::new("IllegalStateException", "read")); }
        if index == 1 {
            let text = match self.0.action { 1 => Some("!"), 2 => Some("\u{100}"), 4 => Some("0123456789012345678901234567890123456789"), _ => None };
            if let Some(text) = text { self.0.sink.java_append_sequence(Some(JavaLocalCharSequence::from_native(JavaString::fresh(text))))?; }
            if self.0.action == 3 {
                match &self.0.sink {
                    JavaAppendableCarrier::StringBuilder(value) => value.ensure_capacity(80),
                    JavaAppendableCarrier::StringBuffer(value) => value.ensure_capacity(80),
                    _ => unreachable!(),
                }
            }
        }
        java_string_char_at_result(&self.0.value, index)
    }
    fn java_sequence_sub_sequence_result(&self, start: i32, end: i32) -> Result<Option<Self::Slice>, JavaException> {
        Ok(Some(JavaLocalCharSequence::from_native(java_string_substring_result(&self.0.value, start, end)?)))
    }
    fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> { Ok(Some(self.0.value.clone())) }
    fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> { Box::new(self.clone()) }
}
fn hex(value: &impl JavaTextView) -> String {
    value.java_text_view().units().iter().map(|unit| format!("{unit:x},")).collect()
}
fn main() {
    for sync in [false, true] {
        for initial in ["p", "\u{100}"] {
            for input in ["abc", "a\u{100}c", "\u{100}bc"] {
                for action in 0..5 {
                    for fail in -1..=2 {
                        let sink: Appendable = if sync { StringBuffer::new_1(initial).into() } else { StringBuilder::new_1(initial).into() };
                        let sequence = StorageSequence(std::rc::Rc::new(StorageSequenceState {
                            value: JavaString::fresh(input), sink: sink.clone(), action, fail, trace: StringBuilder::new(),
                        }));
                        let status = match sink.java_append_sequence(Some(JavaLocalCharSequence::from_source(sequence.clone()))) {
                            Ok(_) => "ok",
                            Err(error) => { assert_eq!(error.class_name(), "IllegalStateException"); "read" },
                        };
                        let (length, capacity, text) = match &sink {
                            JavaAppendableCarrier::StringBuilder(value) => (value.length(), value.capacity(), value.to_string()),
                            JavaAppendableCarrier::StringBuffer(value) => (value.length(), value.capacity(), value.to_string()),
                            _ => unreachable!(),
                        };
                        let trace = String::from_utf16(sequence.0.trace.to_string().java_text_view().units()).unwrap();
                        println!("{sync}:{}:{}:{action}:{fail}:{status}:{length}:{capacity}:{}:{trace}", hex(&JavaString::fresh(initial)), hex(&JavaString::fresh(input)), hex(&text));
                    }
                }
            }
        }
    }
}
