//! Diagnostic-only original-attributed Paths factory reproduction. This tests
//! selection, not emitted execution or the full CLI packet's exact scope.
use super::*;

#[path = "lower_native_charset_initialization_contracts.rs"]
mod charset_initialization_contracts;
#[path = "lower_native_text_identity_refinement_contracts.rs"]
mod native_text_identity_refinement_contracts;
#[path = "lower_source_throwable_upcast_contracts.rs"]
mod source_throwable_upcast_contracts;

pub(super) fn prepared_return(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    let base = source_throwable::contracts::prepared(source);
    let usage = Box::leak(Box::new(crate::usage::analyze_usage_with_facts(
        base.program,
        base.facts,
    )));
    let callables = Box::leak(Box::new(
        plan_lowering_callable_context_with_original_types(
            base.support_local_type_program,
            base.source_summary_type_program,
            base.context_sources_are_emitted,
            base.facts,
            base.signatures,
            base.representations,
            base.prepared_original_types.cloned(),
        ),
    ));
    let owner = base.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = base.current_method_decl.unwrap();
    let signature = base.signatures.required_method_signature(owner, method);
    let statement = &method.body.as_ref().unwrap().statements[0];
    let Stmt::Return(Some(expr)) = statement else {
        panic!("actual original return")
    };
    let mut env = shape_env_for_method(owner, method, signature, base.signatures);
    seed_imported_static_type_aliases(&mut env, base.program);
    seed_primary_type_fields(&mut env, base.program, base.signatures);
    let ctx = LowerCtx {
        call_graph: &callables.call_graph,
        exceptions: &callables.exceptions,
        callable_analysis: Box::leak(Box::new(CallableAnalysis::new(
            usage,
            &callables.exceptions,
            &callables.fallibility,
        ))),
        current_method: Some(&method.name),
        current_stmt: Some(statement),
        current_local_shapes: signature.locals(),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    (ctx, env, expr)
}
fn lexical_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Var(name, _) => Some(name.clone()),
        Expr::FieldAccess(base, name, _) => Some(format!("{}.{name}", lexical_name(base)?)),
        _ => None,
    }
}

/// Mirror the ordered *selection predicates* only, so a failing assertion
/// explains the first refusal without dumping unrelated field observations.
/// The actual factory_shape call below remains the acceptance assertion.
fn first_factory_refusal(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> String {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return "not receiver call".into();
    };
    if name != "get" || args.is_empty() {
        return "not nonempty get".into();
    }
    let Some(target) = lexical_name(receiver) else {
        return "nonlexical Paths receiver".into();
    };
    let types = env.type_env();
    let first = target.split('.').next().unwrap();
    if types.local_type(first).is_some() {
        return "Paths receiver local VALUE".into();
    }
    if types.is_type_parameter_name(first) {
        return "Paths receiver binder".into();
    }
    if types.local_type_prefix_blocks(&target) {
        return "Paths receiver blocked local TYPE prefix".into();
    }
    if crate::call_plan::java_type_owner_is_parsed_source(&target, types, ctx.facts) {
        return "Paths receiver SOURCE".into();
    }
    let scoped = types
        .scoped_type_prefix_bindings()
        .and_then(|scope| scope.get(first));
    if scoped.is_some_and(|binding| binding.is_none()) {
        return "Paths receiver ambiguous scoped prefix".into();
    }
    let owner = types
        .static_type_alias(&target)
        .or_else(|| scoped.flatten())
        .unwrap_or(&target);
    if !matches!(owner, "Paths" | "java.nio.file.Paths") {
        return format!("Paths receiver selected foreign owner {owner}");
    }
    if crate::call_plan::java_type_owner_is_parsed_source(owner, types, ctx.facts) {
        return "Paths selected owner SOURCE".into();
    }
    let path = crate::parser::parse_hierarchy_type("java.nio.file.Path");
    if java_type_is_in_scope_type_parameter(&path, ctx) {
        return "Path binder".into();
    }
    if crate::stdlib::programs_declare_java_platform_facade_support_type(&[
        ctx.program,
        ctx.support_local_type_program,
        ctx.source_summary_type_program,
    ]) {
        return "SOURCE platform facade support".into();
    }
    if !crate::external_original_reference_provider::selected(&path, types, ctx.facts)
        .is_some_and(|recipe| recipe.is_default_native_unix_path())
    {
        return "default native Unix Path provider receipt absent".into();
    }
    let string = |ty: &JavaType| native_path::native_string_type(ty, env, ctx);
    let array = |ty: &JavaType| matches!(crate::types::without_nullable(ty),JavaType::Array(child)if string(child));
    if let Some(call) = resolved {
        if call.kind != CallKind::Static {
            return "resolved nonstatic".into();
        }
        if !call.invocation_is_consistent() {
            return "inconsistent resolved invocation".into();
        }
        if !matches!(
            call.declaring_type.as_str(),
            "Paths" | "java.nio.file.Paths"
        ) {
            return format!("resolved declaring owner {}", call.declaring_type);
        }
        if crate::call_plan::java_type_owner_is_parsed_source(
            &call.declaring_type,
            types,
            ctx.facts,
        ) {
            return "resolved SOURCE owner".into();
        }
        if let Some(invocation) = &call.invocation {
            let params = &invocation.declaration.declared_params;
            if invocation.declaration.java_name != "get" {
                return "original declaration method name".into();
            }
            if params.len() != 2 {
                return format!("original descriptor arity {}", params.len());
            }
            if !string(&params[0].ty) {
                return format!(
                    "original first descriptor is not selected native String: {:?}",
                    params[0].ty
                );
            }
            if !array(&params[1].ty) {
                return format!(
                    "original second descriptor is not selected native String[]: {:?}",
                    params[1].ty
                );
            }
            if !params[1].is_varargs {
                return "original second descriptor not varargs".into();
            }
            return match &invocation.layout {
                crate::java_ir::InvocationLayout::Fixed if args.len() == 2 => {
                    "accepted fixed".into()
                }
                crate::java_ir::InvocationLayout::ExpandedVarargs {
                    fixed_count: 1,
                    component_type,
                    ..
                } if string(component_type) => "accepted expanded".into(),
                other => format!("original invocation layout/component refusal: {other:?}"),
            };
        }
        if call.arg_target_types.len() != 2 {
            return format!(
                "arity-only selected targets len {}",
                call.arg_target_types.len()
            );
        }
        if !string(&call.arg_target_types[0]) {
            return format!(
                "arity-only first target not selected native String: {:?}",
                call.arg_target_types[0]
            );
        }
        if !array(&call.arg_target_types[1]) {
            return format!(
                "arity-only second target not selected native String[]: {:?}",
                call.arg_target_types[1]
            );
        }
    }
    let first = crate::types::infer_expr_type(&args[0], types);
    if !string(&first) {
        return format!("inferred first operand not selected native String: {first:?}");
    }
    if args.len() == 2
        && (array(&crate::types::infer_expr_type(&args[1], types))
            || matches!(&args[1], Expr::Literal(Literal::Null)))
    {
        return "accepted typed fixed".into();
    }
    for (index, arg) in args.iter().enumerate().skip(1) {
        if !string(&crate::types::infer_expr_type(arg, types))
            && !matches!(arg, Expr::Literal(Literal::Null))
        {
            return format!("expanded tail {index} not selected native String");
        }
    }
    "accepted typed expanded".into()
}

#[test]
fn original_paths_property_factory_reports_its_first_selected_predicate() {
    let (ctx, env, expr) = prepared_return(
        r#"
import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run() { return Paths.get(System.getProperty("java.io.tmpdir")); } }
"#,
    );
    let Expr::Call {
        receiver,
        args,
        resolved,
        ..
    } = expr
    else {
        panic!("actual attributed Paths call")
    };
    let first = first_factory_refusal(expr, &env, ctx);
    eprintln!(
        "original_paths_factory first={first}; lexical={:?}; resolved={resolved:#?}; first_inferred={:?}; first_physical={:?}; current_type={:?}; prepared_original={}",
        receiver.as_deref().and_then(lexical_name),
        crate::types::infer_expr_type(&args[0], env.type_env()),
        physical_call_value_shape(&args[0], &env, ctx),
        ctx.current_type,
        ctx.prepared_original_types.is_some()
    );
    assert!(
        native_path::factory_shape(expr, &env, ctx).is_some(),
        "actual original-attributed String factory should select: {first}"
    );
}

#[test]
fn original_paths_method_reference_uses_its_actual_qualified_sam_input() {
    let (ctx, env, expr) = prepared_return(
        r#"
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.function.Function;
class P { static Function<java.lang.String,Path> run() { return Paths::get; } }
"#,
    );
    assert!(
        matches!(expr, Expr::MethodReference { .. }),
        "original method reference"
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let signature = ctx
        .signatures
        .required_method_signature(owner, ctx.current_method_decl.unwrap());
    let result = signature.return_shape().unwrap();
    let inputs = callback_nominal_input_types(result, ctx)
        .expect("actual selected native Function descriptor");
    eprintln!("original_paths_method_reference inputs={inputs:?}; selected_result={result:?}");
    assert!(
        native_path::method_reference_lambda(expr, &inputs, &env, ctx).is_some(),
        "actual original Function<String,Path> input should select: {inputs:?}"
    );
    for rejected in [
        crate::parser::parse_hierarchy_type("foreign.String"),
        JavaType::Unknown("unprovedInput".into()),
        crate::parser::parse_hierarchy_type("java.lang.Object"),
        crate::parser::parse_hierarchy_type("java.net.URI"),
    ] {
        assert!(
            native_path::method_reference_lambda(expr, &[rejected.clone()], &env, ctx).is_none(),
            "a unary Paths overload is not proof of String input: {rejected:?}"
        );
    }
    let mut bound_method = ctx.current_method_decl.unwrap().clone();
    bound_method.type_params.push("String".into());
    let bound_ctx = LowerCtx {
        current_method_decl: Some(&bound_method),
        ..ctx
    };
    assert!(
        native_path::method_reference_lambda(expr, &inputs, &env, bound_ctx).is_none(),
        "current lexical String binder cannot borrow default JDK owner permission"
    );
    for constructor in [false, true] {
        let mut facts = ctx.facts.clone();
        if constructor {
            facts.external_crate_constructor_mapping_facts.push(
                crate::facts::ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: "java.lang.String".into(),
                    arg_count: 1,
                    rust_type_name: Some("JavaString".into()),
                    rust_name: "create".into(),
                    provenance: crate::facts::FactProvenance::UserOverride,
                },
            );
        } else {
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: "java.lang.String".into(),
                    rust_type_name: "JavaString".into(),
                    reference_identity_method: None,
                    provenance: crate::facts::FactProvenance::UserOverride,
                },
            );
        }
        let replaced = LowerCtx {
            facts: &facts,
            ..ctx
        };
        assert!(
            native_path::method_reference_lambda(expr, &inputs, &env, replaced).is_none(),
            "same Rust spelling does not select the default String backend; constructor={constructor}"
        );
    }
}

/// Shared original-attributed batch preparation for selection diagnostics only.
/// Inputs are actual independent compilation units, never forged selected calls.
pub(super) struct PreparedOriginalBatch {
    // This batch is leaked for borrowed test contexts. Its authenticated
    // source files must remain available for the same lifetime, including
    // subsequent exact-current constant queries and per-unit resolutions.
    _original_workspace: std::path::PathBuf,
    context: crate::BatchTranslationContext,
    // Keep the prepared compilation units, not the aggregate as a substitute
    // primary. Production resolves each of these against the shared context.
    units: Vec<crate::parser::ParsedProgram>,
}

pub(super) fn prepared_original_batch(rows: Vec<(&str, &str)>) -> &'static PreparedOriginalBatch {
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let root = std::env::temp_dir().join(format!(
        "native-original-selection-diagnostic-{}-{}",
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
    // Match production's original per-unit native ancestry collection before
    // merging namespaces. A prepared emission test must not silently replace
    // these census-scoped receipts with FactSet::default().
    let original_spliterator_ancestry = {
        let original_units = units.iter().map(|unit| &unit.program).collect::<Vec<_>>();
        let owner_inputs = original_units.iter().zip(&rows)
            .map(|(program, (_, source))| (*program, *source, OriginalTypeUnitRole::Primary))
            .collect::<Vec<_>>();
        let owner_scope = census.hierarchy_owner_scope(&owner_inputs);
        crate::java_spliterator_plan::collect_original_units_with_owner_scope(
            &original_units, owner_scope.as_ref(),
        )
    };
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
    // Production records each emitted unit with its own package. The merged
    // analysis program retains one package and is not declaration authority
    // for the other units in a mixed-package packet.
    for unit in &units {
        emission.add_program(&unit.program);
    }
    let mut external = crate::effective_external_facts_with_stdlib(&facts, None);
    external.source_spliterator_ancestry = original_spliterator_ancestry;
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
    Box::leak(Box::new(PreparedOriginalBatch {
        _original_workspace: root,
        context: built.context,
        units,
    }))
}

/// Keep original methods/expressions by reference and seed the actual callable
/// import scope, solved slots and production fallibility context.
pub(super) fn prepared_batch_method(
    prepared: &'static PreparedOriginalBatch,
    original_owner: &str,
    method_name: &str,
) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
    let batch = &prepared.context;
    let selected_owner = batch.source_symbols.source_type_name(original_owner);
    let mut units = prepared.units.iter().filter(|unit| {
        unit.program
            .types
            .iter()
            .flat_map(type_decl_and_nested_types)
            .any(|ty| ty.name == selected_owner)
    });
    let unit = units.next().expect("actual prepared PRIMARY unit");
    assert!(
        units.next().is_none(),
        "SOURCE owner occurs in more than one original unit"
    );
    // Match translate_parsed_source_with_batch_context: no Java reparse, and
    // current PRIMARY remains separate from global support declarations.
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &unit.program,
        unit.diagnostics.clone(),
        &batch.source_symbols,
        &batch.external_facts,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let program = Box::leak(Box::new(resolved.program));
    assert!(!std::ptr::eq(program, &batch.support_program));
    let owner = program
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
        .find(|ty| ty.name == selected_owner)
        .expect("actual original SOURCE owner");
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if crate::parser::to_snake_case(&method.name) == method_name => {
                Some(method)
            }
            _ => None,
        })
        .expect("actual original method declaration");
    let signature = batch.signatures.required_method_signature(owner, method);
    let index = Box::leak(Box::new(batch.semantic.facts.external_lookup_index()));
    let analysis = Box::leak(Box::new(CallableAnalysis::new(
        &batch.semantic.usage,
        &batch.callable_context.exceptions,
        &batch.callable_context.fallibility,
    )));
    let mut emission = batch.callable_context.source_emission.as_ref().clone();
    emission.add_program(program);
    for local in &emittable_local_capture_types(program, &batch.semantic.facts) {
        emission.add_emitted_local_tree(
            local,
            program.package.as_deref(),
            &batch.callable_context.source_symbols,
        );
    }
    let emission = Box::leak(Box::new(std::sync::Arc::new(emission)));
    let constant_views=Box::leak(Box::new(crate::source_constant_plan::SourceConstantViews::from_prepared(
        batch.callable_context.prepared_original_types(), &[program,&batch.support_program,&batch.summary_program],
    )));
    let ctx = LowerCtx {
        source_constants:Some(constant_views),
        program,
        support_local_type_program: &batch.support_program,
        source_summary_type_program: &batch.summary_program,
        context_sources_are_emitted: batch.context_sources_are_emitted,
        current_type: Some(&owner.name),
        current_method: Some(&method.name),
        current_method_decl: Some(method),
        current_stmt: method
            .body
            .as_ref()
            .and_then(|body| body.statements.first()),
        current_local_shapes: signature.locals(),
        facts: &batch.semantic.facts,
        external_index: index,
        representations: &batch.representations,
        signatures: &batch.signatures,
        source_symbols: &batch.callable_context.source_symbols,
        prepared_original_types: batch.callable_context.prepared_original_types(),
        source_emission: emission,
        source_context_fallback_signature_cache: Box::leak(Box::new(
            SourceContextFallbackSignatureCache::default(),
        )),
        call_graph: &batch.callable_context.call_graph,
        exceptions: &batch.callable_context.exceptions,
        callable_analysis: analysis,
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..tests::lower_test_ctx_with_facts(FactSet::default())
    };
    let mut env = shape_env_for_method(owner, method, signature, &batch.signatures);
    seed_live_native_map_instance_fields(&mut env, owner, ctx.representations);
    seed_imported_static_type_aliases(&mut env, program);
    seed_context_imported_static_type_aliases(&mut env, ctx.support_local_type_program);
    seed_context_imported_static_type_aliases(&mut env, ctx.source_summary_type_program);
    seed_context_static_type_aliases(&mut env, ctx);
    (ctx, env, method)
}

#[test]
fn original_imported_paths_property_batch_reports_exact_invocation_first_gate() {
    let batch = prepared_original_batch(vec![
        (
            "org/apache/commons/cli/Converter.java",
            r#"package org.apache.commons.cli;
import java.nio.file.*;
import java.util.function.Function;
public interface Converter { Function<String,Path> PATH=Paths::get; }
"#,
        ),
        (
            "oracle/P.java",
            r#"package oracle;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.function.*;
import org.apache.commons.cli.*;
public class P { public static Path run(){return Paths.get(System.getProperty("java.io.tmpdir"));} }
"#,
        ),
    ]);
    let (ctx, env, method) = prepared_batch_method(batch, "oracle.P", "run");
    assert_eq!(
        ctx.program.types.len(),
        1,
        "current primary is P's original unit"
    );
    assert!(ctx.support_local_type_program.types.len() > ctx.program.types.len());
    assert!(
        !ctx.program
            .types
            .iter()
            .any(|ty| ty.name.ends_with("Converter"))
    );
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual original return")
    };
    let Expr::Call {
        receiver,
        args,
        resolved,
        ..
    } = expr
    else {
        panic!("actual original call")
    };
    let first = first_factory_refusal(expr, &env, ctx);
    eprintln!(
        "PATHS_BATCH_DIAGNOSTIC first={first}; owner={:?}; receiver={receiver:?}; resolved={resolved:#?}; inferred={:?}; physical={:?}; type_scope_imports={:?}; primary_types={:?}; summary_types={:?}",
        ctx.current_type,
        crate::types::infer_expr_type(&args[0], env.type_env()),
        physical_call_value_shape(&args[0], &env, ctx),
        native_shape_type_scope(ctx).and_then(|scope| scope.imports()),
        ctx.program
            .types
            .iter()
            .map(|ty| &ty.name)
            .collect::<Vec<_>>(),
        ctx.source_summary_type_program
            .types
            .iter()
            .map(|ty| &ty.name)
            .collect::<Vec<_>>()
    );
    assert!(
        native_path::factory_shape(expr, &env, ctx).is_some(),
        "DIAGNOSTIC_FIRST {first}"
    );
    eprintln!(
        "PATHS_BATCH_DIAGNOSTIC NONREPRODUCTION this separately resolved primary in a two-unit original-import/wildcard packet selects; default provider facts are not the full29 receipt"
    );
}

#[test]
fn owned_native_charset_constructor_keeps_result_and_initializer_phase_order() {
    let source = r#"import java.nio.charset.*;
class P {
    static final class Known extends Charset {
        int first = stageOne();
        { stageTwo(); }
        int last = stageThree();
        Known() { super("custom", null); stageFour(); }
        static int stageOne() { return 1; }
        static void stageTwo() {}
        static int stageThree() { return 3; }
        static void stageFour() {}
        public boolean contains(Charset other) { return false; }
        public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
        public CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
    }
    static Known run() { return new Known(); }
}"#;
    let batch = prepared_original_batch(vec![("P.java", source)]);
    let (ctx, _, _) = prepared_batch_method(batch, "P", "run");
    let owner = find_context_type_decl_by_erased_name(ctx, "P").unwrap();
    let known_name = batch.context.source_symbols.source_type_name("P.Known");
    let known = find_context_type_decl_by_erased_name(ctx, known_name).unwrap();
    let constructor = known.members.iter().find_map(|member| match member {
        Member::Constructor(constructor) => Some(constructor), _ => None,
    }).unwrap();
    let key = crate::usage::CallableKey::source_constructor_for_type(known, constructor);
    let effect = batch.context.callable_context.fallibility.callable(&key).unwrap();
    assert!(effect.reasons().contains(
        &crate::exception_plan::FallibilityReason::NativeCharsetConstructorValidationThrow),
        "authenticate the actual constructor effect, not only an unrelated class-init Result");
    assert!(source_constructor_returns_result(known, constructor, ctx));
    let mut file = RustFile::default();
    let mut diagnostics = DiagnosticBag::default();
    lower_type(ctx.program, owner, &mut file, &mut diagnostics, ctx,
        &HashSet::new(), &mut Vec::new());
    let rust = emit::emit_file(&file);
    // Select the real SOURCE implementation before its constructor: shared
    // runtime helpers also define methods named new.
    let known_owner = rust_use_name_for_source_type(known);
    let known_impl = rust.split(&format!("impl {known_owner} {{"))
        .skip(1).find(|implementation| implementation.contains("pub fn new("))
        .expect("emitted actual Known constructor implementation");
    let declaration = known_impl.lines().find(|line| line.contains("pub fn new("))
        .expect("actual Known constructor declaration");
    assert!(declaration.contains(&format!("-> Result<{known_owner}, JavaException>")),
        "checked construction must preserve its solved ABI: {declaration}");
    let constructor_body = known_impl.split("pub fn new(").nth(1).unwrap()
        .split("\n    }\n").next().unwrap();
    assert!(!constructor_body.contains("compile_error!"), "{constructor_body}");
    let mut previous = constructor_body.find("CharsetBaseState::new_result(")
        .expect("checked native base construction precedes instance initialization");
    for stage in ["stage_one(", "stage_two(", "stage_three(", "stage_four("] {
        assert_eq!(constructor_body.matches(stage).count(), 1,
            "initializer must execute exactly once: {constructor_body}");
        let next = constructor_body.find(stage).unwrap();
        assert!(next > previous, "base, field, block, field, body order: {constructor_body}");
        previous = next;
    }
    assert!(constructor_body.contains("return Ok("), "{constructor_body}");
    let source_impl = rust.split(&format!("impl {} {{", rust_use_name_for_source_type(owner)))
        .skip(1).find(|implementation| implementation.contains("fn run("))
        .expect("emitted actual P implementation");
    let run = source_impl.split("fn run(").nth(1).unwrap()
        .split("\n    }\n").next().unwrap();
    assert!(run.contains(&format!("{known_owner}::new()?")),
        "the original caller consumes exactly the declaration's Result ABI: {run}");
    assert!(!run.contains(&format!("{known_owner}::new()??")),
        "constructor completion is propagated once: {run}");
}
