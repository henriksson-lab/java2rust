//! Original-analysis regressions for imported SOURCE SAM input identity.
//! Compiler contracts do not replace independent native execution.
use super::*;

const OPTION: &str = r#"package org.apache.commons.cli;
import java.util.function.Consumer;
import java.util.Comparator;
public class Option {
 public int value;
 public static class Builder {
   private Consumer<Option> handler;
   private Comparator<Option> comparator;
   public Builder handler(Consumer<Option> value) { handler=value; return this; }
   public Builder comparator(Comparator<Option> value) { comparator=value; return this; }
 }
}"#;
const CALLER: &str = r#"package oracle;
import org.apache.commons.cli.Option;
class P {
 static void run(Option original) {
   new Option.Builder().handler(o -> { if(o==original)throw new IllegalStateException("consumer"); });
   new Option.Builder().comparator((a,b) -> { throw new IllegalStateException("comparator"); });
 }
}"#;

/// Use the maintained whole-batch solver after the same owned original TYPE
/// preparation as the original SOURCE throwable harness. Keep every original
/// Expr in the solved program: no reparse or fake expression supplies scope.
fn prepared_imported_units(reverse: bool) -> &'static crate::BatchTranslationContext {
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let mut rows = vec![
        ("org/apache/commons/cli/Option.java", OPTION),
        ("oracle/P.java", CALLER),
    ];
    if reverse {
        rows.reverse();
    }
    let root = std::env::temp_dir().join(format!(
        "native-callback-ingress-diagnostic-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let files = rows
        .iter()
        .map(|(path, text)| {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
            file
        })
        .collect::<Vec<_>>();
    let mut units = rows
        .iter()
        .map(|(_, text)| crate::parser::parse_java_source(text))
        .collect::<Vec<_>>();
    assert!(units.iter().all(|unit| !unit.diagnostics.has_errors()));
    let original = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: files.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let selections = files
        .iter()
        .zip(&units)
        .map(|(file, unit)| (file.clone(), OriginalTypeUnitRole::Primary, unit))
        .collect::<Vec<_>>();
    let context = original.type_selection_context(&selections).unwrap();
    let mut facts = FactSet::default();
    facts.java_string_identity_representation = true;
    let original_rows = files
        .iter()
        .zip(&units)
        .map(|(file, unit)| (file.clone(), unit))
        .collect::<Vec<_>>();
    facts.original_object_equals_context =
        Some(original.object_equals_context(&original_rows).unwrap());
    facts.original_object_hash_context =
        Some(original.object_hash_context(&original_rows).unwrap());
    facts.original_raw_collection_context =
        Some(original.raw_collection_context(&original_rows).unwrap());
    let identities = files
        .iter()
        .map(|file| (Some(file.as_path()), OriginalTypeUnitRole::Primary))
        .collect::<Vec<_>>();
    let census = {
        let mut raw = units
            .iter_mut()
            .zip(&rows)
            .map(|(unit, (_, text))| (&mut unit.program, *text))
            .collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut raw,
            Some(OriginalTypeContextBinding {
                context: &context,
                units: &identities,
            }),
        )
        .unwrap()
    };
    let scopes = crate::scoped_type_parameters::original_scopes_for_programs(
        &units.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
    );
    let mut names = std::collections::BTreeSet::new();
    if let Ok(scopes) = &scopes {
        scopes.reserve_identifiers(&mut names);
    }
    for (unit, (_, text)) in units.iter_mut().zip(&rows) {
        assert!(
            crate::prepare_program_after_parse_with_scopes(
                &mut unit.program,
                text,
                &scopes,
                &mut names
            )
            .is_empty()
        );
    }
    {
        let mut programs = units
            .iter_mut()
            .map(|unit| &mut unit.program)
            .collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut programs);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
        for program in &mut programs {
            assert!(binders.normalize(program).is_empty());
        }
        crate::resolve::normalize_native_optional_units(&mut programs);
    }
    let mut program = Program::default();
    for unit in &units {
        crate::merge_program_context(&mut program, unit.program.clone());
    }
    let prepared = census
        .seal_prepared(
            &program,
            &units.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
            PreparedNamespaceMerge::Empty,
        )
        .unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&program);
    let external = crate::effective_external_facts_with_stdlib(&facts, None);
    let built = crate::build_batch_translation_context(
        program,
        Program::default(),
        true,
        &external,
        &emission,
        None,
        std::time::Instant::now(),
        Some(prepared),
    );
    assert!(!built.diagnostics.has_errors(), "{:?}", built.diagnostics);
    std::fs::remove_dir_all(root).unwrap();
    Box::leak(Box::new(built.context))
}

fn compare_inputs(
    label: &str,
    lambda: &Expr,
    parent: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> bool {
    let Expr::Lambda { params, .. } = lambda else {
        panic!("actual source lambda")
    };
    eprintln!(
        "CALLBACK_DIAGNOSTIC {label} owner={:?} callable={:?} parent={parent:#?} parent_rust={:?}",
        ctx.current_type,
        ctx.current_method,
        rust_type_for_slot_with_facts_and_representations(parent, ctx.facts, ctx.representations)
    );
    let selected = native_callback_inputs::SelectedCallbackInputs::retained(parent, env, ctx);
    let selected = selected.expect("current native retained parent");
    let inputs = selected
        .inputs(parent, env, ctx)
        .expect("same current selected input contract");
    assert_eq!(params.len(), inputs.len(), "{label}: selected SAM arity");
    eprintln!(
        "CALLBACK_DIAGNOSTIC {label} source_arity={} physical_arity={}",
        params.len(),
        inputs.len()
    );
    let mut mismatch = params.len() != inputs.len();
    for (index, (param, expected)) in params.iter().zip(inputs).enumerate() {
        let actual = callback_lambda_param_shape(param, index, Some(inputs), ctx);
        let differences = [
            ("java_ty", actual.java_ty != expected.java_ty),
            (
                "nominal_java_ty",
                actual.nominal_java_ty != expected.nominal_java_ty,
            ),
            ("ownership", actual.ownership != expected.ownership),
            (
                "borrow_target",
                actual.borrow_target != expected.borrow_target,
            ),
            ("view", actual.view != expected.view),
            ("dispatch", actual.dispatch != expected.dispatch),
            (
                "native_allocation",
                actual.native_allocation != expected.native_allocation,
            ),
            (
                "nested_native_allocations",
                actual.nested_native_allocations != expected.nested_native_allocations,
            ),
            (
                "nested_collection_views",
                actual.nested_collection_views != expected.nested_collection_views,
            ),
            (
                "erased_reference_storage",
                actual.erased_reference_storage != expected.erased_reference_storage,
            ),
        ];
        eprintln!(
            "CALLBACK_DIAGNOSTIC {label} index={index} param_name={} param_ty={:?} binding={:?} differing_components={:?}\nphysical={expected:#?}\nlogical={actual:#?}\nphysical_rust={:?}\nlogical_rust={:?}",
            param.name,
            param.ty,
            param.binding,
            differences
                .iter()
                .filter(|(_, different)| *different)
                .map(|(axis, _)| *axis)
                .collect::<Vec<_>>(),
            rust_type_for_slot_with_facts_and_representations(
                expected,
                ctx.facts,
                ctx.representations
            ),
            rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations
            )
        );
        assert_eq!(
            actual, *expected,
            "{label}: current original SOURCE alias must reuse the FULL selected input slot, including carrier role"
        );
        mismatch |= actual != *expected;
    }
    eprintln!("CALLBACK_DIAGNOSTIC {label} observed_guard_mismatch={mismatch}");
    mismatch
}

#[test]
fn imported_source_retained_callback_input_diagnostic() {
    for reverse in [false, true] {
        let batch = prepared_imported_units(reverse);
        let program = &batch.support_program;
        let owner = program
            .types
            .iter()
            .find(|ty| ty.name == "oracle.P" || ty.name == "P")
            .unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "run" => Some(method),
                _ => None,
            })
            .unwrap();
        let signature = batch.signatures.required_method_signature(owner, method);
        let mut env = shape_env_for_method(owner, method, signature, &batch.signatures);
        seed_primary_type_fields(&mut env, program, &batch.signatures);
        let facts = &batch.semantic.facts;
        let index = facts.external_lookup_index();
        let ctx = LowerCtx {
            program,
            support_local_type_program: program,
            source_summary_type_program: &batch.summary_program,
            current_type: Some(&owner.name),
            current_method: Some(&method.name),
            current_method_decl: Some(method),
            current_local_shapes: signature.locals(),
            facts,
            external_index: &index,
            representations: &batch.representations,
            signatures: &batch.signatures,
            source_symbols: &batch.source_symbols,
            prepared_original_types: batch.callable_context.prepared_original_types(),
            source_emission: &batch.callable_context.source_emission,
            ..tests::lower_test_ctx_with_facts(FactSet::default())
        };
        assert_alias_controls(ctx);
        let mut observed = 0;
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
            let Expr::Call {
                name,
                args,
                resolved: Some(call),
                ..
            } = expr
            else {
                return;
            };
            if !matches!(name.as_str(), "handler" | "comparator") {
                return;
            }
            let Some(lambda) = args
                .first()
                .filter(|arg| matches!(arg, Expr::Lambda { .. }))
            else {
                return;
            };
            let builder = crate::inherited_members::find_type_decl_for_owner_context(
                program,
                &owner.name,
                &call.declaring_type,
            )
            .expect("exact selected SOURCE Builder");
            let selected_method = builder
                .members
                .iter()
                .find_map(|member| match member {
                    Member::Method(method) if method.name == *name => Some(method),
                    _ => None,
                })
                .unwrap();
            let target = batch
                .signatures
                .required_method_signature(builder, selected_method)
                .params()[0]
                .shape();
            let mismatch = compare_inputs(
                &format!("reverse={reverse} method={name}"),
                lambda,
                target,
                &env,
                ctx,
            );
            assert!(
                !mismatch,
                "retained callback input contract must be fully preserved"
            );
            eprintln!(
                "CALLBACK_CONTRACT selected_source_owner={} original_id={:?}",
                builder.name, builder.original_declaration
            );
            observed += 1;
        });
        assert_eq!(
            observed, 2,
            "both original imported SOURCE setter call sites inspected"
        );
    }
}

/// Alias permission is semantic identity only. Neither matching Rust names nor
/// a stale original lease may turn a different logical input into this carrier.
fn assert_alias_controls(ctx: LowerCtx) {
    let named = |name: &str| JavaType::Named {
        name: name.into(),
        args: vec![],
    };
    let logical = named("org.apache.commons.cli.Option");
    let physical = named("Option");
    assert!(callback_source_input_alias_matches(
        &logical, &physical, ctx
    ));
    assert!(!callback_source_input_alias_matches(
        &named("foreign.Option"),
        &physical,
        ctx
    ));
    assert!(!callback_source_input_alias_matches(
        &logical,
        &named("foreign.Option"),
        ctx
    ));
    let generic = JavaType::Named {
        name: "Option".into(),
        args: vec![JavaType::String],
    };
    assert!(!callback_source_input_alias_matches(
        &logical, &generic, ctx
    ));
    assert!(
        !callback_source_input_alias_matches(&generic, &generic, ctx),
        "this bounded alias rule does not certify generic instantiations"
    );
    let array = JavaType::Array(Box::new(physical.clone()));
    assert!(!callback_source_input_alias_matches(&logical, &array, ctx));
    let nullable = crate::types::nullable_java_type(physical.clone());
    assert!(
        !callback_source_input_alias_matches(&logical, &nullable, ctx),
        "optional payload projection belongs to the caller, not recursive shell erasure"
    );

    let mut changed_scope = ctx.support_local_type_program.clone();
    changed_scope.package = Some("unrelated_scope".into());
    assert!(!callback_source_input_alias_matches(
        &logical,
        &physical,
        LowerCtx {
            support_local_type_program: &changed_scope,
            ..ctx
        }
    ));
    let mut changed_census = ctx.support_local_type_program.clone();
    changed_census.types.push(changed_census.types[0].clone());
    assert!(!callback_source_input_alias_matches(
        &logical,
        &physical,
        LowerCtx {
            support_local_type_program: &changed_census,
            ..ctx
        }
    ));

    let mut binder = ctx.current_method_decl.unwrap().clone();
    binder.type_params.push("Option".into());
    assert!(
        !callback_source_input_alias_matches(
            &logical,
            &physical,
            LowerCtx {
                current_method_decl: Some(&binder),
                ..ctx
            }
        ),
        "an in-scope type parameter is not the prepared SOURCE owner"
    );
    for spelling in ["Option", "org.apache.commons.cli.Option"] {
        let mut replaced = ctx.facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: spelling.into(),
                rust_type_name: "JavaOption".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        assert!(
            !callback_source_input_alias_matches(
                &logical,
                &physical,
                LowerCtx {
                    facts: &replaced,
                    ..ctx
                }
            ),
            "same Rust type name cannot replace original SOURCE identity: {spelling}"
        );
    }
}
