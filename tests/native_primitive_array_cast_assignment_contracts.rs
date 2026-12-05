#[path = "common/mod.rs"]
mod common;

#[test]
fn checked_array_assignment_preserves_identity_null_failures_and_operand_evaluation() {
    const SOURCE: &str = include_str!("fixtures/PrimitiveArrayCastAssignmentProbe.java");
    common::verify_java_sources_zero_contract(
        "PrimitiveArrayCastAssignmentProbe",
        &[(
            "tests/fixtures/PrimitiveArrayCastAssignmentProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "primitive_array_cast_assignment",
        &[new_java2rust::BatchSource::new(
            "PrimitiveArrayCastAssignmentProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod assignment_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_array_assignment_no_jvm__");
        }
        super::JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().expect("explicit JDK19 classpath origin profile");
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::PrimitiveArrayCastAssignmentProbe::run().code(), 0);
    }
}
fn main() { assignment_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
