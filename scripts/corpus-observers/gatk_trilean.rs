mod probe {
    use translated::{JavaException, JavaString, Trilean};

    fn class_name(error: JavaException) -> String {
        let class = error.class_name();
        if class.contains('.') {
            class.to_owned()
        } else {
            format!("java.lang.{class}")
        }
    }

    pub fn run() {
        for value in [false, true] {
            let result = Trilean::of(value).unwrap();
            println!("of={value}|{}|{}", result.name(), result.ordinal());
        }
        for value in Trilean::values() {
            let name = JavaString::fresh(value.name());
            let looked_up = Trilean::__java_value_of_nullable_result(Some(&name)).unwrap();
            println!(
                "value={}|{}|{}",
                value.name(),
                value.ordinal(),
                looked_up == value
            );
        }
        let mut snapshot = Trilean::values();
        snapshot[0] = Trilean::UNKNOWN;
        println!("values-copy={}", Trilean::values()[0].name());

        let lowercase = JavaString::fresh("true");
        println!(
            "lowercase={}",
            class_name(Trilean::__java_value_of_nullable_result(Some(&lowercase)).unwrap_err())
        );
        println!(
            "null={}",
            class_name(Trilean::__java_value_of_nullable_result(None).unwrap_err())
        );
    }
}

fn main() {
    probe::run();
}
