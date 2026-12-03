use super::*;
use crate::java_ir::PrimitiveType;
use crate::shape_projection::{
    canonical_source_primitive_array_storage_paths, native_collection_stored_child_shape,
    source_param_shape_for_java_type, source_return_shape_for_java_type,
    source_storage_shape_for_java_type,
};
use crate::storage_strategy::StoragePlacement;

const DECLARATIONS: &str = r#"
import java.util.List;
class P {
    byte[] bytes;
    List<byte[]> stored;
    P(byte[] input) { bytes = input; }
    static byte[] castBytes(Object source) { return (byte[])source; }
    static char[] castChars(Object source) { return (char[])source; }
    static int[] castInts(Object source) { return (int[])source; }
    static int read(byte[] values) { return values[0]; }
    static void mutate(byte[] values) { values[0] = 4; }
    static int first(byte... values) { return values[0]; }
    static byte[] retain(byte[] input) { byte[] local = input; return local; }
    static List<byte[]> list(List<byte[]> values) { return values; }
}
"#;

fn prepared(source: &str) -> (Program, FactSet, UsageFacts, RepresentationPlan) {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program,
        &resolved.facts,
        &crate::stdlib::rust_stdlib_signature_facts(),
    );
    let reps = crate::representation::plan_representations(&resolved.program, &semantic.facts);
    (resolved.program, semantic.facts, semantic.usage, reps)
}

fn array(primitive: PrimitiveType) -> JavaType {
    JavaType::Array(Box::new(JavaType::Primitive(primitive)))
}

fn canonical() -> StoragePlacement {
    StoragePlacement::new(true, true, true)
}

fn render(shape: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> String {
    crate::emit::emit_type(
        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, facts, reps),
    )
}

#[test]
fn source_array_storage_contract_is_seeded_before_graph_in_every_declared_slot() {
    let (program, facts, usage, reps) = prepared(DECLARATIONS);
    assert_eq!(
        reps.canonical_native_primitive_array_allocation(&array(PrimitiveType::Byte)),
        Some(canonical())
    );
    let constraints =
        collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
    let expected = SignatureConstraint::RequiredNativeAllocation(canonical());
    for (name, method) in &constraints.methods {
        for (ty, slot) in method.param_java_types.iter().zip(&method.params) {
            if reps
                .canonical_native_primitive_array_allocation(ty)
                .is_some()
            {
                assert!(
                    slot.contains(&expected),
                    "unseeded param {name:?}: {slot:?}"
                );
            }
        }
        if method.return_java_type.as_ref().is_some_and(|ty| {
            reps.canonical_native_primitive_array_allocation(ty)
                .is_some()
        }) {
            assert!(
                method.return_constraints.contains(&expected),
                "unseeded return {name:?}"
            );
        }
        for local in &method.locals {
            if reps
                .canonical_native_primitive_array_allocation(&local.java_ty)
                .is_some()
            {
                assert!(
                    local.constraints.contains(&expected),
                    "unseeded local {local:?}"
                );
            }
        }
    }
    let field = constraints
        .fields
        .iter()
        .find(|(key, _)| key.field_name == "bytes")
        .unwrap()
        .1;
    assert!(field.contains(&expected));
    assert!(
        constraints
            .constructors
            .values()
            .any(|ctor| ctor.params.iter().any(|slot| slot.contains(&expected)))
    );
    let nested = SignatureConstraint::RequiredNestedNativeAllocation {
        path: vec![0],
        placement: canonical(),
    };
    let field = constraints
        .fields
        .iter()
        .find(|(key, _)| key.field_name == "stored")
        .unwrap()
        .1;
    assert!(
        field.contains(&nested),
        "stored List<byte[]> child: {field:?}"
    );
}

#[test]
fn read_mutate_and_varargs_source_formals_preserve_the_same_canonical_array_header() {
    let (program, facts, usage, reps) = prepared(DECLARATIONS);
    let plan = solve_signatures_with_facts(&program, &reps, &usage, &facts);
    let owner = program.types.iter().find(|ty| ty.name == "P").unwrap();
    for method in owner.members.iter().filter_map(|member| match member {
        Member::Method(method) if matches!(method.name.as_str(), "read" | "mutate" | "first") => {
            Some(method)
        }
        _ => None,
    }) {
        let shape = plan.required_method_signature(owner, method).params()[0].shape();
        assert_eq!(
            shape.native_allocation,
            canonical(),
            "{}: {shape:?}",
            method.name
        );
        // The incumbent emitted-source ABI owns a retained array header when
        // its body mutates/rebinds that array. Ownership copies the Arc, never
        // its Vec payload. Read-only and varargs loans retain the same owner.
        let expected = if method.name == "mutate" {
            OwnershipShape::Owned
        } else {
            OwnershipShape::SharedBorrow
        };
        assert_eq!(shape.ownership, expected, "{}: {shape:?}", method.name);
        assert_eq!(shape.view, ViewShape::Native);
        let ty = render(shape, &facts, &reps);
        let header = if expected == OwnershipShape::SharedBorrow {
            "&std::sync::Arc<std::sync::Mutex<Vec<i8>>>"
        } else {
            "std::sync::Arc<std::sync::Mutex<Vec<i8>>>"
        };
        assert!(
            ty == header || ty == format!("Option<{header}>"),
            "{}: {ty}",
            method.name
        );
    }
}

#[test]
fn actual_source_mutation_constraints_normalize_cell_borrow_before_final_owning_abi() {
    let (program, facts, usage, reps) = prepared(DECLARATIONS);
    let owner = program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "mutate" => Some(method),
            _ => None,
        })
        .unwrap();
    let key = MethodKey::source_method(owner, method);
    let constraints =
        collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
    let actual = constraints.methods.get(&key).unwrap().params[0].clone();
    assert!(
        actual.contains(&SignatureConstraint::RequiredOwnership(
            OwnershipShape::MutableBorrow
        )),
        "actual array write must supply the payload mutation contract: {actual:?}"
    );
    let semantic = solve_signature_shape_with_facts(
        &reps,
        SignatureShapeRequest::new(
            method.params[0].ty.clone(),
            SignatureSlotRole::Param { is_varargs: false },
            actual,
            vec![],
        ),
        &facts,
    )
    .unwrap();
    assert_eq!(semantic.native_allocation, canonical());
    assert_eq!(semantic.ownership, OwnershipShape::SharedBorrow);
    assert_eq!(
        render(&semantic, &facts, &reps),
        "&std::sync::Arc<std::sync::Mutex<Vec<i8>>>"
    );
    let plan = solve_signatures_with_facts(&program, &reps, &usage, &facts);
    let finalization = plan
        .source_param_abi_finalizations()
        .iter()
        .find(|change| change.method == key && change.parameter == 0)
        .expect("existing owning retained-array ABI is installed explicitly");
    assert_eq!(
        finalization.semantic_shape.ownership,
        OwnershipShape::SharedBorrow
    );
    assert_eq!(finalization.physical_shape.ownership, OwnershipShape::Owned);
    assert_eq!(
        finalization.semantic_shape.native_allocation,
        finalization.physical_shape.native_allocation
    );
    assert_eq!(finalization.physical_shape.native_allocation, canonical());
}

#[test]
fn nullable_source_array_projection_and_weak_native_producers_are_distinct_contracts() {
    let (_, facts, _, reps) = prepared(DECLARATIONS);
    for (primitive, element) in [
        (PrimitiveType::Byte, "i8"),
        (PrimitiveType::Char, "JavaCodeUnit"),
        (PrimitiveType::Int, "i32"),
    ] {
        let ty = array(primitive);
        let nullable = crate::types::nullable_java_type(ty.clone());
        let storage = source_storage_shape_for_java_type(&reps, nullable.clone(), &facts);
        let param = source_param_shape_for_java_type(&reps, nullable.clone(), false, &facts);
        let returned = source_return_shape_for_java_type(&reps, &nullable, &facts).unwrap();
        assert_eq!(
            render(&storage, &facts, &reps),
            format!("Option<std::sync::Arc<std::sync::Mutex<Vec<{element}>>>>")
        );
        assert_eq!(
            render(&param, &facts, &reps),
            format!("Option<&std::sync::Arc<std::sync::Mutex<Vec<{element}>>>>")
        );
        assert_eq!(returned.ownership, OwnershipShape::Owned);
        assert_eq!(
            render(&returned, &facts, &reps),
            render(&storage, &facts, &reps)
        );
        // Existing physical native operations can still produce plain Vec.
        // The destination contract cannot attest that a payload loan, Rc or
        // Arc<Vec> has the synchronized mutable canonical owner already.
        for placement in [
            StoragePlacement::default(),
            StoragePlacement::new(true, false, false),
            StoragePlacement::new(true, true, false),
            StoragePlacement::new(true, false, true),
        ] {
            let mut actual = crate::shape_projection::value_shape(ty.clone());
            actual.native_allocation = placement;
            assert_ne!(actual.native_allocation, storage.native_allocation);
        }
        assert!(
            !crate::shape_projection::storage_shape_for_java_type(&reps, ty.clone())
                .native_allocation
                .shared()
        );
        assert!(
            !crate::shape_projection::return_shape_for_java_type(&reps, &ty)
                .unwrap()
                .native_allocation
                .shared()
        );
        assert!(
            !crate::shape_projection::param_shape_for_java_type(&reps, ty.clone(), false)
                .native_allocation
                .shared()
        );
        assert!(
            !crate::shape_projection::value_shape_for_java_type(&reps, ty)
                .native_allocation
                .shared()
        );
    }
}

#[test]
fn canonical_arrays_project_only_actual_native_stored_children_not_phantom_or_matrix_rows() {
    let (_, facts, _, reps) = prepared(DECLARATIONS);
    let list = crate::parser::parse_hierarchy_type("java.util.List<byte[]>");
    let shape = source_storage_shape_for_java_type(&reps, list, &facts);
    assert!(!shape.native_allocation.shared());
    assert!(
        shape
            .nested_native_allocations
            .iter()
            .any(|(path, placement)| path == &[0] && *placement == canonical())
    );
    let child = native_collection_stored_child_shape(&shape, 0, &facts, &reps).unwrap();
    assert_eq!(child.native_allocation, canonical());
    assert_eq!(
        render(&child, &facts, &reps),
        "std::sync::Arc<std::sync::Mutex<Vec<i8>>>"
    );
    for java_ty in [
        crate::parser::parse_hierarchy_type("java.lang.Class<byte[]>"),
        JavaType::Array(Box::new(array(PrimitiveType::Byte))),
        JavaType::Array(Box::new(JavaType::String)),
        crate::parser::parse_hierarchy_type("java.lang.Object"),
    ] {
        assert!(
            canonical_source_primitive_array_storage_paths(&java_ty, &facts, &reps).is_empty(),
            "{java_ty:?}"
        );
    }
    let matrix =
        crate::shape_projection::value_shape(JavaType::Array(Box::new(array(PrimitiveType::Byte))));
    let row = native_collection_stored_child_shape(&matrix, 0, &facts, &reps).unwrap();
    assert!(
        !row.native_allocation.shared(),
        "matrix view cannot invent an owning row: {row:?}"
    );
    let inactive = RepresentationPlan::default();
    assert!(
        canonical_source_primitive_array_storage_paths(
            &array(PrimitiveType::Byte),
            &facts,
            &inactive
        )
        .is_empty()
    );
}

#[test]
fn source_array_child_policy_respects_provider_overrides_and_source_shadows() {
    let (_, mut facts, _, reps) = prepared(DECLARATIONS);
    facts
        .type_capability_overrides
        .push(crate::facts::TypeCapabilityOverride {
            type_name: "java.util.List".into(),
            copy: None,
            clone: None,
            string_like: None,
            sequence_like: None,
            implements: vec![],
            extends: None,
            final_type: None,
            object_safe_trait: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let list = crate::parser::parse_hierarchy_type("java.util.List<byte[]>");
    assert!(canonical_source_primitive_array_storage_paths(&list, &facts, &reps).is_empty());
    let source = "class List<T>{} class Byte{} class P{static byte[] cast(Object value){return (byte[])value;} List<byte[]> shadow; Byte[] wrappers;}";
    let (_, facts, _, reps) = prepared(source);
    for ty in [
        crate::parser::parse_hierarchy_type("List<byte[]>"),
        crate::parser::parse_hierarchy_type("Byte[]"),
    ] {
        assert!(
            canonical_source_primitive_array_storage_paths(&ty, &facts, &reps).is_empty(),
            "{ty:?}"
        );
    }
    let mut opaque = RustSlotShape::for_storage(array(PrimitiveType::Byte));
    opaque.view = ViewShape::ReferenceArray;
    let before = opaque.clone();
    crate::shape_projection::apply_source_primitive_array_storage_policy(
        &mut opaque,
        &facts,
        &reps,
    );
    assert_eq!(
        opaque, before,
        "another array protocol is not a primitive payload/header contract"
    );
}

#[test]
fn source_canonical_array_projection_preserves_the_non_native_world_contract() {
    let (_, facts, _, reps) = prepared(DECLARATIONS);
    let raw = crate::parser::parse_java_source(DECLARATIONS);
    let world = crate::execution_world::WorldPlan::for_raw_units(
        crate::execution_world::ExecutionWorld::Jvm,
        &[(&raw.program, DECLARATIONS)],
    )
    .unwrap();
    let reps = reps.with_world_plan(world);
    let ty = array(PrimitiveType::Byte);
    assert_eq!(
        source_storage_shape_for_java_type(&reps, ty.clone(), &facts),
        crate::shape_projection::storage_shape_for_java_type(&reps, ty.clone())
    );
    assert_eq!(
        source_param_shape_for_java_type(&reps, ty.clone(), false, &facts),
        crate::shape_projection::param_shape_for_java_type(&reps, ty.clone(), false)
    );
    assert_eq!(
        source_return_shape_for_java_type(&reps, &ty, &facts),
        crate::shape_projection::return_shape_for_java_type(&reps, &ty)
    );
    assert!(canonical_source_primitive_array_storage_paths(&ty, &facts, &reps).is_empty());
}
