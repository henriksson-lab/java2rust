#[path = "common/mod.rs"]
mod common;

#[test]
fn checked_string_map_collector_keeps_mapper_and_duplicate_errors_in_order() {
    const SOURCE: &str = include_str!("fixtures/CheckedStringMapCollector.java");
    const REFERENCE: &str = include_str!("fixtures/CheckedStringMapCollectorReference.java");
    common::verify_java_sources_zero_contract(
        "CheckedStringMapCollectorReference",
        &[
            ("tests/fixtures/CheckedStringMapCollector.java", SOURCE),
            ("tests/fixtures/CheckedStringMapCollectorReference.java", REFERENCE),
        ],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_string_map_collector",
        &[new_java2rust::BatchSource::new("CheckedStringMapCollector.java", SOURCE)],
        r#"mod collector_probe {
    use translated::*;

    fn message(text: Option<JavaString>) -> String {
        text.unwrap().payload().scalar_string().unwrap()
    }

    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_collector_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());

        let words = ["a", "xx", "a"].map(JavaString::fresh);
        let error = CheckedStringMapCollector::divide(&words).unwrap_err();
        assert!(error.is_instance(&["java.lang.ArithmeticException"]));
        assert_eq!(message(error.get_message()), "/ by zero");
        let error = CheckedStringMapCollector::scores(&words).unwrap_err();
        assert!(error.is_instance(&["java.lang.ArithmeticException"]));
        assert_eq!(message(error.get_message()), "/ by zero");

        let words = ["a", "a", "xx"].map(JavaString::fresh);
        let error = CheckedStringMapCollector::divide(&words).unwrap_err();
        assert!(error.is_instance(&["java.lang.IllegalStateException"]));
        assert_eq!(message(error.get_message()), "Duplicate key a (attempted merging values -12 and -12)");
        let error = CheckedStringMapCollector::scores(&words).unwrap_err();
        assert!(error.is_instance(&["java.lang.IllegalStateException"]));
        assert_eq!(message(error.get_message()), "Duplicate key a (attempted merging values -12 and -12)");

        let words = ["a", "xyz"].map(JavaString::fresh);
        let result = CheckedStringMapCollector::divide(&words).unwrap();
        assert_eq!(result[&words[0]].primitive_value(), -12);
        assert_eq!(result[&words[1]].primitive_value(), 12);
        assert!(result.keys().any(|key| key.identity_ptr() == words[0].identity_ptr()));
        let lengths = CheckedStringMapCollector::lengths(&words).unwrap();
        assert_eq!(lengths[&words[0]].primitive_value(), 1);
        assert_eq!(lengths[&words[1]].primitive_value(), 3);
        let scores = CheckedStringMapCollector::scores(&words).unwrap();
        assert_eq!(scores[&words[0]].primitive_value(), -12);
        assert_eq!(scores[&words[1]].primitive_value(), 12);

        let words = ["a", "a"].map(JavaString::fresh);
        assert_eq!(message(CheckedStringMapCollector::caught(&words).unwrap()),
            "Duplicate key a (attempted merging values 1 and 1)");
        let code: i32 = CheckedStringMapCollector::caught_duplicate(&words);
        assert_eq!(code, 1);

        let words = ["a", "abc"].map(JavaString::fresh);
        assert_eq!(message(CheckedStringMapCollector::caught(&words).unwrap()), "ok");
    }
}

fn main() {
    collector_probe::check();
    println!("0");
}
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}
