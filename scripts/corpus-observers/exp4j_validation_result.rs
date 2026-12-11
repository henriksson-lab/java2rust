mod probe {
    use std::sync::{Arc, Mutex};
    use translated::{JavaString, JavaSyncNativeCollection, ValidationResult};

    fn text(value: JavaString) -> String {
        String::from_utf16(value.units()).unwrap()
    }

    pub fn run() {
        let errors = Arc::new(Mutex::new(JavaSyncNativeCollection::list(Vec::new(), true)));
        let result = Arc::new(ValidationResult::new(false, Some(errors.clone())).unwrap());
        let exposed = ValidationResult::get_errors_with_outer(result.clone()).unwrap();
        println!(
            "initial={}|{}|{}",
            ValidationResult::is_valid_with_outer(result.clone()),
            Arc::ptr_eq(&exposed, &errors),
            exposed.lock().unwrap().len()
        );
        errors
            .lock()
            .unwrap()
            .list_add_result(JavaString::fresh("first error"))
            .unwrap();
        println!(
            "input-mutation={}",
            text(exposed.lock().unwrap().list_get_result(0).unwrap())
        );
        exposed
            .lock()
            .unwrap()
            .list_add_result(JavaString::fresh("second error"))
            .unwrap();
        let errors = errors.lock().unwrap();
        println!(
            "output-mutation={}|{}",
            errors.len(),
            text(errors.list_get_result(1).unwrap())
        );
        drop(errors);
        let no_errors = Arc::new(ValidationResult::new(true, None).unwrap());
        println!(
            "nullable={}|{}",
            ValidationResult::is_valid_with_outer(no_errors.clone()),
            ValidationResult::get_errors_with_outer(no_errors.clone()).is_none()
        );
        let success = ValidationResult::__static_SUCCESS().unwrap().unwrap();
        println!(
            "singleton={}|{}|{}|{}",
            Arc::ptr_eq(
                &success,
                &ValidationResult::__static_SUCCESS().unwrap().unwrap()
            ),
            ValidationResult::is_valid_with_outer(success.clone()),
            ValidationResult::get_errors_with_outer(success.clone()).is_none(),
            Arc::ptr_eq(&success, &no_errors)
        );
    }
}

fn main() {
    probe::run();
}
