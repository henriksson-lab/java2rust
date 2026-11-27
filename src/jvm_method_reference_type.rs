//! Current logical reference projection through exact original method binders.
//! Prepared names may change; binder positions and declarations may not.
use super::*;
use crate::original_java_authority::{OriginalJavaTypeSelection as T,VerifiedMethodTypeParameter};
fn contains_variable(graph:&T)->bool{match graph {
    T::TypeVariable{..}=>true,
    T::Declared{arguments,enclosing,..}=>arguments.iter().any(contains_variable)||enclosing.as_deref().is_some_and(contains_variable),
    T::Array(child)=>contains_variable(child),
    T::Wildcard{upper,lower}=>upper.as_deref().is_some_and(contains_variable)||lower.as_deref().is_some_and(contains_variable),
    _=>false,
}}
pub(super) fn descriptor(input:&BodyInput<'_>,graph:&T)->Result<String,Frontier>{
    if let Some(value)=crate::original_java_authority::jvm_graph_descriptor(graph){return Ok(value)}
    match graph {
        T::TypeVariable{..}=>{
            let OriginalExecutableContext::NamedCallable(id)=input.context else{return Err(Frontier::new("jvm_method_type_parameter","erasure has no original named method"))};
            let bindings=input.environment.method_type_parameters(input.unit,id)?;
            let rows=bindings.iter().filter(|b|b.selected()==graph).collect::<Vec<_>>();
            let [row]=rows.as_slice()else{return Err(Frontier::new("jvm_method_type_parameter","erasure has another original method binder"))};Ok(row.descriptor().into())
        },
        T::Array(child)=>Ok(format!("[{}",descriptor(input,child)?)),
        _=>Err(Frontier::new("jvm_method_type_parameter","no independently proved reference erasure")),
    }
}
pub(super) fn project(input:&BodyInput<'_>,graph:&T)->Result<JavaType,Frontier>{
    if !contains_variable(graph){return field_ops::graph_type(graph,input.census)}
    let fail=||Frontier::new("jvm_method_type_parameter","reference type needs its exact original method binder and current prepared position");
    if input.provenance.is_none(){return Err(fail())}
    let OriginalExecutableContext::NamedCallable(id)=input.context else{return Err(fail())};
    let methods=input.owner.members.iter().filter_map(|member|match member {
        Member::Method(method)if id.matches_declaration_span(method.span)=>Some(method),_=>None }).collect::<Vec<_>>();
    let [method]=methods.as_slice()else{return Err(fail())};
    let bindings=input.environment.method_type_parameters(input.unit,id)?;
    if bindings.len()!=method.type_params.len() || bindings.is_empty(){return Err(fail())}
    fn project(graph:&T,bindings:&[VerifiedMethodTypeParameter],names:&[String],census:&MetadataCensus)->Result<JavaType,Frontier>{
        Ok(match graph {
            T::TypeVariable{..}=>{
                let rows=bindings.iter().filter(|b|b.selected()==graph).collect::<Vec<_>>();
                let [binding]=rows.as_slice()else{return Err(Frontier::new("jvm_method_type_parameter","type variable belongs to another original method"))};
                // Independently validate the actual reference carrier. No Object
                // or source-class substitution is inferred from a descriptor.
                field_ops::graph_type(binding.erased(),census)?;
                JavaType::Named{name:names.get(binding.index()).ok_or_else(||Frontier::new("jvm_method_type_parameter","method binder position lost"))?.clone(),args:vec![]}
            },
            T::Declared{binary_name,arguments,..}=>{
                let mut carrier=graph.clone();if let T::Declared{arguments,..}=&mut carrier{arguments.clear()}
                field_ops::graph_type(&carrier,census)?;
                JavaType::Named{name:binary_name.clone(),args:arguments.iter().map(|g|project(g,bindings,names,census)).collect::<Result<_,_>>()?}
            },
            T::Array(child)=>JavaType::Array(Box::new(project(child,bindings,names,census)?)),
            T::Wildcard{upper,lower}=>{
                if upper.is_some()&&lower.is_some(){return Err(Frontier::new("jvm_method_type_parameter","wildcard has two bounds"))}
                JavaType::Wildcard(if let Some(g)=lower{Some(WildcardBound::Super(Box::new(project(g,bindings,names,census)?)))}else if let Some(g)=upper{Some(WildcardBound::Extends(Box::new(project(g,bindings,names,census)?)))}else{None})
            },
            _=>field_ops::graph_type(graph,census)?,
        })
    }
    project(graph,&bindings,&method.type_params,input.census)
}
