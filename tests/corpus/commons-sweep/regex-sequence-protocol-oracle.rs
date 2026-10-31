// Independent real implementing callers for the checked interface. These
// provide the same Sequence operations as RegexSequenceProtocolOracle.java;
// all regex matching, capture state and replacement work uses emitted runtime.
struct ProtocolState<I> {
    value: JavaString,
    trace: StringBuilder,
    null_text: bool,
    null_slice: bool,
    fail_length: bool,
    fail_read: i32,
    reentrant: Option<JavaMatcherCarrier<I>>,
}
impl<I> ProtocolState<I> {
    fn new(value: JavaString, trace: StringBuilder) -> Self {
        Self { value, trace, null_text: false, null_slice: false, fail_length: false, fail_read: -1, reentrant: None }
    }
}
#[derive(Clone)]
struct LocalSequence(std::rc::Rc<std::cell::RefCell<ProtocolState<JavaLocalCharSequence>>>);
#[derive(Clone)]
struct SyncSequence(std::sync::Arc<std::sync::Mutex<ProtocolState<JavaSyncCharSequence>>>);
impl LocalSequence {
    fn with<R>(&self, action: impl FnOnce(&ProtocolState<JavaLocalCharSequence>) -> R) -> R { action(&self.0.borrow()) }
    fn change<R>(&self, action: impl FnOnce(&mut ProtocolState<JavaLocalCharSequence>) -> R) -> R { action(&mut self.0.borrow_mut()) }
    fn from_state(state: ProtocolState<JavaLocalCharSequence>) -> Self { Self(std::rc::Rc::new(std::cell::RefCell::new(state))) }
}
impl SyncSequence {
    fn with<R>(&self, action: impl FnOnce(&ProtocolState<JavaSyncCharSequence>) -> R) -> R { action(&self.0.lock().unwrap()) }
    fn change<R>(&self, action: impl FnOnce(&mut ProtocolState<JavaSyncCharSequence>) -> R) -> R { action(&mut self.0.lock().unwrap()) }
    fn from_state(state: ProtocolState<JavaSyncCharSequence>) -> Self { Self(std::sync::Arc::new(std::sync::Mutex::new(state))) }
}
fn protocol_note(trace: StringBuilder, note: &str) { let mut trace = trace; trace.append(note); }
fn protocol_text(value: &impl JavaTextView) -> String { String::from_utf16(value.java_text_view().units()).unwrap() }
fn protocol_group(value: Option<JavaString>) -> String { value.map(|value| protocol_text(&value)).unwrap_or_else(|| "null".into()) }
fn protocol_observe<T>(tag: &str, result: Result<T, JavaException>, render: impl FnOnce(T) -> String) {
    match result {
        Ok(value) => println!("{tag}={}", render(value)),
        Err(error) => println!("{tag}={}:{}", error.class_name().rsplit('.').next().unwrap(), protocol_text(error.message())),
    }
}
trait ProtocolOwner: Clone + JavaReferenceIdentity + 'static {
    type Carrier: JavaSequenceAccess + Clone;
    fn new(value: &str) -> Self;
    fn carrier(&self) -> Self::Carrier;
    fn trace(&self) -> String;
    fn set_units(&self, value: &[u16]);
    fn null_text(&self, value: bool);
    fn null_slice(&self, value: bool);
    fn fail_length(&self, value: bool);
    fn fail_read(&self, index: i32);
    fn reentrant(&self, matcher: JavaMatcherCarrier<Self::Carrier>);
}
macro_rules! protocol_owner {
    ($owner:ty, $carrier:ty, $factory:ident, $pointer:path) => {
        impl JavaReferenceIdentity for $owner {
            fn java_reference_identity(&self) -> *const () { $pointer(&self.0).cast() }
        }
        impl JavaSequenceAccess for $owner {
            type Slice = $carrier;
            fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
                let (trace, failed, value) = self.with(|state| (state.trace.clone(), state.fail_length, state.value.clone()));
                protocol_note(trace, "L");
                if failed { return Err(JavaException::new("IllegalStateException", "length failed")); }
                Ok(value.len())
            }
            fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
                let (trace, failed, value, callback) = self.with(|state| (state.trace.clone(), state.fail_read, state.value.clone(), state.reentrant.clone()));
                protocol_note(trace.clone(), &format!("C{index}"));
                if let Some(matcher) = callback { protocol_note(trace, "P"); matcher.pattern(); }
                if failed == index { return Err(JavaException::new("IllegalStateException", "read failed")); }
                java_string_char_at_result(&value, index)
            }
            fn java_sequence_sub_sequence_result(&self, start: i32, end: i32) -> Result<Option<Self::Slice>, JavaException> {
                let (trace, null_slice, null_text, value) = self.with(|state| (state.trace.clone(), state.null_slice, state.null_text, state.value.clone()));
                protocol_note(trace.clone(), &format!("S{start}:{end}"));
                if null_slice { return Ok(None); }
                let slice = Self::from_state(ProtocolState::new(java_string_substring_result(&value, start, end)?, trace));
                slice.change(|state| state.null_text = null_text);
                Ok(Some(<$carrier>::$factory(slice)))
            }
            fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
                let (trace, null, value) = self.with(|state| (state.trace.clone(), state.null_text, state.value.clone()));
                protocol_note(trace, "T");
                Ok(if null { None } else { Some(value) })
            }
            fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> { Box::new(self.clone()) }
        }
        impl ProtocolOwner for $owner {
            type Carrier = $carrier;
            fn new(value: &str) -> Self { Self::from_state(ProtocolState::new(JavaString::fresh(value), StringBuilder::new())) }
            fn carrier(&self) -> Self::Carrier { <$carrier>::$factory(self.clone()) }
            fn trace(&self) -> String { protocol_text(&self.with(|state| state.trace.clone()).to_string()) }
            fn set_units(&self, value: &[u16]) { self.change(|state| state.value = JavaString::from_units(value.to_vec())); }
            fn null_text(&self, value: bool) { self.change(|state| state.null_text = value); }
            fn null_slice(&self, value: bool) { self.change(|state| state.null_slice = value); }
            fn fail_length(&self, value: bool) { self.change(|state| state.fail_length = value); }
            fn fail_read(&self, index: i32) { self.change(|state| state.fail_read = index); }
            fn reentrant(&self, matcher: JavaMatcherCarrier<Self::Carrier>) { self.change(|state| state.reentrant = Some(matcher)); }
        }
    };
}
protocol_owner!(LocalSequence, JavaLocalCharSequence, from_source, std::rc::Rc::as_ptr);
protocol_owner!(SyncSequence, JavaSyncCharSequence, from_synchronized_source, std::sync::Arc::as_ptr);

fn protocol_live<O: ProtocolOwner>(tag: &str, pattern: &str, initial: &[u16], current: &[u16],
                                  fail_length: bool, fail_read: i32, full: bool) {
    let owner = O::new("");
    owner.set_units(initial);
    let matcher = Pattern::compile(pattern).matcher_sequence_result(Some(owner.carrier())).unwrap();
    owner.set_units(current);
    owner.fail_length(fail_length);
    owner.fail_read(fail_read);
    let result = (|| {
        let found = if full { matcher.matches_result()? } else { matcher.find_result()? };
        Ok(if found { format!("true:{},{}", matcher.start_result()?, matcher.end_result()?) }
           else { "false:-".into() })
    })();
    protocol_observe(tag, result, |value| value);
    println!("{tag}-trace={}", owner.trace());
}
fn protocol_run<O: ProtocolOwner>() {
    let normal = O::new("a");
    assert_eq!(normal.carrier().java_reference_identity(), normal.java_reference_identity());
    let original = normal.carrier().java_sequence_original_reference();
    assert_eq!(original.downcast_ref::<O>().unwrap().java_reference_identity(), normal.java_reference_identity());
    let matcher = Pattern::compile("(.)").matcher_sequence_result(Some(normal.carrier())).unwrap();
    println!("created={}", normal.trace());
    matcher.find_result().unwrap(); println!("find-trace={}", normal.trace());
    protocol_observe("group", matcher.group_index_result(1), protocol_group); println!("group-trace={}", normal.trace());
    normal.null_text(true);
    protocol_observe("null-group-text", matcher.group_zero_result(), protocol_group);
    normal.null_slice(true);
    protocol_observe("null-group-slice", matcher.group_zero_result(), protocol_group);
    let no_match = O::new("a"); no_match.null_text(true);
    protocol_observe("null-replace-all", Pattern::compile("z").matcher_sequence_result(Some(no_match.carrier())).unwrap().replace_all_nullable_result("x"), protocol_group);
    protocol_observe("null-replace-first", Pattern::compile("z").matcher_sequence_result(Some(no_match.carrier())).unwrap().replace_first_nullable_result("x"), protocol_group);
    let failure = O::new("a"); failure.fail_length(true);
    protocol_observe("length-error", Pattern::compile(".").matcher_sequence_result(Some(failure.carrier())), |_| "unexpected matcher".into());
    let selected = O::new("ax"); selected.fail_read(1);
    protocol_observe("unselected-read", Pattern::compile("(a|..)").matcher_sequence_result(Some(selected.carrier())).unwrap().find_result(), |value| value.to_string());
    protocol_observe("selected-read", Pattern::compile("..").matcher_sequence_result(Some(selected.carrier())).unwrap().find_result(), |value| value.to_string());
    let callback = O::new("a"); let outer = Pattern::compile(".").matcher_sequence_result(Some(callback.carrier())).unwrap(); callback.reentrant(outer.clone());
    protocol_observe("reentrant-find", outer.find_result(), |value| value.to_string()); println!("reentrant-trace={}", callback.trace());
    for (p, pattern) in [".", ".*", ".+", ".{0,2}", ".{1,2}", "[^a]*", "(.)*", "(.)+"].iter().enumerate() {
        protocol_live::<O>(&format!("growth:{p}"), pattern, &[0xd83d], &[0xd83d, 0xde00], false, -1, false);
    }
    let pair = [0xd83d, 0xde00];
    protocol_live::<O>("length-after", ".", &pair, &pair, true, -1, false);
    protocol_live::<O>("bmp-no-length", "a", &pair, &pair, true, -1, false);
    protocol_live::<O>("bmp-selected-read", "a", &pair, &pair, false, 1, false);
    protocol_live::<O>("bmp-unselected-read", "a", &pair, &pair, false, 1, true);
    let text = [0x61, 0x62, 0x63, 0x64];
    protocol_live::<O>("reverse-selected-read", "abcd", &text, &text, false, 0, false);
    protocol_live::<O>("reverse-no-length", "abcd", &text, &text, true, -1, false);

}
fn main() {
    fn thread_safe<T: Send + Sync>() {}
    thread_safe::<JavaSyncCharSequence>(); thread_safe::<JavaSyncMatcher>();
    let owner = <SyncSequence as ProtocolOwner>::new("a");
    let local = JavaLocalCharSequence::from(owner.carrier());
    assert_eq!(owner.trace(), "");
    assert_eq!(local.java_reference_identity(), owner.java_reference_identity());
    assert_eq!(local.java_sequence_original_reference().downcast_ref::<SyncSequence>().unwrap().java_reference_identity(), owner.java_reference_identity());
    let converted = Pattern::compile("(.)").matcher_sequence_result(Some(local)).unwrap();
    assert!(converted.find_result().unwrap());
    assert_eq!(protocol_group(converted.group_index_result(1).unwrap()), "a");
    assert_eq!(owner.trace(), "LC0S0:1T");
    if std::env::args().nth(1).as_deref() == Some("sync") {
        std::thread::spawn(protocol_run::<SyncSequence>).join().unwrap();
    } else { protocol_run::<LocalSequence>(); }
}
