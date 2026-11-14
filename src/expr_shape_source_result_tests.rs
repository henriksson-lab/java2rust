use super::*;
use crate::java_ir::{Member, Program, Stmt};
use crate::original_string_type_binding::PreparedNamespaceMerge;
use crate::slot_shape::{BorrowTarget, MutabilityShape};

const SOURCE: &str = include_str!("../tests/fixtures/source_result_header/SourceNumberHeaderProbe.java");

// Use the same prepared input and complete batch planner as normal emission.
// No handmade source alias map or placeholder original declaration identity.
fn planned(source: &str) -> crate::BatchTranslationContextBuild {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let mut program = parsed.program;
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut program, source)],
    ).expect("actual original raw TYPE binding");
    crate::prepare_program_after_parse(&mut program, source);
    {
        let mut units = [&mut program];
        crate::qualify_duplicate_program_type_names(&mut units);
        let catalog = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        catalog.normalize(units[0]);
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let prepared = receipt.seal_prepared(&program, &[&program], PreparedNamespaceMerge::Empty)
        .expect("controlled prepared namespace");
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&program);
    let external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    crate::build_batch_translation_context(
        program, Program::default(), true, &external, &emission, None,
        std::time::Instant::now(), Some(prepared),
    )
}
fn owner<'a>(context: &'a crate::BatchTranslationContext, name: &str) -> &'a crate::java_ir::TypeDecl {
    context.support_program.types.iter().find(|ty| ty.source_names.as_ref()
        .is_some_and(|names| names.canonical == format!("p.{name}")))
        .expect("unique actual source owner")
}
fn method<'a>(ty: &'a crate::java_ir::TypeDecl, name: &str) -> &'a crate::java_ir::MethodDecl {
    ty.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == name => Some(method), _ => None,
    }).expect("actual source method")
}
fn result_call(method: &crate::java_ir::MethodDecl) -> (&Expr, &crate::java_ir::ResolvedCall) {
    let Stmt::Return(Some(expr)) = method.body.as_ref().unwrap().statements.last().unwrap()
        else { panic!("fixture returns the exact selected call"); };
    let Expr::Call { resolved: Some(call), .. } = expr else { panic!("resolved fixture call"); };
    (expr, call)
}
fn physical(shape: &RustSlotShape, context: &crate::BatchTranslationContext) -> String {
    crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        shape, &context.semantic.facts, &context.representations,
    ))
}

#[test]
fn source_result_specialization_uses_actual_number_declaration_header() {
    let build = planned(SOURCE);
    let context = &build.context;
    for name in ["MutableNumber", "FrozenNumber", "PlainHeader"] {
        let ty = owner(context, name);
        let relay = method(ty, "relay");
        let (_, call) = result_call(relay);
        let declared = context.signatures.method_signature(ty, method(ty, "make"))
            .unwrap().return_shape().unwrap();
        let actual = resolved_call_return_shape_by_java_key(call, "make", 1,
            &context.signatures, Some(&context.representations), Some(&context.semantic.facts))
            .expect("actual Java-key signature and selected result");
        assert_eq!(physical(&actual, context), physical(declared, context), "{name}");
        let emitted = context.representations.current_source_slot_view(declared, &context.semantic.facts)
            .unwrap_or_else(|| declared.clone());
        assert_eq!(actual.java_ty, emitted.java_ty, "physical owner remains emitted wire");
        assert_eq!(actual.nominal_java_type(), &call.return_type, "selected semantic descriptor stays canonical");
        let mut axes = actual.clone(); axes.nominal_java_ty = emitted.nominal_java_ty.clone();
        assert_eq!(axes, emitted, "the producer may not reconstruct physical axes for {name}");
        eprintln!("DECLARATION_ABI {name} {declared:#?}\nSELECTED_RESULT {:?}\nPRODUCED_ABI {actual:#?}", call.return_type);
        assert!(physical(&actual, context).contains("Arc<"), "fixture forces an owning static header");
    }
}

#[test]
fn source_result_alias_projection_requires_current_receipt_and_selected_facts() {
    let build = planned(SOURCE); let context = &build.context;
    let ty = owner(context, "MutableNumber");
    let (_, call) = result_call(method(ty, "relay"));
    let declared = context.signatures.method_signature(ty, method(ty, "make"))
        .unwrap().return_shape().unwrap();
    let legacy = crate::shape_projection::specialize_nominal_resolved_return_shape(
        &context.representations, declared, &call.return_type,
    );
    let mut facts = context.semantic.facts.clone();
    facts.hierarchy_overrides.push(crate::facts::HierarchyOverride {
        type_name: "p.MutableNumber".into(), strategy: crate::facts::HierarchyStrategy::ErasedObject,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
    let refused = crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
        &context.representations, &facts, declared, &call.return_type,
    );
    assert_eq!(refused, legacy, "a selected alias-specific override vetoes physical alias projection");
    let no_receipt = crate::representation::plan_representations(&context.support_program, &context.semantic.facts);
    assert_eq!(crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
        &no_receipt, &context.semantic.facts, declared, &call.return_type,
    ), crate::shape_projection::specialize_nominal_resolved_return_shape(&no_receipt, declared, &call.return_type));
    let factsless = resolved_call_return_shape_by_java_key(call, "make", 1,
        &context.signatures, Some(&context.representations), None).unwrap();
    assert_eq!(factsless, legacy, "missing facts cannot mint source-alias authority");
}

#[test]
fn source_result_generic_optional_specialization_keeps_nominal_and_child_domains() {
    let build = planned(SOURCE); let context = &build.context;
    let parse = storage_type;
    let mut declared = RustSlotShape::for_storage(parse("Supplier<Nullable<T>>"));
    declared.retain_nominal_java_type(&parse("Supplier<T>"));
    declared.borrow_target = BorrowTarget::Carrier;
    declared.mutability = MutabilityShape::Mutable;
    let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
    declared.native_allocation = placement;
    declared.require_native_allocation_at(&[0], placement);
    let selected = parse("Supplier<java.util.Optional<p.MutableNumber>>");
    let actual = crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
        &context.representations, &context.semantic.facts, &declared, &selected,
    );
    assert_eq!(actual.java_ty, parse("Supplier<Nullable<java.util.Optional<MutableNumber>>>"));
    assert_eq!(actual.nominal_java_type(), &selected);
    assert_eq!(actual.native_allocation, placement);
    assert_eq!(actual.nested_native_allocations, declared.nested_native_allocations);
    assert_eq!(actual.borrow_target, declared.borrow_target);
    assert_eq!(actual.ownership, declared.ownership);
    assert_eq!(actual.mutability, declared.mutability);
    assert_eq!(actual.view, declared.view);
    assert_eq!(actual.dispatch, declared.dispatch);
}

fn storage_type(text: &str) -> JavaType {
    fn project(ty: JavaType) -> JavaType {
        match ty {
            JavaType::Named { name, mut args } if name == "Nullable" && args.len() == 1 =>
                crate::types::nullable_java_type(project(args.remove(0))),
            JavaType::Named { name, args } => JavaType::Named {
                name, args: args.into_iter().map(project).collect(),
            },
            JavaType::Array(child) => JavaType::Array(Box::new(project(*child))),
            other => other,
        }
    }
    project(crate::parser::parse_hierarchy_type(text))
}

#[test]
fn source_result_erased_generic_reification_keeps_real_source_wire_and_allocation() {
    let build = planned(SOURCE); let context = &build.context;
    let mut declared = RustSlotShape::for_storage(storage_type("Nullable<T>"));
    declared.retain_nominal_java_type(&storage_type("T"));
    declared.dispatch = crate::slot_shape::DispatchShape::ErasedObject;
    let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
    declared.native_allocation = placement;
    let selected = storage_type("p.MutableNumber");
    let actual = crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
        &context.representations, &context.semantic.facts, &declared, &selected,
    );
    assert_eq!(actual.java_ty, storage_type("Nullable<MutableNumber>"));
    assert_eq!(actual.nominal_java_type(), &selected);
    assert_eq!(actual.native_allocation, placement);
    assert_eq!(actual.dispatch, crate::slot_shape::DispatchShape::Concrete);
}

#[test]
fn source_result_hygienic_binder_and_native_result_do_not_acquire_source_alias() {
    let build = planned("package p; class T {} class Generic { <T> T identity(T value) { return value; } }");
    let context = &build.context;
    let ty = owner(context, "Generic"); let identity = method(ty, "identity");
    assert_ne!(identity.return_type, storage_type("T"), "real declaration binder is hygienically distinct from source T");
    for selected in [identity.return_type.clone(), storage_type("java.util.Optional<java.lang.String>")] {
        let declared = RustSlotShape::for_storage(selected.clone());
        assert_eq!(crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
            &context.representations, &context.semantic.facts, &declared, &selected,
        ), crate::shape_projection::specialize_nominal_resolved_return_shape(
            &context.representations, &declared, &selected,
        ));
    }
}

#[test]
fn source_result_nullable_pass_retains_selected_nominal_and_existing_null_shell() {
    let build = planned(SOURCE); let context = &build.context;
    let ty = owner(context, "MutableNumber");
    let (_, call) = result_call(method(ty, "relayPass"));
    let declared = context.signatures.method_signature(ty, method(ty, "pass"))
        .unwrap().return_shape().unwrap();
    assert!(declared.optional_element_type().is_some(), "actual null passed by the Java fixture");
    let actual = crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
        &context.representations, &context.semantic.facts, declared, &call.return_type,
    );
    let emitted = context.representations.current_source_slot_view(declared, &context.semantic.facts)
        .unwrap_or_else(|| declared.clone());
    assert_eq!(actual.java_ty, emitted.java_ty);
    assert_eq!(actual.nominal_java_type(), &call.return_type);
    assert_eq!(physical(&actual, context), physical(declared, context));
    let mut physical_axes = actual.clone(); physical_axes.nominal_java_ty = emitted.nominal_java_ty.clone();
    assert_eq!(physical_axes, emitted);
}

#[test]
fn source_result_expanded_generic_varargs_uses_selected_return_in_rust_name_fallback() {
    let source = format!("{SOURCE}\nclass Choice {{ static <T> T first(T... values) {{ return values[0]; }} static MutableNumber relay(MutableNumber value) {{ return first(value, value); }} }}");
    let build = planned(&source); let context = &build.context;
    let choice = owner(context, "Choice");
    let (expr, call) = result_call(method(choice, "relay"));
    let receipt = call.invocation.as_ref().expect("real selected source receipt");
    assert!(receipt.structurally_valid());
    assert_eq!(receipt.phase, crate::java_ir::InvocationPhase::VariableArity);
    assert_eq!(receipt.argument_targets.len(), 2);
    assert_eq!(call.arg_target_types.len(), 1);
    assert!(!receipt.substitutions.is_empty());
    assert_eq!(receipt.generic_argument_indices, vec![0, 1]);
    let declared = context.signatures.method_signature(choice, method(choice, "first"))
        .unwrap().return_shape().unwrap();
    assert_ne!(declared.nominal_java_type(), &call.return_type,
        "generic declaration ABI and selected invocation are independent");
    assert!(resolved_call_return_shape_by_java_key(call, "first", 2,
        &context.signatures, Some(&context.representations), Some(&context.semantic.facts)).is_none());
    let ctx = ExprShapeContext::new(Some(&context.signatures), Some(&context.representations),
        Some(&context.semantic.facts)).with_source_context(&context.source_symbols, Some(&choice.name));
    let actual = infer_expr_shape_with_context(expr, &ShapeEnv::new(), ctx);
    assert_eq!(actual.nominal_java_type(), &call.return_type);
    let required = actual.optional_element_type().unwrap_or_else(|| actual.java_ty.clone());
    assert_eq!(required, storage_type("MutableNumber"));
    assert!(physical(&actual, context).contains("Arc<"));
    eprintln!("SELECTED_VARARGS_RECEIPT {receipt:#?}\nDECLARED_GENERIC_ABI {declared:#?}\nCALLER_RESULT {actual:#?}");
}
