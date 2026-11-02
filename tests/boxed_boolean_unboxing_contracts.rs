#[path = "common/mod.rs"]
mod common;
mod boxed_boolean_guard {
use super::common;
const SOURCE: &str = include_str!("fixtures/BoxedBooleanGuardProbe.java");
const ADAPTER: &str = r#"
mod boxed_boolean_guard_probe {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    pub fn check() { BoxedBooleanGuardProbe::main(&[]).completed(); }
}
"#;
#[test]
fn boxed_boolean_guard_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn boxed_boolean_guard() {{ boxed_boolean_guard_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract("boxed_boolean_guard", "BoxedBooleanGuardProbe",
            "tests/fixtures/BoxedBooleanGuardProbe.java", SOURCE, tests);
    }).unwrap().join().unwrap();
}
#[test]
fn boxed_boolean_guard_production() {
    common::verify_java_sources_zero_contract("BoxedBooleanGuardProbe",
        &[("tests/fixtures/BoxedBooleanGuardProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ boxed_boolean_guard_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources("boxed_boolean_guard_production",
        &[new_java2rust::BatchSource::new("BoxedBooleanGuardProbe.java", SOURCE)], &harness);
    assert_eq!(observed.stdout, "0\n");
}

}
mod boxed_boolean_static_effects {
use super::common;
const SOURCE: &str = include_str!("fixtures/BoxedBooleanEffectsProbe.java");
const ADAPTER: &str = r#"
mod boxed_boolean_static_effects_probe {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    pub fn check() { BoxedBooleanEffectsProbe::main(&[]).completed(); }
}
"#;
#[test]
fn boxed_boolean_static_effects_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn boxed_boolean_static_effects() {{ boxed_boolean_static_effects_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract("boxed_boolean_static_effects", "BoxedBooleanEffectsProbe",
            "tests/fixtures/BoxedBooleanEffectsProbe.java", SOURCE, tests);
    }).unwrap().join().unwrap();
}
#[test]
fn boxed_boolean_static_effects_production() {
    common::verify_java_sources_zero_contract("BoxedBooleanEffectsProbe",
        &[("tests/fixtures/BoxedBooleanEffectsProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ boxed_boolean_static_effects_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources("boxed_boolean_static_effects_production",
        &[new_java2rust::BatchSource::new("BoxedBooleanEffectsProbe.java", SOURCE)], &harness);
    assert_eq!(observed.stdout, "0\n");
}

}
mod boxed_boolean_mutable_instance_effects {
use super::common;
const SOURCE: &str = include_str!("fixtures/BoxedBooleanInstanceEffectsProbe.java");
const ADAPTER: &str = r#"
mod boxed_boolean_mutable_instance_effects_probe {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    pub fn check() { BoxedBooleanInstanceEffectsProbe::main(std::rc::Rc::new(std::cell::RefCell::new(Vec::new()))).completed(); }
}
"#;
#[test]
fn boxed_boolean_mutable_instance_effects_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn boxed_boolean_mutable_instance_effects() {{ boxed_boolean_mutable_instance_effects_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract("boxed_boolean_mutable_instance_effects", "BoxedBooleanInstanceEffectsProbe",
            "tests/fixtures/BoxedBooleanInstanceEffectsProbe.java", SOURCE, tests);
    }).unwrap().join().unwrap();
}
#[test]
fn boxed_boolean_mutable_instance_effects_production() {
    common::verify_java_sources_zero_contract("BoxedBooleanInstanceEffectsProbe",
        &[("tests/fixtures/BoxedBooleanInstanceEffectsProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ boxed_boolean_mutable_instance_effects_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources("boxed_boolean_mutable_instance_effects_production",
        &[new_java2rust::BatchSource::new("BoxedBooleanInstanceEffectsProbe.java", SOURCE)], &harness);
    assert_eq!(observed.stdout, "0\n");
}

}
mod boxed_boolean_mixed_effects {
use super::common;
const SOURCE: &str = include_str!("fixtures/BoxedBooleanValueEffectsProbe.java");
const ADAPTER: &str = r#"
mod boxed_boolean_mixed_effects_probe {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    pub fn check() { BoxedBooleanValueEffectsProbe::main(&[]).completed(); }
}
"#;
#[test]
fn boxed_boolean_mixed_effects_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn boxed_boolean_mixed_effects() {{ boxed_boolean_mixed_effects_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract("boxed_boolean_mixed_effects", "BoxedBooleanValueEffectsProbe",
            "tests/fixtures/BoxedBooleanValueEffectsProbe.java", SOURCE, tests);
    }).unwrap().join().unwrap();
}
#[test]
fn boxed_boolean_mixed_effects_production() {
    common::verify_java_sources_zero_contract("BoxedBooleanValueEffectsProbe",
        &[("tests/fixtures/BoxedBooleanValueEffectsProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ boxed_boolean_mixed_effects_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources("boxed_boolean_mixed_effects_production",
        &[new_java2rust::BatchSource::new("BoxedBooleanValueEffectsProbe.java", SOURCE)], &harness);
    assert_eq!(observed.stdout, "0\n");
}

}
mod boxed_boolean_qualified_effects {
use super::common;
const SOURCE: &str = include_str!("fixtures/BoxedBooleanQualifiedEffectsProbe.java");
const ADAPTER: &str = r#"
mod boxed_boolean_qualified_effects_probe {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    pub fn check() { BoxedBooleanQualifiedEffectsProbe::main(&[]).completed(); }
}
"#;
#[test]
fn boxed_boolean_qualified_effects_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn boxed_boolean_qualified_effects() {{ boxed_boolean_qualified_effects_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract("boxed_boolean_qualified_effects", "BoxedBooleanQualifiedEffectsProbe",
            "tests/fixtures/BoxedBooleanQualifiedEffectsProbe.java", SOURCE, tests);
    }).unwrap().join().unwrap();
}
#[test]
fn boxed_boolean_qualified_effects_production() {
    common::verify_java_sources_zero_contract("BoxedBooleanQualifiedEffectsProbe",
        &[("tests/fixtures/BoxedBooleanQualifiedEffectsProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ boxed_boolean_qualified_effects_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources("boxed_boolean_qualified_effects_production",
        &[new_java2rust::BatchSource::new("BoxedBooleanQualifiedEffectsProbe.java", SOURCE)], &harness);
    assert_eq!(observed.stdout, "0\n");
}

}
