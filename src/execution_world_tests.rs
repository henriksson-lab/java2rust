use super::*;
use crate::{
    facts::FactSet,
    java_ir::{JavaType, PrimitiveType},
    representation::RepresentationPlan,
    slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};
fn jvm() -> RepresentationPlan {
    let source = "class Owner {}";
    let parsed = crate::parser::parse_java_source(source);
    RepresentationPlan::default().with_world_plan(
        WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&parsed.program, source)]).unwrap(),
    )
}
fn text(shape: &RustSlotShape, reps: &RepresentationPlan) -> String {
    crate::emit::emit_type(
        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            shape,
            &FactSet::default(),
            reps,
        ),
    )
}
#[test]
fn all_reference_nominals_project_to_one_owned_optional_header_without_native_children() {
    let reps = jvm();
    for spelling in [
        "java.lang.String",
        "Owner",
        "java.lang.Object",
        "T",
        "java.util.Optional<String>",
        "java.util.List<java.util.Map<String, Owner[]>>",
        "java.lang.Class<?> ",
        "java.lang.Throwable",
        "java.util.function.Supplier<Owner>",
        "int[]",
        "Owner[][]",
    ] {
        let ty = crate::parser::parse_type(spelling);
        let mut shape = RustSlotShape::for_storage(ty.clone());
        shape.nominal_java_ty = Some(ty.clone());
        shape.ownership = OwnershipShape::SharedBorrow;
        shape.borrow_target = BorrowTarget::Payload;
        shape.view = ViewShape::Slice;
        shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
        shape
            .nested_native_allocations
            .push((vec![0], shape.native_allocation));
        shape
            .nested_collection_views
            .push((ty.clone(), ViewShape::JavaSemanticHash));
        let projected = reps.project_world_slot(&shape);
        assert_eq!(projected.java_ty, ty);
        assert_eq!(projected.nominal_java_ty, Some(ty));
        assert_eq!(projected.dispatch, DispatchShape::JvmReference);
        assert_eq!(projected.ownership, OwnershipShape::Owned);
        assert_eq!(projected.borrow_target, BorrowTarget::Carrier);
        assert_eq!(projected.view, ViewShape::Native);
        assert!(projected.nested_native_allocations.is_empty());
        assert!(projected.nested_collection_views.is_empty());
        assert_eq!(projected.native_allocation, Default::default());
        assert_eq!(projected.erased_reference_storage, Default::default());
        assert_eq!(
            text(&projected, &reps),
            "Option<java2rust_jvm::JavaRef<'world>>"
        );
        assert_eq!(reps.project_world_slot(&projected), projected);
    }
}
#[test]
fn factory_projection_precedes_array_parameter_slices_and_preserves_primitive_abis() {
    let reps = jvm();
    let native = RepresentationPlan::default();
    for ty in [
        JavaType::Primitive(PrimitiveType::Int),
        JavaType::Primitive(PrimitiveType::Boolean),
        JavaType::Primitive(PrimitiveType::Char),
    ] {
        assert_eq!(
            crate::shape_projection::value_shape_for_java_type(&reps, ty.clone()),
            crate::shape_projection::value_shape_for_java_type(&native, ty.clone())
        );
        assert_eq!(
            crate::shape_projection::storage_shape_for_java_type(&reps, ty.clone()),
            crate::shape_projection::storage_shape_for_java_type(&native, ty)
        );
    }
    let array = crate::parser::parse_type("String[]");
    let param = crate::shape_projection::param_shape_for_java_type(&reps, array.clone(), true);
    assert_eq!(param.dispatch, DispatchShape::JvmReference);
    assert_eq!(param.view, ViewShape::Native);
    assert_eq!(
        text(&param, &reps),
        "Option<java2rust_jvm::JavaRef<'world>>"
    );
    let borrowed = crate::shape_projection::param_shape_for_java_type(&native, array, false);
    assert_eq!(borrowed.view, ViewShape::Slice);
    assert_eq!(WorldPlan::default().world(), ExecutionWorld::Native);
}
#[test]
fn raw_world_choice_preserves_optional_owner_and_rejects_late_native_preparation() {
    let source = "import java.util.Optional; class Owner { Optional<String> value; }";
    let mut parsed = crate::parser::parse_java_source(source);
    let world =
        WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&parsed.program, source)]).unwrap();
    let before = parsed.program.clone();
    world.normalize_units(&mut [&mut parsed.program]);
    assert_eq!(parsed.program, before);
    let reps = RepresentationPlan::default().with_world_plan(world);
    let optional = crate::parser::parse_type("java.util.Optional<String>");
    let nullable = JavaType::Nullable(Box::new(JavaType::String));
    let a = reps.project_world_slot(&RustSlotShape::conservative(optional.clone()));
    let b = reps.project_world_slot(&RustSlotShape::conservative(nullable.clone()));
    assert_eq!(a.java_ty, optional);
    assert_eq!(b.java_ty, nullable);
    assert_ne!(a.java_ty, b.java_ty);
    assert_eq!(text(&a, &reps), text(&b, &reps));
    WorldPlan::default().normalize_units(&mut [&mut parsed.program]);
    assert_ne!(
        parsed.program, before,
        "native Optional qualification is intentionally distinct preparation"
    );
    assert!(WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&parsed.program, source)]).is_err());
}

#[test]
fn real_signature_pipeline_projects_fields_parameters_locals_and_returns_together() {
    let source = "class Owner<T> { T field; Object[] items; Owner(T input){field=input;} T echo(T input){T local=input;return local;} Object[] arrays(Object[] values){return values;} int count(int input){int local=input;return local;} }";
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let world =
        WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&parsed.program, source)]).unwrap();
    let semantic = crate::semantic_analysis::analyze_program(
        &parsed.program,
        &FactSet::default(),
        &FactSet::default(),
    );
    let native_reps = crate::representation::plan_representations(&parsed.program, &semantic.facts);
    let reps = native_reps.clone().with_world_plan(world);
    assert!(reps.type_representations().all(|entry| matches!(
        entry.representation(),
        crate::object_model::ObjectRepresentation::JvmReference
    )));
    let solved = crate::signature::solve_signatures_with_facts(
        &parsed.program,
        &reps,
        &semantic.usage,
        &semantic.facts,
    );
    assert_eq!(solved.execution_world(), ExecutionWorld::Jvm);
    let owner = &parsed.program.types[0];
    let mut saw_local = false;
    for member in &owner.members {
        match member {
            crate::java_ir::Member::Field(field) => {
                let shape = solved.required_declared_field_shape(owner, field);
                assert_eq!(shape.dispatch, DispatchShape::JvmReference);
                assert_eq!(
                    text(&shape, &reps),
                    "Option<java2rust_jvm::JavaRef<'world>>"
                );
            }
            crate::java_ir::Member::Method(method) => {
                let signature = solved.required_method_signature(owner, method);
                for shape in signature
                    .params()
                    .iter()
                    .map(|p| p.shape())
                    .chain(signature.locals().iter().map(|p| p.shape()))
                    .chain(signature.return_shape())
                {
                    if is_java_reference(&shape.java_ty) {
                        assert_eq!(shape.dispatch, DispatchShape::JvmReference);
                        assert_eq!(text(shape, &reps), "Option<java2rust_jvm::JavaRef<'world>>");
                    } else {
                        assert!(!matches!(shape.dispatch, DispatchShape::JvmReference));
                    }
                }
                if method.name == "echo" {
                    saw_local = !signature.locals().is_empty();
                }
            }
            crate::java_ir::Member::Constructor(ctor) => {
                for param in solved.required_constructor_signature(owner, ctor).params() {
                    assert_eq!(param.shape().dispatch, DispatchShape::JvmReference);
                }
            }
            _ => {}
        }
    }
    assert!(saw_local, "test must cover actual solved local metadata");
    let restored = reps.with_world_plan(WorldPlan::default());
    assert_eq!(
        restored
            .type_representations()
            .map(|r| r.representation())
            .collect::<Vec<_>>(),
        native_reps
            .type_representations()
            .map(|r| r.representation())
            .collect::<Vec<_>>()
    );
}

#[test]
fn projected_world_has_no_native_body_or_payload_emission_fallback() {
    let source = "class Owner {Object value;Object read(){return value;}}";
    let parsed = crate::parser::parse_java_source(source);
    let world =
        WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&parsed.program, source)]).unwrap();
    let semantic = crate::semantic_analysis::analyze_program(
        &parsed.program,
        &FactSet::default(),
        &FactSet::default(),
    );
    let reps = crate::representation::plan_representations(&parsed.program, &semantic.facts)
        .with_world_plan(world);
    let solved = crate::signature::solve_signatures_with_facts(
        &parsed.program,
        &reps,
        &semantic.usage,
        &semantic.facts,
    );
    let lowered = crate::lower::lower_program_with_semantic_plans(
        &parsed.program,
        crate::diagnostics::DiagnosticBag::new(),
        &semantic.facts,
        &semantic.usage,
        &reps,
        &solved,
        &semantic.control_flow_plans,
    );
    assert!(
        lowered
            .diagnostics()
            .iter()
            .any(|d| d.code() == "jvm_world_operations_unavailable")
    );
    assert!(
        lowered.file().items.is_empty(),
        "no native SOURCE payload or default world body may be emitted"
    );
    let array = crate::shape_projection::storage_shape_for_java_type(
        &reps,
        crate::parser::parse_type("java.util.List<Owner>"),
    );
    assert!(
        crate::shape_projection::native_collection_stored_child_shape(
            &array,
            0,
            &semantic.facts,
            &reps
        )
        .is_none()
    );
}

#[test]
fn raw_and_generic_type_renderers_cannot_peel_optional_or_emit_native_any_sam_args() {
    let reps = jvm();
    let facts = FactSet::default();
    let effective = crate::effective_facts::EffectiveFacts::new(&facts);
    for ty in [
        crate::parser::parse_type("java.util.Optional<String>"),
        JavaType::Nullable(Box::new(JavaType::String)),
        crate::parser::parse_type("java.util.Map<String, java.util.List<T>>"),
        crate::parser::parse_type("T"),
        crate::parser::parse_type("java.lang.Throwable"),
    ] {
        let rendered = [
            crate::slot_render::rust_type_for_java_type_with_facts_and_representations(
                &ty, &facts, &reps,
            ),
            crate::slot_render::rust_type_for_java_generic_arg_with_representations(
                &ty, &effective, &reps,
            ),
            crate::slot_render::rust_type_for_source_generic_argument(
                "Owner", 0, &ty, &effective, &reps,
            ),
        ];
        for value in rendered {
            assert_eq!(
                crate::emit::emit_type(&value),
                "Option<java2rust_jvm::JavaRef<'world>>",
                "{ty:?}"
            );
        }
    }
}

#[test]
fn world_raw_gate_accepts_complete_jvm_value_origin_image() {
    let source = "class Owner { int echo(int value){return value + value;} }";
    let native = crate::parser::parse_java_source(source);
    let jvm = crate::parser::parse_java_source_for_jvm(source);
    assert!(!native.diagnostics.has_errors());
    assert!(!jvm.diagnostics.has_errors());
    assert_ne!(native.program, jvm.program);
    for program in [&native.program, &jvm.program] {
        let world = WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(program, source)]).unwrap();
        assert!(world.is_jvm());
        assert_eq!(world.raw_source_sha256().len(), 1);
    }
}

#[test]
fn world_raw_gate_rejects_hybrid_origins_and_changed_algorithm() {
    use crate::java_ir::{Expr, Member, Stmt};
    let source = "class Owner { int echo(int value){return value + value;} }";
    let parsed = crate::parser::parse_java_source_for_jvm(source);
    assert!(!parsed.diagnostics.has_errors());
    let mut hybrid = parsed.program.clone();
    let Member::Method(method) = &mut hybrid.types[0].members[0] else { panic!("method") };
    let Stmt::Return(Some(Expr::Binary { right, .. })) = &mut method.body.as_mut().unwrap().statements[0] else { panic!("binary return") };
    let Expr::Var(_, origin) = right.as_mut() else { panic!("right variable") };
    *origin = Default::default();
    assert_ne!(hybrid, parsed.program);
    assert!(WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&hybrid, source)]).is_err());

    let mut changed = parsed.program.clone();
    let Member::Method(method) = &mut changed.types[0].members[0] else { panic!("method") };
    let Stmt::Return(Some(Expr::Binary { right, .. })) = &mut method.body.as_mut().unwrap().statements[0] else { panic!("binary return") };
    let Expr::Var(name, _) = right.as_mut() else { panic!("right variable") };
    *name = "different".into();
    assert!(WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&changed, source)]).is_err());
}
