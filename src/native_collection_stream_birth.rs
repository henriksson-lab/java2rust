//! Physical item contract of a selected retained native collection's stream().
//! This is a shape/operation receipt, not admission of a SOURCE getter body.
//! Selection never lowers or evaluates its source expression.
use crate::effective_facts::EffectiveFacts;
use crate::expr_shape::{ExprShapeContext, ShapeEnv, infer_expr_shape_with_context};
use crate::facts::{FactProvenance, FactSet};
use crate::java_ir::{CallKind, Expr, JavaType};
use crate::slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape};

// Diagnostic observations are confined to cfg(test); production admission and
// the selected slots are unchanged. Report the first declining stage in the
// actual prepared context instead of guessing from a downstream None.
macro_rules! birth_trace {
    ($stage:expr, $value:expr) => {
        #[cfg(test)]
        {
            eprintln!(
                "COLLECTION_STREAM_BIRTH stage={} value={:#?}",
                $stage, &$value
            );
        }
    };
}

#[derive(Clone, Debug)]
pub(crate) struct SelectedCollectionStreamBirth<'source> {
    expression: &'source Expr,
    source: &'source Expr,
    collection: RustSlotShape,
    item: RustSlotShape,
    produced: RustSlotShape,
}

fn authoritative(provenance: FactProvenance) -> bool {
    provenance != FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(provenance)
            >= crate::effective_facts::fact_precedence_key(FactProvenance::BuiltinExternalModel)
}

// Kind recognition alone is deliberately insufficient: foreign q.List cannot
// acquire a native iterator/header merely because its leaf is familiar.
fn standard_collection_owner(name: &str) -> Option<String> {
    // These are collection declaration identities, not static-facade names.
    // native_static_owner_matches intentionally has a different owner domain
    // and does not identify even java.util.List with the short List spelling.
    let leaf = name.strip_prefix("java.util.").unwrap_or(name);
    if leaf.contains('.') {
        return None;
    }
    let qualified = format!("java.util.{leaf}");
    // Reuse the exact JDK declaration catalogue only for identity. Every
    // operation/backend/storage gate below remains independently required.
    // Map is not Collection; unrelated model kinds such as IntervalList are
    // not JDK java.util declarations either.
    if crate::stdlib::native_collection_metadata_owner(&qualified).is_none()
        && !matches!(leaf, "Queue" | "Deque" | "PriorityQueue" | "ArrayDeque")
    {
        return None;
    }
    Some(leaf.to_string())
}

pub(crate) fn default_stream_backend(facts: &FactSet) -> bool {
    let effective = EffectiveFacts::new(facts);
    ["Stream", "java.util.stream.Stream"]
        .into_iter()
        .all(|owner| !crate::native_jdk_string::replacement_backend_selected(owner, &effective))
        && crate::call_plan::native_reference_stream_default_backend(facts)
}

pub(crate) fn default_collection_operation(owner: &str, facts: &FactSet) -> bool {
    let Some(leaf) = standard_collection_owner(owner) else {
        birth_trace!("backend.nonstandard_owner", owner);
        return false;
    };
    let effective = EffectiveFacts::new(facts);
    // Collection owns the inherited default operation; a selected subclass or
    // interface replacement is an independent veto on that operation.
    for spelling in [
        owner.to_string(),
        leaf.clone(),
        format!("java.util.{leaf}"),
        "Collection".into(),
        "java.util.Collection".into(),
    ] {
        if !effective.allows_platform_hierarchy_fallback(&spelling)
            || crate::native_jdk_string::replacement_backend_selected(&spelling, &effective)
            || effective
                .external_rust_crate_mapping_pack_for_type(&spelling)
                .is_some()
            || facts
                .external_crate_type_mapping_for(&spelling)
                .is_some_and(|row| authoritative(row.provenance))
            || facts.hierarchy_overrides.iter().any(|row| {
                crate::facts::external_type_name_matches(&row.type_name, &spelling)
                    && authoritative(row.provenance)
            })
            || facts.type_capability_overrides.iter().any(|row| {
                crate::facts::external_type_name_matches(&row.type_name, &spelling)
                    && authoritative(row.provenance)
            })
            || facts
                .facade_abi_for_external_call(&spelling, "stream", 0, &[])
                .is_some_and(|row| authoritative(row.provenance))
            || facts
                .external_rust_result_for_receiver(Some(&spelling), "stream", Some(0))
                .is_some_and(|row| authoritative(row.provenance))
            || facts
                .external_rust_return_type_for_receiver(Some(&spelling), "stream", Some(0))
                .is_some_and(|row| authoritative(row.provenance))
            || facts
                .external_crate_api_mapping_for_receiver(&spelling, "stream", Some(0))
                .is_some_and(|row| authoritative(row.provenance))
        {
            birth_trace!(
                "backend.replaced_collection",
                (
                    &spelling,
                    effective.allows_platform_hierarchy_fallback(&spelling),
                    crate::native_jdk_string::replacement_backend_selected(&spelling, &effective),
                    facts.external_crate_type_mapping_for(&spelling),
                    facts.facade_abi_for_external_call(&spelling, "stream", 0, &[]),
                    facts.external_rust_return_type_for_receiver(
                        Some(&spelling),
                        "stream",
                        Some(0)
                    ),
                )
            );
            return false;
        }
        let effect_candidate = facts.external_api_effect_facts.iter().any(|row| {
            authoritative(row.provenance)
                && row.method_name == "stream"
                && row.arg_count.is_none_or(|arity| arity == 0)
                && row
                    .receiver_type
                    .as_deref()
                    .is_none_or(|name| crate::facts::external_type_name_matches(name, &spelling))
        });
        if effect_candidate
            && facts
                .external_api_effect_for_call(Some(&spelling), "stream", &[])
                .is_some_and(|row| authoritative(row.provenance))
        {
            birth_trace!("backend.replaced_effect", &spelling);
            return false;
        }
    }
    // The result cursor's selected class backend is independent of the
    // collection. Constructor-only mappings can replace its Rust class too.
    let selected = default_stream_backend(facts);
    birth_trace!("backend.stream_selected", (owner, selected));
    selected
}

fn source_collection_shape(
    source: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let facts = ctx.facts()?;
    let representations = ctx.representations()?;
    match source {
        Expr::Var(name, _) => {
            birth_trace!(
                "source.binding_slots",
                (name, env.local_shape(name), env.field_shape(name))
            );
            env.local_shape(name)
                .or_else(|| env.field_shape(name))
                .cloned()
        }
        Expr::FieldAccess(receiver, field, _) => {
            let actual = infer_expr_shape_with_context(receiver, env, ctx);
            let JavaType::Named { name, .. } = crate::types::without_nullable(&actual.java_ty)
            else {
                return None;
            };
            representations.current_parsed_source_owner_with_facts(name, facts)?;
            ctx.signatures()?
                .field_shape_for_receiver_type(&actual.java_ty, field)
        }
        Expr::Call {
            receiver,
            name,
            args,
            resolved,
            ..
        } => {
            let recovered = resolved.clone().or_else(|| {
                let arg_types = args
                    .iter()
                    .map(|arg| crate::types::infer_expr_type(arg, env.type_env()))
                    .collect::<Vec<_>>();
                crate::resolve::resolve_source_call_with_types(
                    receiver.as_deref(),
                    name,
                    &arg_types,
                    ctx.current_type()?,
                    ctx.source_symbols()?,
                    env.type_env(),
                    facts,
                )
            });
            birth_trace!(
                "source.call_selection",
                (
                    ctx.current_type(),
                    name,
                    args.len(),
                    recovered.as_ref().map(|call| (
                        &call.declaring_type,
                        &call.rust_name,
                        &call.return_type,
                        &call.arg_target_types,
                        call.invocation.is_some(),
                        call.invocation_is_consistent()
                    )),
                )
            );
            if recovered
                .as_ref()
                .is_some_and(|call| !call.invocation_is_consistent())
            {
                return None;
            }
            if let Some(call) = recovered.as_ref()
                && ctx
                    .source_symbols()
                    .is_some_and(|symbols| symbols.has_source_type(&call.declaring_type))
            {
                let current_owner = representations
                    .current_parsed_source_owner_with_facts(&call.declaring_type, facts);
                birth_trace!(
                    "source.current_owner",
                    (&call.declaring_type, current_owner)
                );
                current_owner?;
                if call.invocation.is_none() || call.arg_target_types.len() != args.len() {
                    birth_trace!(
                        "source.invocation_or_arity_refused",
                        (
                            call.invocation.is_some(),
                            call.arg_target_types.len(),
                            args.len()
                        )
                    );
                    return None;
                }
                birth_trace!("source.signature_plan_present", ctx.signatures().is_some());
                let actual = ctx
                    .signatures()?
                    .resolved_source_method_return_shape(call, name);
                birth_trace!("source.signature_result", &actual);
                let actual = actual?;
                Some(
                    crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
                        representations,
                        facts,
                        &actual,
                        &call.return_type,
                    ),
                )
            } else {
                // Other native producers need their actual selected collection
                // operation. An arbitrary external List-return effect is not
                // authority for the physical iterator's element ABI.
                let plan = if let Some(index) = ctx.external_index() {
                    crate::call_plan::plan_call_expr_with_external_index(
                        receiver.as_deref(),
                        name,
                        args,
                        recovered.as_ref(),
                        facts,
                        index,
                        env.type_env(),
                    )
                } else {
                    crate::call_plan::plan_call_expr(
                        receiver.as_deref(),
                        name,
                        args,
                        recovered.as_ref(),
                        facts,
                        env.type_env(),
                    )
                };
                birth_trace!("source.native_producer_plan", &plan);
                match plan {
                    crate::call_plan::CallExprPlan::Target(
                        crate::call_plan::CallTargetPlan::NativeCollectionMethod { .. }
                        | crate::call_plan::CallTargetPlan::NativeCollectionStatic { .. },
                    ) => Some(infer_expr_shape_with_context(source, env, ctx)),
                    _ => None,
                }
            }
        }

        // Casts and arbitrary expressions do not mint a new provider receipt.
        _ => None,
    }
}

impl<'source> SelectedCollectionStreamBirth<'source> {
    pub(crate) fn select(
        expression: &'source Expr,
        env: &ShapeEnv,
        ctx: ExprShapeContext<'_>,
    ) -> Option<Self> {
        let Expr::Call {
            receiver: Some(source),
            name,
            args,
            resolved,
            ..
        } = expression
        else {
            return None;
        };
        // Parallel execution needs its own operation contract. Do not label a
        // sequential cursor as a proof of arbitrary parallelStream semantics.
        if name != "stream" || !args.is_empty() {
            return None;
        }
        birth_trace!(
            "select.expression",
            (
                ctx.current_type(),
                name,
                args.len(),
                resolved.as_ref().map(|call| (
                    &call.declaring_type,
                    &call.rust_name,
                    &call.return_type
                ))
            )
        );
        let facts = ctx.facts()?;
        let representations = ctx.representations()?;
        if representations.world_plan().is_jvm() {
            return None;
        }
        let collection = source_collection_shape(source, env, ctx);
        birth_trace!("select.collection_result", &collection);
        let collection = collection?;
        let JavaType::Named {
            name: owner,
            args: children,
        } = crate::types::without_nullable(&collection.java_ty)
        else {
            birth_trace!("select.collection_not_named", &collection);
            return None;
        };
        let default_backend = default_collection_operation(owner, facts);
        let retained = crate::call_plan::retained_native_iteration_element_type(&collection, facts);
        birth_trace!(
            "select.collection_gates",
            (
                owner,
                children.len(),
                env.type_env().is_type_parameter_name(owner),
                ctx.source_symbols()
                    .is_some_and(|symbols| symbols.has_source_type(owner)),
                crate::call_plan::java_type_owner_is_parsed_source(owner, env.type_env(), facts),
                &collection.dispatch,
                &collection.view,
                &collection.ownership,
                default_backend,
                &retained,
            )
        );
        if children.len() != 1
            || env.type_env().is_type_parameter_name(owner)
            || ctx
                .source_symbols()
                .is_some_and(|symbols| symbols.has_source_type(owner))
            || crate::call_plan::java_type_owner_is_parsed_source(owner, env.type_env(), facts)
            || collection.dispatch != DispatchShape::Concrete
            || collection.view != ViewShape::Native
            || !matches!(
                collection.ownership,
                OwnershipShape::Owned
                    | OwnershipShape::SharedBorrow
                    | OwnershipShape::MutableBorrow
            )
            || !default_backend
            || retained.is_none()
        {
            return None;
        }
        if let Some(call) = resolved {
            birth_trace!(
                "select.resolved_stream",
                (
                    &call.declaring_type,
                    &call.rust_name,
                    call.kind,
                    &call.return_type,
                    &call.arg_target_types,
                    call.invocation
                        .as_ref()
                        .map(|inv| (&inv.declaration.java_name, &inv.declaration.declared_params))
                )
            );
            if call.kind != CallKind::Instance
                || !call.invocation_is_consistent()
                || !call.arg_target_types.is_empty()
                || !default_collection_operation(&call.declaring_type, facts)
                || ctx
                    .source_symbols()
                    .is_some_and(|symbols| symbols.has_source_type(&call.declaring_type))
            {
                return None;
            }
            if let Some(invocation) = &call.invocation {
                if invocation.declaration.java_name != "stream"
                    || !invocation.declaration.declared_params.is_empty()
                {
                    return None;
                }
            }
            let JavaType::Named { name, args } = crate::types::without_nullable(&call.return_type)
            else {
                return None;
            };
            if !crate::call_plan::native_static_owner_matches(name, "Stream") || args.len() != 1 {
                return None;
            }
        }
        let item = crate::shape_projection::native_collection_stored_child_shape(
            &collection,
            0,
            facts,
            representations,
        );
        birth_trace!("select.stored_child", &item);
        let mut item = item?;
        if matches!(
            crate::types::without_nullable(&item.java_ty),
            JavaType::Unknown(_) | JavaType::Void
        ) {
            return None;
        }
        item.ownership = OwnershipShape::Owned;
        if matches!(item.view, ViewShape::Str | ViewShape::Slice) {
            item.view = ViewShape::Native;
        }
        let produced = crate::shape_projection::native_cursor_shape_with_element(
            "java.util.stream.Stream",
            item.clone(),
        );
        birth_trace!("select.produced_stream", &produced);
        Some(Self {
            expression,
            source,
            collection,
            item,
            produced,
        })
    }

    pub(crate) fn source(&self) -> &'source Expr {
        self.source
    }
    pub(crate) fn collection(&self) -> &RustSlotShape {
        &self.collection
    }
    pub(crate) fn item(&self) -> &RustSlotShape {
        &self.item
    }
    pub(crate) fn produced(&self) -> &RustSlotShape {
        &self.produced
    }

    /// Recheck the current source/signature/backend without re-lowering it.
    pub(crate) fn is_current(
        &self,
        expression: &Expr,
        env: &ShapeEnv,
        ctx: ExprShapeContext<'_>,
    ) -> bool {
        if !std::ptr::eq(self.expression, expression) {
            return false;
        }
        SelectedCollectionStreamBirth::select(expression, env, ctx).is_some_and(|current| {
            self.collection == current.collection
                && self.item == current.item
                && self.produced == current.produced
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The cheap variant has syntax/census authority only. The owned variant
    // additionally runs the maintained JDK analysis during central tests.
    fn source_case() -> (&'static Expr, ShapeEnv, ExprShapeContext<'static>) {
        prepare_source_case(false)
    }

    fn prepare_source_case(
        owned_original: bool,
    ) -> (&'static Expr, ShapeEnv, ExprShapeContext<'static>) {
        let source = r#"
class StreamOwner {
    static java.util.List<String> values = new java.util.ArrayList<>();
    static java.util.List<String> getValues() {
        values.add("retained");
        values.add(null);
        return values;
    }
    static void run() { getValues().stream(); }
}
"#;
        let (program, ctx) = prepare_case(source, owned_original);
        let owner = &program.types[0];
        let method = source_method(owner, "run");
        let signatures = ctx.signatures().unwrap();
        let signature = signatures.required_method_signature(owner, method);
        let env = crate::expr_shape::shape_env_for_method(owner, method, signature, signatures);
        let crate::java_ir::Stmt::Expr(expression) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("original getter().stream statement");
        };
        (expression, env, ctx)
    }

    fn source_method<'a>(
        owner: &'a crate::java_ir::TypeDecl,
        name: &str,
    ) -> &'a crate::java_ir::MethodDecl {
        owner
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap_or_else(|| panic!("source method {name}"))
    }

    fn prepare_case(
        source: &str,
        owned_original: bool,
    ) -> (&'static crate::java_ir::Program, ExprShapeContext<'static>) {
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let mut input_facts = FactSet::default();
        input_facts.java_string_identity_representation = true;
        let census = if owned_original {
            use crate::original_java_authority::{
                OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
                VerifiedOriginalEnvironment,
            };
            use crate::original_string_type_binding::OriginalTypeContextBinding;
            let root = std::env::temp_dir().join(format!(
                "native-collection-stream-original-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&root).unwrap();
            let file = root.join("StreamOwner.java");
            std::fs::write(&file, source).unwrap();
            let original = std::sync::Arc::new(
                VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                    jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                    source_files: vec![file.clone()],
                    encoding: OriginalEncoding::Utf8,
                    workspace: root.join("analysis"),
                })
                .unwrap(),
            );
            let context = original
                .type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)])
                .unwrap();
            input_facts.original_raw_collection_context = Some(
                original
                    .raw_collection_context(&[(file.clone(), &parsed)])
                    .unwrap(),
            );
            input_facts.original_object_equals_context = Some(
                original
                    .object_equals_context(&[(file.clone(), &parsed)])
                    .unwrap(),
            );
            input_facts.original_object_hash_context = Some(
                original
                    .object_hash_context(&[(file.clone(), &parsed)])
                    .unwrap(),
            );
            let identities = [(Some(file.as_path()), OriginalTypeUnitRole::Primary)];
            let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
                &mut [(&mut parsed.program, source)], Some(OriginalTypeContextBinding {
                    context: &context, units: &identities,
                })).unwrap();
            std::fs::remove_dir_all(root).unwrap();
            receipt
        } else {
            crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
                &mut parsed.program,
                source,
            )])
            .unwrap()
        };
        crate::prepare_program_after_parse(&mut parsed.program, source);
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let prepared = census
            .seal_prepared(
                &parsed.program,
                &[&parsed.program],
                crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput,
            )
            .unwrap();
        let symbols =
            crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared)
                .unwrap();
        let mut external = crate::effective_external_facts_with_stdlib(&input_facts, None);
        external.java_string_identity_representation = true;
        let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &parsed.program,
            parsed.diagnostics,
            &symbols,
            &external,
        );
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let mut semantic = crate::semantic_analysis::analyze_program_with_config(
            &resolved.program,
            &resolved.facts,
            &external,
            crate::semantic_analysis_config_from_facts(&external),
        );
        semantic.facts.storage_strategies =
            crate::storage_strategy::plan_storage_strategies_from_facts(
                &resolved.program,
                &semantic.usage,
                &resolved.facts,
            );
        let aliases = symbols
            .current_prepared_source_aliases(&resolved.program)
            .unwrap();
        let representations =
            crate::representation::plan_representations_with_prepared_source_aliases(
                &resolved.program,
                &semantic.facts,
                Some(&aliases),
            );
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let program = Box::leak(Box::new(resolved.program));
        let owner = &program.types[0];
        let ctx = ExprShapeContext::new(
            Some(Box::leak(Box::new(signatures))),
            Some(Box::leak(Box::new(representations))),
            Some(Box::leak(Box::new(semantic.facts))),
        )
        .with_source_context(Box::leak(Box::new(symbols)), Some(&owner.name));
        (program, ctx)
    }

    #[test]
    fn source_getter_birth_retains_its_selected_stored_item() {
        let (expression, env, ctx) = source_case();
        let receipt = SelectedCollectionStreamBirth::select(expression, &env, ctx)
            .expect("actual SOURCE getter signature and retained collection");
        let child = crate::shape_projection::native_collection_stored_child_shape(
            receipt.collection(),
            0,
            ctx.facts().unwrap(),
            ctx.representations().unwrap(),
        )
        .unwrap();
        assert_eq!(receipt.item(), &child);
        assert!(
            receipt.item().optional_element_type().is_some(),
            "collection stores nullable references"
        );
        assert_eq!(
            crate::shape_projection::native_collection_stored_child_shape(
                receipt.produced(),
                0,
                ctx.facts().unwrap(),
                ctx.representations().unwrap()
            )
            .unwrap(),
            child
        );
        assert!(receipt.is_current(expression, &env, ctx));
        assert!(
            !receipt.is_current(&expression.clone(), &env, ctx),
            "a detached AST is not this birth"
        );
    }

    #[test]
    fn direct_local_replay_uses_current_storage_not_old_item_expectations() {
        let (expression, mut env, ctx) = source_case();
        let source = SelectedCollectionStreamBirth::select(expression, &env, ctx).unwrap();
        env.insert_local_shape("alias", source.collection().clone());
        let local = crate::parser::parse_expr("alias.stream()");
        let receipt = SelectedCollectionStreamBirth::select(&local, &env, ctx).unwrap();
        assert_eq!(receipt.item(), source.item());
        let mut changed = source.collection().clone();
        changed.java_ty = JavaType::Named {
            name: "java.util.List".into(),
            args: vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Int)],
        };
        env.insert_local_shape("alias", changed);
        assert!(!receipt.is_current(&local, &env, ctx));
        assert!(
            SelectedCollectionStreamBirth::select(
                &crate::parser::parse_expr("alias.parallelStream()"),
                &env,
                ctx
            )
            .is_none()
        );
    }

    #[test]
    fn foreign_owner_and_same_rust_backend_cannot_borrow_native_birth() {
        assert_eq!(
            standard_collection_owner("java.util.List").as_deref(),
            Some("List")
        );
        assert_eq!(standard_collection_owner("List").as_deref(), Some("List"));
        for foreign in [
            "foreign.List",
            "java.util.foreign.List",
            "java.util.Map",
            "java.util.IntervalList",
        ] {
            assert!(standard_collection_owner(foreign).is_none(), "{foreign}");
        }
        let (expression, mut env, ctx) = source_case();
        let receipt = SelectedCollectionStreamBirth::select(expression, &env, ctx).unwrap();
        let mut foreign = receipt.collection().clone();
        let JavaType::Named { name, .. } = (match &mut foreign.java_ty {
            JavaType::Nullable(inner) => inner.as_mut(),
            ty => ty,
        }) else {
            panic!("actual collection owner");
        };
        *name = "foreign.List".into();
        env.insert_local_shape("foreign", foreign);
        assert!(
            SelectedCollectionStreamBirth::select(
                &crate::parser::parse_expr("foreign.stream()"),
                &env,
                ctx
            )
            .is_none()
        );
        let mut replaced = ctx.facts().unwrap().clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.util.Collection".into(),
                rust_type_name: "JavaNativeCollection".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            },
        );
        let replaced_ctx =
            ExprShapeContext::new(ctx.signatures(), ctx.representations(), Some(&replaced))
                .with_source_context(ctx.source_symbols().unwrap(), ctx.current_type());
        assert!(SelectedCollectionStreamBirth::select(expression, &env, replaced_ctx).is_none());
    }

    #[test]
    fn constructor_only_collection_and_stream_backends_cannot_reuse_native_birth() {
        let (expression, env, ctx) = source_case();
        assert!(SelectedCollectionStreamBirth::select(expression, &env, ctx).is_some());
        for owner in [
            "java.util.List",
            "java.util.Collection",
            "java.util.stream.Stream",
        ] {
            for rust in [
                "ForeignCollection",
                if owner == "java.util.stream.Stream" {
                    "JavaStream"
                } else {
                    "JavaNativeCollection"
                },
            ] {
                let mut replaced = ctx.facts().unwrap().clone();
                replaced.external_crate_constructor_mapping_facts.push(
                    crate::facts::ExternalCrateConstructorMappingFact {
                        pack_name: None,
                        type_name: owner.into(),
                        arg_count: 0,
                        rust_type_name: Some(rust.into()),
                        rust_name: "new".into(),
                        provenance: FactProvenance::UserOverride,
                    },
                );
                let replaced_ctx =
                    ExprShapeContext::new(ctx.signatures(), ctx.representations(), Some(&replaced))
                        .with_source_context(ctx.source_symbols().unwrap(), ctx.current_type());
                assert!(
                    SelectedCollectionStreamBirth::select(expression, &env, replaced_ctx).is_none(),
                    "constructor-only {owner}->{rust} is a selected class backend"
                );
            }
        }
    }

    #[test]
    fn array_list_constructor_only_override_refuses_its_direct_retained_slot() {
        let (expression, mut env, ctx) = source_case();
        let receipt = SelectedCollectionStreamBirth::select(expression, &env, ctx).unwrap();
        let mut array_list = receipt.collection().clone();
        let required = match &mut array_list.java_ty {
            JavaType::Nullable(inner) => inner.as_mut(),
            ty => ty,
        };
        let JavaType::Named { name, .. } = required else {
            panic!("collection");
        };
        *name = "java.util.ArrayList".into();
        array_list.nominal_java_ty = Some(array_list.java_ty.clone());
        env.insert_local_shape("array_list", array_list);
        let expression = crate::parser::parse_expr("array_list.stream()");
        assert!(SelectedCollectionStreamBirth::select(&expression, &env, ctx).is_some());
        let mut replaced = ctx.facts().unwrap().clone();
        replaced.external_crate_constructor_mapping_facts.push(
            crate::facts::ExternalCrateConstructorMappingFact {
                pack_name: None,
                type_name: "java.util.ArrayList".into(),
                arg_count: 0,
                rust_type_name: Some("JavaNativeCollection".into()),
                rust_name: "new".into(),
                provenance: FactProvenance::UserOverride,
            },
        );
        let replaced_ctx =
            ExprShapeContext::new(ctx.signatures(), ctx.representations(), Some(&replaced))
                .with_source_context(ctx.source_symbols().unwrap(), ctx.current_type());
        assert!(SelectedCollectionStreamBirth::select(&expression, &env, replaced_ctx).is_none());
    }

    #[test]
    fn owned_original_getter_result_is_the_stream_item_authority() {
        let (expression, env, ctx) = prepare_source_case(true);
        let receipt = SelectedCollectionStreamBirth::select(expression, &env, ctx)
            .expect("owned JDK original TYPE selection and actual SOURCE getter signature");
        assert!(matches!(receipt.source(), Expr::Call { .. }));
        assert!(receipt.item().optional_element_type().is_some());
        assert_eq!(
            crate::shape_projection::native_collection_stored_child_shape(
                receipt.produced(),
                0,
                ctx.facts().unwrap(),
                ctx.representations().unwrap()
            )
            .unwrap(),
            receipt.item().clone()
        );
        assert!(receipt.is_current(expression, &env, ctx));
    }

    #[test]
    fn owned_original_stream_birth_survives_source_return_local_alias_and_mapper() {
        let source = r#"
class StreamOwner {
    static class Node { int value; Node(int value) { this.value = value; } }
    static Node original = new Node(10);
    static java.util.List<Node> values = new java.util.ArrayList<>();
    static java.util.List<Node> source() {
        values.add(null);
        values.add(original);
        values.add(original);
        return values;
    }
    static java.util.stream.Stream<Node> born() { return source().stream(); }
    static void run() {
        java.util.stream.Stream<Node> stored = born();
        java.util.stream.Stream<Node> alias = stored;
        java.util.stream.Stream<Integer> mapped = alias.map(node -> {
            if (node == null) return -1;
            node.value++;
            return node.value;
        });
    }
}
"#;
        let (program, ctx) = prepare_case(source, true);
        let owner = &program.types[0];
        let signatures = ctx.signatures().unwrap();
        let facts = ctx.facts().unwrap();
        let representations = ctx.representations().unwrap();
        let born = source_method(owner, "born");
        let born_signature = signatures.required_method_signature(owner, born);
        let born_env =
            crate::expr_shape::shape_env_for_method(owner, born, born_signature, signatures);
        let crate::java_ir::Stmt::Return(Some(birth)) = &born.body.as_ref().unwrap().statements[0]
        else {
            panic!("actual collection stream return");
        };
        let receipt = SelectedCollectionStreamBirth::select(birth, &born_env, ctx)
            .expect("actual original SOURCE collection stream birth");
        let expected = receipt.item();
        assert!(
            expected.optional_element_type().is_some(),
            "actual null insertion reaches birth: {expected:#?}"
        );
        let render = |shape: &RustSlotShape| {
            crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                shape,
                facts,
                representations,
            )
        };
        let check = |label: &str, parent: &RustSlotShape| {
            let child = crate::shape_projection::native_collection_stored_child_shape(
                parent,
                0,
                facts,
                representations,
            )
            .unwrap_or_else(|| panic!("{label} has a physical stream item: {parent:#?}"));
            assert_eq!(
                render(&child),
                render(expected),
                "{label} rendered item ABI"
            );
            assert_eq!(&child, expected, "{label} complete item schema");
        };
        check("born return", born_signature.return_shape().unwrap());
        let run = source_method(owner, "run");
        let run_signature = signatures.required_method_signature(owner, run);
        for statement in &run.body.as_ref().unwrap().statements[..2] {
            let crate::java_ir::Stmt::VarDecl {
                binding: Some(binding),
                name,
                ..
            } = statement
            else {
                panic!("actual stored/alias declaration");
            };
            let slot = signatures
                .local_shape_by_binding(run_signature.locals(), binding)
                .unwrap_or_else(|| panic!("exact current local {binding:?}"));
            check(name, slot);
        }
        let crate::java_ir::Stmt::VarDecl {
            initializer: Some(Expr::Call { args, .. }),
            ..
        } = &run.body.as_ref().unwrap().statements[2]
        else {
            panic!("actual mapper invocation");
        };
        let Expr::Lambda { params, .. } = &args[0] else {
            panic!("actual mapper lambda");
        };
        let binding = params[0]
            .binding
            .as_ref()
            .expect("original mapper parameter declaration");
        let input = signatures
            .local_shape_by_binding(run_signature.locals(), binding)
            .expect("mapper input has an exact current signature slot");
        assert_eq!(render(input), render(expected), "mapper input rendered ABI");
        assert_eq!(input, expected, "mapper input complete item schema");
        assert!(receipt.is_current(birth, &born_env, ctx));
    }

    #[test]
    fn non_null_collection_storage_does_not_acquire_a_nullable_stream_item() {
        let source = r#"
class StreamOwner {
    static java.util.List<String> values = new java.util.ArrayList<>();
    static java.util.List<String> source() { values.add("retained"); return values; }
    static java.util.stream.Stream<String> born() { return source().stream(); }
    static void run() { java.util.stream.Stream<String> stored = born(); }
}
"#;
        let (program, ctx) = prepare_case(source, false);
        let owner = &program.types[0];
        let signatures = ctx.signatures().unwrap();
        let born = source_method(owner, "born");
        let signature = signatures.required_method_signature(owner, born);
        let env = crate::expr_shape::shape_env_for_method(owner, born, signature, signatures);
        let crate::java_ir::Stmt::Return(Some(birth)) = &born.body.as_ref().unwrap().statements[0]
        else {
            panic!("actual non-null stream return");
        };
        let receipt = SelectedCollectionStreamBirth::select(birth, &env, ctx).unwrap();
        assert!(
            receipt.item().optional_element_type().is_none(),
            "no null source store"
        );
        let run = source_method(owner, "run");
        let signature = signatures.required_method_signature(owner, run);
        let crate::java_ir::Stmt::VarDecl {
            binding: Some(binding),
            ..
        } = &run.body.as_ref().unwrap().statements[0]
        else {
            panic!("actual stored declaration");
        };
        let stored = signatures
            .local_shape_by_binding(signature.locals(), binding)
            .unwrap();
        let child = crate::shape_projection::native_collection_stored_child_shape(
            stored,
            0,
            ctx.facts().unwrap(),
            ctx.representations().unwrap(),
        )
        .unwrap();
        assert_eq!(
            &child,
            receipt.item(),
            "non-null birth/local complete schema"
        );
    }
}
