// PROPOSED TEST MODULE ONLY. Not compiled or installed into any source.
// Suggested registration in stdlib.rs:
// #[cfg(test)]
// #[path = "stdlib_inherited_source_inventory_tests.rs"]
// mod inherited_source_inventory_contracts;
use super::*;
use crate::java_ir::{Program, TypeDecl};

const NUMBER_SOURCE: &str = r#"
package base;
public class Base<T> extends java.lang.Number {
    public int intValue() { return 1; }
    public long longValue() { return 1; }
    public float floatValue() { return 1; }
    public double doubleValue() { return 1; }
    public byte byteValue() { return 1; }
    public short shortValue() { return 1; }
}
"#;
const CHILD_SOURCE: &str = r#"
package client;
class Mid<V> extends base.Base<V> {}
class DefaultNum<U> extends Mid<U> {}
class OverrideNum<U> extends base.Base<U> {
    public byte byteValue() { return 2; }
    public short shortValue() { return 3; }
}
class StaticBase { public static int tag() { return 4; } }
class StaticChild extends StaticBase {}
class PlainParent<Q> { public int borrowedOperation() { return 8; } }
abstract class ConstructionOnly extends PlainParent<String> {
    int state;
    ConstructionOnly() { this.state = 3; }
}
class ConcreteControl extends ConstructionOnly {}
class Foreign { public int untouched() { return 9; } }
"#;

// Real raw TYPE census -> prepared namespace -> scoped normalization -> actual
// resolver. No signature solve/full batch context, actual JDK subprocess, Rust
// emission or source-body inventory fabricated in test code.
fn prepared_resolved(sources: &[&str]) -> (Program, crate::facts::FactSet) {
    let mut parsed = sources.iter().map(|source| crate::parser::parse_java_source(source)).collect::<Vec<_>>();
    for unit in &parsed { assert!(!unit.diagnostics.has_errors(), "{:?}", unit.diagnostics); }
    let receipt = {
        let mut units = parsed.iter_mut().zip(sources).map(|(unit, source)| (&mut unit.program, *source)).collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt(&mut units).unwrap()
    };
    for (unit, source) in parsed.iter_mut().zip(sources) { crate::prepare_program_after_parse(&mut unit.program, source); }
    {
        let mut units = parsed.iter_mut().map(|unit| &mut unit.program).collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units { binders.normalize(unit); }
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let mut namespace = Program::default();
    for unit in &parsed { crate::merge_program_context(&mut namespace, unit.program.clone()); }
    let inputs = parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>();
    let prepared = receipt.seal_prepared(&namespace, &inputs,
        crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&namespace, prepared).unwrap();
    let external = crate::effective_external_facts_with_stdlib(&crate::facts::FactSet::default(), None);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &namespace, crate::diagnostics::DiagnosticBag::new(), &symbols, &external);
    assert!(symbols.current_prepared_source_aliases(&resolved.program).is_some(), "same owned prepared namespace retained");
    (resolved.program, resolved.facts)
}
fn declared<'a>(program: &'a Program, canonical: &str) -> &'a TypeDecl {
    program.types.iter().find(|ty| ty.source_names.as_ref().is_some_and(|names| names.canonical == canonical)).unwrap()
}
const NUMERIC: [(&str, &str); 6] = [
    ("int_value", "i32"), ("long_value", "i64"), ("float_value", "f32"),
    ("double_value", "f64"), ("byte_value", "i8"), ("short_value", "i16"),
];
fn assert_native_candidates_suppressed(support: &mut ExternalApiFacadeSupport<'_>, owner: &str) {
    for (name, output) in NUMERIC {
        assert!(!support.add_method(owner.to_owned(), external_facade_instance_method(name, 0, output)),
            "source operation owns {owner}::{name}/0; fallback must not be emitted");
    }
}

#[test]
fn prepared_generic_source_inherited_slots_suppress_matching_numeric_fallbacks() {
    let (program, facts) = prepared_resolved(&[NUMBER_SOURCE, CHILD_SOURCE]);
    let representations = crate::representation::plan_representations(&program, &facts);
    let mut support = ExternalApiFacadeSupport::default();
    support.add_emitted_source_method_signatures_with_representations(
        &program, &BTreeSet::new(), Some(&representations));
    for (canonical, expected_inherited) in [("client.DefaultNum", 6), ("client.OverrideNum", 4)] {
        let owner = declared(&program, canonical);
        // Same selector/name/arity consumed by lower.rs source operation append.
        let inherited = crate::inherited_members::inherited_instance_method_refs_for_type(owner, &program);
        let selected = inherited.iter().filter(|entry| NUMERIC.iter().any(|(name, _)| entry.rust_name() == *name)).collect::<Vec<_>>();
        assert_eq!(selected.len(), expected_inherited);
        assert!(selected.iter().all(|entry| entry.method().params.is_empty()));
        let rust_owner = rust_name_for_java_named_type(&owner.name);
        assert_native_candidates_suppressed(&mut support, &rust_owner);
        // Exact arity/name suppression only; unrelated callable survives.
        assert!(support.add_method(rust_owner.clone(), external_facade_instance_method("unrelated", 0, "i32")));
        assert!(support.add_method(rust_owner, external_facade_instance_method("int_value", 1, "i32")));
    }
    // Retain existing nongeneric inherited static-family inventory behavior.
    let static_child = declared(&program, "client.StaticChild");
    let static_owner = rust_name_for_java_named_type(&static_child.name);
    assert!(support.emitted_source_methods.contains(&(static_owner.clone(), "tag".into(), 0)));
    assert!(!support.add_method(static_owner, external_facade_static_method("tag", 0, "i32")));
}

#[test]
fn construction_only_and_explicit_source_surfaces_do_not_gain_new_suppression() {
    let (program, facts) = prepared_resolved(&[NUMBER_SOURCE, CHILD_SOURCE]);
    let representations = crate::representation::plan_representations(&program, &facts);
    let construction = declared(&program, "client.ConstructionOnly");
    // Actual computed representation classification, not a hand-minted flag.
    assert!(representations.abstract_owner_is_construction_only(&construction.name));
    let inherited = crate::inherited_members::inherited_instance_method_refs_for_type(construction, &program);
    assert!(inherited.iter().any(|entry| entry.rust_name() == "borrowed_operation"));
    let mut support = ExternalApiFacadeSupport::default();
    // Explicit summary/boundary exclusion also remains authoritative even with
    // the new Some(actual representations) publication path.
    let excluded = declared(&program, "client.OverrideNum");
    let excluded_keys = BTreeSet::from([excluded.name.clone()]);
    support.add_emitted_source_method_signatures_with_representations(
        &program, &excluded_keys, Some(&representations));
    let construction_owner = rust_name_for_java_named_type(&construction.name);
    assert!(!support.emitted_source_methods.contains(&(
        construction_owner.clone(), "borrowed_operation".into(), 0)),
        "construction-only class does not publish the new selected inherited operation");
    assert!(support.add_method(construction_owner,
        external_facade_instance_method("borrowed_operation", 0, "i32")));
    let owner = rust_name_for_java_named_type(&excluded.name);
    assert!(!support.emitted_source_methods.iter().any(|(name, _, _)| name == &owner));
    for (name, output) in NUMERIC {
        assert!(support.add_method(owner.clone(), external_facade_instance_method(name, 0, output)));
    }
    let other = declared(&program, "client.Foreign");
    assert!(crate::inherited_members::inherited_instance_method_refs_for_type(other, &program).is_empty());
    assert!(support.add_method(rust_name_for_java_named_type(&other.name),
        external_facade_instance_method("int_value", 0, "i32")));
    assert!(support.add_method("JavaLangNumberExternalControl".into(),
        external_facade_instance_method("int_value", 0, "i32")));
}
