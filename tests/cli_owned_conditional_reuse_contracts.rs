#[path = "common/mod.rs"]
mod common;
const OWNED: &str = include_str!("fixtures/CliStringOwnedBoundaryProbe.java");
const GUARDS: &str = include_str!("fixtures/ConditionalBranchReuseGuardsProbe.java");

fn adapter(owner: &str) -> String {
    format!(r#"
mod conditional_reuse_probe {{
    use super::*;
    trait Completed {{ fn completed(self); }}
    impl Completed for () {{ fn completed(self) {{}} }}
    impl<E: std::fmt::Debug> Completed for Result<(), E> {{
        fn completed(self) {{ self.unwrap(); }}
    }}
    pub fn check() {{ {owner}::main(&[]).completed(); }}
}}
"#)
}

fn standalone(name: &str, owner: &str, path: &str, source: &str) {
    let tests: &'static str = Box::leak(format!(
        "{}\n#[test] fn conditional_reuse() {{ conditional_reuse_probe::check(); }}\n", adapter(owner),
    ).into_boxed_str());
    common::verify_java_fixture_zero_contract(name, owner, path, source, tests);
}

fn production(name: &str, owner: &str, path: &str, source: &str) {
    common::verify_java_sources_zero_contract(owner, &[(path, source)]);
    let harness = format!("use translated::*;\n{}\nfn main() {{ conditional_reuse_probe::check(); }}\n", adapter(owner));
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        name, &[new_java2rust::BatchSource::new(path, source)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn cli_owned_conditional_reuse_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        standalone("cli_owned_conditional_reuse", "CliStringOwnedBoundaryProbe", "tests/fixtures/CliStringOwnedBoundaryProbe.java", OWNED);
    }).unwrap().join().unwrap();
}

#[test]
fn cli_owned_conditional_reuse_production() {
    production("cli_owned_conditional_reuse_production", "CliStringOwnedBoundaryProbe", "tests/fixtures/CliStringOwnedBoundaryProbe.java", OWNED);
}

#[test]
fn conditional_branch_reuse_guards_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        standalone("conditional_branch_reuse_guards", "ConditionalBranchReuseGuardsProbe", "tests/fixtures/ConditionalBranchReuseGuardsProbe.java", GUARDS);
    }).unwrap().join().unwrap();
}

#[test]
fn conditional_branch_reuse_guards_production() {
    production("conditional_branch_reuse_guards_production", "ConditionalBranchReuseGuardsProbe", "tests/fixtures/ConditionalBranchReuseGuardsProbe.java", GUARDS);
}
