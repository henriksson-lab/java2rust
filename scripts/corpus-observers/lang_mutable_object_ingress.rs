use std::{cell::RefCell, rc::Rc};
use translated::{JavaString, Mutable, MutableObject};

fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    let owner = Rc::new(RefCell::new(MutableObject::<JavaString>::new_t(None)));
    let get = || MutableObject::get_value_with_outer(Rc::clone(&owner));
    println!("constructor|{}|{}",
        get().is_none(), MutableObject::hash_code_with_outer(Rc::clone(&owner)).unwrap());
    let token = JavaString::from_scalar("value");
    MutableObject::set_value_with_outer(Rc::clone(&owner), Some(token.clone()));
    println!("class-store|{}", get().unwrap().java_identity_eq(&token));

    let view: &dyn Mutable<JavaString> = &owner;
    view.set_value(None);
    println!("interface-clear|{}|{}", get().is_none(), view.get_value().is_none());
    view.set_value(Some(token));
    MutableObject::set_value_with_outer(Rc::clone(&owner), None);
    println!("class-clear|{}|{}", get().is_none(), view.get_value().is_none());
}
