use super::*;
use crate::java_ir::{Expr, JavaType, PrimitiveType};
use crate::types::TypeEnv;

#[test]
fn runtime_reader_facades_require_exact_native_owner_in_registry_and_call_plan() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let index = ExternalFactLookupIndex::new(&facts);
    for owner in ["StringReader", "java.io.StringReader", "foreign.StringReader", "source.StringReader"] {
        let native = matches!(owner, "StringReader" | "java.io.StringReader");
        let mut env = TypeEnv::new();
        env.insert_local("reader", JavaType::Named { name: owner.into(), args: vec![] });
        for (method, args) in [("read",vec![]), ("reset",vec![]), ("mark",vec![crate::parser::parse_expr("3")])] {
            let types = args.iter().map(|_|JavaType::Primitive(PrimitiveType::Int)).collect::<Vec<_>>();
            let key = CallableKey::method(owner, method, Staticness::Unknown, args.len());
            assert_eq!(facts.facade_abi_for_call(&key,&types).is_some(),native,"{owner}.{method}");
            assert_eq!(crate::call_plan::facade_abi_for_receiver_call(&Expr::Var("reader".into(), Default::default()),method,&args,&facts,&index,&env).is_some(),native,"actual selected receiver {owner}.{method}");
        }
    }
}

#[test]
fn exact_foreign_provider_keeps_its_own_reader_contract() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    let key = CallableKey::method("foreign.StringReader","read",Staticness::Unknown,0);
    let provider = FacadeAbiFact {
        key:key.clone(),rust_path:"foreign_reader::read".into(),receiver:ReceiverAbi::BorrowedSelf,
        args:vec![],return_slot:FacadeSlot::Owned,result:ResultAbi::Plain,borrow_source:None,
        borrowed_return_recovery:None,provenance:FactProvenance::UserOverride,
    };
    facts.facade_abi_facts.push(provider);
    assert_eq!(facts.facade_abi_for_call(&key,&[]).unwrap().rust_path,"foreign_reader::read");
    let index = ExternalFactLookupIndex::new(&facts);
    let mut env=TypeEnv::new();env.insert_local("reader",JavaType::Named{name:"foreign.StringReader".into(),args:vec![]});
    let selected=crate::call_plan::facade_abi_for_receiver_call(&Expr::Var("reader".into(), Default::default()),"read",&[],&facts,&index,&env).unwrap();
    assert_eq!(selected.rust_path,"foreign_reader::read");
    assert_eq!(selected.result,ResultAbi::Plain);
}

#[test]
fn source_reader_veto_and_other_legacy_facade_aliases_are_preserved() {
    let parsed=crate::parser::parse_java_source("class StringReader { int read(){return 7;} }");
    let mut facts=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).facts;
    facts.facade_abi_facts.extend(crate::stdlib::rust_stdlib_signature_facts().facade_abi_facts);
    assert!(facts.facade_abi_for_call(&CallableKey::method("StringReader","read",Staticness::Unknown,0),&[]).is_none());
    let mut legacy=FactSet::default();
    legacy.facade_abi_facts.push(FacadeAbiFact {
        key:CallableKey::method("legacy.Widget","inspect",Staticness::Unknown,0),rust_path:"legacy_widget::inspect".into(),
        receiver:ReceiverAbi::BorrowedSelf,args:vec![],return_slot:FacadeSlot::Owned,result:ResultAbi::Plain,
        borrow_source:None,borrowed_return_recovery:None,provenance:FactProvenance::BuiltinExternalModel,
    });
    assert_eq!(legacy.facade_abi_for_call(&CallableKey::method("imported.Widget","inspect",Staticness::Unknown,0),&[]).unwrap().rust_path,"legacy_widget::inspect","this change does not redesign legacy aliases");
}
