use super::*;
use crate::facts::{CallableKey,ExternalCrateTypeMappingFact,HierarchyOverride,HierarchyStrategy};

fn facts()->FactSet {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation=true;facts
}

#[test]
fn native_path_receipt_requires_both_exact_current_compiled_operations(){
    let current=facts();
    for owner in ["Path","java.nio.file.Path"] {assert!(selected(owner,&current).is_some(),"{owner}");}
    for owner in ["Paths","java.nio.file.Paths","q.Path","sun.nio.fs.UnixPath",
        "java.net.URI","java.nio.file.FileSystem"] {assert!(selected(owner,&current).is_none(),"{owner}");}
    assert!(selected("Path",&FactSet::default()).is_none());
    let mut scalar=current.clone();scalar.java_string_identity_representation=false;
    assert!(selected("Path",&scalar).is_none());
    for (owner,method,arity) in [("java.nio.file.Paths","get",2),("java.nio.file.Path","toString",0)] {
        for axis in 0..8 {
            let mut changed=current.clone();
            let arguments=if arity==2 {vec![JavaType::String,JavaType::Array(Box::new(JavaType::String))]} else {vec![]};
            let mut row=changed.facade_abi_for_external_call(owner,method,arity,&arguments).expect("root builtin ABI").clone();
            changed.facade_abi_facts.retain(|candidate|candidate.key!=row.key);
            match axis {
                0=>row.rust_path="Other::operation".into(),
                1=>row.receiver=ReceiverAbi::OwnedSelf,
                2=>row.return_slot=FacadeSlot::Borrowed,
                3=>row.result=ResultAbi::OptionWrapped,
                4=>row.args=vec![FacadeSlot::Owned],
                5=>row.provenance=FactProvenance::UserOverride,
                6=>row.key=CallableKey::method(owner,method,Staticness::Unknown,arity),
                _=>row.borrow_source=Some(crate::facts::BorrowSource::Receiver),
            }
            changed.facade_abi_facts.push(row);
            assert!(selected("Path",&changed).is_none(),"{owner}.{method} axis {axis}");
        }
    }
}

#[test]
fn native_path_receipt_rejects_provider_and_member_overrides_across_current_namespaces(){
    let current=facts();
    assert!(selected("Path",&current).is_some());
    for owner in ["Path","java.nio.file.Path","Paths","java.nio.file.Paths",
        "FileSystem","java.nio.file.FileSystem","sun.nio.fs.UnixPath",
        "sun.nio.fs.UnixFileSystem","sun.nio.fs.LinuxFileSystem"] {
        let mut mapped=current.clone();mapped.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
            type_name:owner.into(),rust_type_name:"OtherProvider".into(),reference_identity_method:None,
            provenance:FactProvenance::UserOverride,
        });
        assert!(selected("Path",&mapped).is_none(),"mapped {owner}");
        let mut hierarchy=current.clone();hierarchy.hierarchy_overrides.push(HierarchyOverride {
            type_name:owner.into(),strategy:HierarchyStrategy::ErasedObject,provenance:FactProvenance::UserOverride,
        });
        assert!(selected("Path",&hierarchy).is_none(),"hierarchy {owner}");
        let mut member=current.clone();member.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
            receiver_type:Some(owner.into()),method_name:"getFileSystem".into(),arg_count:Some(0),returns_result:true,
            provenance:FactProvenance::UserOverride,
        });
        assert!(selected("Path",&member).is_none(),"member {owner}");
    }
    let mut informational=current.clone();
    let mut effect=informational.external_api_effect_for_call(Some("java.nio.file.Path"),"toString",&[])
        .expect("root native Path declaration").clone();
    effect.provenance=FactProvenance::ConservativeFallback;
    informational.external_api_effect_facts.push(effect);
    assert!(selected("Path",&informational).is_some(),"analysis metadata does not replace compiled ABI");
}
