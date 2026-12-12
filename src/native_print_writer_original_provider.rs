//! Finite native owning PrintWriter ABI. Java Writer inheritance alone grants
//! neither this receipt nor an adapter for SOURCE virtual Writer operations.
use crate::{
    facts::{FactSet,FactProvenance,FacadeSlot,ReceiverAbi,ResultAbi,Staticness},
    java_ir::{Expr,JavaType,PrimitiveType,ResolvedConstructor},types::TypeEnv};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct NativePrintWriterRecipe {_private:()}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum NativePrintWriterConstructorKind {Writer,OutputStream}
fn builtin(p:FactProvenance)->bool {p==FactProvenance::BuiltinExternalModel}
fn replaces(p:FactProvenance)->bool {
    !matches!(p,FactProvenance::BuiltinExternalModel|FactProvenance::ConservativeFallback)
}
// Provider authority is namespace exact. General external-fact lookup permits
// nested leaf aliases (Base64.OutputStream -> OutputStream), which are useful
// for call discovery but cannot replace this compiled java.io owner.
fn family(owner:&str)->Option<(&'static str,&'static str)>{
    match owner {
        "PrintWriter"|"java.io.PrintWriter"=>Some(("PrintWriter","java.io.PrintWriter")),
        "Writer"|"java.io.Writer"=>Some(("Writer","java.io.Writer")),
        "StringWriter"|"java.io.StringWriter"=>Some(("StringWriter","java.io.StringWriter")),
        "OutputStreamWriter"|"java.io.OutputStreamWriter"=>Some(("OutputStreamWriter","java.io.OutputStreamWriter")),
        "BufferedWriter"|"java.io.BufferedWriter"=>Some(("BufferedWriter","java.io.BufferedWriter")),
        "OutputStream"|"java.io.OutputStream"=>Some(("OutputStream","java.io.OutputStream")),
        "InputStream"|"java.io.InputStream"=>Some(("InputStream","java.io.InputStream")),
        "FilterInputStream"|"java.io.FilterInputStream"=>Some(("FilterInputStream","java.io.FilterInputStream")),
        "FilterOutputStream"|"java.io.FilterOutputStream"=>Some(("FilterOutputStream","java.io.FilterOutputStream")),
        "GZIPOutputStream"|"java.util.zip.GZIPOutputStream"=>Some(("GZIPOutputStream","java.util.zip.GZIPOutputStream")),
        "DeflaterOutputStream"|"java.util.zip.DeflaterOutputStream"=>Some(("DeflaterOutputStream","java.util.zip.DeflaterOutputStream")),
        "Deflater"|"java.util.zip.Deflater"=>Some(("Deflater","java.util.zip.Deflater")),
        "CRC32"|"java.util.zip.CRC32"=>Some(("CRC32","java.util.zip.CRC32")),
        "PrintStream"|"java.io.PrintStream"=>Some(("PrintStream","java.io.PrintStream")),
        "ByteArrayOutputStream"|"java.io.ByteArrayOutputStream"=>Some(("ByteArrayOutputStream","java.io.ByteArrayOutputStream")),
        "FileOutputStream"|"java.io.FileOutputStream"=>Some(("FileOutputStream","java.io.FileOutputStream")),
        "Object"|"java.lang.Object"=>Some(("Object","java.lang.Object")),
        "String"|"java.lang.String"=>Some(("String","java.lang.String")),
        "StringBuilder"|"java.lang.StringBuilder"=>Some(("StringBuilder","java.lang.StringBuilder")),
        "StringBuffer"|"java.lang.StringBuffer"=>Some(("StringBuffer","java.lang.StringBuffer")),_=>None,
    }
}
pub(crate) fn current(owner:&str,facts:&FactSet)->bool {
    let Some((short,full))=family(owner) else{return false;};
    let owns=|name:&str|name==short||name==full;
    // Replay the backend/fallback veto with the same exact namespace as the
    // remaining member axes. Generic EffectiveFacts lookups use leaf aliases.
    if facts.external_crate_type_mapping_facts.iter().any(|r|owns(&r.type_name)&&!builtin(r.provenance))
        || facts.external_library_packs.iter().any(|r|
            r.mode==crate::facts::ExternalLibraryMode::RustCrateMapping
                && (owns(&r.package_prefix)||full.strip_prefix(r.package_prefix.as_str()).is_some_and(|suffix|suffix.starts_with('.'))))
    {return false;}
    !facts.hierarchy_overrides.iter().any(|r|owns(&r.type_name)&&!builtin(r.provenance))
        && !facts.type_capability_overrides.iter().any(|r|owns(&r.type_name)&&replaces(r.provenance))
        && !facts.external_original_reference_provider_facts.iter().any(|r|owns(&r.type_name)&&!builtin(r.provenance))
        && !facts.external_api_effect_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(&owns)&&replaces(r.provenance))
        && !facts.external_api_argument_effect_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(&owns)&&replaces(r.provenance))
        && !facts.facade_abi_facts.iter().any(|r|owns(r.key.owner_type())&&!builtin(r.provenance))
        && !facts.external_rust_return_type_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(&owns)&&!builtin(r.provenance))
        && !facts.external_rust_result_facts.iter().any(|r|r.receiver_type.as_deref().is_some_and(&owns)&&!builtin(r.provenance))
        && !facts.external_crate_api_mapping_facts.iter().any(|r|owns(&r.receiver_type)&&!builtin(r.provenance))
        && !facts.external_constructor_facts.iter().any(|r|owns(&r.type_name)&&replaces(r.provenance))
        && !facts.external_constructor_argument_effect_facts.iter().any(|r|owns(&r.type_name)&&!builtin(r.provenance))
        && !facts.external_constructor_rust_result_facts.iter().any(|r|owns(&r.type_name)&&!builtin(r.provenance))
        && !facts.external_crate_constructor_mapping_facts.iter().any(|r|owns(&r.type_name)&&!builtin(r.provenance))
}

pub(crate) fn selected(owner:&str,facts:&FactSet)->Option<NativePrintWriterRecipe>{
    if !matches!(owner,"PrintWriter"|"java.io.PrintWriter") {return None;}
    if !current("java.lang.String",facts){return None;}
    for owner in ["PrintWriter","java.io.PrintWriter","Writer","java.io.Writer",
        "OutputStream","java.io.OutputStream","PrintStream","java.io.PrintStream",
        "Object","java.lang.Object"] {
        if !current(owner,facts) {return None;}
    }
    for arity in [1,2] {
        let row=facts.external_constructor_rust_result_facts.iter().rev().find(|row|
            matches!(row.type_name.as_str(),"PrintWriter"|"java.io.PrintWriter")&&row.arg_count==arity)?;
        if !builtin(row.provenance)||!row.returns_result {return None;}
    }
    for (java,rust) in [("flush","flush_result"),("close","close_result"),("checkError","check_error_result")] {
        let row=facts.facade_abi_facts.iter().rev().find(|row|
            matches!(row.key.owner_type(),"PrintWriter"|"java.io.PrintWriter")
                &&row.key.member_name()==java&&row.key.arity()==0)?;
        if !builtin(row.provenance)||row.key.kind()!=crate::facts::CallableKind::Method
            ||!row.key.params().is_empty()||row.key.staticness()!=Staticness::Instance
            ||row.rust_path!=format!("JavaIoPrintWriter::{rust}")
            ||row.receiver!=ReceiverAbi::BorrowedSelf||!row.args.is_empty()
            ||row.return_slot!=FacadeSlot::Owned||row.result!=ResultAbi::ResultWrapped
            ||row.borrow_source.is_some()||row.borrowed_return_recovery.is_some() {return None;}
    }
    Some(NativePrintWriterRecipe{_private:()})
}

fn lexical_owner(ty:&JavaType,env:&TypeEnv,facts:&FactSet)->Option<String>{
    let JavaType::Named{name,args}=crate::types::without_nullable(ty) else{return None;};
    if !args.is_empty(){return None;}
    let first=name.split('.').next()?;
    if env.is_type_parameter_name(name)||env.is_type_parameter_name(first)
        ||env.local_type_prefix_blocks(first)
        ||crate::call_plan::java_type_owner_is_parsed_source(name,env,facts) {return None;}
    let scope=env.scoped_type_prefix_bindings();
    if name.contains('.')&&scope.is_some_and(|s|s.get(first).is_some()) {return None;}
    let scoped=scope.and_then(|s|s.get(name));
    if scoped.is_some_and(|s|s.is_none()){return None;}
    let owner=env.static_type_alias(name).or_else(||scoped.flatten()).unwrap_or(name);
    if crate::call_plan::java_type_owner_is_parsed_source(owner,env,facts)||!current(owner,facts){return None;}
    Some(owner.into())
}

/// Logical native transport inventory only. The lowering caller must still
/// prove that the expression's actual Rust slot owns/loans this physical header.
pub(crate) fn native_transport_kind(ty:&JavaType,env:&TypeEnv,facts:&FactSet)->Option<NativePrintWriterConstructorKind>{
    use NativePrintWriterConstructorKind::*;
    let owner=lexical_owner(ty,env,facts)?;
    match owner.as_str() {
        "PrintWriter"|"java.io.PrintWriter"=>{selected(&owner,facts)?;Some(Writer)},
        "Writer"|"java.io.Writer"|"StringWriter"|"java.io.StringWriter"
        |"OutputStreamWriter"|"java.io.OutputStreamWriter"|"BufferedWriter"|"java.io.BufferedWriter"=>Some(Writer),
        "OutputStream"|"java.io.OutputStream"|"PrintStream"|"java.io.PrintStream"
        |"ByteArrayOutputStream"|"java.io.ByteArrayOutputStream"|"FileOutputStream"|"java.io.FileOutputStream"=>Some(OutputStream),
        _=>None,
    }
}

pub(crate) fn selected_constructor(ty:&JavaType,resolved:Option<&ResolvedConstructor>,arguments:&[Expr],
    env:&TypeEnv,facts:&FactSet)->Option<NativePrintWriterConstructorKind>{
    let owner=lexical_owner(ty,env,facts)?;selected(&owner,facts)?;
    if !matches!(arguments.len(),1|2){return None;}
    if arguments.len()==2&&crate::types::infer_expr_type(&arguments[1],env)!=JavaType::Primitive(PrimitiveType::Boolean){return None;}
    let actual=native_transport_kind(&crate::types::infer_expr_type(&arguments[0],env),env,facts)?;
    if let Some(call)=resolved {
        let constructed=lexical_owner(&call.constructed_type,env,facts)?;selected(&constructed,facts)?;
        if !call.invocation_is_consistent()||!matches!(call.declaring_type.as_str(),"PrintWriter"|"java.io.PrintWriter")
            ||crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,env,facts)
            ||call.params.len()!=arguments.len()||call.params.iter().any(|p|p.is_varargs){return None;}
        let formal=lexical_owner(&call.params[0].ty,env,facts)?;
        let kind=match formal.as_str(){"Writer"|"java.io.Writer"=>NativePrintWriterConstructorKind::Writer,
            "OutputStream"|"java.io.OutputStream"=>NativePrintWriterConstructorKind::OutputStream,_=>return None};
        if kind!=actual||(arguments.len()==2&&call.params[1].ty!=JavaType::Primitive(PrimitiveType::Boolean)){return None;}
    }
    Some(actual)
}

#[cfg(test)]
#[path="native_print_writer_original_provider_tests.rs"]
mod tests;
