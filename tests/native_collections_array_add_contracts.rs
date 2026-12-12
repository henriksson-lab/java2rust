use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, PartialEq, Eq)]
struct JavaException {
    class: &'static str,
    message: String,
}

impl JavaException {
    fn new(class: &'static str, message: String) -> Self {
        Self { class, message }
    }
}

mod runtime {
    use super::JavaException;
    include!("../src/java_collections_array_add.rs");
}

use runtime::java_collections_add_all_array_result;

#[test]
fn each_array_read_follows_the_previous_checked_add() {
    let array = Rc::new(RefCell::new(vec![Some(1), Some(2), None]));
    let seen = RefCell::new(Vec::new());
    let changed =
        java_collections_add_all_array_result(Some(&seen), Some(&array), |destination, item| {
            destination.borrow_mut().push(item);
            if item == Some(1) {
                array.borrow_mut()[1] = Some(3);
            }
            Ok(item == Some(1))
        })
        .unwrap();
    assert!(changed);
    assert_eq!(seen.into_inner(), [Some(1), Some(3), None]);
}

#[test]
fn array_null_check_precedes_the_first_destination_access() {
    let empty = Rc::new(RefCell::new(Vec::<i32>::new()));
    assert!(
        !java_collections_add_all_array_result(None::<&()>, Some(&empty), |_, _| {
            unreachable!("an empty input should not invoke Collection.add")
        })
        .unwrap()
    );

    let error = java_collections_add_all_array_result(None::<&()>, None, |_, _: i32| {
        unreachable!("a null input should not invoke Collection.add")
    })
    .unwrap_err();
    assert_eq!(error.class, "NullPointerException");
    assert!(error.message.contains("array"));
}

#[test]
fn callback_failure_keeps_prior_additions_and_stops_before_the_next_element() {
    let array = Rc::new(RefCell::new(vec![1, 2, 3]));
    let seen = RefCell::new(Vec::new());
    let error =
        java_collections_add_all_array_result(Some(&seen), Some(&array), |destination, item| {
            if item == 2 {
                return Err(JavaException::new(
                    "IllegalStateException",
                    "callback".into(),
                ));
            }
            destination.borrow_mut().push(item);
            Ok(true)
        })
        .unwrap_err();
    assert_eq!(error.class, "IllegalStateException");
    assert_eq!(seen.into_inner(), [1]);
}
