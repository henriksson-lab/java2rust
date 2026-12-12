#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CliStringNullableStagingProbe.java");
const ADAPTER: &str = r#"
mod nullable_string_probe {
    use super::*;
    trait ResultValue { fn value(self); }
    impl ResultValue for () { fn value(self) {} }
    impl<E: std::fmt::Debug> ResultValue for Result<(), E> {
        fn value(self) { self.unwrap() }
    }
    pub fn check() { CliStringNullableStagingProbe::main(&[]).value(); }
}
"#;

#[test]
fn nullable_string_conditional_preserves_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn nullable_conditional() {{ nullable_string_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "nullable_string_conditional", "CliStringNullableStagingProbe",
            "tests/fixtures/CliStringNullableStagingProbe.java", SOURCE, tests,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn nullable_string_conditional_preserves_production_semantics() {
    common::verify_java_sources_zero_contract("CliStringNullableStagingProbe",
        &[("tests/fixtures/CliStringNullableStagingProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ nullable_string_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "nullable_string_conditional_production",
        &[new_java2rust::BatchSource::new("nullable_string_conditional.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn owning_nullable_source_string_stays_in_its_local_until_the_check() {
    let source = r#"
public class NullableLocalStringProbe {
    private int calls;

    private String optional(boolean ordinary) {
        calls++;
        if (ordinary) {
            return null;
        }
        return "selected";
    }

    private String implicit(boolean ordinary) {
        String value = optional(ordinary);
        if (value != null) {
            return value;
        }
        return "ordinary";
    }

    private String explicit(boolean ordinary) {
        String value = this.optional(ordinary);
        if (value == null) {
            return "ordinary";
        }
        return value;
    }

    private int run() {
        return "ordinary".equals(implicit(true)) && "selected".equals(implicit(false))
            && "ordinary".equals(explicit(true)) && "selected".equals(explicit(false))
            && calls == 4 ? 0 : 1;
    }

    public static void main(String[] args) {
        System.out.println(new NullableLocalStringProbe().run());
    }
}
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "owning_nullable_source_string_local",
        &[new_java2rust::BatchSource::new("NullableLocalStringProbe.java", source)],
        r#"
trait Completion { fn finish(self); }
impl Completion for () { fn finish(self) {} }
impl Completion for Result<(), translated::JavaException> {
    fn finish(self) { self.unwrap(); }
}
fn main() { translated::NullableLocalStringProbe::main(&[]).finish(); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}
