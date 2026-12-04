#[path = "common/mod.rs"]
mod common;

#[test]
fn native_field_array_snapshots_keep_the_original_owner_across_reentrant_rebinding() {
    const SOURCE: &str =
        include_str!("fixtures/native_field_array_snapshot/NativeFieldArraySnapshotProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeFieldArraySnapshotProbe",
        &[(
            "tests/fixtures/native_field_array_snapshot/NativeFieldArraySnapshotProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_field_array_snapshot",
        &[new_java2rust::BatchSource::new(
            "NativeFieldArraySnapshotProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod field_array_snapshot_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_field_array_snapshot_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeFieldArraySnapshotProbe::run().code(), 0);
    }
}
fn main() { field_array_snapshot_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
