mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{
        JavaException, JavaString, OptionalIfPresentChecked as Check,
        OptionalIfPresentChecked_Trace as Trace,
    };

    fn trace() -> Rc<RefCell<Trace>> {
        Rc::new(RefCell::new(Trace::new()))
    }

    fn null_action(name: &str, value: Option<Option<JavaString>>) {
        let owner = trace();
        let outcome = match Check::check_null_action(value, owner.clone()) {
            Ok(()) => "ok".to_owned(),
            Err(error) => {
                let name = error.class_name();
                if name.contains('.') {
                    name.to_owned()
                } else {
                    format!("java.lang.{name}")
                }
            }
        };
        println!("{name}={outcome}|{}", Trace::events_with_outer(owner));
    }

    pub fn run() {
        null_action("empty", Some(None));
        null_action("presentNullAction", Some(Some(JavaString::fresh("value"))));
        null_action("nullReceiver", None);
        let marker = JavaException::new("java.lang.IllegalStateException", "same Java object");
        let argument = trace();
        let error =
            Check::check_argument_throw(None, argument.clone(), marker.clone()).unwrap_err();
        println!(
            "argumentThrow={}|{}",
            marker.reference_identity() == error.reference_identity(),
            Trace::events_with_outer(argument)
        );
        let callback = trace();
        let error = Check::check_selected_payload(callback.clone(), marker.clone()).unwrap_err();
        println!(
            "callbackThrow={}|{}",
            marker.reference_identity() == error.reference_identity(),
            Trace::events_with_outer(callback)
        );
    }
}

fn main() {
    probe::run();
}
