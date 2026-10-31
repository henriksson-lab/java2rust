#[path = "common/mod.rs"]
mod common;

fn verify(id: &str, class: &str, source: &str) {
    let driver = format!(
        r#"
trait Exit {{ fn value(self) -> i32; }}
impl Exit for i32 {{ fn value(self) -> i32 {{ self }} }}
impl<E: std::fmt::Debug> Exit for Result<i32,E> {{ fn value(self) -> i32 {{ self.unwrap() }} }}
#[test] fn java_semantics() {{ assert_eq!({class}::run().value(), 0); }}
"#
    );
    common::verify_java_fixture_zero_contract(id, class, &format!("tests/corpus/commons-sweep/{class}.java"), source, Box::leak(driver.into_boxed_str()));
}

#[test]
fn conditional_values_discharge_branch_exceptions_once() {
    verify("sweep_conditional_effects", "ConditionalEffectsProbe", include_str!("corpus/commons-sweep/ConditionalEffectsProbe.java"));
}

#[test]
fn compound_array_reads_drop_loans_before_rhs_and_keep_checks_ordered() {
    verify("sweep_compound_array", "ArrayCompoundReadProbe", include_str!("corpus/commons-sweep/ArrayCompoundReadProbe.java"));
}

#[test]
fn stateful_supplier_branches_assign_locals_and_retain_one_escaping_owner() {
    verify("sweep_supplier_branch", "StatefulSupplierBranchProbe", include_str!("corpus/commons-sweep/StatefulSupplierBranchProbe.java"));
}
