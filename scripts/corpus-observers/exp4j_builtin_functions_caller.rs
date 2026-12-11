mod probe {
    use std::sync::{Arc, Mutex};
    use translated::{
        Exp4jBuiltinFunctionsCaller as Caller, FunctionValue, Functions, JavaException, JavaString,
        java_register_sync_array_class,
    };

    fn failure<T>(label: &str, outcome: Result<T, JavaException>) {
        let error = outcome.err().expect("Java operation must fail");
        let class = error.get_class().get_name();
        let message = error.message().scalar_string().unwrap().to_string();
        let detail = if class == "java.lang.IllegalArgumentException" {
            &message
        } else {
            "-"
        };
        println!("{label}={class}|{detail}");
    }

    fn call(label: &str, function: FunctionValue, operands: Vec<f64>) {
        let array = java_register_sync_array_class(Arc::new(Mutex::new(operands)), "[D");
        let name = function
            .get_name()
            .unwrap()
            .scalar_string()
            .unwrap()
            .to_string();
        let value = function.apply(Some(array)).unwrap();
        println!(
            "{label}={name}|{}|{:x}",
            function.get_num_arguments(),
            value.to_bits()
        );
    }

    pub fn run() {
        failure("lookup-null", Caller::lookup_null());
        let name = JavaString::fresh("abs");
        let abs = Functions::get_builtin_function(Some(&name))
            .unwrap()
            .unwrap();
        failure("apply-empty", Caller::apply_empty(abs.clone()));
        failure("apply-null-array", Caller::apply_null(abs));

        call(
            "callback",
            Caller::difference(JavaString::fresh("_difference")).unwrap(),
            vec![4.0, 1.25],
        );
        call("default-arity", Caller::unary().unwrap(), vec![1.25]);

        failure(
            "negative-arity",
            Caller::difference_with_arity(Some(JavaString::fresh("bad-name")), -1),
        );
        failure(
            "invalid-name",
            Caller::difference_with_arity(Some(JavaString::fresh("bad-name")), 2),
        );
        failure("null-name", Caller::difference_null());
    }
}

fn main() {
    probe::run();
}
