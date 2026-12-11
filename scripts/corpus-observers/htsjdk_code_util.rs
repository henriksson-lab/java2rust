mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{CodeUtil, HtsjdkCodeUtilNullConsumer, JavaException};

    type Payload = Rc<RefCell<String>>;

    fn select(value: Option<Payload>, fallback: Option<Payload>) -> Option<Payload> {
        CodeUtil::get_or_else(value, fallback)
    }

    pub fn run() {
        let first = Rc::new(RefCell::new("first".to_owned()));
        let fallback = Rc::new(RefCell::new("fallback".to_owned()));
        println!(
            "selected={}|{}|{}",
            Rc::ptr_eq(
                &select(Some(first.clone()), Some(fallback.clone())).unwrap(),
                &first
            ),
            Rc::ptr_eq(&select(None, Some(fallback.clone())).unwrap(), &fallback),
            select(None, None).is_none()
        );
        println!(
            "same={}",
            Rc::ptr_eq(
                &select(Some(first.clone()), Some(first.clone())).unwrap(),
                &first
            )
        );
        CodeUtil::apply_if_not_null::<Payload>(None, &mut |_| {
            panic!("null input invoked consumer")
        })
        .unwrap();
        HtsjdkCodeUtilNullConsumer::run(false).unwrap();
        CodeUtil::apply_if_not_null(Some(first.clone()), &mut |value: Option<Payload>| {
            let value = value.unwrap();
            println!("consumer={}", Rc::ptr_eq(&value, &first));
            value.borrow_mut().push('!');
            Ok(())
        })
        .unwrap();
        println!("mutation={}", first.borrow());
        let error = HtsjdkCodeUtilNullConsumer::run(true).unwrap_err();
        println!("null-action={}", error.get_class().get_name());
        let error = CodeUtil::apply_if_not_null(Some(first), &mut |value: Option<Payload>| {
            let value = value.unwrap().borrow().clone();
            Err(JavaException::new("IllegalStateException", value))
        })
        .unwrap_err();
        println!(
            "propagation={}|{}",
            error.get_class().get_name(),
            String::from_utf16(error.message().units()).unwrap()
        );
    }
}

fn main() {
    probe::run();
}
