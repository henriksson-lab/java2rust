use super::*;
use crate::facts::{CallableKey,FacadeAbiFact,FacadeSlot,FactProvenance,ReceiverAbi,ResultAbi,TypePattern};
fn text() -> Vec<Expr> { vec![Expr::Literal(crate::java_ir::Literal::String("42".into()))] }
fn selected(owner:&str, args:&[Expr], env:&TypeEnv, facts:&FactSet)->Option<NativeBoxedNumericTextFactory> {
    selected_native_boxed_numeric_text_factory(&Expr::Var(owner.into(), Default::default()),"valueOf",args,None,env,facts,None)
}
#[test]
fn exact_default_numeric_text_factories_preserve_owner_and_signature() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();let env=TypeEnv::new();
    for (owner,primitive) in [("Byte",PrimitiveType::Byte),("Short",PrimitiveType::Short),
        ("Integer",PrimitiveType::Int),("Long",PrimitiveType::Long),
        ("Float",PrimitiveType::Float),("Double",PrimitiveType::Double)] {
        for owner in [owner.to_string(),format!("java.lang.{owner}")] {
            assert_eq!(selected(&owner,&text(),&env,&facts).unwrap().primitive(),primitive);
        }
    }
    assert!(selected("Integer",&[Expr::Literal(crate::java_ir::Literal::Null)],&env,&facts).is_some());
    let radix=vec![text().remove(0),Expr::Literal(crate::java_ir::Literal::Int(16))];
    assert!(selected("Integer",&radix,&env,&facts).is_some());
    assert!(selected("Double",&radix,&env,&facts).is_none());
    assert!(selected_native_boxed_numeric_text_factory(&Expr::Var("Integer".into(), Default::default()),"decode",
        &[Expr::Literal(crate::java_ir::Literal::Int(7))],None,&env,&facts,None).is_none());
}
#[test]
fn numeric_text_factory_does_not_borrow_foreign_value_or_binder_namespace() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    assert!(selected("foreign.Long",&text(),&TypeEnv::new(),&facts).is_none());
    assert!(plan_native_java_static_owner_call_with_facts("foreign.Long","valueOf",Some(&text()),&TypeEnv::new(),&facts).is_none());
    let mut bound=TypeEnv::new();bound.insert_type_param_bound("Long",JavaType::Named{name:"Object".into(),args:vec![]});
    assert!(selected("Long",&text(),&bound,&facts).is_none());
    assert!(plan_native_java_static_owner_call_with_facts("Long","valueOf",Some(&text()),&bound,&facts).is_none());
    assert!(selected("java.lang.Long",&text(),&bound,&facts).is_some());
    let mut value=TypeEnv::new();value.insert_local("Long",JavaType::Named{name:"java.lang.Long".into(),args:vec![]});
    assert!(selected("Long",&text(),&value,&facts).is_none());
    let mut imported=TypeEnv::new();imported.insert_static_type_alias("Long","foreign.Long");
    assert!(selected("Long",&text(),&imported,&facts).is_none());
}
#[test]
fn typed_factory_provider_veto_preserves_unrelated_overload_and_ordinary_dispatch() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();let env=TypeEnv::new();
    for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
        for (parameter,allowed) in [("int",true),("java.lang.String",false)] {
            let mut changed=facts.clone();changed.facade_abi_facts.push(FacadeAbiFact{
                key:CallableKey::method_with_params("java.lang.Integer","valueOf",crate::facts::Staticness::Static,
                    vec![TypePattern::exact(parameter)]),rust_path:"ForeignInteger::selected_value".into(),
                receiver:ReceiverAbi::AssociatedFunction,args:vec![FacadeSlot::Owned],return_slot:FacadeSlot::Owned,
                result:ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance,
            });
            assert_eq!(selected("Integer",&text(),&env,&changed).is_some(),allowed);
            assert_eq!(plan_native_java_static_owner_call_with_facts("Integer","valueOf",Some(&text()),&env,&changed).is_some(),allowed);
        }
    }
}
