//! Object queries do not write the receiver's generic storage domain.
use super::*;

// An upcast to the selected platform Object does not change the referenced
// Integer allocation. This is not a cast-to-native or same-leaf rule.
fn integer_query<'a>(query: &'a Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(&'a Expr, RustSlotShape)> {
    let query = native_platform_object_upcast_operand(query, env, ctx);
    let mut actual = physical_call_value_shape(query, env, ctx);
    actual.ownership = OwnershipShape::Owned;
    if captured_assignment_numeric_header(&actual, ctx) != Some(PrimitiveType::Int) { return None; }
    Some((query, actual))
}

// The emitted source signature owns a materialized raw/wild collection schema.
// Nominal call specialization cannot reconstruct that child after erasing it.
// Join the exact selected SOURCE declaration, never a raw List spelling alone.
fn source_schema_receiver(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let Expr::Call { receiver, name, args, resolved: Some(call), .. } = expr else { return None; };
    let selected = plan_call_expr_with_lower_context(receiver.as_deref(), name, args, Some(call), ctx, env);
    if !matches!(selected, CallExprPlan::Target(CallTargetPlan::StaticSelf { .. }
        | CallTargetPlan::StaticOwner { .. } | CallTargetPlan::InstanceSelf { .. }
        | CallTargetPlan::InstanceReceiver { .. })) { return None; }
    let emitted_owner = ctx.source_emission.rust_owner(&call.declaring_type)?;
    let owner = find_preferred_emitted_context_type_by_key(ctx, &call.declaring_type)?;
    if ctx.source_emission.rust_owner(&owner.name) != Some(emitted_owner) { return None; }
    let candidates = declared_methods_by_name_and_arity(owner, name, args.len());
    let mut candidates = candidates.into_iter().filter(|method|
        crate::java_signature::source_method_rust_name(method) == call.rust_name);
    let method = candidates.next()?;
    if candidates.next().is_some() { return None; }
    let actual = ctx.signatures.method_signature(owner, method)?.return_shape()?.clone();
    // Signature solving can retain a propagated wildcard as the slot's
    // nominal metadata even when this method DECLARES a raw return. The
    // selected current declaration, not that propagated slot view, owns the
    // callable's Java descriptor. The actual signature still owns its ABI.
    let (JavaType::Named { name: nominal_owner, args: nominal },
         JavaType::Named { name: selected_owner, args: selected }) =
        (crate::types::without_nullable(&method.return_type), crate::types::without_nullable(&call.return_type))
    else { return None; };
    if !(nominal.is_empty() || nominal.iter().all(|arg| matches!(arg, JavaType::Wildcard(None))))
        || nominal != selected { return None; }
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if effective.retained_native_collection_kind(&method.return_type) != Some(crate::stdlib::JavaCollectionKind::List)
        || effective.retained_native_collection_kind(&call.return_type) != Some(crate::stdlib::JavaCollectionKind::List) { return None; }
    let nominal_key = crate::stdlib::native_collection_metadata_owner(nominal_owner).unwrap_or(nominal_owner);
    let selected_key = crate::stdlib::native_collection_metadata_owner(selected_owner).unwrap_or(selected_owner);
    if nominal_key != selected_key { return None; }
    // This is the published physical child, not an invented Object argument.
    native_collection_child_result_shape(&actual, 0, ctx)?;
    Some(actual)
}

fn generic_list_query_reference(shape: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(&shape.java_ty) else {
        return false;
    };
    if !args.is_empty() || !env.type_env().is_type_parameter_name(name) {
        return false;
    }
    let Some(method) = ctx.current_method_decl else { return false; };
    ctx.current_type.and_then(|owner| find_preferred_emitted_context_type_by_key(ctx, owner))
        .is_some_and(|owner| ctx.signatures.requires_generic_list_query(owner, method, name))
}

pub(super) fn lower(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if args.len() != 1 { return None; }
    if !native_object_erasure_uses_default_backend(&JavaType::Named {
        name: "java.lang.Object".into(), args: vec![],
    }, ctx) { return None; }
    // The generic call planner's native collection shortcut predates method
    // facade selection. A selected external/user operation must retain its
    // own ABI; physical List storage is not operation authority.
    if crate::call_plan::facade_abi_for_receiver_call(receiver, name, args,
        ctx.facts, ctx.external_index, env.type_env()).is_some_and(|abi|
            matches!(abi.provenance, crate::facts::FactProvenance::UserOverride
                | crate::facts::FactProvenance::ExternalLibraryPack))
    { return None; }
    let parent = source_schema_receiver(receiver, env, ctx)
        .unwrap_or_else(|| physical_call_value_shape(receiver, env, ctx));
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if effective.retained_native_collection_kind(&parent.java_ty) != Some(crate::stdlib::JavaCollectionKind::List)
        || !parent.native_allocation.shared() { return None; }
    let CallExprPlan::Target(CallTargetPlan::NativeCollectionMethod { method, .. }) =
        plan_call_expr_with_lower_context(Some(receiver), name, args, resolved.as_ref(), ctx, env) else { return None; };
    let operation = match method {
        NativeCollectionMethod::Contains => "java_native_list_contains_object_query_result",
        NativeCollectionMethod::ListIndexOf => "java_native_list_index_of_object_query_result",
        NativeCollectionMethod::ListRemoveObject => "java_native_list_remove_object_query_result",
        _ => return None,
    };
    let child = native_collection_child_result_shape(&parent, 0, ctx)?;
    let nullable_child = child.optional_element_type().is_some();
    let mut required_child = child.clone();
    if let Some(inner) = child.optional_element_type() { required_child.java_ty = inner; }
    let generic_child = method != NativeCollectionMethod::ListRemoveObject
        && generic_list_query_reference(&child, env, ctx);
    let child_type = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&child, ctx.facts, ctx.representations));
    let project = if generic_child {
        "JavaListQueryReference::into_list_query_header".to_owned()
    } else if crate::erased_reference_storage::canonical_header_slot(&child, ctx.facts)
        && !child.native_allocation.sync()
        && child_type == if nullable_child { "Option<JavaErasedValue>" } else { "JavaErasedValue" } {
        if nullable_child { "|value| value".to_owned() } else { "|value| Some(value)".to_owned() }
    } else if child.native_allocation.sync()
        && crate::erased_reference_storage::canonical_header_slot(&child, ctx.facts)
        && child_type == if nullable_child { "Option<JavaSyncErasedReference>" } else { "JavaSyncErasedReference" } {
        // Copy the existing synchronized header. local_view retains its actual
        // synchronized storage, reference identity and operation projections.
        if nullable_child { "|value| value.map(|header| header.local_view())".to_owned() }
        else { "|value| Some(value.local_view())".to_owned() }
    } else {
        native_bulk_pure_header_copy(&required_child, env, ctx)?;
        let JavaType::Named { name, args } = &required_child.java_ty else { return None; };
        if !args.is_empty() { return None; }
        let source = find_context_type_decl_by_erased_name(ctx, name)?;
        if !source_java_canonical_equals_factory_eligible(source, ctx) { return None; }
        let factory = emit::emit_expr(&owner_associated_path_projection(&rust_use_name_for_source_type(source),
            &source_java_canonical_equals_factory_name(source, ctx.support_local_type_program)));
        if nullable_child { format!("|value| value.map({factory})") } else { format!("|value| Some({factory}(value))") }
    };
    let query_actual = physical_call_value_shape(&args[0], env, ctx);
    let generic_query = method != NativeCollectionMethod::ListRemoveObject
        && generic_list_query_reference(&query_actual, env, ctx);
    let query_base = query_actual.optional_element_type().unwrap_or_else(|| query_actual.java_ty.clone());
    // An erased ABI wrapper may carry a positive original operation already.
    // Borrow it for lookup; do not turn the unknown payload into a new header.
    let legacy_query = effective.native_erased_object_carrier(&query_actual.java_ty)
        && !crate::erased_reference_storage::canonical_header_slot(&query_actual, ctx.facts);
    let integer = integer_query(&args[0], env, ctx);
    let legacy_query = legacy_query && integer.is_none();
    let null = crate::types::is_null_reference_expression(&args[0]);
    let has_operation = generic_query || legacy_query || integer.is_some() || null || crate::erased_reference_storage::canonical_header_slot(&query_actual, ctx.facts) || native_string_materialization_has_header(&query_actual, ctx)
        || source_enum_equals_header(&query_actual,ctx)
        || match &query_base {
            JavaType::Named { name, args } if args.is_empty() => find_context_type_decl_by_erased_name(ctx, name)
                .is_some_and(|source| source_java_canonical_equals_factory_eligible(source, ctx)),
            _ => false,
        };
    let result = RustSlotShape::for_storage(if method == NativeCollectionMethod::ListIndexOf {
        JavaType::Primitive(PrimitiveType::Int)
    } else { JavaType::Primitive(PrimitiveType::Boolean) });
    if !has_operation { return Some((crate::unsupported::compile_error_expr("Object query lacks an original canonical equals operation"), result)); }
    // This shape is a transient argument boundary, not a collection write/demand.
    let mut query_slot = RustSlotShape::for_storage(JavaType::Named { name: "java.lang.Object".into(), args: vec![] });
    query_slot.erased_reference_storage.require_canonical_at(&[]);
    query_slot.java_ty = crate::types::nullable_java_type(JavaType::Named { name: "java.lang.Object".into(), args: vec![] });
    query_slot.ownership = OwnershipShape::Owned;
    let query = if generic_query {
        let borrowed = lower_argument_for_explicit_slot(
            &args[0], env, Slot::BorrowedCarrier(query_actual.java_ty.clone()), ctx,
        );
        RustExpr::Raw(format!(
            "JavaListQueryReference::into_list_query_header(std::clone::Clone::clone({}))",
            emit::emit_expr(&borrowed),
        ))
    } else if let Some((source, actual)) = integer {
        let borrowed = lower_argument_for_explicit_slot(source, env, Slot::BorrowedCarrier(actual.java_ty.clone()), ctx);
        let borrowed = emit::emit_expr(&borrowed);
        if actual.optional_element_type().is_some() {
            RustExpr::Raw(format!("({borrowed}).as_ref().map(|value| JavaErasedValue::from_java_boxed_integer_with_object_equals(JavaBoxedInteger::clone(value)))"))
        } else {
            RustExpr::Raw(format!("Some(JavaErasedValue::from_java_boxed_integer_with_object_equals(JavaBoxedInteger::clone({borrowed})))"))
        }
    } else if legacy_query {
        lower_argument_for_explicit_slot(&args[0], env, Slot::BorrowedCarrier(query_actual.java_ty.clone()), ctx)
    } else { lower_argument_for_explicit_slot(&args[0], env, Slot::Argument(query_slot), ctx) };
    let handle = materialize_current_self_handle_shared_field_receiver(receiver, lower_expr(receiver, env, ctx), env, ctx);
    let handle = clone_native_allocation_reference_for_evaluation(handle, &parent);
    let handle_name = env.fresh_local_name("__java_object_query_receiver");
    let query_name = env.fresh_local_name("__java_object_query_value");
    let mut handle_value = RustExpr::Var(handle_name.clone());
    if parent.optional_element_type().is_some() {
        handle_value = crate::coercion::checked_optional_borrowed_receiver_projection(handle_value,
            crate::coercion::OptionalSequenceReceiverProjection::Shared,
            ctx.result_propagation_mode == ResultPropagationMode::Propagate);
    } else { handle_value = force_shared_borrow_projection(handle_value); }
    let query_borrow = if legacy_query {
        if query_actual.optional_element_type().is_some() {
            format!("{query_name}.as_ref().map(|value| JavaErasedObjectBorrow::java_erased_object_borrow(value))")
        } else { format!("Some(JavaErasedObjectBorrow::java_erased_object_borrow(&{query_name}))") }
    } else { format!("{query_name}.as_ref().map(|value| value as &dyn std::any::Any)") };
    let call = RustExpr::Raw(format!("{{ let __java_query = JavaObjectEqualsQuery::try_from_erased({query_borrow}).expect(\"unsupported Object query: missing original canonical equals operation\"); {operation}({}, &__java_query, std::clone::Clone::clone, {}) }}", emit::emit_expr(&handle_value), project));
    let call = if ctx.result_propagation_mode == ResultPropagationMode::Propagate { propagate_result_projection(call) }
        else { unwrap_result_or_panic_uncaught_java_exception(call) };
    Some((RustExpr::Block { stmts: vec![
        RustStmt::Let { mutable: false, name: handle_name, ty: None, value: Some(handle) },
        RustStmt::Let { mutable: false, name: query_name, ty: if legacy_query { None } else { Some(RustType::Option(Box::new(RustType::Named("JavaErasedValue".into())))) }, value: Some(query) },
    ], tail: Some(Box::new(call)) }, result))
}

#[cfg(test)]
mod contracts {
    use super::*;
    fn owned_translation(source: &str) -> crate::Translation {
        let root = std::env::temp_dir().join(format!("java2rust-list-object-query-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("ObjectQueryIngress.java");
        std::fs::write(&file, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        let environment = crate::original_java_authority::VerifiedOriginalEnvironment::analyze(&crate::original_java_authority::OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files: vec![file.clone()], encoding: crate::original_java_authority::OriginalEncoding::Utf8, workspace: root.join("owned"),
        }).unwrap();
        let environment = std::sync::Arc::new(environment);
        let mut facts = crate::facts::FactSet::default();
        facts.java_string_identity_representation = true;
        facts.original_object_equals_context = Some(environment.object_equals_context(&[(file.clone(), &parsed)]).unwrap());
        facts.original_raw_collection_context = Some(environment.raw_collection_context(&[(file, &parsed)]).unwrap());
        let output = crate::translate_source_with_facts(source, &facts);
        std::fs::remove_dir_all(root).unwrap();
        output
    }
    fn method<'a>(rust: &'a str, owner: &str, name: &str) -> &'a str {
        let implementation = rust.split(&format!("impl {owner} {{")).nth(1).expect(rust);
        let start = implementation.find(&format!("fn {name}")).expect(implementation);
        let rest = &implementation[start..];
        let end = rest[3..].find("fn ").map_or(rest.len(), |index| index + 3);
        &rest[..end]
    }
    #[test]
    fn canonical_object_list_queries_use_original_equals_outside_storage_guards() {
        let output = owned_translation("import java.util.*; class QueryIngress { final List<Object> items=new ArrayList<>(); Object query(){return \"same\";} boolean contains(){return items.contains(query());} int index(String key){return items.indexOf(key);} boolean remove(String key){return items.remove(key);} Object at(){return items.remove(0);} }");
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        for (name, helper) in [("contains", "contains"), ("index", "index_of"), ("remove", "remove")] {
            let body = method(&output.rust, "QueryIngress", name);
            assert!(body.contains(&format!("java_native_list_{helper}_object_query_result")), "{body}");
            assert!(body.contains("JavaObjectEqualsQuery::try_from_erased"), "{body}");
            assert!(!body.contains("java_map_key_eq"), "{body}");
        }
        assert!(!method(&output.rust, "QueryIngress", "at").contains("remove_object_query_result"));
    }
    #[test]
    fn throwing_source_equals_query_keeps_result_boundary_and_java_catch() {
        let output = owned_translation("import java.util.*; class ThrowingQuery {public boolean equals(Object value){throw new IllegalStateException();}} class QueryCatch {final List<Object> values=new ArrayList<>(); boolean unchecked(ThrowingQuery query){return values.contains(query);} boolean caught(ThrowingQuery query){try{return values.contains(query);}catch(RuntimeException error){return false;}}}");
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        let unchecked = method(&output.rust, "QueryCatch", "unchecked");
        assert!(unchecked.contains("Result<") && unchecked.contains("java_native_list_contains_object_query_result"), "{unchecked}");
        assert!(!unchecked.contains("uncaught Java exception"), "{unchecked}");
        let caught = method(&output.rust, "QueryCatch", "caught");
        assert!(caught.contains("java_native_list_contains_object_query_result") && caught.contains("RuntimeException"), "{caught}");
    }
    #[test]
    fn selected_list_provider_and_source_subclass_keep_their_declared_operation() {
        use crate::facts::{CallableKey, FacadeAbiFact, FacadeSlot, FactProvenance, ReceiverAbi, ResultAbi, Staticness};
        let mut facts = crate::facts::FactSet::default();
        facts.facade_abi_facts.push(FacadeAbiFact {
            key: CallableKey::method("java.util.List", "contains", Staticness::Instance, 1),
            rust_path: "selected_provider::contains".into(), receiver: ReceiverAbi::BorrowedSelf,
            args: vec![FacadeSlot::Owned], return_slot: FacadeSlot::Owned,
            result: ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
            provenance: FactProvenance::UserOverride,
        });
        let output = crate::translate_source_with_facts("import java.util.*; class ProviderQuery {boolean run(List<Object> values,Object query){return values.contains(query);}}", &facts);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        assert!(!method(&output.rust, "ProviderQuery", "run").contains("java_native_list_contains_object_query_result"));
        let output = crate::translate_source("import java.util.*; class OwnList extends ArrayList<Object> {public boolean contains(Object query){return false;}} class InheritedQuery {boolean run(OwnList values,Object query){return values.contains(query);}}");
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        assert!(!method(&output.rust, "InheritedQuery", "run").contains("java_native_list_contains_object_query_result"));
    }
    #[test]
    fn native_string_object_return_keeps_original_operation_in_existing_legacy_abi() {
        let mut facts = crate::facts::FactSet::default();
        facts.java_string_identity_representation = true;
        let output = crate::translate_source_with_facts("class LegacyStringQuery {static Object query(){return new String(\"x\");}}", &facts);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        let body = method(&output.rust, "LegacyStringQuery", "query");
        assert!(body.contains("Box<dyn std::any::Any>"), "preserve the actual legacy return ABI: {body}");
        assert!(body.contains("JavaErasedValue::from_java_string_with_object_equals"), "retain the original operation at its owning producer boundary: {body}");
    }
    #[test]
    fn integer_query_and_transient_object_require_actual_default_backends() {
        use super::super::tests::lower_test_ctx_with_facts;
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let integer = JavaType::Named { name: "java.lang.Integer".into(), args: vec![] };
        let mut env = ShapeEnv::new();
        env.insert_local_shape("value", RustSlotShape::for_storage(integer));
        let mut values = RustSlotShape::for_storage(JavaType::Named { name: "java.util.List".into(), args: vec![JavaType::Nullable(Box::new(JavaType::Named { name: "java.lang.Object".into(), args: vec![] }))] });
        values.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
        values.erased_reference_storage.require_canonical_at(&[0]);
        env.insert_local_shape("values", values);
        let call = crate::parser::parse_expr("values.contains(value)");
        assert!(super::lower(&call, &env, lower_test_ctx_with_facts(facts.clone())).is_some(), "default selected query control must be admitted");
        let expr = crate::parser::parse_expr("(Object)value");
        assert!(super::integer_query(&expr, &env, lower_test_ctx_with_facts(facts.clone())).is_some());
        let mut changed = facts.clone();
        changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Integer".into(), rust_type_name: "JavaBoxedInteger".into(),
            reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
        });
        assert!(super::integer_query(&expr, &env, lower_test_ctx_with_facts(changed)).is_none(), "same physical Rust spelling does not select the native Integer operation");
        let mut changed = facts;
        changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Object".into(), rust_type_name: "JavaErasedValue".into(),
            reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
        });
        let ctx = lower_test_ctx_with_facts(changed);
        let unpeeled = native_platform_object_upcast_operand(&expr, &env, ctx);
        assert!(matches!(unpeeled, Expr::Cast { .. }), "custom Object cast keeps its selected boundary");
        assert!(super::lower(&call, &env, ctx).is_none(), "Object query cannot mint a default transient endpoint under custom mapping");
    }
    #[test]
    fn raw_and_wild_source_getter_queries_consume_the_emitted_child_schema() {
        let output = owned_translation("import java.util.*; class RawSchemaQuery {final List<Object> values=new ArrayList<>(); List<?> wildcard(){return values;} List raw(){return wildcard();} boolean throughRaw(Object query){values.add(\"x\");return raw().contains(query);} boolean throughWildcard(Object query){return wildcard().contains(query);}}");
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        for name in ["through_raw", "through_wildcard"] {
            let body = method(&output.rust, "RawSchemaQuery", name);
            assert!(body.contains("java_native_list_contains_object_query_result"), "selected raw/wild getter must retain the actual emitted child: {body}");
            assert!(!body.contains("JavaMapKey::java_map_key_eq"), "raw getter is not homogeneous query coercion: {body}");
        }
    }
    #[test]
    fn static_raw_wild_chain_uses_declared_descriptor_with_published_physical_child() {
        let output = owned_translation("import java.util.*; class StaticRawSchemaQuery {static List<?> wildcard(List<Object> values){return Collections.unmodifiableList(values);} static List raw(List<?> values){return values;} static boolean run(String key){List<Object> values=new ArrayList<>();values.add(\"x\");return raw(wildcard(values)).contains(key);}}");
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        let body = method(&output.rust, "StaticRawSchemaQuery", "run");
        assert!(body.contains("java_native_list_contains_object_query_result"), "raw declaration and propagated wildcard slot are separate products: {body}");
        assert!(!body.contains("JavaMapKey::java_map_key_eq"), "no homogeneous Object query fallback: {body}");
    }
    #[test]
    fn source_collection_operation_is_not_a_native_object_query() {
        let output = crate::translate_source("class SourceList {boolean contains(Object value){return true;}} class SourceQuery {boolean run(SourceList source,Object value){return source.contains(value);}}");
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        assert!(!method(&output.rust,"SourceQuery","run").contains("java_native_list_contains_object_query_result"));
    }
}
