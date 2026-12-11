mod probe {
    use std::{
        cell::RefCell,
        rc::Rc,
        sync::{Arc, Mutex},
    };
    use translated::{
        JavaException, JtsMatrixNullCaller as Caller, java_register_local_array_class,
        java_register_sync_array_class,
    };

    fn failure<T>(label: &str, result: Result<T, JavaException>) {
        let error = result.err().expect("the Java array access must fail");
        println!(
            "{label}={}|{}",
            error.get_class().get_name(),
            error.message().scalar_string().unwrap()
        );
    }

    pub fn run() {
        let right = java_register_sync_array_class(Arc::new(Mutex::new(vec![5.0])), "[D");
        failure("missing-matrix", Caller::missing_matrix(&right));
        println!("right-after={:?}", &*right.lock().unwrap());

        let first = java_register_local_array_class(Rc::new(RefCell::new(vec![2.0])), "[D");
        let rows = java_register_local_array_class(
            Rc::new(RefCell::new(vec![Some(first.clone())])),
            "[[D",
        );
        failure("missing-right", Caller::missing_right(&rows));
        assert!(Rc::ptr_eq(rows.borrow()[0].as_ref().unwrap(), &first));
        println!("rows-after=[{:?}]", &*first.borrow());

        failure("missing-both", Caller::missing_both());
    }
}

fn main() {
    probe::run();
}
