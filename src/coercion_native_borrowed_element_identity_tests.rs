use super::*;
use crate::conversion_plan::{LoweredType, Slot, SlotConversionPlan, plan_lowered_slot_conversion};
use crate::java_ir::{Expr, Member, Stmt};

fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}

fn borrowed(name: &str) -> RustSlotShape {
    let mut shape = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type(name));
    shape.ownership = OwnershipShape::SharedBorrow;
    shape
}

fn policy(
    element: RustSlotShape,
    target: RustSlotShape,
    facts: &FactSet,
) -> BorrowedElementSlotAdapterPolicy {
    let actual = LoweredType::optional_element_borrow_shape(element);
    let plan = plan_lowered_slot_conversion(&actual, Slot::Argument(target), facts);
    let SlotConversionPlan::BorrowedElement(policy) = plan.conversion() else {
        panic!("actual optional element plan: {plan:?}");
    };
    policy.clone()
}

// A rejected borrowed-element identity may select another valid conversion
// route. Refusal means no selected value-identity receipt, not a forced enum
// variant for an erased or otherwise incompatible destination.
fn selected_value_identity_is_admitted(
    element: RustSlotShape,
    target: RustSlotShape,
    facts: &FactSet,
) -> bool {
    let actual = LoweredType::optional_element_borrow_shape(element);
    let plan = plan_lowered_slot_conversion(&actual, Slot::Argument(target), facts);
    matches!(plan.conversion(), SlotConversionPlan::BorrowedElement(policy)
        if policy.selected_value_abi_matches())
}

#[test]
fn native_alias_element_identity_keeps_required_check_and_nullable_carrier() {
    let facts = facts();
    for (from, to) in [
        ("ByteBuffer", "java.nio.ByteBuffer"),
        ("java.nio.ByteBuffer", "ByteBuffer"),
    ] {
        for nullable_target in [false, true] {
            let mut target = borrowed(to);
            if nullable_target {
                target.java_ty = crate::types::nullable_java_type(target.java_ty);
                target.nominal_java_ty = Some(crate::parser::parse_hierarchy_type(to));
            }
            let policy = policy(borrowed(from), target, &facts);
            assert!(policy.selected_value_abi_matches(), "{policy:?}");
            assert!(
                !policy.mapped_value_abi_matches(),
                "native is not Rust-crate mapped"
            );
            let result = apply_slot_conversion_plan(
                RustExpr::Var("actual_getter_reference".into()),
                &SlotConversionPlan::BorrowedElement(policy),
            );
            let text = crate::emit::emit_expr(&result);
            assert_eq!(text.matches("actual_getter_reference").count(), 1, "{text}");
            assert!(
                !text.contains("_java_value")
                    && !text.contains("&JavaNioByteBuffer")
                    && !text.contains("&ByteBuffer"),
                "{text}"
            );
            assert_eq!(
                text.contains("Java null receiver"),
                !nullable_target,
                "null projection stays independent: {text}"
            );
            assert_eq!(text.contains("expect("), !nullable_target, "{text}");
        }
    }
}

#[test]
fn actual_source_map_getter_and_solved_formal_preserve_selected_reference() {
    let source = r#"import java.nio.ByteBuffer;
import java.util.Map;
class GetterProbe {
  static int inspect(ByteBuffer value) { return value.remaining(); }
  static int read(Map<String, java.nio.ByteBuffer> values) { return inspect(values.get("key")); }
}"#;
    let parsed = crate::parser::parse_java_source(source);
    let mut facts = facts();
    let symbols = crate::resolve::source_symbols_from_program(&parsed.program);
    let resolved = crate::resolve::resolve_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &facts,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    facts.extend_from(resolved.facts.clone());
    let program = &resolved.program;
    let usage = crate::usage::analyze_usage_with_facts(program, &facts);
    let representations = crate::representation::plan_representations(program, &facts);
    let signatures =
        crate::signature::solve_signatures_with_facts(program, &representations, &usage, &facts);
    let owner = &program.types[0];
    let method = |name: &str| {
        owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap()
    };
    let target = signatures
        .required_method_signature(owner, method("inspect"))
        .params()[0]
        .shape()
        .clone();
    assert_eq!(target.ownership, OwnershipShape::SharedBorrow);
    let read = method("read");
    let env = crate::expr_shape::shape_env_for_method(
        owner,
        read,
        signatures.required_method_signature(owner, read),
        &signatures,
    );
    let Stmt::Return(Some(Expr::Call { args, .. })) = &read.body.as_ref().unwrap().statements[0]
    else {
        panic!("source inspect invocation");
    };
    let Expr::Call {
        receiver: Some(receiver),
        ..
    } = &args[0]
    else {
        panic!("source Map.get");
    };
    let actual = crate::call_plan::native_collection_lowered_type(
        receiver,
        crate::call_plan::NativeCollectionMethod::MapGet,
        env.type_env(),
    )
    .unwrap();
    assert!(matches!(actual, LoweredType::OptionalElementBorrow { .. }));
    let plan = plan_lowered_slot_conversion(&actual, Slot::Argument(target), &facts);
    let SlotConversionPlan::BorrowedElement(policy) = plan.conversion() else {
        panic!("{plan:?}");
    };
    assert!(policy.selected_value_abi_matches());
    let result = apply_slot_conversion_plan(
        RustExpr::Var("actual_values_get_reference".into()),
        plan.conversion(),
    );
    let text = crate::emit::emit_expr(&result);
    assert!(text.contains("Java null receiver"), "{text}");
    assert_eq!(
        text.matches("actual_values_get_reference").count(),
        1,
        "{text}"
    );
    assert!(
        !text.contains("_java_value") && !text.contains("&ByteBuffer"),
        "{text}"
    );
}

#[test]
fn native_element_identity_refuses_source_binder_backend_and_physical_changes() {
    let base = facts();
    let element = borrowed("java.nio.ByteBuffer");
    let target = borrowed("ByteBuffer");
    for bad in [
        {
            let mut value = target.clone();
            value.java_ty = crate::parser::parse_hierarchy_type("other.ByteBuffer");
            value
        },
        {
            let mut value = target.clone();
            value.nominal_java_ty = Some(crate::parser::parse_hierarchy_type("T"));
            value
        },
        {
            let mut value = target.clone();
            value.nominal_java_ty = Some(crate::parser::parse_hierarchy_type("other.ByteBuffer"));
            value
        },
        {
            let mut value = target.clone();
            value.java_ty = crate::parser::parse_hierarchy_type("ByteBuffer<String>");
            value
        },
        {
            let mut value = target.clone();
            value.native_allocation =
                crate::storage_strategy::StoragePlacement::new(true, true, true);
            value
        },
        {
            let mut value = target.clone();
            value.nested_native_allocations.push((
                vec![0],
                crate::storage_strategy::StoragePlacement::new(true, true, true),
            ));
            value
        },
        {
            let mut value = target.clone();
            value.view = ViewShape::Str;
            value
        },
        {
            let mut value = target.clone();
            value.dispatch = DispatchShape::ErasedObject;
            value
        },
    ] {
        assert!(!selected_value_identity_is_admitted(
            element.clone(),
            bad,
            &base
        ));
    }
    let mut source = base.clone();
    source.extend_from(crate::resolve::declaration_facts_from_program(
        &crate::parser::parse_java_source("class ByteBuffer { int value; }").program,
    ));
    assert!(!selected_value_identity_is_admitted(
        element.clone(),
        target.clone(),
        &source
    ));
    let mut mapped = base;
    mapped
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "ByteBuffer".into(),
            rust_type_name: "JavaNioByteBuffer".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(!selected_value_identity_is_admitted(
        element, target, &mapped
    ));
    // The historical Source wire-name identity rule is not a native receipt.
    assert!(!selected_value_identity_is_admitted(
        borrowed("Owner.Item"),
        borrowed("Owner_Item"),
        &FactSet::default()
    ));
}

#[test]
fn mapped_element_identity_retains_its_separate_selected_policy() {
    let facts = crate::external_packs::parse_external_pack_manifest(include_str!(
        "../runtime/java-math/manifests/big-integer.facts"
    ))
    .facts()
    .clone();
    let policy = policy(
        borrowed("BigInteger"),
        borrowed("java.math.BigInteger"),
        &facts,
    );
    assert!(policy.mapped_value_abi_matches() && policy.selected_value_abi_matches());
    let result = apply_slot_conversion_plan(
        RustExpr::Var("mapped_reference".into()),
        &SlotConversionPlan::BorrowedElement(policy),
    );
    let text = crate::emit::emit_expr(&result);
    assert!(text.contains("Java null receiver"), "{text}");
    assert!(
        !text.contains("_java_value") && !text.contains("&JavaMathBigInteger"),
        "{text}"
    );
}
