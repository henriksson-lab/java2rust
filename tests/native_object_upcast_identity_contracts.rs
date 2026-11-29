#[path = "common/mod.rs"]
mod common;

#[test]
fn source_object_upcast_identity_retains_managed_owner_without_erasing_its_transport() {
    const SOURCE: &str =
        include_str!("fixtures/native_object_upcast_identity/NativeObjectUpcastIdentityProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeObjectUpcastIdentityProbe",
        &[(
            "tests/fixtures/native_object_upcast_identity/NativeObjectUpcastIdentityProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_object_upcast_identity",
        &[new_java2rust::BatchSource::new(
            "NativeObjectUpcastIdentityProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod object_upcast_identity_probe {
    use super::*;
    trait Exit { fn code(self)->i32; }
    impl Exit for i32 { fn code(self)->i32 {self} }
    impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn code(self)->i32 {self.unwrap()} }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(),Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_object_upcast_identity_no_jvm__");
        }
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeObjectUpcastIdentityProbe::run().code(),0);
    }
}
fn main(){object_upcast_identity_probe::check();println!("0");}
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
