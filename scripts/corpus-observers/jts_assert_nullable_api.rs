mod probe {
    use std::{any::Any, sync::Arc};
    use translated::{
        Assert, AssertionFailedException, JavaErasedValue, JavaException, JavaString,
    };

    fn text(value: &str) -> Option<JavaString> {
        Some(JavaString::fresh(value))
    }

    fn object(value: &str) -> Option<Box<dyn Any>> {
        Some(Box::new(JavaErasedValue::from_native_reference(
            JavaString::fresh(value),
        )))
    }

    fn message(error: &JavaException) -> String {
        error.get_message().map_or_else(
            || "null".to_owned(),
            |message| String::from_utf16(message.payload().units()).expect("scalar oracle output"),
        )
    }

    fn row(name: &str, outcome: Result<(), JavaException>) {
        match outcome {
            Ok(()) => println!("{name}=returned"),
            Err(error) => {
                let detail = if error.is_instance(&["java.lang.NullPointerException"]) {
                    "-".to_owned()
                } else {
                    message(&error)
                };
                println!("{name}={}|{detail}", error.get_class().get_name());
            }
        }
    }

    pub fn run() {
        row("true", Assert::is_true_boolean(true));
        row(
            "true-message",
            Assert::is_true_boolean_string(true, text("unused")),
        );
        row("false", Assert::is_true_boolean(false));
        row(
            "false-message",
            Assert::is_true_boolean_string(false, text("")),
        );
        row(
            "equals-success",
            Assert::equals_object_object(object("same"), object("same")),
        );
        row(
            "equals-failure",
            Assert::equals_object_object_string(
                object("expected"),
                object("actual"),
                text("detail").as_ref(),
            ),
        );
        row(
            "null-expected",
            Assert::equals_object_object(None, object("actual")),
        );
        row(
            "null-receiver",
            Assert::equals_object_object_string(object("expected"), None, text("detail").as_ref()),
        );
        row("never", Assert::should_never_reach_here());
        row(
            "never-message",
            Assert::should_never_reach_here_string(text("detail").as_ref()),
        );
        let plain = JavaException::from(Arc::new(AssertionFailedException::new()));
        let detail = JavaException::from(Arc::new(AssertionFailedException::new_string(text(
            "constructed",
        ))));
        println!(
            "construct={}|{}|{}",
            message(&plain),
            message(&detail),
            detail.is_instance(&["java.lang.RuntimeException"]),
        );
    }
}

fn main() {
    probe::run();
}
