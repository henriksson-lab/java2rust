//! Finite URL(String) constructor authority, separate from reference identity.
use crate::{
    facts::{FactProvenance, FactSet, FacadeSlot, ReceiverAbi, ResultAbi},
    java_ir::{Expr, JavaType},
    types::TypeEnv,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NativeUrlStringConstructor { _private: () }
impl NativeUrlStringConstructor {
    pub(crate) fn physical_owner(self) -> &'static str { "JavaNetURL" }
}
fn owns(name: &str) -> bool { matches!(name,"URL"|"java.net.URL") }
fn builtin(p: FactProvenance) -> bool { p == FactProvenance::BuiltinExternalModel }
fn replaces(p: FactProvenance) -> bool {
    !matches!(p,FactProvenance::BuiltinExternalModel|FactProvenance::ConservativeFallback)
}
fn controls(selected: &str, name: &str, p: FactProvenance) -> bool {
    owns(name) && !(selected=="java.net.URL" && name=="URL" && p==FactProvenance::ParsedSource)
}
fn lexical_owner(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> Option<String> {
    let JavaType::Named {name,args}=crate::types::without_nullable(ty) else {return None};
    if !args.is_empty() {return None;}
    let first=name.split('.').next()?;
    if env.is_type_parameter_name(name)||env.is_type_parameter_name(first)
        ||env.local_type_prefix_blocks(first)
        ||crate::call_plan::java_type_owner_is_parsed_source(name,env,facts) {return None;}
    let scope=env.scoped_type_prefix_bindings();
    if name.contains('.') && scope.is_some_and(|s|s.get(first).is_some()) {return None;}
    let scoped=scope.and_then(|s|s.get(name));
    if scoped.is_some_and(|s|s.is_none()) {return None;}
    let owner=env.static_type_alias(name).or_else(||scoped.flatten()).unwrap_or(name);
    if scoped.is_some_and(|s|s.as_deref()!=Some(owner))
        ||!owns(owner)||crate::call_plan::java_type_owner_is_parsed_source(owner,env,facts) {return None;}
    Some(owner.into())
}
pub(crate) fn current(owner: &str, facts: &FactSet) -> bool {
    let controls=|name:&str,p|controls(owner,name,p);
    if facts.external_library_packs.iter().any(|r|
        r.mode==crate::facts::ExternalLibraryMode::RustCrateMapping
            && (owns(&r.package_prefix)||"java.net.URL".strip_prefix(&r.package_prefix).is_some_and(|s|s.starts_with('.'))))
    {return false;}
    !facts.external_crate_type_mapping_facts.iter().any(|r|controls(&r.type_name,r.provenance)&&!builtin(r.provenance))
        && !facts.hierarchy_overrides.iter().any(|r|controls(&r.type_name,r.provenance)&&!builtin(r.provenance))
        && !facts.type_capability_overrides.iter().any(|r|controls(&r.type_name,r.provenance)&&replaces(r.provenance))
        && !facts.external_original_reference_provider_facts.iter().any(|r|controls(&r.type_name,r.provenance)&&!builtin(r.provenance))
        && !facts.external_api_effect_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(|n|controls(n,r.provenance))&&replaces(r.provenance))
        && !facts.external_api_argument_effect_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(|n|controls(n,r.provenance))&&!builtin(r.provenance))
        && !facts.facade_abi_facts.iter().any(|r|controls(r.key.owner_type(),r.provenance)&&!builtin(r.provenance))
        && !facts.external_rust_return_type_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(|n|controls(n,r.provenance))&&!builtin(r.provenance))
        && !facts.external_rust_result_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(|n|controls(n,r.provenance))&&!builtin(r.provenance))
        && !facts.external_crate_api_mapping_facts.iter().any(|r|controls(&r.receiver_type,r.provenance)&&!builtin(r.provenance))
        && !facts.external_constructor_facts.iter().any(|r|controls(&r.type_name,r.provenance)&&replaces(r.provenance))
        && !facts.external_constructor_argument_effect_facts.iter().any(|r|controls(&r.type_name,r.provenance)&&!builtin(r.provenance))
        && !facts.external_constructor_rust_result_facts.iter().any(|r|controls(&r.type_name,r.provenance)&&!builtin(r.provenance))
        && !facts.external_crate_constructor_mapping_facts.iter().any(|r|controls(&r.type_name,r.provenance)&&!builtin(r.provenance))
}
fn string(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
    let ty = crate::types::without_nullable(ty);
    // Values already have semantic TYPEs: a caller's prefix binder cannot
    // rebind an outer field or another declaration's genuine JDK String.
    if let JavaType::Named {name,..} = ty {
        if env.is_type_parameter_name(name)
            || crate::call_plan::java_type_owner_is_parsed_source(name,&TypeEnv::default(),facts)
        { return false; }
    }
    crate::effective_facts::EffectiveFacts::new(facts).native_jdk_string_owner(ty).is_some()
}
// Resolved constructor owners/formals are declaration descriptors, not names
// written in the caller's lexical scope. A caller binder cannot rebind them.
fn semantic_owner(ty: &JavaType, facts: &FactSet) -> bool {
    let JavaType::Named {name,args}=crate::types::without_nullable(ty) else {return false};
    args.is_empty() && owns(name)
        && !crate::call_plan::java_type_owner_is_parsed_source(name,&TypeEnv::default(),facts)
        && current(name,facts)
}
fn string_descriptor(ty: &JavaType, facts: &FactSet) -> bool {
    crate::effective_facts::EffectiveFacts::new(facts)
        .native_jdk_string_owner(crate::types::without_nullable(ty)).is_some()
}
pub(crate) fn selected(expr: &Expr, env: &TypeEnv, facts: &FactSet) -> Option<NativeUrlStringConstructor> {
    if !crate::call_plan::new_expression_is_plain(expr) {return None;}
    let Expr::New {origin,ty,args,resolved,qualifier:None,infer_type_arguments:false,..}=expr else {return None};
    // Qualification publishes a semantic owner; replay caller lexical checks
    // against immutable original syntax, not that rewritten descriptor. Syntax
    // alone grants nothing: the current semantic owner/backend must also agree.
    let written=origin.original_written_type().unwrap_or(ty);
    let owner=lexical_owner(written,env,facts)?;
    if !semantic_owner(ty,facts) {return None;}
    crate::native_url_original_provider::selected(&owner, facts)?;
    if !current(&owner,facts)||args.len()!=1 {return None;}
    let ctor=facts.external_constructor_facts.iter().rev().find(|r|
        controls(&owner,&r.type_name,r.provenance)
            &&r.provenance!=FactProvenance::ConservativeFallback&&r.arg_types.len()==1)?;
    if !builtin(ctor.provenance)||ctor.arg_types!=[JavaType::String] {return None;}
    let result=facts.external_constructor_rust_result_facts.iter().rev().find(|r|
        controls(&owner,&r.type_name,r.provenance)&&r.arg_count==1)?;
    if !builtin(result.provenance)||!result.returns_result {return None;}
    // This existing method row is a compiled physical-backend witness only;
    // it does not grant a URL parser, hierarchy or original-owner capability.
    let abi=facts.facade_abi_facts.iter().rev().find(|r|
        controls(&owner,r.key.owner_type(),r.provenance)&&r.key.member_name()=="getFile"&&r.key.arity()==0)?;
    if !builtin(abi.provenance)||abi.key.kind()!=crate::facts::CallableKind::Method
        ||!abi.key.params().is_empty()||abi.rust_path!="JavaNetURL::get_file"
        ||abi.receiver!=ReceiverAbi::BorrowedSelf||!abi.args.is_empty()
        ||abi.return_slot!=FacadeSlot::Optional(Box::new(FacadeSlot::Owned))||abi.result!=ResultAbi::Plain
        ||abi.borrow_source.is_some()||abi.borrowed_return_recovery.is_some() {return None;}
    let actual=crate::types::infer_expr_type(&args[0],env);
    if let Some(call)=resolved {
        if !semantic_owner(&call.constructed_type,facts) {return None;}
        if !call.invocation_is_consistent()||!semantic_owner(&JavaType::Named {name:call.declaring_type.clone(),args:vec![]},facts)
            ||call.params.len()!=1||call.params[0].is_varargs||!string_descriptor(&call.params[0].ty,facts) {return None;}
        if !string(&actual,env,facts)&&!matches!(&actual,JavaType::Unknown(n)if n=="null") {return None;}
    } else if !string(&actual,env,facts)&&!matches!(&actual,JavaType::Unknown(n)if n=="null") {return None;}
    Some(NativeUrlStringConstructor {_private:()})
}

/// A selected builtin URL owner cannot fall through to an unchecked nominal
/// `new_*` facade for another overload. This is an implementation boundary,
/// not a replacement-provider or SOURCE constructor restriction.
pub(crate) fn unsupported_overload(expr: &Expr, env: &TypeEnv, facts: &FactSet) -> Option<&'static str> {
    if !crate::call_plan::new_expression_is_plain(expr) { return None; }
    let Expr::New {origin, ty, resolved, qualifier: None, infer_type_arguments: false, ..} = expr else { return None; };
    let owner = lexical_owner(origin.original_written_type().unwrap_or(ty), env, facts)?;
    if !semantic_owner(ty, facts) || !current(&owner, facts) { return None; }
    crate::native_url_original_provider::selected(&owner, facts)?;
    if let Some(call) = resolved {
        if !call.invocation_is_consistent()
            || !semantic_owner(&call.constructed_type, facts)
            || !semantic_owner(&JavaType::Named {name: call.declaring_type.clone(), args: vec![]}, facts)
        { return None; }
    }
    if selected(expr, env, facts).is_some() { return None; }
    Some("native_url_constructor_overload_not_implemented: the selected native URL owner implements URL(String) only; another constructor descriptor requires its own parser/handler/evaluation contract")
}
#[cfg(test)]
#[path="native_url_constructor_tests.rs"]
mod tests;
