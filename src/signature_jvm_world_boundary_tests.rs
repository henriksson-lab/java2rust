//! Physical-world selection precedes Native provider storage contracts.
use super::*;
use crate::{
    execution_world::{ExecutionWorld, WorldPlan},
    slot_shape::DispatchShape,
};

#[test]
fn jvm_provider_solver_does_not_resurrect_real_source_throwable_native_inventory() {
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let source = "import java.util.Map; import java.util.HashMap; interface Face<T,E extends Throwable>{} class Fault extends Exception {} class Host {private final Map<Class<?>,Face<?,? extends Throwable>> values=new HashMap<>(); public Map<Class<?>,Face<?,? extends Throwable>> raw(){return values;}}";
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let world =
        WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&parsed.program, source)]).unwrap();
    let root = std::env::temp_dir().join(format!(
        "signature-jvm-world-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("Host.java");
    std::fs::write(&path, source).unwrap();
    let original = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        source_files: vec![path.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: root.join("analysis"),
    })
    .unwrap();
    let original = std::sync::Arc::new(original);
    let context = original
        .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let receipt =
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, source)],
            Some(OriginalTypeContextBinding {
                context: &context,
                units: &identities,
            }),
        )
        .unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = receipt
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(
        prepared.namespace(),
        prepared.clone(),
    )
    .unwrap();
    let external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        prepared.namespace(),
        crate::diagnostics::DiagnosticBag::new(),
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
    semantic.facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
        &resolved.program,
        &semantic.usage,
        &resolved.facts,
    );
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&resolved.program);
    let proofs = crate::source_throwable_authority::plan(
        &resolved.program,
        Some(&prepared),
        Some(&emission),
        &semantic.facts,
    );
    assert_eq!(
        proofs.len(),
        1,
        "genuine original Fault ancestry must be present, otherwise this test would not detect resurrection"
    );
    let base = crate::representation::plan_representations_with_prepared_source_aliases(
        &resolved.program,
        &semantic.facts,
        symbols
            .current_prepared_source_aliases(&resolved.program)
            .as_ref(),
    );
    let native_facts = semantic.facts.clone();
    let mut native_reps = base.clone();
    let mut native_facts = native_facts;
    let native = solve_signatures_and_provider_storage_with_original_types(
        &resolved.program,
        &mut native_reps,
        &semantic.usage,
        &mut native_facts,
        &resolved.program,
        &Program::default(),
        &emission,
        None,
        Some(&prepared),
    );
    assert_eq!(native.plan.execution_world(), ExecutionWorld::Native);
    assert_eq!(
        native
            .plan
            .native_contract_inventory()
            .source_throwable_owners,
        proofs
    );
    let original_storage = semantic.facts.storage_strategies.clone();
    let mut reps = base.with_world_plan(world);
    let solved = solve_signatures_and_provider_storage_with_original_types(
        &resolved.program,
        &mut reps,
        &semantic.usage,
        &mut semantic.facts,
        &resolved.program,
        &Program::default(),
        &emission,
        None,
        Some(&prepared),
    );
    assert_eq!(solved.plan.execution_world(), ExecutionWorld::Jvm);
    assert_eq!(
        solved.plan.native_contract_inventory(),
        &crate::plan_contracts::NativeContractInventory::default()
    );
    assert!(solved.plan.native_contract_report.is_none());
    assert!(
        !solved
            .plan
            .diagnostics()
            .iter()
            .any(|d| d.code.starts_with("native_contract_")),
        "{:?}",
        solved.plan.diagnostics()
    );
    let host = resolved
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Host")
        .unwrap();
    let fields = solved
        .plan
        .fields
        .iter()
        .filter(|(key, _)| key.owner.as_str() == host.name)
        .map(|(_, shape)| shape)
        .collect::<Vec<_>>();
    assert_eq!(fields.len(), 1);
    for shape in fields {
        assert_eq!(shape.dispatch, DispatchShape::JvmReference);
        assert_eq!(shape.native_allocation, Default::default());
        assert!(shape.nested_native_allocations.is_empty());
    }
    assert_eq!(
        semantic.facts.storage_strategies, original_storage,
        "JVM provider boundary must not mutate Native storage requirements"
    );
    original.validate_unchanged().unwrap();
}
#[test]
fn native_default_provider_entry_keeps_native_contract_validation() {
    let parsed = crate::parser::parse_java_source(
        "import java.util.Map; import java.util.HashMap; interface Face {} class Host {Map<Class<?>,Face> values=new HashMap<>(); Map<Class<?>,Face> raw(){return values;}}",
    );
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program,
        &resolved.facts,
        &FactSet::default(),
    );
    let mut facts = semantic.facts.clone();
    let mut reps = crate::representation::plan_representations(&resolved.program, &facts);
    let solved = solve_signatures_and_provider_storage(
        &resolved.program,
        &mut reps,
        &semantic.usage,
        &mut facts,
        &resolved.program,
        None,
    );
    assert_eq!(solved.plan.execution_world(), ExecutionWorld::Native);
    assert!(
        solved.plan.native_contract_report.is_some(),
        "Native must still execute the physical contract checker"
    );
}
