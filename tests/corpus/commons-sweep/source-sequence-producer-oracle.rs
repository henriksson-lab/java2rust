// Thin ABI consumer. All sequence operations and mutations are real translated
// Java declarations; all matching and replacement uses the emitted runtime.
type EmittedLocalOwner = std::rc::Rc<std::cell::RefCell<SourceSequenceProducerProbe_Local>>;
type EmittedSyncOwner = std::sync::Arc<std::sync::Mutex<SourceSequenceProducerProbe_Sync>>;
trait EmittedSequenceOwner: JavaSequenceAccess + Clone {
    type Carrier: JavaSequenceAccess + Clone;
    fn create() -> Self;
    fn carrier(&self) -> Self::Carrier;
    fn trace(&self) -> String;
    fn flags(&self, flags: i32);
    fn change(&self);
    fn reads(&self) -> i32;
}
fn emitted_text(value: JavaString) -> String {
    String::from_utf16(value.java_text_view().units()).unwrap()
}
fn emitted_nullable_text(value: Option<JavaString>) -> String {
    value.map(emitted_text).unwrap_or_else(|| "null".into())
}
fn emitted_observe<T>(tag: &str, result: Result<T, JavaException>, render: impl FnOnce(T) -> String) {
    match result {
        Ok(value) => println!("{tag}={}", render(value)),
        Err(error) => println!("{tag}={}:{}", error.class_name().rsplit('.').next().unwrap(), emitted_text(error.message().clone())),
    }
}
macro_rules! emitted_owner {
    ($owner:ty, $carrier:ty, $factory:ident, $create:expr, $trace:ident, $flags:ident, $change:ident, $reads:ident) => {
        impl EmittedSequenceOwner for $owner {
            type Carrier = $carrier;
            fn create() -> Self { $create }
            fn carrier(&self) -> Self::Carrier { <$carrier>::$factory(self.clone()) }
            fn trace(&self) -> String { emitted_nullable_text(SourceSequenceProducerProbe::$trace(self.clone())) }
            fn flags(&self, flags: i32) { SourceSequenceProducerProbe::$flags(self.clone(), flags); }
            fn change(&self) { SourceSequenceProducerProbe::$change(self.clone()).unwrap(); }
            fn reads(&self) -> i32 { SourceSequenceProducerProbe::$reads(self.clone()) }
        }
    };
}
emitted_owner!(EmittedLocalOwner, JavaLocalCharSequence, from_source,
    SourceSequenceProducerProbe::local().unwrap(), trace_local, flags_local, change_local, reads_local);
emitted_owner!(EmittedSyncOwner, JavaSyncCharSequence, from_synchronized_source,
    SourceSequenceProducerProbe::shared(), trace_sync, flags_sync, change_sync, reads_sync);

fn emitted_exercise<O: EmittedSequenceOwner + 'static>() {
    let owner = O::create();
    let input = owner.carrier();
    assert_eq!(input.java_reference_identity(), owner.java_reference_identity());
    let token = input.java_sequence_original_reference();
    assert_eq!(token.downcast_ref::<O>().unwrap().java_reference_identity(), owner.java_reference_identity());
    let matcher = SourceSequenceProducerProbe::pattern().unwrap().matcher_sequence_result(Some(input)).unwrap();
    println!("created={}", owner.trace());
    println!("find={}", matcher.find_result().unwrap());
    println!("reads={}", owner.reads());
    println!("find-trace={}", owner.trace());
    println!("group={}", emitted_nullable_text(matcher.group_index_result(1).unwrap()));
    owner.change();
    println!("live-group={}", emitted_nullable_text(matcher.group_index_result(1).unwrap()));
    println!("group-trace={}", owner.trace());
    owner.flags(1);
    emitted_observe("null-text", owner.java_sequence_text_result(), |value| value.is_none().to_string());
    emitted_observe("null-no-match", Pattern::compile("z").matcher_sequence_result(Some(owner.carrier())).unwrap().replace_all_nullable_result("q"), |value| value.is_none().to_string());
    owner.flags(2);
    emitted_observe("null-slice", matcher.group_zero_result(), emitted_nullable_text);
    owner.flags(4);
    emitted_observe("length-error", Pattern::compile(".").matcher_sequence_result(Some(owner.carrier())), |_| "unexpected matcher".into());
    owner.flags(8);
    emitted_observe("read-error", Pattern::compile(".").matcher_sequence_result(Some(owner.carrier())).unwrap().find_result(), |value| value.to_string());
    owner.flags(0);
    println!("final-trace={}", owner.trace());
}
fn main() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<EmittedSyncOwner>();
    send_sync::<JavaSyncCharSequence>();
    emitted_exercise::<EmittedLocalOwner>();
    std::thread::spawn(emitted_exercise::<EmittedSyncOwner>).join().unwrap();
}
