#[path = "common/mod.rs"]
mod common;

#[test]
fn prior_field_initializers_preserve_identity_order_scope_and_throwing_completion() {
    const SOURCE: &str = include_str!("fixtures/PriorFieldStagingProbe.java");
    common::verify_java_sources_zero_contract(
        "PriorFieldStagingProbe",
        &[(
            "tests/fixtures/PriorFieldStagingProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "prior_field_staging",
        &[new_java2rust::BatchSource::new(
            "PriorFieldStagingProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
        mod prior_field_staging_probe {
            trait Exit { fn code(self) -> i32; }
            impl Exit for i32 { fn code(self) -> i32 { self } }
            impl<E: std::fmt::Debug> Exit for Result<i32,E> {
                fn code(self) -> i32 { self.unwrap() }
            }
            pub fn check() {
                assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
                unsafe {
                    std::env::set_var("PATH", "");
                    std::env::set_var("JAVA_HOME", "/__native_prior_field_staging_no_jvm__");
                }
                assert_eq!(super::PriorFieldStagingProbe::run().code(), 0);
            }
        }
        fn main() { prior_field_staging_probe::check(); println!("0"); }"#,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn ordered_independent_frozen_array_initializer_preserves_native_aliases() {
    for (owner, path, source) in [
        ("OrderedFrozenInitializerProbe", "tests/fixtures/OrderedFrozenInitializerProbe.java",
            include_str!("fixtures/OrderedFrozenInitializerProbe.java")),
        ("DependentFrozenInitializerProbe", "tests/fixtures/DependentFrozenInitializerProbe.java",
            include_str!("fixtures/DependentFrozenInitializerProbe.java")),
    ] {
        let adapter =
        r#"
mod ordered_frozen_initializer_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    #[test] fn retained_array_owner() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_ordered_array_no_jvm__");
        }
        assert_eq!(ENTRY::run().value(), 0);
    }
}
"#.replace("ENTRY", owner);
        let adapter: &'static str = Box::leak(adapter.into_boxed_str());
        common::verify_java_fixture_zero_contract(owner, owner, path, source, adapter);
    }
}
