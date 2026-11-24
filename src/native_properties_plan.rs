//! Closed logical operation schema for the selected native Properties backend.
//! This selects no physical allocation domain and creates no generic Map owner.
use crate::{facts::{FactProvenance, FactSet}, java_ir::{CallKind, Expr, JavaType, PrimitiveType}, types::TypeEnv};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativePropertiesOperation {
    Constructor, ConstructorDefaults, GetProperty, Put, SetProperty, PropertyNames, Get, ContainsKey, Size, Clear,
}

pub(crate) struct NativePropertiesPlan<'a> {
    pub operation: NativePropertiesOperation,
    pub receiver: Option<&'a Expr>,
    pub args: &'a [Expr],
}
fn object() -> JavaType { JavaType::Named{name:"java.lang.Object".into(),args:vec![]} }
fn properties() -> JavaType { JavaType::Named{name:"java.util.Properties".into(),args:vec![]} }
impl NativePropertiesPlan<'_> {
    pub(crate) fn owner_type(&self)->JavaType { properties() }
    pub(crate) fn argument_types(&self)->Vec<JavaType> {
        use NativePropertiesOperation::*;
        match self.operation {
            Constructor|PropertyNames|Size|Clear=>vec![],
            ConstructorDefaults=>vec![crate::types::nullable_java_type(properties())],
            GetProperty=>vec![JavaType::String;self.args.len()],
            SetProperty=>vec![JavaType::String,JavaType::String],
            Put=>vec![object(),object()], Get|ContainsKey=>vec![object()],
        }
    }
    pub(crate) fn return_type(&self)->JavaType {
        use NativePropertiesOperation::*;
        match self.operation {
            Constructor|ConstructorDefaults=>properties(),
            GetProperty=>crate::types::nullable_java_type(JavaType::String),
            Get|Put|SetProperty=>crate::types::nullable_java_type(object()),
            PropertyNames=>JavaType::Named{name:"java.util.Enumeration".into(),args:vec![JavaType::Wildcard(None)]},
            ContainsKey=>JavaType::Primitive(PrimitiveType::Boolean),
            Size=>JavaType::Primitive(PrimitiveType::Int), Clear=>JavaType::Void,
        }
    }
    /// The Java Enumeration remains existential; only its selected READ ABI
    /// publishes canonical erased Object elements to the runtime consumer.
    pub(crate) fn erased_item_java_type(&self)->Option<JavaType> {
        (self.operation==NativePropertiesOperation::PropertyNames).then(object)
    }
    pub(crate) fn nullable_result(&self)->bool {
        matches!(self.operation, NativePropertiesOperation::GetProperty|NativePropertiesOperation::Get|NativePropertiesOperation::Put|NativePropertiesOperation::SetProperty)
    }
    /// Defaults (including null) and getProperty's fallback value may be null.
    pub(crate) fn null_sensitive_arguments(&self)->&'static [usize] {
        use NativePropertiesOperation::*;
        match self.operation { Put|SetProperty=>&[0,1],Get|ContainsKey|GetProperty=>&[0],_=>&[] }
    }
    /// Includes unchecked callback completion; not a Java throws declaration.
    pub(crate) fn possible_exceptions(&self)->Vec<&'static str> {
        use NativePropertiesOperation::*;
        match self.operation {
            Put|Get|ContainsKey|GetProperty|SetProperty=>vec!["NullPointerException","Throwable"],
            PropertyNames=>vec!["ClassCastException"],
            _=>vec![],
        }
    }
}
fn native_owner(name:&str)->bool{matches!(name,"Properties"|"java.util.Properties")}
fn authoritative(provenance:FactProvenance)->bool {
    provenance!=FactProvenance::BuiltinExternalModel && crate::effective_facts::fact_precedence_key(provenance)>=crate::effective_facts::fact_precedence_key(FactProvenance::BuiltinExternalModel)
}
fn selected_owner(ty:&JavaType,types:&TypeEnv,facts:&FactSet)->Option<String>{
    let JavaType::Named{name,args}=crate::types::without_nullable(ty) else{return None;};
    if !args.is_empty(){return None;}
    let selected=types.static_type_alias(name).unwrap_or(name);
    if !native_owner(name)||!native_owner(selected)||types.is_type_parameter_name(name)
        ||types.is_type_parameter_name(name.split('.').next().unwrap_or(name))
        ||types.local_type_prefix_blocks(name.split('.').next().unwrap_or(name))
        ||types.scoped_type_prefix_bindings().is_some_and(|scope|scope.is_source_owner(name)||scope.is_source_owner(selected)
            ||matches!(scope.get(name.split('.').next().unwrap_or(name)),Some(None))) {return None;}
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    for owner in [name.as_str(),selected,"java.util.Properties"] {
        if crate::call_plan::java_type_owner_is_parsed_source(owner,types,facts)
            ||!effective.allows_platform_hierarchy_fallback(owner)
            ||crate::native_jdk_string::replacement_backend_selected(owner,&effective){return None;}
    }
    Some(selected.into())
}
fn same_formal(actual:&JavaType,expected:&JavaType)->bool{
    let actual=crate::types::without_nullable(actual);let expected=crate::types::without_nullable(expected);
    actual==expected || matches!((actual,expected),
        (JavaType::Named{name,args},JavaType::String) if name=="java.lang.String"&&args.is_empty())
        ||matches!((actual,expected),(JavaType::Named{name,args},JavaType::Named{name:target,args:target_args})
            if args.is_empty()&&target_args.is_empty()&&((native_owner(name)&&native_owner(target))
                ||(matches!(name.as_str(),"Object"|"java.lang.Object")&&target=="java.lang.Object")))
}
fn default_method(owner:&str,name:&str,args:&[JavaType],facts:&FactSet)->bool{
    !facts.facade_abi_for_external_call(owner,name,args.len(),args).is_some_and(|r|authoritative(r.provenance))
        && !facts.external_rust_result_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|r|authoritative(r.provenance))
        && !facts.external_rust_return_type_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|r|authoritative(r.provenance))
        && !facts.external_crate_api_mapping_for_receiver(owner,name,Some(args.len())).is_some_and(|r|authoritative(r.provenance))
        && !facts.external_api_effect_for_call(Some(owner),name,args).is_some_and(|r|authoritative(r.provenance))
}
/// Logical schema only; consumers must independently select the native owner.
pub(crate) fn logical_method_return_type(owner:&str,name:&str,arity:usize)->Option<JavaType>{
    if !native_owner(owner){return None;}
    use NativePropertiesOperation::*;
    let operation=match(name,arity){
        ("getProperty"|"get_property",1|2)=>GetProperty,("put",2)=>Put,
        ("setProperty"|"set_property",2)=>SetProperty,("propertyNames"|"property_names",0)=>PropertyNames,
        ("get",1)=>Get,("containsKey"|"contains_key",1)=>ContainsKey,("size",0)=>Size,("clear",0)=>Clear,_=>return None};
    Some(NativePropertiesPlan{operation,receiver:None,args:&[]}.return_type())
}

/// Select only the genuine fixed Java owner and its closed operation schema.
pub(crate) fn select<'a>(expr:&'a Expr,types:&TypeEnv,facts:&FactSet)->Option<NativePropertiesPlan<'a>>{
    use NativePropertiesOperation::*;
    let (operation,receiver,args,resolved_call)=match expr {
        Expr::New{ty,args,resolved,body:None,qualifier:None,..}=>{
            if !crate::call_plan::new_expression_is_plain(expr){return None;}
            selected_owner(ty,types,facts)?;
            let operation=match args.len(){0=>Constructor,1=>ConstructorDefaults,_=>return None};
            if operation==ConstructorDefaults && !matches!(&args[0],Expr::Literal(crate::java_ir::Literal::Null)){
                selected_owner(&crate::types::infer_expr_type(&args[0],types),types,facts)?;
            }
            let plan=NativePropertiesPlan{operation,receiver:None,args};let formals=plan.argument_types();
            if let Some(call)=resolved {
                selected_owner(&call.constructed_type,types,facts)?;
                if !native_owner(&call.declaring_type)
                    ||crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,types,facts)
                    ||!call.invocation_is_consistent()||call.params.len()!=formals.len()
                    ||!call.params.iter().zip(&formals).all(|(param,expected)|same_formal(&param.ty,expected)){return None;}
            }
            for owner in ["Properties","java.util.Properties"]{
                if facts.external_crate_constructor_mapping_for(owner,args.len()).is_some_and(|r|authoritative(r.provenance))
                    ||facts.external_constructor_rust_result_for(owner,args.len()).is_some_and(|r|authoritative(r.provenance))
                    ||facts.external_constructor_for(owner,&formals).is_some_and(|r|authoritative(r.provenance))
                    ||facts.facade_abi_for_call(&crate::facts::CallableKey::constructor(owner,formals.iter().map(crate::facts::type_pattern_for_external_java_type).collect()),&formals).is_some_and(|r|authoritative(r.provenance)){return None;}
            }
            return Some(plan);
        }
        Expr::Call{receiver:Some(receiver),name,args,resolved,..}=>{
            if let Expr::Var(name, _)=receiver.as_ref(){if types.local_type(name).is_none()&&types.field_type(name).is_none(){return None;}}
            selected_owner(&crate::types::infer_expr_type(receiver,types),types,facts)?;
            let operation=match(name.as_str(),args.len()){
                ("getProperty"|"get_property",1|2)=>GetProperty,("put",2)=>Put,
                ("setProperty"|"set_property",2)=>SetProperty,("propertyNames"|"property_names",0)=>PropertyNames,
                ("get",1)=>Get,("containsKey"|"contains_key",1)=>ContainsKey,("size",0)=>Size,("clear",0)=>Clear,_=>return None};
            (operation,Some(receiver.as_ref()),args.as_slice(),Some((name.as_str(),resolved.as_ref())))
        }
        _=>return None,
    };
    let plan=NativePropertiesPlan{operation,receiver,args};let formals=plan.argument_types();
    let (name,resolved)=resolved_call?;
    let mut owners=vec!["Properties","java.util.Properties"];
    if let Some(call)=resolved {
        if !matches!(call.kind,CallKind::Instance)||!call.invocation_is_consistent()
            ||call.arg_target_types.len()!=formals.len()||!call.arg_target_types.iter().zip(&formals).all(|(actual,expected)|same_formal(actual,expected)){return None;}
        let inherited=matches!(operation,Put|Get|ContainsKey|Size|Clear)&&call.declaring_type=="java.util.Hashtable";
        if (!native_owner(&call.declaring_type)&&!inherited)
            ||crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,types,facts)
            ||!crate::effective_facts::EffectiveFacts::new(facts).allows_platform_hierarchy_fallback(&call.declaring_type)
        {return None;}
        owners.push(&call.declaring_type);
    }
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    for owner in owners {
        if crate::native_jdk_string::replacement_backend_selected(owner,&effective)
            ||!default_method(owner,name,&formals,facts){return None;}
    }
    if matches!(operation,GetProperty|SetProperty)&&crate::native_jdk_string::owner(&JavaType::String,&effective).is_none(){return None;}
    if matches!(operation,Put|Get|ContainsKey|SetProperty|PropertyNames)&&crate::native_jdk_string::replacement_backend_selected("java.lang.Object",&effective){return None;}
    Some(plan)
}

#[cfg(test)]
#[path = "native_properties_plan_tests.rs"]
mod contracts;

#[cfg(test)]
mod contains_key_contracts {
    use super::*;
    #[test]
    fn contains_key_keeps_object_query_bool_result_and_closed_owner() {
        let mut types=TypeEnv::new();types.insert_local("props",properties());types.insert_local("key",object());
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        let call=crate::parser::parse_expr("props.containsKey(key)");let plan=select(&call,&types,&facts).unwrap();
        assert_eq!(plan.operation,NativePropertiesOperation::ContainsKey);
        assert_eq!(plan.argument_types(),vec![object()]);assert_eq!(plan.return_type(),JavaType::Primitive(PrimitiveType::Boolean));
        assert!(!plan.nullable_result());assert_eq!(plan.null_sensitive_arguments(),&[0]);
        assert!(plan.possible_exceptions().contains(&"Throwable"));
        for owner in ["Properties","java.util.Properties"] {assert_eq!(logical_method_return_type(owner,"contains_key",1),Some(JavaType::Primitive(PrimitiveType::Boolean)));}
        types.insert_local("props",JavaType::Named{name:"foreign.Properties".into(),args:vec![]});assert!(select(&call,&types,&facts).is_none());
        assert!(logical_method_return_type("foreign.Properties","containsKey",1).is_none());
    }
}
