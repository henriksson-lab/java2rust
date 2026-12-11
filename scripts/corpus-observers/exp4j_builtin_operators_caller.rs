mod probe {
    use translated::{
        Exp4jBuiltinOperatorsCaller as Caller, JavaException, JavaString, OperatorValue,
    };

    fn failure(label: &str, result: Result<f64, JavaException>) {
        let error = result.unwrap_err();
        println!(
            "{label}={}|{}",
            error.get_class().get_name(),
            error.message().scalar_string().unwrap()
        );
    }

    fn call(label: &str, value: &OperatorValue, result: f64) {
        let symbol = value.get_symbol();
        let symbol = symbol
            .as_ref()
            .map(|symbol| symbol.scalar_string().unwrap().to_string())
            .unwrap_or_else(|| "null".to_owned());
        println!(
            "{label}={symbol}|{}|{}|{}|{:x}",
            value.get_num_operands(),
            value.is_left_associative(),
            value.get_precedence(),
            result.to_bits(),
        );
    }

    pub fn run() {
        println!("shared={}", Caller::change_allowed_character().unwrap());
        failure("short-args", Caller::apply_short());
        failure("absent-args", Caller::apply_empty());
        failure("null-args", Caller::apply_null());

        let symbol = JavaString::fresh("custom");
        let weighted = Caller::weighted(symbol.clone()).unwrap();
        call("callback", &weighted, Caller::weighted_result().unwrap());
        println!(
            "symbol-identity={}",
            weighted.get_symbol().unwrap().java_identity_eq(&symbol),
        );
        let nullable = Caller::no_operands().unwrap();
        call(
            "custom-constructor",
            &nullable,
            Caller::no_operands_result().unwrap(),
        );
        println!(
            "ignored-null-array={:x}",
            nullable.apply(None).unwrap().to_bits()
        );
    }
}

fn main() {
    probe::run();
}
