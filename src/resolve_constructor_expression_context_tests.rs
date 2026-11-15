//! Prepared-source expression targets: inspect actual selected constructor
//! receipts rather than accepting a standalone inferred expression type.
use super::*;

fn prepared(source: &str) -> ResolvedProgram {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program, source)],
    ).expect("actual original TYPE census");
    crate::prepare_program_after_parse(&mut parsed.program, source);
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    binders.normalize(&mut parsed.program);
    normalize_native_optional_units(&mut [&mut parsed.program]);
    let owned = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput)
        .expect("actual prepared owner lease");
    let symbols = source_symbols_from_prepared_original_types(&parsed.program, owned)
        .expect("current original owners");
    resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &crate::stdlib::rust_stdlib_signature_facts(),
    )
}

fn assert_value_cells(result: &ResolvedProgram, count: usize) {
    assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
    let mut seen = 0;
    crate::semantic_analysis::walk_program_exprs(&result.program, &mut |expr| {
        if let Expr::New { infer_type_arguments: true, ty: JavaType::Named { name, .. }, resolved, .. } = expr
            && name == "Cell"
        {
            seen += 1;
            let call = resolved.as_ref().expect("contextual Cell diamond must select its constructor");
            assert_eq!(call.declaring_type, "Cell");
            assert!(matches!(&call.constructed_type, JavaType::Named { name, args }
                if name == "Cell" && args == &[JavaType::Named { name: "Value".into(), args: vec![] }]), "{call:?}");
            let receipt = call.invocation.as_deref().expect("actual selected invocation receipt");
            assert!(receipt.validation_error.is_none(), "{receipt:?}");
            assert!(receipt.pending_poly_arguments.is_empty(), "{receipt:?}");
            assert!(receipt.structurally_valid() && call.invocation_is_consistent(), "{call:?}");
            assert_eq!(receipt.owner_substitutions.len(), 1, "{receipt:?}");
            assert_eq!(receipt.owner_substitutions[0].1,
                JavaType::Named { name: "Value".into(), args: vec![] });
        }
    });
    assert_eq!(seen, count, "all real contextual constructor sites were inspected");
}

#[test]
fn expression_assignment_targets_lambda_result_before_diamond_selection() {
    let result = prepared(r#"
        interface Sup<T> { T get(); }
        class Value {}
        class Cell<T> { Cell() {} }
        class Host {
            Sup<Cell<Value>> make() {
                Sup<Cell<Value>> s = null;
                return (s = () -> new Cell<>());
            }
        }
    "#);
    assert_value_cells(&result, 1);
}

#[test]
fn named_and_anonymous_fields_keep_their_own_diamond_targets() {
    let result = prepared(r#"
        class Value {}
        class Cell<T> { Cell() {} }
        interface View { Cell<Value> make(); }
        class Host {
            Cell<Value> field = new Cell<>();
            View view = new View() {
                Cell<Value> inner = new Cell<>();
                public Cell<Value> make() { return new Cell<>(); }
            };
        }
    "#);
    assert_value_cells(&result, 3);
}

#[test]
fn switch_expression_targets_each_value_without_targeting_selector() {
    let result = prepared(r#"
        class Value {}
        class Cell<T> { Cell() {} }
        class Host {
            Cell<Value> make(int selector) {
                return switch (selector) {
                    case 0 -> new Cell<>();
                    default -> new Cell<>();
                };
            }
        }
    "#);
    assert_value_cells(&result, 2);
}
