use std::rc::Rc;
use translated::{FluentBitSet, JavaException, JavaTextView};

fn require_null<T>(result: Result<T, JavaException>) {
    match result {
        Err(error) => assert!(error.is_instance(&["NullPointerException"]), "{error:?}"),
        Ok(_) => panic!("a null input completed normally"),
    }
}

fn display(value: &FluentBitSet) -> String {
    let owned = value.to_string().expect("BitSet display");
    String::from_utf16(owned.java_text_view().units()).expect("ASCII BitSet display")
}

fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    translated::java_native_process_install_classpath_properties(vec![]).unwrap();
    translated::JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
    let _ = translated::java_class_initialization_register_current_thread_name("main".into());
    require_null(FluentBitSet::new_bit_set(None));
    let set = Rc::new(FluentBitSet::new().unwrap());
    assert!(Rc::ptr_eq(&set, &FluentBitSet::set_int_with_outer(set.clone(), 1).unwrap()));
    require_null(FluentBitSet::and_fluent_bit_set_with_outer(set.clone(), None));
    println!("null-and|{}", display(&set));
    require_null(FluentBitSet::and_not_fluent_bit_set_with_outer(set.clone(), None));
    require_null(FluentBitSet::or_fluent_bit_set_with_outer(set.clone(), None));
    require_null(FluentBitSet::xor_fluent_bit_set_with_outer(set.clone(), None));
    require_null(FluentBitSet::and_bit_set_with_outer(set.clone(), None));
    require_null(FluentBitSet::intersects_fluent_bit_set_with_outer(set.clone(), None));
    println!("null-intersects|{}", display(&set));
    require_null(FluentBitSet::clear_int_array_varargs_with_outer(set.clone(), None));
    println!("null-clear|{}", display(&set));
    require_null(FluentBitSet::set_int_array_varargs_with_outer(set.clone(), None));
    println!("null-set|{}", display(&set));
    require_null(FluentBitSet::or_fluent_bit_set_array_varargs_with_outer(set.clone(), None));
    println!("null-or-array|{}", display(&set));
    let peer = Rc::new(FluentBitSet::new().unwrap());
    FluentBitSet::set_int_with_outer(peer.clone(), 3).unwrap();
    require_null(FluentBitSet::or_fluent_bit_set_array_varargs_with_outer(
        set.clone(), Some(&[Some(peer), None]),
    ));
    println!("null-or-element|{}", display(&set));
    let unchanged = FluentBitSet::set_int_array_varargs_with_outer(set.clone(), Some(&[])).unwrap();
    assert!(Rc::ptr_eq(&set, &unchanged));
    assert_eq!(display(&set), "{1, 3}");
    FluentBitSet::clear_int_array_varargs_with_outer(set.clone(), Some(&[1, 3])).unwrap();
    assert_eq!(display(&set), "{}");
}
