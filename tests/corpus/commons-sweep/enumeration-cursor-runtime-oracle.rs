use translated::*;
fn failure<T>(value: Result<T, JavaException>, expected: &str, label: &str) {
    match value {
        Err(error) => { assert_eq!(error.class_name(), expected); println!("{label}"); }
        Ok(_) => panic!("expected {expected}"),
    }
}
fn main() {
    let values = std::rc::Rc::new(std::cell::RefCell::new(JavaNativeCollection::list(
        vec![Some(JavaString::fresh("first")), None, Some(JavaString::fresh("last"))], true)));
    let cursor = Enumeration::from_collection_result(Some(&values)).unwrap();
    let alias = cursor.clone();
    println!("{}", cursor == alias);
    println!("{}", cursor.has_more_elements().unwrap());
    println!("{}", alias.has_more_elements().unwrap());
    values.borrow_mut().list_set_result(0, Some(JavaString::fresh("late"))).unwrap();
    println!("{}", JavaTextView::java_text_view(&cursor.next_element().unwrap().unwrap()).scalar_string().unwrap());
    println!("{}", alias.next_element().unwrap().is_none());
    let adapter = cursor.as_iterator();
    let mut other = cursor.as_iterator();
    println!("{}", adapter != other);
    println!("{}", adapter.java_reference_identity() != cursor.java_reference_identity());
    println!("{}", adapter.has_next_result().unwrap());
    values.borrow_mut().list_set_result(2, Some(JavaString::fresh("updated"))).unwrap();
    println!("{}", JavaTextView::java_text_view(&other.next_result().unwrap().unwrap()).scalar_string().unwrap());
    println!("{}", adapter.has_next_result().unwrap());
    println!("{}", cursor.has_more_elements().unwrap());
    failure(alias.next_element(), "NoSuchElementException", "exhausted");
    failure(adapter.clone().remove_result(), "UnsupportedOperationException", "unsupported-remove");
    let empty = Enumeration::<Option<JavaString>>::default();
    println!("{}", empty.has_more_elements().unwrap());
    failure(empty.next_element(), "NoSuchElementException", "empty-exhausted");
    let absent: Option<&std::rc::Rc<std::cell::RefCell<JavaNativeCollection<Option<JavaString>>>>> = None;
    failure(Enumeration::from_collection_result(absent), "NullPointerException", "null-collection");
    let changed = Enumeration::from_collection_result(Some(&values)).unwrap();
    values.borrow_mut().list_add_result(Some(JavaString::fresh("extra"))).unwrap();
    failure(changed.next_element(), "ConcurrentModificationException", "modified");

    // Header copies and reads need neither Clone nor Default on opaque values.
    struct OwnedOnly(i32);
    let cursor = Enumeration::from_iterator(JavaIterator::new(vec![OwnedOnly(7)]));
    let alias = cursor.clone();
    assert_eq!(cursor.next_element().unwrap().0, 7);
    assert_eq!(alias.next_element().err().unwrap().class_name(), "NoSuchElementException");
}
