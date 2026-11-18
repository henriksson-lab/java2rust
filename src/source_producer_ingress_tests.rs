use super::*;
use crate::java_ir::{Modifier, TypeKind};

const SOURCE: &str = r#"package ingress;
interface Producer<T,E extends Throwable> { T apply(String text) throws E; }
class Wrong implements Producer<Object,RuntimeException> {
    String value = new String("wrong"); int calls;
    public Object apply(String text) { calls++; return value; }
}
class Holder {
    static Wrong wrong = new Wrong();
    static Producer<Object,RuntimeException> callback = wrong;
    static void take(Producer<Object,RuntimeException> value) {}
    static void test() { Producer raw = (Producer) wrong; take(wrong); }
}"#;

fn finalized() -> (Program, FactSet, RepresentationPlan, SignaturePlan) {
    let mut parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,SOURCE)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program,SOURCE).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
    let mut facts=crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation=true;
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&facts);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let program=resolved.program;
    let semantic=crate::semantic_analysis::analyze_program(&program,&facts,&FactSet::default());
    facts=semantic.facts;
    facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&program,&semantic.usage,&facts);
    let aliases=symbols.current_prepared_source_aliases(&program).unwrap();
    let mut reps=crate::representation::plan_representations_with_prepared_source_aliases(&program,&facts,Some(&aliases));
    reps.project_source_hierarchy_carriers_into_facts(&mut facts);
    let signatures=crate::signature::solve_signatures_and_provider_storage(&program,&mut reps,&semantic.usage,&mut facts,&program,None).into_parts().0;
    reps.source_generic_allocations=signatures.source_generic_allocations.clone(); reps.install_hierarchy_products(&program,&signatures);
    (program,facts,reps,signatures)
}
fn shapes(program:&Program, reps:&RepresentationPlan) -> (RustSlotShape,RustSlotShape) {
    let class=program.types.iter().find(|ty|ty.name.ends_with("Wrong")).unwrap();
    let interface=program.types.iter().find(|ty|ty.kind==TypeKind::Interface).unwrap();
    let actual=crate::shape_projection::storage_shape_for_java_type(reps,JavaType::Named{name:class.name.clone(),args:vec![]});
    let target=crate::shape_projection::storage_shape_for_java_type(reps,JavaType::Named{name:interface.name.clone(),args:vec![]});
    (actual,target)
}
#[test]
fn original_wrong_raw_and_ordinary_ingress_select_same_owning_from_without_invocation() {
    let (program,facts,reps,signatures)=finalized(); let (actual,raw)=shapes(&program,&reps);
    let plan=plan_exact_assignment(&actual,&raw,&program,&facts,&reps,&signatures).expect("original raw interface owning From");
    assert!(plan.matches_current(&program,&facts,&reps,&signatures));
    let source=plan.source_declaration(); let interface=plan.interface_declaration();
    let endpoint=crate::representation_lowering::source_producer_from_endpoint(source,interface,&program,&facts,&reps,&signatures).unwrap();
    assert_eq!(plan.source_header(),endpoint.source_header);
    assert_eq!(plan.target_header(),endpoint.target_header);
    let mut ordinary=raw.clone();ordinary.java_ty=plan.actual_interface().clone();ordinary.nominal_java_ty=Some(ordinary.java_ty.clone());
    let ordinary=plan_exact_assignment(&actual,&ordinary,&program,&facts,&reps,&signatures).expect("ordinary actual implemented instantiation");
    assert_eq!(plan.target_header(),ordinary.target_header());
    let emission=plan.emit_from("original_header_once()");
    assert_eq!(emission.matches("original_header_once()").count(),1);
    assert!(!emission.contains("apply")&&!emission.contains("downcast")&&!emission.contains("clone"));
    assert_eq!(plan.source(),&actual);
    assert!(matches!(plan.target().dispatch,DispatchShape::BoxedDynTrait{..}));
}
#[test]
fn erased_physical_equality_does_not_grant_invariant_assignment_or_payload_loans() {
    let (program,facts,reps,signatures)=finalized();let(actual,raw)=shapes(&program,&reps);
    let plan=plan_physical(&actual,&raw,&program,&facts,&reps,&signatures).unwrap();
    let JavaType::Named{name,args}=plan.actual_interface().clone()else{unreachable!()};
    let mut wrong=raw.clone();let mut bad_args=args;bad_args[0]=JavaType::String;
    wrong.java_ty=JavaType::Named{name,args:bad_args};wrong.nominal_java_ty=Some(wrong.java_ty.clone());
    assert!(plan_physical(&actual,&wrong,&program,&facts,&reps,&signatures).is_some(),"erased physical relation alone");
    assert!(plan_exact_assignment(&actual,&wrong,&program,&facts,&reps,&signatures).is_none(),"Object producer is not String producer");
    for ownership in [OwnershipShape::SharedBorrow,OwnershipShape::MutableBorrow] {
        let mut loan=actual.clone();loan.ownership=ownership;
        assert!(plan_physical(&loan,&raw,&program,&facts,&reps,&signatures).is_none());
    }
    let mut foreign=actual.clone();foreign.java_ty=JavaType::Named{name:"foreign.Wrong".into(),args:vec![]};
    assert!(plan_physical(&foreign,&raw,&program,&facts,&reps,&signatures).is_none());
    let mut incompatible_header=actual.clone();incompatible_header.view=ViewShape::DynTraitView;
    assert!(plan_physical(&incompatible_header,&raw,&program,&facts,&reps,&signatures).is_none());
}
#[test]
fn snapshots_reject_changed_class_interface_and_final_signature() {
    let (program,facts,reps,signatures)=finalized();let(actual,raw)=shapes(&program,&reps);
    let plan=plan_physical(&actual,&raw,&program,&facts,&reps,&signatures).unwrap();
    for name in [plan.source_declaration().name.as_str(),plan.interface_declaration().name.as_str()] {
        let mut stale=program.clone();let ty=stale.types.iter_mut().find(|ty|ty.name==name).unwrap();
        ty.modifiers.push(Modifier::Final);
        assert!(!plan.matches_current(&stale,&facts,&reps,&signatures));
    }
    assert!(!plan.matches_current(&program,&facts,&reps,&SignaturePlan::default()));
}
#[test]
fn from_endpoint_rejects_supplied_source_clones_with_changed_implements_or_body() {
    let (program,facts,reps,signatures)=finalized();let(actual,raw)=shapes(&program,&reps);
    let plan=plan_physical(&actual,&raw,&program,&facts,&reps,&signatures).unwrap();
    let original=plan.source_declaration();let interface=plan.interface_declaration();
    assert!(crate::representation_lowering::source_producer_from_endpoint(
        original,interface,&program,&facts,&reps,&signatures).is_some());
    let mut changed_relation=original.clone();changed_relation.implements.clear();
    let mut changed_body=original.clone();
    let method=changed_body.members.iter_mut().find_map(|member|match member{
        Member::Method(method)if method.name=="apply"=>Some(method),_=>None,
    }).unwrap();
    method.body.as_mut().unwrap().statements.clear();
    for changed in [changed_relation,changed_body] {
        assert_eq!(changed.name,original.name);
        assert_eq!(changed.source_names,original.source_names,
            "same original owner identity cannot certify a changed declaration snapshot");
        assert!(crate::representation_lowering::source_producer_from_endpoint(
            &changed,interface,&program,&facts,&reps,&signatures).is_none(),
            "the endpoint must use the complete current source declaration, not its supplied clone");
    }
}
#[test]
fn same_rust_provider_override_and_foreign_source_domain_cannot_supply_from_evidence() {
    let (program,facts,reps,signatures)=finalized();let(actual,raw)=shapes(&program,&reps);
    let plan=plan_physical(&actual,&raw,&program,&facts,&reps,&signatures).unwrap();
    for (owner,rust_type_name) in [(plan.source_declaration().name.clone(),plan.source_header().to_string()),
        (plan.interface_declaration().name.clone(),plan.target_header().to_string())] {
        let mut overridden=facts.clone();
        overridden.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name:owner,rust_type_name,reference_identity_method:None,
            provenance:crate::facts::FactProvenance::UserOverride });
        assert!(plan_physical(&actual,&raw,&program,&overridden,&reps,&signatures).is_none(),"same Rust header spelling does not restore SOURCE authority");
    }
    let mut other_namespace=program.clone();other_namespace.package=Some("foreign".into());
    assert!(plan_physical(&actual,&raw,&other_namespace,&facts,&reps,&signatures).is_none());
    let mut optional=actual.clone();optional.java_ty=crate::types::nullable_java_type(optional.java_ty);
    let optional=plan_physical(&optional,&raw,&program,&facts,&reps,&signatures).unwrap();
    assert!(optional.target().optional_element_type().is_some(),"nullable source preserves actual null shell");
    assert_eq!(optional.source_header(),plan.source_header());
}
