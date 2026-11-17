use super::*;

#[test]
fn selected_static_object_list_store_retains_existing_source_binding_and_alias_before_birth() {
    let parsed=crate::parser::parse_java_source(r#"import java.util.List; import java.util.ArrayList;
        class StoredComparator implements java.util.Comparator<String> {
            public int compare(String left,String right){return left.compareTo(right);}
        }
        class StoreExisting {
            static List<Object> values=new ArrayList<Object>();
            static void run(){StoredComparator value=new StoredComparator();StoredComparator alias=value;values.add(alias);}
        }"#);
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);facts.extend_from(resolved.facts);
    let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&facts,&FactSet::default());
    assert!(semantic.usage.method_entries().any(|(_,body)|body.native_list_source_header_retentions().iter().any(|(_,_,source,_)|source.is_some())),
        "existing binding gets retention, not only new/this birth provenance");
    let mut facts=semantic.facts;
    let mut reps=crate::representation::plan_representations(&resolved.program,&facts);
    let plan=crate::signature::solve_signatures_and_provider_storage(&resolved.program,&mut reps,&semantic.usage,&mut facts,&resolved.program,None).into_parts().0;
    let inventory=plan.native_contract_inventory();
    let providers=inventory.source_protocol_providers.iter().filter(|provider|provider.type_name=="StoredComparator").collect::<Vec<_>>();
    assert!(!providers.is_empty());
    assert!(providers.iter().all(|provider|provider.physical.shared()&&provider.physical.sync()),"{providers:?}");
    assert!(!inventory.list_source_header_retentions.is_empty());
    let report=plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(!report.diagnostics.iter().any(|diagnostic| matches!(diagnostic.code,
        "native_contract_source_provider_domain"|"native_contract_missing_requirement")),"{report:?}");
}
