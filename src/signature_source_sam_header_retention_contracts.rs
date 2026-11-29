use super::*;

const SOURCE: &str = r#"
import java.util.function.Function;
import java.util.function.UnaryOperator;
interface Rank extends UnaryOperator<double[]> { double[] apply(double[] values); }
class Actor implements Rank {
 int calls; double[] last;
 public double[] apply(double[] values) { calls++; last=values; values[0]+=calls; return values; }
}
class Probe {
 static Function<double[],double[]> GLOBAL;
 static void run() {
  Rank ranking=new Actor();
  UnaryOperator<double[]> unary=ranking;
  Function<double[],double[]> function=ranking;
  GLOBAL=function;
  double[] values={1};
  function.apply(values); ranking.apply(values); unary.apply(values);
 }
}
"#;

fn context(
    source: &str,
) -> (
    &'static Program,
    &'static FactSet,
    &'static RepresentationPlan,
    &'static SignaturePlan,
) {
    let (program, _, facts, representations, signatures, _) =
        crate::lower::publication_test_context(vec![("Probe.java", source)], "Probe", "run");
    (program, facts, representations, signatures)
}

#[test]
fn source_sam_alias_root_retains_local_and_synchronized_owning_source_headers() {
    let local = SOURCE
        .replace("static Function<double[],double[]> GLOBAL;", "")
        .replace("GLOBAL=function;", "");
    for (source, sync) in [(local.as_str(), false), (SOURCE, true)] {
        let (_, facts, representations, signatures) = context(source);
        let report = signatures
            .resolved_native_contracts(facts)
            .with_representations(representations)
            .check();
        assert!(report.diagnostics.is_empty(), "{report:?}");
        let headers = &signatures.native_contracts.source_sam_header_domains;
        let header = headers
            .iter()
            .find(|header| {
                matches!(&header.slot.node,
            SignatureDependencyNode::MethodLocal { name, .. } if name == "ranking")
            })
            .expect("actual SOURCE alias root");
        assert!(header.interface && header.providers == ["Actor"]);
        assert_eq!(header.carrier_sync, sync);
        assert_eq!(
            facts
                .storage_strategies
                .source_callback_requires_sync("Rank"),
            sync
        );
        let provider = signatures
            .native_contracts
            .source_protocol_providers
            .iter()
            .find(|provider| provider.slot == header.slot && provider.type_name == "Actor")
            .unwrap();
        assert!(provider.physical.shared());
        assert_eq!(provider.physical.sync(), sync);
        assert!(
            signatures
                .native_contracts
                .requirements
                .iter()
                .any(|required| required.slot == header.slot
                    && required.placement.shared()
                    && required.placement.sync() == sync)
        );
        if sync {
            let field = signatures
                .field_shape("Actor", "last")
                .expect("actual retained instance array");
            assert!(
                field.native_allocation.shared() && field.native_allocation.sync(),
                "{field:?}"
            );
        }
    }
}

#[test]
fn source_sam_root_requires_every_provider_and_actual_source_trait_capability() {
    let (_, facts, representations, signatures) = context(SOURCE);
    for missing_evidence in 0..3 {
        let mut changed = signatures.clone();
        if missing_evidence == 0 {
            for header in &mut changed.native_contracts.source_sam_header_domains {
                header.carrier_sync = false;
            }
        } else if missing_evidence == 1 {
            changed.native_contracts.source_protocol_providers.clear();
        } else {
            for header in &mut changed.native_contracts.source_sam_header_domains {
                header.provider_selections.clear();
            }
        }
        let report = changed
            .resolved_native_contracts(facts)
            .with_representations(representations)
            .check();
        assert!(
            !report.diagnostics.is_empty(),
            "missing physical evidence cannot discharge root retention"
        );
    }
    let mut replaced = facts.clone();
    replaced
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "Actor".into(),
            rust_type_name: "Actor".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let report = signatures
        .resolved_native_contracts(&replaced)
        .with_representations(representations)
        .check();
    assert!(
        report
            .diagnostics
            .iter()
            .any(|row| row.code == "native_contract_source_sam_carrier"),
        "{report:?}"
    );
}

#[test]
fn original_source_composition_capture_root_has_complete_source_provider_domain() {
    let source =
        include_str!("../tests/fixtures/native_callback_inputs/NativeSourceSamViewProbe.java");
    let (program, _, facts, representations, signatures, _) =
        crate::lower::publication_test_context(
            vec![("NativeSourceSamViewProbe.java", source)],
            "NativeSourceSamViewProbe",
            "run",
        );
    let report = signatures
        .resolved_native_contracts(facts)
        .with_representations(representations)
        .check();
    assert!(report.diagnostics.is_empty(), "{report:?}");
    assert!(signatures.native_contracts.source_sam_header_domains.iter().any(|header|
        matches!(&header.slot.node,SignatureDependencyNode::MethodLocal{name,..}if name=="ranking")
            &&header.carrier_sync&&!header.providers.is_empty()));
    let owner = program
        .types
        .iter()
        .find(|owner| owner.name == "NativeSourceSamViewProbe")
        .unwrap();
    assert!(
        owner
            .source_names
            .as_ref()
            .unwrap()
            .original_declaration
            .is_some()
    );
}
