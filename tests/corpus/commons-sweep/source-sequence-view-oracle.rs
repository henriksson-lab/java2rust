// Thin callers of actual emitted source operations. Token has neither Clone
// nor Send; cloning the source owner or its views must retain its header.
struct Token(std::rc::Rc<std::cell::Cell<i32>>);
type Owner<T> = std::sync::Arc<std::sync::Mutex<SourceSequenceViewProbe_Sequence<T>>>;
trait ReadySupplier<T> { fn ready(self) -> Supplier<T>; }
impl<T> ReadySupplier<T> for Supplier<T> { fn ready(self) -> Supplier<T> { self } }
impl<T> ReadySupplier<T> for Result<Supplier<T>, JavaException> { fn ready(self) -> Supplier<T> { self.unwrap() } }

fn exercise<T: 'static, C: JavaSequenceAccess<Slice = C> + Clone>(owner: Owner<T>, view: C) {
    println!("{}", view.java_sequence_length_result().unwrap());
    let callback = SourceSequenceViewProbe::escaped(owner.clone()).ready();
    println!("{}", callback.get_result().unwrap().unwrap().java_reference_identity() == owner.java_reference_identity());
    let matcher = Pattern::compile(".").matcher_sequence_result(Some(view.clone())).unwrap();
    println!("{}", matcher.matches_result().unwrap());
    println!("{}", matcher.group_zero_result().unwrap().unwrap().java_text_view().len());
    let slice = view.java_sequence_sub_sequence_result(0, 2).unwrap().unwrap();
    println!("{}", slice.java_reference_identity() == owner.java_reference_identity());
    let original = slice.java_sequence_original_reference();
    assert_eq!(original.downcast_ref::<Owner<T>>().unwrap().java_reference_identity(), owner.java_reference_identity());
    drop(original);
    println!("{}", slice.java_sequence_char_at_result(1).unwrap().as_u16());
    println!("{}", owner.lock().unwrap().reads());
    println!("{}", owner.lock().unwrap().slices());
    owner.lock().unwrap().mode(1);
    println!("{}", view.java_sequence_sub_sequence_result(0, 2).unwrap().is_none());
    println!("{}", callback.get_result().unwrap().is_none());
    owner.lock().unwrap().mode(2);
    match view.java_sequence_sub_sequence_result(0, 2) {
        Err(error) => println!("{}:{}", error.class_name().rsplit('.').next().unwrap(), String::from_utf16(error.message().java_text_view().units()).unwrap()),
        Ok(_) => panic!("source exception missing"),
    }
    match callback.get_result() {
        Err(error) => println!("{}:{}", error.class_name().rsplit('.').next().unwrap(), String::from_utf16(error.message().java_text_view().units()).unwrap()),
        Ok(_) => panic!("callback exception missing"),
    }
    println!("{}", owner.lock().unwrap().slices());
    owner.lock().unwrap().mode(0);
    drop(matcher);
    drop(owner);
    drop(view);
    println!("{}", callback.get_result().unwrap().unwrap().java_reference_identity() == slice.java_reference_identity());
    drop(callback);
    println!("{}", slice.java_sequence_char_at_result(0).unwrap().as_u16());
}

fn main() {
    let marker = std::rc::Rc::new(std::cell::Cell::new(1));
    let owner = std::sync::Arc::new(std::sync::Mutex::new(SourceSequenceViewProbe_Sequence::new(
        Token(marker.clone()), JavaString::from("😀"),
    )));
    let view = JavaLocalCharSequence::from_provider(owner.clone());
    exercise(owner, view);
    assert_eq!(std::rc::Rc::strong_count(&marker), 1);
    let owner = SourceSequenceViewProbe::shared();
    let view = JavaSyncCharSequence::from_synchronized_provider(owner.clone());
    std::thread::spawn(move || exercise(owner, view)).join().unwrap();
}
