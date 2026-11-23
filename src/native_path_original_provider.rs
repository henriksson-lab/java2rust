//! Finite compiled default Unix Path owner. Nominal Path/URI/custom filesystem
//! values still require their own authenticated birth and original operations.
use crate::{effective_facts::EffectiveFacts,
    facts::{FactProvenance, FactSet, FacadeSlot, ReceiverAbi, ResultAbi, Staticness, TypePattern},
    java_ir::JavaType};

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) struct NativePathRecipe { _private: () }

fn builtin(provenance:FactProvenance)->bool {provenance==FactProvenance::BuiltinExternalModel}
fn replaces(provenance:FactProvenance)->bool {
    !matches!(provenance,FactProvenance::BuiltinExternalModel|FactProvenance::ConservativeFallback)
}

pub(crate) fn selected(owner:&str,facts:&FactSet)->Option<NativePathRecipe>{
    if !matches!(owner,"Path"|"java.nio.file.Path") || !facts.java_string_identity_representation {return None;}
    let effective=EffectiveFacts::new(facts);
    effective.native_jdk_string_owner(&JavaType::String)?;
    for owner in ["Path","java.nio.file.Path","Paths","java.nio.file.Paths",
        "FileSystem","java.nio.file.FileSystem","sun.nio.fs.UnixPath",
        "sun.nio.fs.UnixFileSystem","sun.nio.fs.LinuxFileSystem"] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || crate::native_jdk_string::replacement_backend_selected(owner,&effective)
            || facts.hierarchy_overrides.iter().any(|row|
                row.type_name==owner && !builtin(row.provenance))
        {return None;}
        let owns=|candidate:&str|crate::facts::external_type_name_matches(candidate,owner);
        // An override of any operation on this finite compiled provider must
        // select its own receipt. Informational analysis effects are harmless.
        if facts.external_api_effect_facts.iter().any(|row|
                row.receiver_type.as_deref().is_some_and(&owns)&&replaces(row.provenance))
            || facts.external_api_argument_effect_facts.iter().any(|row|
                row.receiver_type.as_deref().is_some_and(&owns)&&replaces(row.provenance))
            || facts.type_capability_overrides.iter().any(|row|owns(&row.type_name)&&replaces(row.provenance))
            || facts.external_original_reference_provider_facts.iter().any(|row|owns(&row.type_name)&&!builtin(row.provenance))
            || facts.facade_abi_facts.iter().any(|row|owns(row.key.owner_type())&&!builtin(row.provenance))
            || facts.external_rust_return_type_facts.iter().any(|row|
                row.receiver_type.as_deref().is_some_and(&owns)&&!builtin(row.provenance))
            || facts.external_rust_result_facts.iter().any(|row|
                row.receiver_type.as_deref().is_some_and(&owns)&&!builtin(row.provenance))
            || facts.external_crate_api_mapping_facts.iter().any(|row|
                owns(&row.receiver_type)&&!builtin(row.provenance))
            || facts.external_constructor_facts.iter().any(|row|owns(&row.type_name)&&replaces(row.provenance))
            || facts.external_constructor_argument_effect_facts.iter().any(|row|owns(&row.type_name)&&!builtin(row.provenance))
            || facts.external_constructor_rust_result_facts.iter().any(|row|owns(&row.type_name)&&!builtin(row.provenance))
            || facts.external_crate_constructor_mapping_facts.iter().any(|row|owns(&row.type_name)&&!builtin(row.provenance))
        {return None;}
    }
    let strings=[JavaType::String,JavaType::Array(Box::new(JavaType::String))];
    let factory=facts.facade_abi_for_external_call("java.nio.file.Paths","get",2,&strings)?;
    if !builtin(factory.provenance) || factory.key.staticness()!=Staticness::Static
        || factory.key.params()!=[TypePattern::exact("String"),TypePattern::exact("String[]")]
        || factory.rust_path!="Path::from_java_strings_result"
        || factory.receiver!=ReceiverAbi::AssociatedFunction
        || factory.args!=vec![FacadeSlot::Optional(Box::new(FacadeSlot::Owned));2]
        || factory.return_slot!=FacadeSlot::Owned || factory.result!=ResultAbi::ResultWrapped
        || factory.borrow_source.is_some() || factory.borrowed_return_recovery.is_some()
    {return None;}
    let text=facts.facade_abi_for_external_call("java.nio.file.Path","toString",0,&[])?;
    if !builtin(text.provenance) || text.key.staticness()!=Staticness::Instance
        || text.rust_path!="Path::to_string" || text.receiver!=ReceiverAbi::BorrowedSelf
        || !text.args.is_empty() || text.return_slot!=FacadeSlot::Owned || text.result!=ResultAbi::Plain
        || text.borrow_source.is_some() || text.borrowed_return_recovery.is_some()
    {return None;}
    Some(NativePathRecipe{_private:()})
}

#[cfg(test)]
#[path="native_path_original_provider_tests.rs"]
mod tests;
