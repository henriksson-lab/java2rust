use super::*;
use crate::facts::{CallableKey,FacadeAbiFact,FacadeSlot,ReceiverAbi,ResultAbi,Staticness,TypePattern};
fn prepared(source:&str,facts:&FactSet)->ResolvedProgram {
    let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
    crate::prepare_program_after_parse(&mut parsed.program,source);
    crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);binders.normalize(&mut parsed.program);
    normalize_native_optional_units(&mut[&mut parsed.program]);
    let owned=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
    resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,facts)
}
fn facts()->FactSet {
    let parsed=crate::external_packs::parse_external_pack_manifest(include_str!("../runtime/java-math/manifests/big-integer.facts"));
    assert!(!parsed.diagnostics().has_errors());
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.extend_from(parsed.into_parts().0);
    // The CLI derives this descriptor from the same real crate API. Pin the
    // selected declared signature, not a fabricated SOURCE invocation receipt.
    facts.facade_abi_facts.push(FacadeAbiFact {
        key:CallableKey::method_with_params("java.math.BigInteger","valueOf",Staticness::Static,vec![TypePattern::exact("long")]),
        rust_path:"java_math_runtime::BigInteger::value_of".into(),receiver:ReceiverAbi::AssociatedFunction,args:vec![FacadeSlot::Owned],
        return_slot:FacadeSlot::Owned,result:ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance:FactProvenance::ExternalLibraryPack,
    });facts
}
#[test]
fn native_schema_widening_big_integer_factory_type_reaches_actual_source_consumer() {
    let facts=facts();
    for literal in ["3","3L","(byte)3","'x'"] {
        let source=format!("import java.math.BigInteger;class P{{static int sink(BigInteger x){{return x.intValue();}}static int run(){{return sink(BigInteger.valueOf({literal}));}}}}");
        let resolved=prepared(&source,&facts);
        assert!(!resolved.diagnostics.has_errors(),"{literal}: {:?}",resolved.diagnostics);
        let mut seen=0;crate::semantic_analysis::walk_program_exprs(&resolved.program,&mut|e|if let Expr::Call{name,resolved:Some(call),..}=e{
            if name=="sink" {assert!(call.invocation_is_consistent());assert!(matches!(&call.arg_coercions[0].actual,JavaType::Named{name,..}if name.ends_with("BigInteger")));seen+=1;}
        });assert_eq!(seen,1);
    }
}
#[test]
fn native_schema_widening_source_shadow_and_explicit_unknown_do_not_gain_model_result() {
    let facts=facts();let parsed=crate::parser::parse_java_source("class BigInteger{}class P{}");let symbols=source_symbols_from_program(&parsed.program);
    let receiver=JavaType::Named{name:"BigInteger".into(),args:vec![]};
    assert!(external_fact_method_return_type_for_call(Some(&receiver),"valueOf",&[JavaType::Primitive(PrimitiveType::Int)],&ResolverExternalFacts::new(&facts),&symbols.symbols).is_none());
    let mut override_facts=facts;let mut effect=override_facts.external_api_effect_facts.iter().find(|e|e.receiver_type.as_deref()==Some("java.math.BigInteger")&&e.method_name=="valueOf").unwrap().clone();effect.provenance=FactProvenance::UserOverride;effect.parameter_patterns=Some(vec![TypePattern::exact("int")]);effect.return_type=None;override_facts.external_api_effect_facts.push(effect);
    let parsed=crate::parser::parse_java_source("class P{}");let symbols=source_symbols_from_program(&parsed.program);let receiver=JavaType::Named{name:"java.math.BigInteger".into(),args:vec![]};
    assert!(matches!(external_fact_method_return_type_for_call(Some(&receiver),"valueOf",&[JavaType::Primitive(PrimitiveType::Int)],&ResolverExternalFacts::new(&override_facts),&symbols.symbols),Some(JavaType::Unknown(_))));
}
