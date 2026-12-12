//! Shared Java invocation phases. A conversion cost is diagnostic data, never
//! a phase or a specificity proof. No source body is emitted from this module.
use super::*;
use crate::java_ir::{InvocationDeclaration, InvocationLayout, InvocationPhase, SelectedInvocation};

#[derive(Clone, Debug)]
enum Proof { Yes, No, Unproven(String) }

fn boxed(ty: &JavaType, symbols: &ProgramSymbols, facts: &FactSet) -> Option<JavaType> {
    let JavaType::Primitive(p) = ty else { return Some(ty.clone()) };
    let name = match p {
        PrimitiveType::Boolean => "Boolean", PrimitiveType::Byte => "Byte",
        PrimitiveType::Short => "Short", PrimitiveType::Char => "Character",
        PrimitiveType::Int => "Integer", PrimitiveType::Long => "Long",
        PrimitiveType::Float => "Float", PrimitiveType::Double => "Double",
    };
    let name = format!("java.lang.{name}");
    allows_native_owner(&name, symbols, facts).then_some(JavaType::Named { name, args:vec![] })
}

fn aligned(params: &[Param], count: usize, phase: InvocationPhase) -> Option<Vec<Param>> {
    if phase != InvocationPhase::VariableArity {
        return (count == params.len()).then(|| params.to_vec());
    }
    let last = params.last().filter(|p|p.is_varargs)?;
    let JavaType::Array(element) = &last.ty else { return None };
    let fixed = params.len()-1;
    if count < fixed { return None; }
    let mut out=params[..fixed].to_vec();
    for _ in fixed..count { let mut p=last.clone();p.ty=*element.clone();p.is_varargs=false;out.push(p); }
    Some(out)
}

fn bound_for(name:&str, decl:&InvocationDeclaration) -> JavaType {
    decl.type_params.iter().position(|n|n==name)
        .and_then(|i|decl.type_param_bounds.get(i)).and_then(Clone::clone)
        .unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]})
}

fn scope_upper(ty:&JavaType,scope:&TypeEnv,depth:usize)->Result<JavaType,String>{
    if depth>24{return Err("unproven recursive caller bound".into())}
    if let JavaType::Named{name,args}=ty && args.is_empty() && scope.is_type_parameter_name(name) {
        let bound=scope.type_param_bound(name).cloned().unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]});
        return scope_upper(&bound,scope,depth+1);
    }
    Ok(ty.clone())
}
// Audited against JDK19.0.2 metadata twice (A168 query SHA a2db2748...).
// These are measured parameter maps, not an arity-based inheritance guess.
#[derive(Clone,Copy)]
enum ProjectionSlot { Argument(usize), Fixed(&'static str) }
const NATIVE_PROJECTIONS:&[(&str,&str,usize,&[ProjectionSlot])]=&[
    ("java.io.Closeable", "java.lang.AutoCloseable", 0, &[]),
    ("java.lang.Boolean","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Boolean")]),
    ("java.lang.Byte","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Byte")]),
    ("java.lang.Character","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Character")]),
    ("java.lang.Double","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Double")]),
    ("java.lang.Float","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Float")]),
    ("java.lang.Integer","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Integer")]),
    ("java.lang.Long","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Long")]),
    ("java.lang.Short","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.Short")]),
    ("java.lang.String","java.lang.Comparable",0,&[ProjectionSlot::Fixed("java.lang.String")]),
    ("java.util.AbstractList","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.AbstractList","java.util.AbstractCollection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.AbstractList","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.AbstractList","java.util.List",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.AbstractMap","java.util.Map",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.ArrayList","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.ArrayList","java.util.AbstractCollection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.ArrayList","java.util.AbstractList",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.ArrayList","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.ArrayList","java.util.List",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Collection","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Deque","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Deque","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Deque","java.util.Queue",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.HashMap","java.util.AbstractMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.HashMap","java.util.Map",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.HashSet","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.HashSet","java.util.AbstractSet",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.HashSet","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.HashSet","java.util.Set",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedHashMap","java.util.AbstractMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.LinkedHashMap","java.util.HashMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.LinkedHashMap","java.util.Map",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.LinkedHashSet","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedHashSet","java.util.AbstractSet",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedHashSet","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedHashSet","java.util.HashSet",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedHashSet","java.util.Set",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedList","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedList","java.util.AbstractSequentialList",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedList","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedList","java.util.Deque",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedList","java.util.List",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.LinkedList","java.util.Queue",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.List","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.List","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.NavigableMap","java.util.Map",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.NavigableMap","java.util.SortedMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.NavigableSet","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.NavigableSet","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.NavigableSet","java.util.Set",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.NavigableSet","java.util.SortedSet",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Queue","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Queue","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Set","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.Set","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.SortedMap","java.util.Map",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.SortedSet","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.SortedSet","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.SortedSet","java.util.Set",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.TreeMap","java.util.AbstractMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.TreeMap","java.util.Map",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.TreeMap","java.util.NavigableMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.TreeMap","java.util.SortedMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.TreeSet","java.lang.Iterable",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.TreeSet","java.util.AbstractSet",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.TreeSet","java.util.Collection",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.TreeSet","java.util.NavigableSet",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.TreeSet","java.util.Set",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.TreeSet","java.util.SortedSet",1,&[ProjectionSlot::Argument(0)]),
    ("java.util.concurrent.ConcurrentHashMap","java.util.AbstractMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.concurrent.ConcurrentHashMap","java.util.Map",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
    ("java.util.concurrent.ConcurrentHashMap","java.util.concurrent.ConcurrentMap",2,&[ProjectionSlot::Argument(0),ProjectionSlot::Argument(1)]),
 ];
fn projection_owner(name:&str)->Option<&'static str>{
    let key=crate::stdlib::canonical_external_receiver_type_key(name);
    NATIVE_PROJECTIONS.iter().flat_map(|(a,b,_,_)|[*a,*b])
        .chain(["java.util.function.Supplier", "java.util.Iterator"]).find(|owner| {
        if name.contains('.') {name==*owner}
        else{key==*owner||key==owner.rsplit('.').next().unwrap_or(owner)}
    })
}
fn native_projection(actual:&JavaType,target:&str,symbols:&ProgramSymbols,facts:&FactSet)->Option<Vec<JavaType>> {
    if !allows_native_owner(target,symbols,facts){return None}
    let target=projection_owner(target)?;
    if !allows_native_owner(target,symbols,facts){return None}
    let (name,args)=match actual {
        JavaType::String if crate::native_jdk_string::owner(actual,&crate::effective_facts::EffectiveFacts::new(facts)).is_some()=> ("java.lang.String",&[][..]),
        JavaType::Named{name,args} if allows_native_owner(name,symbols,facts)=>(name.as_str(),args.as_slice()),
        _=>return None,
    };
    let owner=projection_owner(name)?;
    if !allows_native_owner(owner,symbols,facts){return None}
    let (_,_,arity,slots)=NATIVE_PROJECTIONS.iter().find(|(a,b,_,_)|*a==owner&&*b==target)?;
    if args.len()!=*arity{return None}
    slots.iter().map(|slot|match slot{
        ProjectionSlot::Argument(index)=>args.get(*index).cloned(),
        ProjectionSlot::Fixed(name)=>Some(JavaType::Named{name:(*name).into(),args:vec![]}),
    }).collect()
}
fn reference_projection(actual:&JavaType,target:&str,symbols:&ProgramSymbols,facts:&FactSet)->Result<Option<Vec<JavaType>>,String>{
    if let Some(args)=native_projection(actual,target,symbols,facts){return Ok(Some(args))}
    let JavaType::Named{name,args}=actual else{return Ok(None)};
    if symbols.source_type_kind(name).is_none()||!allows_native_owner(target,symbols,facts){return Ok(None)}
    let Some(target_owner)=projection_owner(target)else{return Ok(None)};
    // Keep an already-qualified SOURCE projection usable when the class
    // also has parents outside the audited native projection table.
    if target_owner == "java.util.function.Supplier"
        && let Some(args) = symbols.source_supertype_args(actual, target_owner)
    {
        return Ok(Some(args));
    }
    let mut pending=vec![(symbols.source_type_name(name).to_string(),args.clone())];
    let mut visited=HashSet::new();let mut found:Option<Vec<JavaType>>=None;let mut budget=0;
    while let Some((owner,args))=pending.pop(){
        budget+=1;if budget>64{return Err("unproven cyclic source generic projection".into())}
        if !visited.insert((owner.clone(),format!("{args:?}"))){continue}
        let binders=symbols.type_params_for(&owner).unwrap_or(&[]);
        if binders.len()!=args.len(){return Err("unproven raw source generic parent projection".into())}
        let substitutions=binders.iter().cloned().zip(args).collect::<HashMap<_,_>>();
        for(position,parent)in symbols.extends_type_by_type.get(&owner).into_iter()
            .chain(symbols.implements_type_by_type.get(&owner).into_iter().flatten()).enumerate(){
            let JavaType::Named{name:written,args}=substitute_method_type_variables(parent,&substitutions)else{return Err("unproven nonnominal source parent".into())};
            let native=symbols.original_declarations_by_type.get(&owner).and_then(|id|symbols.original_native_parent_names.iter()
                .find(|(original,slot,_)|original==id&&*slot==position).map(|(_,_,name)|name.clone()));
            let selected=native.clone().unwrap_or_else(||written.clone());
            if native.is_none()&&symbols.source_type_kind(&selected).is_some(){pending.push((symbols.source_type_name(&selected).to_string(),args));continue}
            // Short native parent names need the original owning-unit HEADER
            // receipt. Fully qualified written JDK names are independently
            // admitted by the same endpoint/facts authority as native calls.
            if !selected.contains('.')||!allows_native_owner(&selected,symbols,facts){return Err("unproven native source-parent owner".into())}
            if matches!(selected.as_str(),"java.lang.Object"|"java.lang.Number"){continue}
            // The exact Java marker has no superinterfaces or parameters.
            if selected == "java.io.Serializable" && args.is_empty() { continue; }
            let parent_type=JavaType::Named{name:selected.clone(),args:args.clone()};
            let projected=if selected==target_owner{Some(args)}else{native_projection(&parent_type,target_owner,symbols,facts)};
            if let Some(projected)=projected {
                if let Some(prior)=&found {
                    if prior.len()!=projected.len()||!prior.iter().zip(&projected).all(|(a,b)|invariant_equal(a,b,symbols,facts)){return Err("unproven conflicting source/native projections".into())}
                }else{found=Some(projected)}
            }else if projection_owner(&selected).is_none()||crate::stdlib::is_known_java_platform_subtype(&selected,target_owner){
                return Err("unproven unaudited native source-parent parameter map".into());
            }
        }
    }
    Ok(found)
}
fn scoped_argument_compatible(actual:&JavaType,target:&JavaType,scope:&TypeEnv,symbols:&ProgramSymbols,facts:&FactSet)->Result<bool,String>{
    if let JavaType::Named{name,args}=target && !args.is_empty() && let Some(projected)=reference_projection(actual,name,symbols,facts)? {
        let projected=JavaType::Named{name:name.clone(),args:projected};
        return Ok(scoped_type_arguments_are_compatible(&projected,target,scope,symbols,facts,&mut HashSet::new()));
    }
    Ok(scoped_type_arguments_are_compatible(actual,target,scope,symbols,facts,&mut HashSet::new()))
}

fn projection_arguments_fit(actual:&[JavaType],target:&[JavaType],symbols:&ProgramSymbols,facts:&FactSet)->bool {
    generic_arguments_match_score(actual,target,symbols,facts).is_some()
}

/// A caller binder remains a reference type after invocation inference. Its
/// spelling is not evidence: require the actual caller scope and a declared
/// reference bound. An F-bound's arguments may contain that same binder; only
/// the bound's independently resolved reference owner supplies this proof.
fn caller_reference_binder_target(target:&JavaType,scope:&TypeEnv,symbols:&ProgramSymbols,facts:&FactSet)->bool {
    let JavaType::Named{name,args}=target else{return false};
    if !args.is_empty() || !scope.is_type_parameter_name(name){return false;}
    let Some(bound)=scope.type_param_bound(name) else {
        return native_object_target("java.lang.Object",symbols,facts);
    };
    let JavaType::Named{name:owner,..}=bound else{return false};
    if scope.is_type_parameter_name(owner){return false;}
    symbols.source_type_kind(owner).is_some() || native_object_target(owner,symbols,facts)
}

// This is a logical reference proof for a real scoped capture, not a spelling
// heuristic or permission to emit a native body. Reuse selected backend models.
fn capture_reference_upper(ty: &JavaType, scope: &TypeEnv, symbols: &ProgramSymbols, facts: &FactSet, visiting: &mut HashSet<String>) -> bool {
    match ty {
        JavaType::Nullable(inner) => capture_reference_upper(inner,scope,symbols,facts,visiting),
        JavaType::String => crate::native_jdk_string::owner(ty,&crate::effective_facts::EffectiveFacts::new(facts)).is_some(),
        JavaType::Array(inner) => match inner.as_ref() {
            JavaType::Primitive(_) => true,
            _ => capture_reference_upper(inner,scope,symbols,facts,visiting),
        },
        JavaType::Named { name, .. } => {
            if scope.is_type_parameter_name(name) {
                if !visiting.insert(name.clone()) { return false; }
                let proved=scope.type_param_bound(name).is_some_and(|bound| capture_reference_upper(bound,scope,symbols,facts,visiting));
                visiting.remove(name); return proved;
            }
            symbols.source_type_kind(name).is_some()
                || (allows_native_owner(name,symbols,facts)
                    && (crate::effective_facts::EffectiveFacts::new(facts).native_shared_reference_carrier(ty)
                        || crate::native_jdk_string::owner(ty,&crate::effective_facts::EffectiveFacts::new(facts)).is_some()))
        }
        _ => false,
    }
}

fn capture_argument_conversion(actual: &JavaType, target: &JavaType, scope: &TypeEnv, symbols: &ProgramSymbols, facts: &FactSet) -> Result<Option<(OverloadArgumentConversion,u32)>,String> {
    let JavaType::Named { name, args }=target else { return Ok(None); };
    if !args.is_empty() || !scope.is_inference_capture(name) || symbols.source_type_kind(name).is_some() { return Ok(None); }
    if matches!(actual,JavaType::Unknown(kind) if kind=="null") {
        return Ok(scope.type_param_bound(name).is_some_and(|upper| capture_reference_upper(upper,scope,symbols,facts,&mut HashSet::new()))
            .then_some((OverloadArgumentConversion::NullToReference,30)));
    }
    // Java nullability metadata does not unbox or dereference an owning header.
    let mut actual=actual;
    while let JavaType::Nullable(inner)=actual {
        if matches!(inner.as_ref(),JavaType::Primitive(_)|JavaType::Void|JavaType::Unknown(_)) { return Ok(None); }
        actual=inner;
    }
    if actual==target { return Ok(Some((OverloadArgumentConversion::ReferenceWidening,10))); }
    let mut destination=target;
    let mut visited=HashSet::new();
    while let JavaType::Named { name, args }=destination {
        if !args.is_empty() || !scope.is_inference_capture(name) { break; }
        if !visited.insert(name.clone()) { return Err("recursive invocation capture lower bound".into()); }
        let Some(lower)=scope.inference_capture_lower_bound(name) else { return Ok(None); };
        if actual==lower { return Ok(Some((OverloadArgumentConversion::ReferenceWidening,10))); }
        destination=lower;
    }
    let converted=argument_conversion(actual,destination,scope,symbols,facts)?;
    Ok(match converted {
        Some((OverloadArgumentConversion::Exact|OverloadArgumentConversion::ReferenceWidening,score)) => Some((OverloadArgumentConversion::ReferenceWidening,score.max(10))),
        Some((OverloadArgumentConversion::Boxing|OverloadArgumentConversion::BoxingWidening,score)) => Some((OverloadArgumentConversion::BoxingWidening,score)),
        // Unknown/generic guesses and unboxing never prove a capture write.
        _ => None,
    })
}

fn argument_conversion(actual:&JavaType,target:&JavaType,scope:&TypeEnv,symbols:&ProgramSymbols,facts:&FactSet)->Result<Option<(OverloadArgumentConversion,u32)>,String>{
    if actual==target{return Ok(Some((OverloadArgumentConversion::Exact,0)))}
    let mut reference_target=target;
    while let JavaType::Nullable(inner)=reference_target { reference_target=inner; }
    if matches!(reference_target,JavaType::Named{name,args} if args.is_empty() && scope.is_inference_capture(name)) {
        return capture_argument_conversion(actual,reference_target,scope,symbols,facts);
    }
    if matches!(actual,JavaType::Unknown(kind)if kind=="null")
        && caller_reference_binder_target(target,scope,symbols,facts)
    {
        // The callee binder has already been substituted. Null supplies no
        // inference constraint and converts to this caller reference without
        // replacing it by its upper bound or reopening generic inference.
        return Ok(Some((OverloadArgumentConversion::NullToReference,30)));
    }
    if let JavaType::Unknown(kind)=actual && (kind=="lambda"||kind=="method_reference") {
        if sam(target,symbols,facts).is_some() {
            return Ok(Some((if kind=="lambda" {OverloadArgumentConversion::LambdaToFunctionalInterface}
                else {OverloadArgumentConversion::MethodReferenceToFunctionalInterface},20)));
        }
        if constructor_owner_inference::definitely_nonfunctional(target,symbols)
            || (!matches!(target,JavaType::Named{name,..}if symbols.source_type_kind(name).is_some())
                && crate::native_jdk_string::owner(target,&crate::effective_facts::EffectiveFacts::new(facts)).is_some()) {
            return Ok(None);
        }
        return Err("unproven functional target for poly argument".into());
    }
    if let JavaType::Named{name,args}=target && let Some(projected)=reference_projection(actual,name,symbols,facts)? {
        return Ok(projection_arguments_fit(&projected,args,symbols,facts).then_some((OverloadArgumentConversion::ReferenceWidening,10)));
    }

    let upper=scope_upper(actual,scope,0)?;
    if upper!=*actual {
        if let Some((kind,score))=argument_conversion(&upper,target,scope,symbols,facts)? {
            if matches!(kind,OverloadArgumentConversion::Exact|OverloadArgumentConversion::ReferenceWidening){return Ok(Some((OverloadArgumentConversion::ReferenceWidening,score)))}
            if matches!(kind,OverloadArgumentConversion::Unboxing){return Ok(Some((kind,score)))}
        }
        return Ok(None);
    }
    Ok(java_type_applicability(actual,target,symbols,facts).ok())
}

#[cfg(test)]
#[path="resolve_null_caller_tests.rs"]
mod null_caller_contracts;

#[derive(Clone, Copy)]
struct MethodInference<'a> {
    result: &'a JavaType,
    expected: Option<&'a JavaType>,
    expressions: Option<(&'a [Expr], &'a str)>,
    final_inference: bool,
}

// One authority for both early proper-slot refutations and completed evidence.
// Early callers may use a proved mismatch, but never turn an unproved result
// into applicability or discard that uncertain declaration.
fn invocation_argument_conversion(index: usize, actual: &JavaType, target: &JavaType, scope: &TypeEnv, symbols: &ProgramSymbols, facts: &FactSet, phase: InvocationPhase) -> Result<Option<OverloadArgumentConversion>, String> {
    if !scoped_argument_compatible(actual,target,scope,symbols,facts)? { return Ok(None); }
    let Some((conversion,_))=argument_conversion(actual,target,scope,symbols,facts)? else { return Ok(None); };
    if matches!(conversion,OverloadArgumentConversion::UnknownFallback|OverloadArgumentConversion::GenericInference) {
        return Err(format!("unproven invocation applicability at argument {index}: {conversion:?}"));
    }
    if phase==InvocationPhase::StrictFixed && matches!(conversion,OverloadArgumentConversion::Boxing|OverloadArgumentConversion::Unboxing|OverloadArgumentConversion::BoxingWidening) { return Ok(None); }
    if matches!(conversion,OverloadArgumentConversion::Unboxing) && scope_upper(actual,scope,0)?!=*actual {
        return Err("unproven caller-bound unboxing storage projection".into());
    }
    Ok(Some(conversion))
}

fn contains_unproved_argument_type(ty: &JavaType) -> bool {
    match ty {
        JavaType::Unknown(_) => true,
        JavaType::Named { args, .. } | JavaType::Intersection(args) => args.iter().any(contains_unproved_argument_type),
        JavaType::Array(inner) | JavaType::Nullable(inner)
            | JavaType::Wildcard(Some(WildcardBound::Extends(inner) | WildcardBound::Super(inner))) => contains_unproved_argument_type(inner),
        _ => false,
    }
}

fn original_collection_bound(
    declaration: &InvocationDeclaration,
    binder: &str,
    symbols: &ProgramSymbols,
) -> bool {
    let Some(owner) = symbols.current_unique_original_owner(&declaration.declaring_type) else {
        return false;
    };
    let Some(methods) = symbols.methods_by_type.get(&declaration.declaring_type) else {
        return false;
    };
    let mut matching = methods.iter().filter(|method| {
        !method.inherited_contract
            && method.java_name == declaration.java_name
            && method.rust_name == declaration.rust_name
            && method.params == declaration.declared_params
            && method.method_type_params == declaration.type_params
            && method.method_type_param_bounds == declaration.type_param_bounds
    });
    let Some(method) = matching.next() else { return false; };
    let Some(original) = method.original_declaration.as_ref() else { return false; };
    if matching.next().is_some() || !original.is_direct_method_of(owner) {
        return false;
    }
    let Some(formal) = declaration.declared_params.iter().position(|param| {
        !param.is_varargs() && matches!(&param.ty, JavaType::Named { name, args }
            if name == binder && args.is_empty())
    }) else {
        return false;
    };
    symbols.original_method_selection_replay.as_ref()
        .and_then(|prepared| prepared.method_selections())
        .is_some_and(|catalogue| catalogue.contains(|selected| {
            selected.target_origin() == "SOURCE_DECLARED"
                && selected.target_source_owner() == Some(owner)
                && selected.target_source_declaration() == Some(original)
                && selected.java_name() == declaration.java_name
                && crate::jvm_class_metadata::method_descriptor(selected.declared_erasure_descriptor())
                    .is_ok_and(|descriptor| matches!(
                        descriptor.parameters().get(formal),
                        Some(crate::jvm_class_metadata::ValueType::Reference(name))
                            if name == "Ljava/util/Collection;"
                    ))
        }))
}

// A lower A of T in T extends Collection<I> must itself project to
// Collection<I>. Its item contributes an equality before I is solved. Keep
// capture, wildcard and more general dependent bounds in their existing
// inference lanes.
fn incorporate_collection_item_bounds(
    declaration: &InvocationDeclaration,
    fresh: &HashMap<String, JavaType>,
    variables: &HashSet<String>,
    constraints: &mut HashMap<String, Bounds>,
    scope: &TypeEnv,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> Result<bool, String> {
    fn proper_item(ty: &JavaType, scope: &TypeEnv) -> bool {
        match ty {
            JavaType::Named { name, args } => {
                !scope.is_type_parameter_name(name)
                    && !scope.is_inference_capture(name)
                    && args.iter().all(|arg| proper_item(arg, scope))
            }
            JavaType::String => true,
            JavaType::Array(child) => {
                matches!(child.as_ref(), JavaType::Primitive(_)) || proper_item(child, scope)
            }
            _ => false,
        }
    }

    let mut equalities = Vec::new();
    for (name, bound) in declaration.type_params.iter().zip(&declaration.type_param_bounds) {
        let Some(JavaType::Named { name: collection, args }) = bound else { continue; };
        if projection_owner(collection) != Some("java.util.Collection")
            || !allows_native_owner(collection, symbols, facts)
        {
            continue;
        }
        let [JavaType::Named { name: item_binder, args }] = args.as_slice() else { continue; };
        if !args.is_empty() || item_binder == name {
            continue;
        }
        let (Some(JavaType::Named { name: parent, .. }), Some(item @ JavaType::Named { name: item_key, .. })) =
            (fresh.get(name), fresh.get(item_binder))
        else { continue; };
        if !variables.contains(parent) || !variables.contains(item_key) {
            continue;
        }
        let Some(lower_bounds) = constraints.get(parent).map(|bound| &bound.lowers) else { continue; };
        if lower_bounds.is_empty() || !original_collection_bound(declaration, name, symbols) {
            continue;
        }
        let mut items = Vec::new();
        for lower in lower_bounds {
            let actual = crate::types::without_nullable(lower);
            let JavaType::Named { name: actual_owner, args: actual_args } = actual else { break; };
            if scope.is_type_parameter_name(actual_owner) || scope.is_inference_capture(actual_owner) {
                break;
            }
            let projection = if projection_owner(actual_owner) == Some("java.util.Collection")
                && allows_native_owner(actual_owner, symbols, facts)
            {
                Some(actual_args.clone())
            } else {
                reference_projection(actual, "java.util.Collection", symbols, facts)?
            };
            let Some(projection) = projection else { break; };
            let [element] = projection.as_slice() else { break; };
            if !proper_item(element, scope)
                || variables.iter().any(|binder| contains_type_parameter(element, binder))
            {
                break;
            }
            items.push(element.clone());
        }
        if items.len() == lower_bounds.len() {
            equalities.extend(items.into_iter().map(|element| (element, item)));
        }
    }
    for (element, item) in equalities {
        match constrain(&element, item, variables, constraints, &HashMap::new(), symbols, facts, true) {
            Proof::Yes => {}
            Proof::No => return Ok(false),
            Proof::Unproven(reason) => return Err(reason),
        }
    }
    Ok(true)
}

fn evaluate(
    decl:&InvocationDeclaration, owner:&HashMap<String,JavaType>, explicit:&HashMap<String,JavaType>,
    actual:&[JavaType], scope:&TypeEnv, symbols:&ProgramSymbols, facts:&FactSet, phase:InvocationPhase,
    method:Option<MethodInference<'_>>,
) -> Result<Option<SelectedInvocation>,String> {
    let Some(mut params)=aligned(&decl.declared_params,actual.len(),phase) else {return Ok(None)};
    let declared_aligned=params.clone();
    let mut substitutions=owner.clone();substitutions.extend(explicit.clone());
    let mut fresh=HashMap::new();let mut variables=HashSet::new();
    for(i,name)in decl.type_params.iter().enumerate(){
        let replacement=if let Some(value)=explicit.get(name){value.clone()}else{
            let alpha=format!("__invocation#binder#{i}");variables.insert(alpha.clone());JavaType::Named{name:alpha,args:vec![]}
        };fresh.insert(name.clone(),replacement);
    }
    for (index,(param,arg)) in params.iter().zip(actual).enumerate() {
        // Method variables without argument/explicit witnesses remain symbolic.
        // In particular, no Object default or expected return filters rivals.
        let target=substitute_method_type_variables(&substitute_method_type_variables(&param.ty,owner),&fresh);
        if variables.iter().any(|name|contains_type_parameter(&target,name))
            || contains_unproved_argument_type(&target)
            || (contains_unproved_argument_type(arg) && !matches!(arg,JavaType::Unknown(kind) if kind=="null")) { continue; }
        if matches!(invocation_argument_conversion(index,arg,&target,scope,symbols,facts,phase),Ok(None)) {
            return Ok(None);
        }
        // An error remains uncertainty. The final pass still proves every
        // argument; another proper slot can independently refute this rival.
    }
    let mut constraints=HashMap::<String,Bounds>::new();let mut poly_binders=HashSet::new();
    for (param,arg) in params.iter_mut().zip(actual) {
        param.ty=substitute_method_type_variables(&param.ty,owner);
        let direct_binder=matches!(&param.ty,JavaType::Named{name,args} if args.is_empty() && decl.type_params.contains(name));
        let target=substitute_method_type_variables(&param.ty,&fresh);
        if !variables.iter().any(|n|contains_type_parameter(&target,n)){continue}
        let infer_arg=if direct_binder&&matches!(arg,JavaType::Primitive(_)){
            if phase==InvocationPhase::StrictFixed{return Ok(None)}
            let Some(arg)=boxed(arg,symbols,facts)else{return Ok(None)};arg
        }else if direct_binder{arg.clone()}else{scope_upper(arg,scope,0)?};
        if matches!(infer_arg,JavaType::Unknown(ref name)if name=="lambda"||name=="method_reference"){
            for name in &decl.type_params {if contains_type_parameter(&param.ty,name){poly_binders.insert(name.clone());}}continue;
        }
        if matches!(infer_arg,JavaType::Unknown(ref name)if name=="null"){continue}
        match constrain_invocation_argument(&infer_arg,&target,&variables,&mut constraints,symbols,facts){
            Proof::Yes=>{},Proof::No=>return Ok(None),Proof::Unproven(reason)=>return Err(format!("unproven invocation inference: {reason}")),
        }
    }
    if let Some(context)=method {
        if let Some((expressions,current))=context.expressions {
            for (expr,param) in expressions.iter().zip(&params) {
                if !matches!(expr,Expr::Lambda{..}|Expr::MethodReference{..}) {continue;}
                let target=substitute_method_type_variables(&param.ty,&fresh);
                if constructor_owner_inference::definitely_nonfunctional(&target,symbols) {return Ok(None);}
                if sam(&target,symbols,facts).is_none() {continue;}
                if let Some((result,values))=constructor_owner_inference::poly_results(
                    expr,&target,current,symbols,facts,scope,&variables,&mut constraints,&HashMap::new())? {
                    // A fixed/void SAM result contributes no method-variable
                    // inference equation. Full lambda compatibility (including
                    // discarded statement-expression values) is finish_poly's job.
                    if !variables.iter().any(|v|contains_type_parameter(&result,v)){continue;}
                    for value in values {
                        if matches!(&value,JavaType::Unknown(kind)if kind=="null") {continue;}
                        if matches!(value,JavaType::Unknown(_)) || variables.iter().any(|v|contains_type_parameter(&value,v)) {continue;}
                        let value=boxed(&value,symbols,facts).ok_or("unproven SAM result boxing")?;
                        match constrain(&value,&result,&variables,&mut constraints,&HashMap::new(),symbols,facts,false) {
                            Proof::Yes=>{},Proof::No=>return Ok(None),Proof::Unproven(reason)=>return Err(reason),
                        }
                    }
                }
            }
        }
        // Invocation target inference runs after declaration selection. A
        // nongeneric return is never used to remove an overload competitor.
        if context.final_inference && let Some(expected)=context.expected {
            let result=substitute_method_type_variables(
                &substitute_method_type_variables(context.result,owner),&fresh);
            if variables.iter().any(|v|contains_type_parameter(&result,v)) {
                let rigid=scope.type_parameter_names().into_iter().map(|name|{
                    let bound=scope.type_param_bound(&name).cloned().unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]});(name,bound)
                }).collect();
                match constrain_method_result(&result,expected,&variables,&mut constraints,&rigid,symbols,facts) {
                    Proof::Yes=>{},Proof::No=>return Ok(None),Proof::Unproven(reason)=>return Err(reason),
                }
            }
        }
    }
    if method.is_some() && !incorporate_collection_item_bounds(
        decl, &fresh, &variables, &mut constraints, scope, symbols, facts,
    )? {
        return Ok(None);
    }
    for name in &decl.type_params {
        if explicit.contains_key(name){continue}
        let JavaType::Named{name:alpha,..}=&fresh[name]else{unreachable!()};
        let constraint=constraints.get(alpha);
        if constraint.is_none()&&poly_binders.contains(name)&&!method.is_some_and(|m|m.final_inference){return Err("unproven invocation inference from poly expression result".into())}
        let bound=substitute_method_type_variables(&bound_for(name,decl),&substitutions);
        let candidate=if let Some(equal)=constraint.and_then(|c|c.equalities.first()){equal.clone()}
        else if let Some(lowers)=constraint.map(|c|&c.lowers).filter(|l|!l.is_empty()){
            let mut chosen=lowers[0].clone();
            for lower in &lowers[1..]{
                let a=scope_upper(lower,scope,0)?;let b=scope_upper(&chosen,scope,0)?;
                match(subtype(&a,&b,&HashMap::new(),symbols,facts,0),subtype(&b,&a,&HashMap::new(),symbols,facts,0)){
                    (Proof::Yes,_)=>{},(_,Proof::Yes)=>chosen=lower.clone(),
                    _=>return Err("unproven invocation inference: least upper bound required".into()),
                }
            }chosen
        }else{
            let rigid=scope.type_parameter_names().into_iter().map(|name|{
                let bound=scope.type_param_bound(&name).cloned().unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]});(name,bound)
            }).collect();
            let dependent=decl.type_params.iter().any(|name|contains_type_parameter(&bound,name));
            // An F-bound is checked after substitution, never compared as if
            // Comparable<T> with unsolved T were an independent proper upper.
            let mut chosen=if dependent {
                if let Some(upper)=constraint.and_then(|c|c.uppers.first()){upper.clone()}
                else if let Some(target)=constraint.and_then(|c|c.primitive_results.first()){
                    boxed(target,symbols,facts).ok_or("unproven primitive result boxing")?
                }else{return Err("unproven dependent invocation result bound".into())}
            }else{bound.clone()};
            if let Some(constraint)=constraint {
                for upper in &constraint.uppers {
                    match (subtype(&chosen,upper,&rigid,symbols,facts,0),subtype(upper,&chosen,&rigid,symbols,facts,0)) {
                        (Proof::Yes,_)=>{},(_,Proof::Yes)=>chosen=upper.clone(),
                        _=>return Err("unproven invocation result intersection required".into()),
                    }
                }
                for target in &constraint.primitive_results {
                    if proved_result_assignment(&chosen,target,scope,symbols,facts)?{continue;}
                    let candidate=boxed(target,symbols,facts).ok_or("unproven primitive result boxing")?;
                    if dependent || matches!(subtype(&candidate,&chosen,&rigid,symbols,facts,0),Proof::Yes){chosen=candidate;}
                    else{return Err("unproven primitive result and declaration bound intersection".into())}
                }
            }
            chosen
        };
        if let Some(constraint)=constraint{
            for lower in &constraint.lowers{
                if argument_conversion(lower,&candidate,scope,symbols,facts)?.is_none(){return Ok(None)}
            }
            if constraint.equalities.iter().any(|t|!invariant_equal(t,&candidate,symbols,facts)){return Ok(None)}
            for upper in &constraint.uppers {
                if !scoped_argument_compatible(&candidate,upper,scope,symbols,facts)?
                    || !proved_result_assignment(&candidate,upper,scope,symbols,facts)?{return Ok(None)}
            }
            for target in &constraint.primitive_results {
                if !proved_result_assignment(&candidate,target,scope,symbols,facts)?{return Ok(None)}
            }
        }
        if decl.type_params.iter().any(|n|contains_type_parameter(&candidate,n)){
            // A caller variable with the same spelling is retained only when
            // its scope declaration independently proves that identity.
            fn proved_caller_references(ty:&JavaType,names:&[String],scope:&TypeEnv,symbols:&ProgramSymbols)->bool {
                match ty {
                    JavaType::Named{name,args} => (!names.contains(name)||scope.is_type_parameter_name(name)||symbols.source_type_kind(name).is_some())
                        && args.iter().all(|t|proved_caller_references(t,names,scope,symbols)),
                    JavaType::Array(inner)|JavaType::Nullable(inner)=>proved_caller_references(inner,names,scope,symbols),
                    JavaType::Wildcard(Some(WildcardBound::Extends(inner)|WildcardBound::Super(inner)))=>proved_caller_references(inner,names,scope,symbols),
                    JavaType::Intersection(types)=>types.iter().all(|t|proved_caller_references(t,names,scope,symbols)),
                    _=>true,
                }
            }
            if !proved_caller_references(&candidate,&decl.type_params,scope,symbols){
                return Err("unproven dependent invocation binder".into());
            }
        }
        substitutions.insert(name.clone(),candidate);
    }
    for binder in &decl.type_params{
        let ty=&substitutions[binder];
        if matches!(ty,JavaType::Primitive(_)){return Err("unproven reference binder inferred as primitive".into())}
        let bound=substitute_method_type_variables(&bound_for(binder,decl),&substitutions);
        if !scoped_argument_compatible(ty,&bound,scope,symbols,facts)?
            || argument_conversion(ty,&bound,scope,symbols,facts)?.is_none(){return Ok(None)}
    }
    let instantiated_params=decl.declared_params.iter().map(|p| {let mut p=p.clone();p.ty=substitute_method_type_variables(&p.ty,&substitutions);p}).collect::<Vec<_>>();
    let targets=aligned(&instantiated_params,actual.len(),phase).expect("already checked invocation layout");
    let mut evidence=Vec::new();let mut pending_poly_arguments=Vec::new();
    for (index,(arg,param)) in actual.iter().zip(&targets).enumerate() {
        let Some(conversion)=invocation_argument_conversion(index,arg,&param.ty,scope,symbols,facts,phase)? else {return Ok(None)};
        if matches!(conversion,OverloadArgumentConversion::LambdaToFunctionalInterface|OverloadArgumentConversion::MethodReferenceToFunctionalInterface) {pending_poly_arguments.push(index);}
        evidence.push(JavaCoercionEvidence{arg_index:index,actual:arg.clone(),target:param.ty.clone(),kind:java_coercion_kind_from_overload_conversion(conversion)});
    }
    let layout=if phase==InvocationPhase::VariableArity {
        let fixed=instantiated_params.len()-1;
        let JavaType::Array(component)=&instantiated_params[fixed].ty else {unreachable!()};
        InvocationLayout::ExpandedVarargs{fixed_count:fixed,component_type:*component.clone(),erased_component_type:erase_component(component,decl,owner,scope,0)?}
    } else {InvocationLayout::Fixed};
    let mut owner_substitutions=owner.iter().map(|(n,t)|(n.clone(),t.clone())).collect::<Vec<_>>();owner_substitutions.sort_by(|a,b|a.0.cmp(&b.0));
    let inference_witnesses=decl.type_params.iter().filter(|n|explicit.contains_key(*n)||matches!(fresh.get(*n),Some(JavaType::Named{name,..})if constraints.contains_key(name))).cloned().collect();
    let mut substitution_rows=substitutions.into_iter().collect::<Vec<_>>();substitution_rows.sort_by(|a,b|a.0.cmp(&b.0));
    let all_binders=decl.owner_type_params.iter().chain(&decl.type_params).collect::<Vec<_>>();
    let generic_argument_indices=declared_aligned.iter().enumerate().filter_map(|(i,p)|all_binders.iter().any(|b|contains_type_parameter(&p.ty,b)).then_some(i)).collect();
    Ok(Some(SelectedInvocation{capture:None,validation_error:None,pending_poly_arguments,
        caller_type_param_bounds:scope.type_parameter_names().into_iter().map(|n|{let b=scope.type_param_bound(&n).cloned().unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]});(n,b)}).collect(),phase,layout,declaration:decl.clone(),owner_substitutions,substitutions:substitution_rows,inference_witnesses,
        instantiated_params,argument_targets:targets.into_iter().map(|p|p.ty).collect(),argument_coercions:evidence,generic_argument_indices}))
}

fn erase_component(ty:&JavaType,decl:&InvocationDeclaration,owner:&HashMap<String,JavaType>,scope:&TypeEnv,depth:usize)->Result<JavaType,String> {
    if depth>24{return Err("unproven invocation packing: recursive caller erasure bound".into())}
    match ty {
        JavaType::Named{name,args} if args.is_empty() && scope.is_type_parameter_name(name)=>{
            let bound=scope.type_param_bound(name).cloned().unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]});
            erase_component(&bound,decl,owner,scope,depth+1)
        }
        JavaType::Named{name,args} if args.is_empty() && decl.type_params.contains(name) =>
            erase_component(&substitute_method_type_variables(&bound_for(name,decl),owner),decl,owner,scope,depth+1),
        JavaType::Named{name,..}=>Ok(JavaType::Named{name:name.clone(),args:vec![]}),
        JavaType::Array(inner)=>Ok(JavaType::Array(Box::new(erase_component(inner,decl,owner,scope,depth+1)?))),
        JavaType::Intersection(bounds)=>bounds.first().ok_or("unproven empty erasure intersection".into()).and_then(|t|erase_component(t,decl,owner,scope,depth+1)),
        JavaType::Wildcard(Some(WildcardBound::Extends(bound)))=>erase_component(bound,decl,owner,scope,depth+1),
        JavaType::Unknown(_)|JavaType::Wildcard(_)=>Err("unproven invocation packing component".into()),
        other=>Ok(other.clone()),
    }
}

// Strict formal subtyping never boxes, unboxes or borrows an Into adapter.
fn subtype(a:&JavaType,b:&JavaType,rigid:&HashMap<String,JavaType>,symbols:&ProgramSymbols,facts:&FactSet,depth:usize)->Proof {
    if depth>24 {return Proof::Unproven("recursive specificity bound".into())}
    if a==b || crate::native_jdk_string::same_default_backend_owner(a,b,&crate::effective_facts::EffectiveFacts::new(facts)) {return Proof::Yes}
    if let JavaType::Named{name,args}=a && args.is_empty() && let Some(bound)=rigid.get(name) {
        return subtype(bound,b,rigid,symbols,facts,depth+1);
    }
    if let JavaType::Named{name,args}=b && args.is_empty() && rigid.contains_key(name) {return Proof::No}
    if let JavaType::Named{name,args}=b && let Some(projected)=match reference_projection(a,name,symbols,facts){Ok(value)=>value,Err(reason)=>return Proof::Unproven(reason)} {
        if args.is_empty(){return Proof::Yes}
        if projected.len()!=args.len(){return Proof::Unproven("raw native generic specificity".into())}
        for(a,b)in projected.iter().zip(args){
            if matches!(a,JavaType::Wildcard(_))||matches!(b,JavaType::Wildcard(_)){return Proof::Unproven("wildcard native generic specificity".into())}
            if !invariant_equal(a,b,symbols,facts){return Proof::No}
        }return Proof::Yes;
    }
    match (a,b) {
        (JavaType::Primitive(a),JavaType::Primitive(b)) => if primitive_widening_distance(*a,*b).is_some(){Proof::Yes}else{Proof::No},
        (JavaType::Primitive(_),_)|(_,JavaType::Primitive(_))=>Proof::No,
        (JavaType::Array(a),JavaType::Array(b))=>if array_component_conversion_allowed(a,b){subtype(a,b,rigid,symbols,facts,depth+1)}else{Proof::No},
        (JavaType::Array(_),_)=>if array_reference_widens_to(a,b,symbols,facts){Proof::Yes}else{Proof::No},
        (JavaType::String,JavaType::Named{name,args}) if args.is_empty()=>if native_subtype_matches("java.lang.String",name,symbols,facts){Proof::Yes}else{Proof::No},
        (JavaType::Named{name:an,args:aa},JavaType::Named{name:bn,args:ba})=>{
            if native_object_target(bn,symbols,facts)&&ba.is_empty(){return Proof::Yes}
            let same=same_resolved_nominal_owner(an,bn,symbols);
            let projected=if same {Some(aa.clone())}else{symbols.source_supertype_args(a,bn)};
            if !same && symbols.source_subtype_distance(an,bn,facts).is_none() && !native_subtype_matches(an,bn,symbols,facts){return Proof::No}
            if ba.is_empty(){return Proof::Yes}
            let projected=projected.or_else(||native_projection(a,bn,symbols,facts));
            let Some(projected)=projected else{return Proof::Unproven("generic ancestor specificity projection".into())};
            if projected.len()!=ba.len(){return Proof::Unproven("raw generic specificity".into())}
            for (a,b) in projected.iter().zip(ba) {
                if matches!(a,JavaType::Wildcard(_))||matches!(b,JavaType::Wildcard(_)){return Proof::Unproven("wildcard specificity constraint".into())}
                if !invariant_equal(a,b,symbols,facts){return Proof::No}
            }
            Proof::Yes
        }
        (JavaType::Unknown(_),_)|(_,JavaType::Unknown(_))|(_,JavaType::Intersection(_))|(JavaType::Intersection(_),_)=>Proof::Unproven("unresolved specificity type".into()),
        _=>Proof::No,
    }
}
/// Return substitutability is not invocation conversion: primitive widening,
/// boxing/unboxing, unknown values and runtime adapters cannot implement an
/// overriding Java return contract. Reuse the existing subtype proof only.
pub(super) fn override_return_subtype(candidate: &MethodSymbol, parent: &MethodSymbol, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
    fn java_return(ty: &JavaType) -> &JavaType {
        if let JavaType::Nullable(inner) = ty { java_return(inner) } else { ty }
    }
    let first = super::override_alpha_substitutions(candidate);
    let second = super::override_alpha_substitutions(parent);
    let a = substitute_method_type_variables(&candidate.return_type, &first);
    let b = substitute_method_type_variables(&parent.return_type, &second);
    let a = java_return(&a); let b = java_return(&b);
    fn unresolved(ty: &JavaType, depth: usize) -> bool {
        if depth > 24 { return true; }
        match ty {
            JavaType::Unknown(_) => true,
            JavaType::Nullable(inner) | JavaType::Array(inner) => unresolved(inner, depth + 1),
            JavaType::Named { args, .. } | JavaType::Intersection(args) => args.iter().any(|ty| unresolved(ty, depth + 1)),
            JavaType::Wildcard(Some(WildcardBound::Extends(inner) | WildcardBound::Super(inner))) => unresolved(inner, depth + 1),
            _ => false,
        }
    }
    if unresolved(a, 0) || unresolved(b, 0) { return false; }
    if matches!(a, JavaType::Primitive(_) | JavaType::Void) || matches!(b, JavaType::Primitive(_) | JavaType::Void) { return a == b; }
    let mut rigid = HashMap::new();
    for (method, substitutions) in [(candidate, &first), (parent, &second)] {
        for (name, bound) in super::type_param_erasure_bounds(&method.owner_type_params, &method.owner_type_param_bounds) { rigid.insert(name,bound); }
        for (index,name) in method.method_type_params.iter().enumerate() {
            let JavaType::Named { name: alpha, .. } = &substitutions[name] else { return false; };
            let bound = method.method_type_param_bounds.get(index).and_then(Clone::clone)
                .unwrap_or_else(|| JavaType::Named { name: "java.lang.Object".into(), args:vec![] });
            rigid.insert(alpha.clone(), substitute_method_type_variables(&bound, substitutions));
        }
    }
    matches!(subtype(a,b,&rigid,symbols,facts,0), Proof::Yes)
}

fn invariant_equal(a:&JavaType,b:&JavaType,symbols:&ProgramSymbols,facts:&FactSet)->bool {
    if a==b||crate::native_jdk_string::same_default_backend_owner(a,b,&crate::effective_facts::EffectiveFacts::new(facts)){return true}
    match(a,b){
        (JavaType::Named{name:a,args:aa},JavaType::Named{name:b,args:ba})=>same_resolved_nominal_owner(a,b,symbols)&&aa.len()==ba.len()&&aa.iter().zip(ba).all(|(a,b)|invariant_equal(a,b,symbols,facts)),
        (JavaType::Array(a),JavaType::Array(b))=>invariant_equal(a,b,symbols,facts),_=>false,
    }
}

// Directional specificity: FIRST binders are rigid; only SECOND's fresh
// reference variables may be solved. Invocation inference is not reused.
#[derive(Default)]
struct Bounds { equalities: Vec<JavaType>, lowers: Vec<JavaType>, uppers: Vec<JavaType>, primitive_results: Vec<JavaType> }

fn proved_result_assignment(actual:&JavaType,target:&JavaType,scope:&TypeEnv,symbols:&ProgramSymbols,facts:&FactSet)->Result<bool,String>{
    Ok(match argument_conversion(actual,target,scope,symbols,facts)? {
        Some((OverloadArgumentConversion::UnknownFallback|OverloadArgumentConversion::GenericInference
            |OverloadArgumentConversion::LambdaToFunctionalInterface|OverloadArgumentConversion::MethodReferenceToFunctionalInterface,_))=>false,
        Some(_)=>true,None=>false,
    })
}

// Result assignment/containment is separate from overload specificity. A
// wildcard target admits a range, not equality between an existential and T.
fn result_reference_assignment(actual: &JavaType, target: &JavaType, scope: &TypeEnv, symbols: &ProgramSymbols, facts: &FactSet) -> Result<bool,String> {
    if invariant_equal(actual,target,symbols,facts) { return Ok(true); }
    if let JavaType::Nullable(inner) = actual { return result_reference_assignment(inner,target,scope,symbols,facts); }
    if let JavaType::Nullable(inner) = target { return result_reference_assignment(actual,inner,scope,symbols,facts); }
    if let JavaType::Named { name, args } = actual && args.is_empty() && scope.is_inference_capture(name) {
        let upper = scope.type_param_bound(name).ok_or("missing result capture upper bound")?;
        if upper == actual { return Err("recursive result capture upper bound".into()); }
        return result_reference_assignment(upper,target,scope,symbols,facts);
    }
    if let JavaType::Named { name, args } = target && args.is_empty() && scope.is_inference_capture(name) { return Ok(false); }
    if let JavaType::Named { name, args } = target && !args.is_empty() {
        let projected = if let JavaType::Named { name: owner, args: values } = actual
            && same_resolved_nominal_owner(owner,name,symbols) { Some(values.clone()) }
            else { reference_projection(actual,name,symbols,facts)? .or_else(|| symbols.source_supertype_args(actual,name)) };
        let Some(projected) = projected else { return Ok(false); };
        if projected.len()!=args.len() { return Ok(false); }
        for (value,wanted) in projected.iter().zip(args) {
            let proved = match wanted {
                JavaType::Wildcard(None) => !matches!(value, JavaType::Primitive(_)|JavaType::Void|JavaType::Unknown(_)),
                JavaType::Wildcard(Some(WildcardBound::Extends(upper))) => {
                    let actual_upper = match value {
                        JavaType::Wildcard(Some(WildcardBound::Extends(bound))) => bound.as_ref(),
                        JavaType::Wildcard(_) => return Ok(false),
                        other => other,
                    };
                    result_reference_assignment(actual_upper,upper,scope,symbols,facts)?
                }
                JavaType::Wildcard(Some(WildcardBound::Super(lower))) => {
                    let actual_lower = match value {
                        JavaType::Named{name,args} if args.is_empty() && scope.is_inference_capture(name) => scope.inference_capture_lower_bound(name),
                        JavaType::Wildcard(Some(WildcardBound::Super(bound))) => Some(bound.as_ref()),
                        JavaType::Wildcard(_) => None,
                        other => Some(other),
                    };
                    actual_lower.is_some_and(|bound| result_reference_assignment(lower,bound,scope,symbols,facts).unwrap_or(false))
                }
                other => invariant_equal(value,other,symbols,facts),
            };
            if !proved { return Ok(false); }
        }
        return Ok(true);
    }
    if let (JavaType::Array(a),JavaType::Array(b)) = (actual,target) {
        return Ok(array_component_conversion_allowed(a,b) && result_reference_assignment(a,b,scope,symbols,facts)?);
    }
    proved_result_assignment(actual,target,scope,symbols,facts)
}

fn constrain_result_argument(result: &JavaType, expected: &JavaType, variables: &HashSet<String>, solution: &mut HashMap<String,Bounds>, rigid: &HashMap<String,JavaType>, symbols: &ProgramSymbols, facts: &FactSet) -> Proof {
    match expected {
        JavaType::Wildcard(None) => Proof::Yes,
        JavaType::Wildcard(Some(WildcardBound::Extends(upper))) => match result {
            JavaType::Wildcard(Some(WildcardBound::Extends(bound))) => constrain_method_result(bound,upper,variables,solution,rigid,symbols,facts),
            JavaType::Wildcard(_) => Proof::Unproven("unproven result wildcard upper containment".into()),
            _ => constrain_method_result(result,upper,variables,solution,rigid,symbols,facts),
        },
        JavaType::Wildcard(Some(WildcardBound::Super(lower))) => match result {
            JavaType::Wildcard(Some(WildcardBound::Super(bound))) => constrain(lower,bound,variables,solution,rigid,symbols,facts,false),
            JavaType::Wildcard(_) => Proof::No,
            _ => constrain(lower,result,variables,solution,rigid,symbols,facts,false),
        },
        _ => constrain(expected,result,variables,solution,rigid,symbols,facts,true),
    }
}

/// Selected method result assignment contributes upper bounds. This is never
/// used to decide overload applicability/specificity. Generic owner arguments
/// remain invariant; only the outer reference/array relation is covariant.
fn constrain_method_result(result:&JavaType,expected:&JavaType,variables:&HashSet<String>,solution:&mut HashMap<String,Bounds>,rigid:&HashMap<String,JavaType>,symbols:&ProgramSymbols,facts:&FactSet)->Proof {
    if let JavaType::Nullable(inner)=result {return constrain_method_result(inner,expected,variables,solution,rigid,symbols,facts)}
    if let JavaType::Nullable(inner)=expected {return constrain_method_result(result,inner,variables,solution,rigid,symbols,facts)}
    if let JavaType::Named{name,args}=result && args.is_empty() && variables.contains(name) {
        if matches!(expected,JavaType::Primitive(_)) {
            // Integer can satisfy a double assignment by unboxing+widening;
            // this is not the reference-subtype constraint T <: Double.
            solution.entry(name.clone()).or_default().primitive_results.push(expected.clone());return Proof::Yes;
        }
        let upper=expected.clone();
        if matches!(upper,JavaType::Unknown(_)|JavaType::Void|JavaType::Wildcard(_)|JavaType::Intersection(_)) {
            return Proof::Unproven("unproven invocation result upper constraint".into());
        }
        solution.entry(name.clone()).or_default().uppers.push(upper);return Proof::Yes;
    }
    if let (JavaType::Array(component),JavaType::Array(target))=(result,expected) {
        if !array_component_conversion_allowed(component,target){return Proof::No}
        return constrain_method_result(component,target,variables,solution,rigid,symbols,facts);
    }
    if let JavaType::Named{name:target,args}=expected && !args.is_empty() {
        let projected=match result {
            JavaType::Named{name:actual,..}if same_resolved_nominal_owner(actual,target,symbols)=>Some(result.clone()),
            _=>match reference_projection(result,target,symbols,facts) {
                Ok(projected)=>projected.or_else(||symbols.source_supertype_args(result,target)).map(|args|JavaType::Named{name:target.clone(),args}),
                Err(reason)=>return Proof::Unproven(reason),
            },
        };
        if let Some(JavaType::Named { args: projected, .. })=projected {
            if projected.len()!=args.len() { return Proof::No; }
            for (result, expected) in projected.iter().zip(args) {
                match constrain_result_argument(result,expected,variables,solution,rigid,symbols,facts) { Proof::Yes=>{}, proof=>return proof }
            }
            return Proof::Yes;
        }
    }
    // Concrete/no-equation results are checked by the final assignment gate.
    Proof::Yes
}
// Applicability containment is distinct from directional overload specificity.
// Capture conversion changes an actual C<T, ?> into C<T, CAP>; the formal
// unbounded wildcard contains CAP without constraining the method binder T.
// Only immediate formal arguments participate: nested invariant C<List<?>>
// does not acquire covariance with C<List<String>> here.
fn constrain_invocation_argument(actual:&JavaType,target:&JavaType,variables:&HashSet<String>,solution:&mut HashMap<String,Bounds>,symbols:&ProgramSymbols,facts:&FactSet)->Proof {
    if let JavaType::Named{name,args}=target
        && args.iter().any(|arg| matches!(arg,JavaType::Wildcard(None))) {
        let projected=match actual {
            JavaType::Named{name:owner,args} if same_resolved_nominal_owner(owner,name,symbols)=>Some(args.clone()),
            _=>match reference_projection(actual,name,symbols,facts){
                Ok(value)=>value.or_else(||symbols.source_supertype_args(actual,name)),
                Err(reason)=>return Proof::Unproven(reason),
            },
        };
        if let Some(projected)=projected {
            if projected.len()!=args.len(){return Proof::Unproven("raw generic argument containment".into())}
            for (actual,target) in projected.iter().zip(args) {
                if matches!(target,JavaType::Wildcard(None)) {
                    if matches!(actual,JavaType::Primitive(_)|JavaType::Void|JavaType::Unknown(_)) {
                        return Proof::Unproven("unproved reference wildcard argument".into());
                    }
                    continue;
                }
                match constrain(actual,target,variables,solution,&HashMap::new(),symbols,facts,true){
                    Proof::Yes=>{},proof=>return proof,
                }
            }
            return Proof::Yes;
        }
    }
    constrain(actual,target,variables,solution,&HashMap::new(),symbols,facts,false)
}

fn constrain(a:&JavaType,b:&JavaType,variables:&HashSet<String>,solution:&mut HashMap<String,Bounds>,rigid:&HashMap<String,JavaType>,symbols:&ProgramSymbols,facts:&FactSet,equality:bool)->Proof {
    if a==b{return Proof::Yes}
    if matches!(a,JavaType::Wildcard(_)|JavaType::Intersection(_))||matches!(b,JavaType::Wildcard(_)|JavaType::Intersection(_)){return Proof::Unproven("wildcard/intersection specificity constraint".into())}
    if let JavaType::Named{name,args}=b && args.is_empty() && variables.contains(name) {
        if matches!(a,JavaType::Primitive(_)){return Proof::No}
        let bounds=solution.entry(name.clone()).or_default();
        if equality {
            if bounds.equalities.iter().any(|prior|!invariant_equal(a,prior,symbols,facts)){return Proof::No}
            bounds.equalities.push(a.clone());
        } else {bounds.lowers.push(a.clone());}
        return Proof::Yes;
    }
    if !equality && let JavaType::Named{name,args}=b && !args.is_empty()
        && let Some(projected)=match reference_projection(a,name,symbols,facts){Ok(value)=>value,Err(reason)=>return Proof::Unproven(reason)} {
        if projected.len()!=args.len(){return Proof::Unproven("raw native generic constraint".into())}
        for(a,b)in projected.iter().zip(args){match constrain(a,b,variables,solution,rigid,symbols,facts,true){Proof::Yes=>{},p=>return p}}
        return Proof::Yes;
    }
    if let (JavaType::Named{name:an,args:aa},JavaType::Named{name:bn,args:ba})=(a,b) {
        let same=same_resolved_nominal_owner(an,bn,symbols);
        if equality&&!same{return Proof::No}
        let projected=if same{Some(aa.clone())}else{match reference_projection(a,bn,symbols,facts){Ok(Some(value))=>Some(value),Ok(None)=>symbols.source_supertype_args(a,bn),Err(reason)=>return Proof::Unproven(reason)}};
        if let Some(projected)=projected && !ba.is_empty() {
            if projected.len()!=ba.len(){return Proof::Unproven("raw generic constraint".into())}
            for (a,b) in projected.iter().zip(ba) {match constrain(a,b,variables,solution,rigid,symbols,facts,true){Proof::Yes=>{},p=>return p}}
            return Proof::Yes;
        }
    }
    if let (JavaType::Array(a),JavaType::Array(b))=(a,b){
        if !array_component_conversion_allowed(a,b){return Proof::No}
        return constrain(a,b,variables,solution,rigid,symbols,facts,equality)
    }
    if equality {return if invariant_equal(a,b,symbols,facts){Proof::Yes}else{Proof::No}}
    subtype(a,b,rigid,symbols,facts,0)
}

#[derive(Clone, Copy)]
struct SpecificityView<'a> {
    declaration:&'a InvocationDeclaration,
    owner_substitutions:&'a [(String,JavaType)],
    caller_type_param_bounds:&'a [(String,JavaType)],
    phase:InvocationPhase,
}
fn specificity(a:&SelectedInvocation,b:&SelectedInvocation,count:usize,symbols:&ProgramSymbols,facts:&FactSet)->Proof {
    specificity_views(SpecificityView{declaration:&a.declaration,owner_substitutions:&a.owner_substitutions,caller_type_param_bounds:&a.caller_type_param_bounds,phase:a.phase},
        SpecificityView{declaration:&b.declaration,owner_substitutions:&b.owner_substitutions,caller_type_param_bounds:&b.caller_type_param_bounds,phase:b.phase},count,symbols,facts)
}
fn specificity_views(a:SpecificityView<'_>,b:SpecificityView<'_>,count:usize,symbols:&ProgramSymbols,facts:&FactSet)->Proof {
    let mut rigid=a.caller_type_param_bounds.iter().cloned().collect::<HashMap<_,_>>();
    let mut first:HashMap<String,JavaType>=a.owner_substitutions.iter().cloned().collect();
    let mut second:HashMap<String,JavaType>=b.owner_substitutions.iter().cloned().collect();
    let mut vars=HashSet::new();
    for (i,n) in a.declaration.type_params.iter().enumerate(){first.insert(n.clone(),JavaType::Named{name:format!("__specificity#first#{i}"),args:vec![]});}
    for n in &a.declaration.type_params {let JavaType::Named{name,..}=&first[n] else{unreachable!()};rigid.insert(name.clone(),substitute_method_type_variables(&bound_for(n,&a.declaration),&first));}
    for(i,n)in b.declaration.type_params.iter().enumerate(){let name=format!("__specificity#second#{i}");vars.insert(name.clone());second.insert(n.clone(),JavaType::Named{name,args:vec![]});}
    let aparams=a.declaration.declared_params.iter().map(|p|{let mut p=p.clone();p.ty=substitute_method_type_variables(&p.ty,&first);p}).collect::<Vec<_>>();
    let bparams=b.declaration.declared_params.iter().map(|p|{let mut p=p.clone();p.ty=substitute_method_type_variables(&p.ty,&second);p}).collect::<Vec<_>>();
    // Including the declared component handles zero-tail invocations. Different
    // prefixes need the extra component constraint even with no actual tail.
    if a.phase==InvocationPhase::VariableArity && aparams.len()!=bparams.len() {
        return Proof::Unproven("different-prefix variable-arity specificity requires declaration constraints".into());
    }
    let n=if a.phase==InvocationPhase::VariableArity{if bparams.len()==count+1 {count+1}else{count}}else{count};
    let Some(ap)=aligned(&aparams,n,a.phase)else{return Proof::No};
    let Some(bp)=aligned(&bparams,n,b.phase)else{return Proof::No};
    let mut solution=HashMap::new();
    for(a,b)in ap.iter().zip(&bp){match constrain(&a.ty,&b.ty,&vars,&mut solution,&rigid,symbols,facts,false){Proof::Yes=>{},p=>return p}}
    for n in &b.declaration.type_params {
        let JavaType::Named{name,..}=&second[n]else{unreachable!()};
        let bound=substitute_method_type_variables(&bound_for(n,&b.declaration),&second);
        if vars.iter().any(|n|contains_type_parameter(&bound,n)){return Proof::Unproven("dependent generic specificity bound".into())}
        let constraints=solution.get(name);
        let candidate=if let Some(equal)=constraints.and_then(|c|c.equalities.first()) {equal.clone()}
            else if let Some(lowers)=constraints.map(|c|&c.lowers).filter(|l|!l.is_empty()) {
                let mut chosen=lowers[0].clone();
                for lower in &lowers[1..] {
                    match (subtype(lower,&chosen,&rigid,symbols,facts,0),subtype(&chosen,lower,&rigid,symbols,facts,0)) {
                        (Proof::Yes,_)=>{},(_,Proof::Yes)=>chosen=lower.clone(),
                        _=>{
                            // Specificity asks whether the SECOND declaration
                            // has a satisfying substitution, not for the LUB
                            // used to type an actual invocation. Its proper,
                            // independent declared upper bound is a witness;
                            // every lower/equality is still proved below.
                            chosen=bound.clone();break;
                        },
                    }
                }
                chosen
            }else{bound.clone()};
        if let Some(constraints)=constraints {
            for lower in &constraints.lowers {match subtype(lower,&candidate,&rigid,symbols,facts,0){Proof::Yes=>{},p=>return p}}
            if constraints.equalities.iter().any(|t|!invariant_equal(t,&candidate,symbols,facts)){return Proof::No}
        }
        match subtype(&candidate,&bound,&rigid,symbols,facts,0){Proof::Yes=>{},p=>return p}
    }
    Proof::Yes
}

fn choose<'a,T>(candidates:&[&'a T],actual:&[JavaType],symbols:&ProgramSymbols,facts:&FactSet,mut eval:impl FnMut(&T,InvocationPhase)->Result<Option<SelectedInvocation>,String>)->Result<Option<(&'a T,SelectedInvocation)>,String>{
    for phase in [InvocationPhase::StrictFixed,InvocationPhase::LooseFixed,InvocationPhase::VariableArity] {
        let mut applicable=Vec::new();let mut unknown=None;
        for candidate in candidates {match eval(candidate,phase){Ok(Some(receipt))=>applicable.push((*candidate,receipt)),Ok(None)=>{},Err(e)=>unknown=Some(e)}}
        if let Some(e)=unknown{return Err(e)}
        if applicable.is_empty(){continue}
        if applicable.len()==1{return Ok(applicable.pop())}
        if applicable.iter().any(|(_,r)|!r.pending_poly_arguments.is_empty()) {return Err("unproven invocation specificity for poly expression competitors".into())}
        let mut winners=Vec::new();let mut unproven=None;
        for (i,(_,a))in applicable.iter().enumerate(){
            let mut dominates=true;
            for(j,(_,b))in applicable.iter().enumerate(){if i==j{continue}
                let forward=specificity(a,b,actual.len(),symbols,facts);
                let reverse=specificity(b,a,actual.len(),symbols,facts);
                match(forward,reverse){
                    (Proof::Yes,Proof::No)=>{},
                    (Proof::Unproven(e),_)|(_,Proof::Unproven(e))=>{unproven=Some(e);dominates=false},
                    _=>dominates=false,
                }
            }
            if dominates{winners.push(i)}
        }
        if let [index]=winners.as_slice(){return Ok(Some(applicable.swap_remove(*index)))}
        if let Some(e)=unproven{return Err(format!("unproven invocation specificity: {e}"))}
        if applicable.iter().any(|(_,r)|r.argument_coercions.iter().any(|e|matches!(e.kind,crate::java_ir::JavaCoercionKind::LambdaAdaptation|crate::java_ir::JavaCoercionKind::MethodReferenceAdaptation))){return Err("unproven expression-sensitive functional specificity".into())}
        return Err(format!("ambiguous invocation in {phase:?} for {actual:?}"));
    }
    Ok(None)
}

// Diagnostic context does not participate in phase selection or applicability.
fn candidate_failure_context(
    message: String,
    declaration: &InvocationDeclaration,
    phase: InvocationPhase,
    owner: &HashMap<String, JavaType>,
    explicit: &HashMap<String, JavaType>,
) -> String {
    let mut owner = owner.iter().collect::<Vec<_>>();
    owner.sort_by(|a, b| a.0.cmp(b.0));
    let mut explicit = explicit.iter().collect::<Vec<_>>();
    explicit.sort_by(|a, b| a.0.cmp(b.0));
    let parameters = declaration.declared_params.iter()
        .map(|p| (&p.ty, p.is_varargs)).collect::<Vec<_>>();
    format!("{message}; candidate={}::{}; phase={phase:?}; declared_parameters={parameters:?}; owner_bindings={owner:?}; explicit_bindings={explicit:?}", declaration.declaring_type, declaration.java_name)
}

pub(super) fn methods<'a>(candidates:&[&'a MethodSymbol],actual:&[JavaType],symbols:&ProgramSymbols,facts:&FactSet,receiver:Option<&JavaType>,scope:&TypeEnv,explicit:&[JavaType],expressions:Option<(&[Expr],&str)>)->Result<Option<(&'a MethodSymbol,SelectedInvocation)>,String>{
    methods_with_target(candidates,actual,symbols,facts,receiver,scope,explicit,expressions,None)
}

/// Publish one selected invocation's usable Java result value, without
/// changing its receiver/input substitutions or manufacturing capture rows.
/// Only a direct OWNER binder's existential value is projected; invariant
/// generic/array children and independent method binders remain untouched.
pub(super) fn selected_result_read_type(receipt: &SelectedInvocation, declared: &JavaType) -> JavaType {
    let produced = inference_capture::captured_result_type(receipt, declared);
    if !receipt.structurally_valid() { return produced; }
    fn read(receipt: &SelectedInvocation, declared: &JavaType, produced: JavaType) -> JavaType {
        if let JavaType::Nullable(inner) = produced {
            let declared = match declared { JavaType::Nullable(inner) => inner.as_ref(), other => other };
            return JavaType::Nullable(Box::new(read(receipt, declared, *inner)));
        }
        let JavaType::Named { name, args } = declared else { return produced; };
        if !args.is_empty() || receipt.declaration.type_params.contains(name) { return produced; }
        let Some(index) = receipt.declaration.owner_type_params.iter().position(|owner| owner == name) else { return produced; };
        let JavaType::Wildcard(bound) = &produced else { return produced; };
        // This exact substitution is the selected receiver's owner argument,
        // not a caller/callee method-variable result inferred from a target.
        if !receipt.owner_substitutions.iter().any(|(owner, actual)| owner == name && crate::types::without_nullable(actual) == &produced) { return produced; }
        let substitutions = receipt.substitutions.iter().cloned().collect();
        let upper = receipt.declaration.owner_type_param_bounds.get(index)
            .and_then(Option::as_ref)
            .map(|upper| substitute_method_type_variables(upper, &substitutions))
            .unwrap_or(JavaType::Named { name: "java.lang.Object".into(), args: vec![] });
        inference_capture::wildcard_value_bounds(bound, upper).0
    }
    read(receipt, declared, produced)
}

// Potential applicability is private declaration-level evidence, never a
// completed invocation receipt. Unknown competitors remain in specificity.
pub(super) fn methods_with_target<'a>(candidates:&[&'a MethodSymbol],actual:&[JavaType],symbols:&ProgramSymbols,facts:&FactSet,receiver:Option<&JavaType>,scope:&TypeEnv,explicit_types:&[JavaType],expressions:Option<(&[Expr],&str)>,expected:Option<&JavaType>)->Result<Option<(&'a MethodSymbol,SelectedInvocation)>,String>{
    // `var`/unresolved slots are not a Java assignment target and add no
    // invocation-type constraint. The resolved call still needs its own proof.
    let expected=expected.filter(|target|!matches!(target,JavaType::Unknown(_)));
    struct Candidate<'a> {
        method:&'a MethodSymbol,
        declaration:InvocationDeclaration,
        owner:HashMap<String,JavaType>,
        explicit:HashMap<String,JavaType>,
        owner_rows:Vec<(String,JavaType)>,
        uncertainty:Option<String>,
    }
    let caller=scope.type_parameter_names().into_iter().map(|name|{
        let bound=scope.type_param_bound(&name).cloned().unwrap_or(JavaType::Named{name:"java.lang.Object".into(),args:vec![]});(name,bound)
    }).collect::<Vec<_>>();
    for phase in [InvocationPhase::StrictFixed,InvocationPhase::LooseFixed,InvocationPhase::VariableArity] {
        let mut potential=Vec::new();
        for m in candidates {
            let declaration=InvocationDeclaration{rust_name:m.rust_name.clone(),declaring_type:m.declaring_type.clone(),java_name:m.java_name.clone(),declared_params:m.params.clone(),owner_type_params:m.owner_type_params.clone(),owner_type_param_bounds:m.owner_type_param_bounds.clone(),type_params:m.method_type_params.clone(),type_param_bounds:m.method_type_param_bounds.clone()};
            let owner=receiver_type_substitutions(m,receiver,symbols);
            let explicit=m.method_type_params.iter().cloned().zip(explicit_types.iter().cloned()).collect();
            let frame=MethodInference{result:&m.return_type,expected:None,expressions,final_inference:false};
            let evaluated=evaluate(&declaration,&owner,&explicit,actual,scope,symbols,facts,phase,Some(frame));
            let uncertainty=match evaluated {
                Ok(None)=>continue,
                Ok(Some(mut receipt))=>{
                    if let Some((args,current))=expressions {
                        match finish_poly(&mut receipt,args,current,symbols,scope,facts){
                            Ok(())=>None,Err(reason)if reason.starts_with("refuted ")=>continue,Err(reason)=>Some(reason),
                        }
                    }else{None}
                }
                Err(reason)if reason.starts_with("refuted ")=>continue,
                Err(reason)=>Some(reason),
            };
            let mut owner_rows=owner.iter().map(|(n,t)|(n.clone(),t.clone())).collect::<Vec<_>>();owner_rows.sort_by(|a,b|a.0.cmp(&b.0));
            potential.push(Candidate{method:m,declaration,owner,explicit,owner_rows,uncertainty});
        }
        if potential.is_empty(){continue;}
        fn view<'c>(c:&'c Candidate<'_>,caller:&'c [(String,JavaType)],phase:InvocationPhase)->SpecificityView<'c> {
            SpecificityView{declaration:&c.declaration,owner_substitutions:&c.owner_rows,caller_type_param_bounds:caller,phase}
        }
        let selected=if potential.len()==1{0}else{
            let mut winners=Vec::new();
            for (i,a)in potential.iter().enumerate(){
                if potential.iter().enumerate().all(|(j,b)|i==j||matches!(
                    (specificity_views(view(a,&caller,phase),view(b,&caller,phase),actual.len(),symbols,facts),specificity_views(view(b,&caller,phase),view(a,&caller,phase),actual.len(),symbols,facts)),
                    (Proof::Yes,Proof::No))) {winners.push(i);}
            }
            if winners.len()!=1 {
                if let Some(reason)=potential.iter().find_map(|c|c.uncertainty.as_ref()) {return Err(format!("unproven invocation competitors: {reason}"));}
                return Err(format!("ambiguous invocation in {phase:?} for {actual:?}"));
            }
            winners[0]
        };
        let selected=&potential[selected];
        // The selected declaration is fixed before its target type participates
        // in inference. A contextual failure NEVER retries another overload.
        let frame=MethodInference{result:&selected.method.return_type,expected,expressions,final_inference:true};
        let mut receipt=evaluate(&selected.declaration,&selected.owner,&selected.explicit,actual,scope,symbols,facts,phase,Some(frame))
            .map_err(|reason|candidate_failure_context(reason,&selected.declaration,phase,&selected.owner,&selected.explicit))?
            .ok_or_else(||candidate_failure_context("selected invocation is incompatible after target inference".into(),&selected.declaration,phase,&selected.owner,&selected.explicit))?;
        if let Some((args,current))=expressions {finish_poly(&mut receipt,args,current,symbols,scope,facts)
            .map_err(|reason|candidate_failure_context(reason,&selected.declaration,phase,&selected.owner,&selected.explicit))?;}
        if let Some(expected)=expected {
            let result=selected_result_read_type(&receipt,&selected.method.return_type);
            if !scoped_argument_compatible(&result,expected,scope,symbols,facts)? {
                return Err("selected invocation return is incompatible with destination".into());
            }
            match argument_conversion(&result,expected,scope,symbols,facts)? {
                Some((OverloadArgumentConversion::UnknownFallback|OverloadArgumentConversion::GenericInference
                    |OverloadArgumentConversion::LambdaToFunctionalInterface|OverloadArgumentConversion::MethodReferenceToFunctionalInterface,_))
                    =>return Err("unproven selected invocation return conversion".into()),
                None=>return Err("selected invocation return is incompatible with destination".into()),
                Some(_)=>{},
            }
        }
        return Ok(Some((selected.method,receipt)));
    }
    Ok(None)
}
pub(super) fn constructors<'a>(candidates:&[&'a ConstructorSymbol],actual:&[JavaType],symbols:&ProgramSymbols,facts:&FactSet,constructed:Option<&JavaType>,scope:&TypeEnv)->Result<Option<(&'a ConstructorSymbol,SelectedInvocation)>,String>{
    choose(candidates,actual,symbols,facts,|c,phase|{
        let owner_params=symbols.type_params_for(&c.declaring_type).unwrap_or(&[]);
        let declaration=InvocationDeclaration{rust_name:c.rust_name.clone(),declaring_type:c.declaring_type.clone(),java_name:"<init>".into(),declared_params:c.params.clone(),owner_type_params:owner_params.to_vec(),owner_type_param_bounds:symbols.type_param_bounds_for(&c.declaring_type).unwrap_or(&[]).to_vec(),type_params:c.type_params.clone(),type_param_bounds:c.type_param_bounds.clone()};
        let owner=if let Some(JavaType::Named{args,..})=constructed{owner_type_argument_substitutions(owner_params,&c.type_params,args,symbols.type_param_bounds_for(&c.declaring_type).unwrap_or(&[]))}else{HashMap::new()};
        evaluate(&declaration,&owner,&HashMap::new(),actual,scope,symbols,facts,phase,None).map_err(|message| candidate_failure_context(message, &declaration, phase, &owner, &HashMap::new()))
    })
}

pub(super) fn report(params:&[Param],param_types:&[JavaType],actual:&[JavaType],symbols:&ProgramSymbols,facts:&FactSet)->OverloadApplicabilityReport {
    let params=params.iter().zip(param_types).map(|(p,t)|{let mut p=p.clone();p.ty=t.clone();p}).collect();
    let declaration=InvocationDeclaration{rust_name:String::new(),declaring_type:String::new(),java_name:String::new(),declared_params:params,
        owner_type_params:vec![],owner_type_param_bounds:vec![],type_params:vec![],type_param_bounds:vec![]};
    for phase in [InvocationPhase::StrictFixed,InvocationPhase::LooseFixed,InvocationPhase::VariableArity]{
        match evaluate(&declaration,&HashMap::new(),&HashMap::new(),actual,&TypeEnv::new(),symbols,facts,phase,None){
            Ok(Some(selected))=>{
                if !selected.pending_poly_arguments.is_empty(){return OverloadApplicabilityReport{phase:None,mode:None,score:None,arguments:vec![],rejections:vec![OverloadRejectionReason::UnprovenInvocation{message:"poly expression body is unavailable to type-only report".into()}]}}
                let mut arguments=Vec::new();
                for e in selected.argument_coercions {let (conversion,score)=argument_conversion(&e.actual,&e.target,&TypeEnv::new(),symbols,facts).ok().flatten().expect("same selected argument conversion proof");arguments.push(OverloadArgumentApplicability{arg_index:e.arg_index,actual:e.actual,target:e.target,conversion,score});}
                return OverloadApplicabilityReport{phase:Some(phase),mode:Some(if phase==InvocationPhase::VariableArity{OverloadApplicabilityMode::VariableArity}else{OverloadApplicabilityMode::FixedArity}),score:Some(arguments.iter().map(|a|a.score).sum()),arguments,rejections:vec![]};
            }
            Ok(None)=>{},Err(message)=>return OverloadApplicabilityReport{phase:None,mode:None,score:None,arguments:vec![],rejections:vec![OverloadRejectionReason::UnprovenInvocation{message}]},
        }
    }
    OverloadApplicabilityReport{phase:None,mode:None,score:None,arguments:vec![],rejections:vec![OverloadRejectionReason::UnprovenInvocation{message:"no applicable Java invocation phase".into()}]}
}

pub(super) fn actual_params(receipt:&SelectedInvocation)->Vec<Param>{
    receipt.argument_targets.iter().enumerate().map(|(index,ty)|{
        let formal=match receipt.layout{InvocationLayout::Fixed=>index,InvocationLayout::ExpandedVarargs{fixed_count,..}=>index.min(fixed_count)};
        let mut p=receipt.instantiated_params[formal].clone();p.ty=ty.clone();p.is_varargs=false;p
    }).collect()
}

fn sam(ty:&JavaType,symbols:&ProgramSymbols,facts:&FactSet)->Option<(Vec<JavaType>,JavaType)>{
    if let Some(method)=symbols.source_functional_interface_method(ty){
        let subst=functional_interface_type_substitutions(ty,symbols);
        return Some((method.params.iter().map(|p|substitute_method_type_variables(&p.ty,&subst)).collect(),substitute_method_type_variables(&method.return_type,&subst)))
    }
    let JavaType::Named{name,args}=ty else{return None};
    if symbols.source_type_kind(name).is_some(){return None}
    if !allows_native_owner(name,symbols,facts){return None}
    let key=crate::stdlib::canonical_external_receiver_type_key(name);
    let simple=key.rsplit('.').next().unwrap_or(&key);
    let native_name=match simple {
        "Runnable"|"Comparable"|"Iterable"=>format!("java.lang.{simple}"),
        "Comparator"=>"java.util.Comparator".into(),
        _=>format!("java.util.function.{simple}"),
    };
    if name.contains('.')&&name!=&native_name{return None}
    if !allows_native_owner(&native_name,symbols,facts){return None}
    let native=JavaType::Named{name:native_name,args:args.clone()};
    let shape=crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(&native)?;
    Some((shape.input_types(args)?,shape.return_type(args)?))
}
fn poly_result(expr:&Expr,target:&JavaType,current:&str,symbols:&ProgramSymbols,env:&TypeEnv,facts:&FactSet)->Result<(),String>{
    if matches!(expr,Expr::Lambda{..}|Expr::MethodReference{..}){return validate_poly(expr,target,current,symbols,env,facts)}
    let actual=infer_resolver_expr_type_with_facts(expr,current,symbols,env,&ResolverExternalFacts::new(facts));
    if *target==JavaType::Void {
        return if matches!(expr,Expr::Call{..}|Expr::New{..}|Expr::Unary{op:crate::java_ir::UnaryOp::PreInc|crate::java_ir::UnaryOp::PreDec|crate::java_ir::UnaryOp::PostInc|crate::java_ir::UnaryOp::PostDec,..}|Expr::Binary{op:crate::java_ir::BinaryOp::Assign|crate::java_ir::BinaryOp::CompoundAssign(_),..})||actual==JavaType::Void {Ok(())}else{Err("refuted expression is not void-compatible lambda statement expression".into())}
    }
    match argument_conversion(&actual,target,env,symbols,facts)? {
        Some((OverloadArgumentConversion::UnknownFallback|OverloadArgumentConversion::GenericInference|OverloadArgumentConversion::LambdaToFunctionalInterface|OverloadArgumentConversion::MethodReferenceToFunctionalInterface,_))=>Err(format!("unproven lambda return conversion {actual:?} -> {target:?}")),
        None=>Err(format!("refuted lambda return conversion {actual:?} -> {target:?}")),
        Some(_)=>Ok(()),
    }
}
fn validate_lambda_block(block:&Block,result:&JavaType,current:&str,symbols:&ProgramSymbols,env:&TypeEnv,facts:&FactSet)->Result<bool,String>{
    let mut local=env.clone();let mut terminal=false;
    for stmt in &block.statements {
        terminal=match stmt {
            Stmt::VarDecl{name,ty,initializer,..}=>{
                let ty=if matches!(ty,JavaType::Unknown(_)){initializer.as_ref().map(|e|infer_resolver_expr_type_with_facts(e,current,symbols,&local,&ResolverExternalFacts::new(facts))).unwrap_or(ty.clone())}else{ty.clone()};
                local.insert_local(name.clone(),ty);false
            }
            Stmt::Return(Some(expr))=>{if *result==JavaType::Void{return Err("refuted value-return statement in void SAM block".into())}poly_result(expr,result,current,symbols,&local,facts)?;true}
            Stmt::Return(None)=>{if *result!=JavaType::Void{return Err("refuted missing lambda result".into())}true}
            Stmt::Throw(_)=>true,
            Stmt::Block(block)=>validate_lambda_block(block,result,current,symbols,&local,facts)?,
            Stmt::If{then_block,else_block,..}=>{
                let a=validate_lambda_block(then_block,result,current,symbols,&local,facts)?;
                let b=if let Some(block)=else_block{validate_lambda_block(block,result,current,symbols,&local,facts)?}else{false};a&&b
            }
            _=>{
                // Complex completion is unsupported, but a value-return in a
                // void callback cannot be hidden inside a loop/try either.
                let wrapper=Block{statements:vec![stmt.clone()]};let mut error=None;
                crate::semantic_analysis::walk_block_stmts(&wrapper,&mut |stmt|if let Stmt::Return(value)=stmt{
                    let check=match value{Some(_)if *result==JavaType::Void=>Err("refuted value-return statement in void SAM block".into()),Some(expr)=>poly_result(expr,result,current,symbols,&local,facts),None if *result==JavaType::Void=>Ok(()),None=>Err("refuted missing lambda result".into())};
                    if let Err(e)=check{error=Some(e)}
                });if let Some(e)=error{return Err(e)}false
            }
        };
    }
    Ok(terminal)
}
// A native lowering classifier is not a Java signature inventory. These
// descriptors cover exactly the audited production boundary: both static
// java.lang.Math members have descriptor (D)D and declare no checked throws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NativePolyDescriptor { MathFloor, MathCeil }
#[derive(Debug)]
struct NativeStaticPolyProof {
    descriptor: NativePolyDescriptor,
    phase: InvocationPhase,
    input: JavaCoercionEvidence,
    result: JavaCoercionEvidence,
}

fn native_static_poly_proof(
    owner: &str, method: &str, receiver: Option<&Expr>, inputs: &[JavaType],
    result: &JavaType, current: &str, symbols: &ProgramSymbols,
    env: &TypeEnv, facts: &FactSet,
) -> Result<Option<NativeStaticPolyProof>, String> {
    // Do not convert a value-bound, binder-bound, or lexical SOURCE name into
    // a static platform owner. Exact qualified owners and explicit imports
    // still pass the ordinary native call planner's independent guards below.
    if env.is_type_parameter_name(owner)
        || method_reference_target_type(owner, env, symbols).is_some()
        || symbols.lexical_source_type_name(owner, current).is_some()
        || receiver.is_some_and(|receiver| receiver != &crate::parser::parse_expr(owner))
    { return Ok(None); }
    let selected_owner = env.static_type_alias(owner).unwrap_or(owner);
    if !matches!(selected_owner, "Math" | "java.lang.Math")
        || !allows_native_owner("java.lang.Math", symbols, facts)
    { return Ok(None); }
    let descriptor = match method {
        "floor" => NativePolyDescriptor::MathFloor,
        "ceil" => NativePolyDescriptor::MathCeil,
        _ => return Ok(None),
    };
    if inputs.len() != 1 {
        return Err("refuted native Math method-reference arity: descriptor requires one double parameter".into());
    }
    let mut local = env.clone();
    let argument_name = "__java_native_poly_argument";
    local.insert_local(argument_name, inputs[0].clone());
    let argument = Expr::Var(argument_name.into(), Default::default());
    let lexical = crate::parser::parse_expr(owner);
    let index = facts.external_lookup_index();
    let planned = crate::call_plan::plan_call_target_with_external_index_and_args(
        Some(&lexical), method, std::slice::from_ref(&argument), None,
        facts, &index, &local,
    );
    let selected = match planned {
        crate::call_plan::CallTargetPlan::NativeJavaStatic {
            method: crate::call_plan::NativeJavaStaticMethod::MathFloor,
        } => NativePolyDescriptor::MathFloor,
        crate::call_plan::CallTargetPlan::NativeJavaStatic {
            method: crate::call_plan::NativeJavaStaticMethod::MathCeil,
        } => NativePolyDescriptor::MathCeil,
        _ => return Ok(None),
    };
    if selected != descriptor { return Ok(None); }
    let parameter = JavaType::Primitive(PrimitiveType::Double);
    let Some((conversion, _)) = argument_conversion(&inputs[0], &parameter, env, symbols, facts)?
    else { return Err("refuted native Math method-reference input conversion".into()); };
    let phase = match conversion {
        OverloadArgumentConversion::Exact | OverloadArgumentConversion::PrimitiveWidening => InvocationPhase::StrictFixed,
        OverloadArgumentConversion::Unboxing => {
            // Java loose applicability is known, but the existing Math call
            // consumer has no formal double slot proving nullable unboxing.
            // Do not erase the invocation-time null/error boundary.
            return Err("unproven native Math method-reference loose unboxing consumer".into());
        }
        _ => return Err("unproven native Math method-reference input adaptation".into()),
    };
    if *result == JavaType::Void {
        return Err("unproven native Math method-reference discarded-result consumer".into());
    }
    let Some((return_conversion, _)) = argument_conversion(&parameter, result, env, symbols, facts)?
    else { return Err("refuted native Math method-reference result conversion".into()); };
    if !matches!(return_conversion, OverloadArgumentConversion::Exact) {
        // Result boxing/discarding is a separate consumer obligation; a Java
        // conversion proof alone must not certify a bare Rust f64 closure.
        return Err("unproven native Math method-reference result adaptation consumer".into());
    }
    Ok(Some(NativeStaticPolyProof {
        descriptor, phase,
        input: JavaCoercionEvidence {
            arg_index: 0, actual: inputs[0].clone(), target: parameter.clone(),
            kind: java_coercion_kind_from_overload_conversion(conversion),
        },
        result: JavaCoercionEvidence {
            arg_index: 0, actual: parameter, target: result.clone(),
            kind: java_coercion_kind_from_overload_conversion(return_conversion),
        },
    }))
}

fn validate_poly(expr:&Expr,target:&JavaType,current:&str,symbols:&ProgramSymbols,env:&TypeEnv,facts:&FactSet)->Result<(),String>{
    let (inputs,result)=sam(target,symbols,facts).ok_or("unproven functional interface contract")?;
    match expr {
        Expr::Lambda{params,body, ..}=>{
            if params.len()!=inputs.len(){return Err("refuted lambda parameter arity does not match selected SAM".into())}
            let mut local=env.clone();
            for (p,t) in params.iter().zip(inputs){
                if p.ty.as_ref().is_some_and(|written|!invariant_equal(written,&t,symbols,facts)){return Err("refuted lambda parameter type differs from selected SAM".into())}
                local.insert_local(p.name.clone(),t);
            }
            lambda_source_throws::validate(body,target,current,symbols,&local,facts)?;
            match body {
                LambdaBody::Expr(expr)=>poly_result(expr,&result,current,symbols,&local,facts),
                LambdaBody::Block(block)=>{
                    let terminal=validate_lambda_block(block,&result,current,symbols,&local,facts)?;
                    if result!=JavaType::Void&&!terminal{return Err("unproven lambda block completion".into())}
                    Ok(())
                }
            }
        }
        Expr::MethodReference{target:owner,method,receiver, ..}=>{
            if method == "new" {
                if receiver.is_some() { return Err("unproven constructor-reference expression receiver".into()); }
                if array_constructor_reference_selection(owner,target,&inputs,current,symbols,env,facts)?.is_some() { return Ok(()); }
                return source_constructor_reference_selection(owner,target,&inputs,current,symbols,env,facts)?
                    .map(|_|()).ok_or_else(||"unproven non-source constructor reference".into());
            }
            let Some(selected)=resolve_source_method_reference_with_symbols(owner,method,&inputs,current,symbols,env,facts) else {
                return native_static_poly_proof(owner,method,receiver.as_deref(),&inputs,&result,current,symbols,env,facts)?
                    .map(|_| ()).ok_or_else(|| "unproven method-reference applicability".into());
            };
            if result==JavaType::Void{return Ok(())}
            match argument_conversion(&selected.return_type,&result,env,symbols,facts)? {
                Some((OverloadArgumentConversion::UnknownFallback|OverloadArgumentConversion::GenericInference|OverloadArgumentConversion::LambdaToFunctionalInterface|OverloadArgumentConversion::MethodReferenceToFunctionalInterface,_))|None=>Err("unproven method-reference result".into()),Some(_)=>Ok(()),
            }
        }
        Expr::Ternary{then_expr,else_expr,..}=>{validate_poly(then_expr,target,current,symbols,env,facts)?;validate_poly(else_expr,target,current,symbols,env,facts)},
        _=>Err("poly invocation argument changed expression kind".into()),
    }
}
pub(super) fn finish_poly(receipt:&mut SelectedInvocation,args:&[Expr],current:&str,symbols:&ProgramSymbols,env:&TypeEnv,facts:&FactSet)->Result<(),String>{
    if let Some(reason)=&receipt.validation_error{return Err(reason.clone())}
    for index in receipt.pending_poly_arguments.clone(){
        let arg=args.get(index).ok_or("poly argument index missing")?;
        validate_poly(arg,&receipt.argument_targets[index],current,symbols,env,facts)?;
    }
    receipt.pending_poly_arguments.clear();Ok(())
}

pub(super) fn refresh_constructor(old:&SelectedInvocation,constructed:&JavaType,actual:&[JavaType],symbols:&ProgramSymbols,facts:&FactSet)->Result<SelectedInvocation,String>{
    if let Some(e)=&old.validation_error{return Err(e.clone())}
    let mut scope=TypeEnv::new();for (n,b) in &old.caller_type_param_bounds{scope.insert_type_param_bound(n.clone(),b.clone());}
    let owner=if let JavaType::Named{args,..}=constructed{
        if args.len()!=old.declaration.owner_type_params.len() {
            // Preserve the existing raw compatibility route; it is not diamond inference.
            owner_type_argument_substitutions(&old.declaration.owner_type_params,&old.declaration.type_params,args,&old.declaration.owner_type_param_bounds)
        } else { old.declaration.owner_type_params.iter().cloned().zip(args.iter().cloned()).collect() }
    }else{return Err("constructor target is no longer nominal".into())};
    let formal_owner=owner.iter().filter(|(name,_)|!old.declaration.type_params.contains(name)).map(|(name,ty)|(name.clone(),ty.clone())).collect();
    let explicit=old.substitutions.iter().filter(|(n,_)|old.declaration.type_params.contains(n)).cloned().collect();
    let Some(mut updated)=evaluate(&old.declaration,&formal_owner,&explicit,actual,&scope,symbols,facts,old.phase,None)? else{return Err("selected constructor no longer applicable in its certified phase".into())};
    updated.owner_substitutions=owner.into_iter().collect();
    updated.owner_substitutions.sort_by(|a,b|a.0.cmp(&b.0));
    updated.inference_witnesses.extend(old.inference_witnesses.iter().filter(|name|name.starts_with("constructor-owner:")).cloned());
    if std::mem::discriminant(&updated.layout)!=std::mem::discriminant(&old.layout){return Err("selected constructor invocation layout changed".into())}
    // Already-targeted poly arguments keep the same Java adaptation proof if
    // their selected actual target is unchanged. Changed targets need replay.
    if old.pending_poly_arguments.is_empty() && old.argument_targets==updated.argument_targets{updated.pending_poly_arguments.clear();}
    Ok(updated)
}

pub(super) fn refresh_call_result_target(old:&SelectedInvocation,result:&JavaType,expected:&JavaType,explicit_types:&[JavaType],expressions:(&[Expr],&str),scope:&TypeEnv,symbols:&ProgramSymbols,facts:&FactSet)->Result<SelectedInvocation,String>{
    if !old.structurally_valid(){return Err("stale selected invocation before result targeting".into())}
    // structurally_valid proves the coercion rows are ordered by actual index;
    // zero rows are valid for a zero-tail expanded invocation.
    if !old.argument_coercions.iter().enumerate().all(|(i,e)|e.arg_index==i){return Err("unordered selected invocation arguments".into())}
    let owner=old.owner_substitutions.iter().cloned().collect();
    let captures = inference_capture::CapturedArguments::replay(old,scope,symbols)?;
    let scope = captures.as_ref().map_or(scope, |capture| &capture.scope);
    let mut explicit: HashMap<_,_> = old.declaration.type_params.iter().cloned().zip(explicit_types.iter().cloned()).collect();
    if let Some(evidence) = &old.capture {
        for (name,ty) in &evidence.semantic_substitutions {
            if old.inference_witnesses.contains(name) && old.declaration.type_params.contains(name) {
                if explicit.get(name).is_some_and(|written| written!=ty) { return Err("changed explicit invocation capture witness".into()); }
                explicit.insert(name.clone(),ty.clone());
            }
        }
    }
    let actual = captures.as_ref().map_or_else(|| old.argument_coercions.iter().map(|e|e.actual.clone()).collect::<Vec<_>>(), |capture| capture.types.clone());
    let frame=MethodInference{result,expected:Some(expected),expressions:Some(expressions),final_inference:true};
    let Some(mut updated)=evaluate(&old.declaration,&owner,&explicit,&actual,scope,symbols,facts,old.phase,Some(frame))?else{return Err("selected invocation no longer meets result target".into())};
    if std::mem::discriminant(&updated.layout)!=std::mem::discriminant(&old.layout){return Err("result target changed selected invocation layout".into())}
    finish_poly(&mut updated,expressions.0,expressions.1,symbols,scope,facts)?;
    let produced=selected_result_read_type(&updated,result);
    let assignment = if captures.is_some() {
        result_reference_assignment(&produced,expected,scope,symbols,facts)?
    } else {
        scoped_argument_compatible(&produced,expected,scope,symbols,facts)? && proved_result_assignment(&produced,expected,scope,symbols,facts)?
    };
    if !assignment { return Err("selected invocation result is incompatible with destination".into()); }
    if let Some(captures) = captures { captures.restore_receipt(&mut updated); }
    Ok(updated)
}

pub(super) fn refresh_call(old:&SelectedInvocation,extra:&HashMap<String,JavaType>,symbols:&ProgramSymbols,facts:&FactSet)->Result<SelectedInvocation,String>{
    if let Some(e)=&old.validation_error{return Err(e.clone())}
    let mut scope=TypeEnv::new();for(n,b)in &old.caller_type_param_bounds{
        if !old.capture.as_ref().is_some_and(|capture| capture.rows.iter().any(|row| row.id==*n)) { scope.insert_type_param_bound(n.clone(),b.clone()); }
    }
    let captures=inference_capture::CapturedArguments::replay(old,&scope,symbols)?;
    let scope=captures.as_ref().map_or(&scope,|capture|&capture.scope);
    let semantic=old.capture.as_ref().map_or(&old.substitutions,|capture|&capture.semantic_substitutions);
    let owner=old.owner_substitutions.iter().map(|(name,ty)| (name.clone(),semantic.iter().find(|(n,_)|n==name).map_or(ty.clone(),|(_,t)|t.clone()))).collect();
    let mut explicit=semantic.iter().filter(|(n,_)|old.declaration.type_params.contains(n)).cloned().collect::<HashMap<_,_>>();
    for (name,ty) in extra.iter().filter(|(n,_)|old.declaration.type_params.contains(n)) {
        let value=if old.substitutions.iter().any(|(n,t)|n==name&&t==ty) { semantic.iter().find(|(n,_)|n==name).map_or(ty.clone(),|(_,t)|t.clone()) } else { ty.clone() };
        explicit.insert(name.clone(),value);
    }
    let actual=captures.as_ref().map_or_else(||old.argument_coercions.iter().map(|e|e.actual.clone()).collect::<Vec<_>>(),|capture|capture.types.clone());
    let Some(mut new)=evaluate(&old.declaration,&owner,&explicit,&actual,scope,symbols,facts,old.phase,None)?else{return Err("context no longer validates selected invocation".into())};
    if std::mem::discriminant(&old.layout)!=std::mem::discriminant(&new.layout){return Err("context changed selected invocation layout".into())}
    if let Some(captures)=captures { captures.restore_receipt(&mut new); }
    if old.pending_poly_arguments.is_empty() && old.argument_targets==new.argument_targets{new.pending_poly_arguments.clear();}
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resolve(source:&str)->ResolvedProgram {
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        resolve_program_with_source_program_and_facts(&parsed.program,parsed.diagnostics.clone(),&parsed.program,&crate::stdlib::rust_stdlib_signature_facts())
    }
    #[test]
    fn rejected_invocation_diagnostic_identifies_caller_candidate_and_phase_without_admission() {
        let result = resolve("class Integer {} class Probe { static void take(Object x) {} static void uses(Integer value) { take(-value); } }");
        let failures = result.diagnostics.iter().filter(|d| d.code() == "resolve_call_ambiguous").collect::<Vec<_>>();
        assert!(!failures.is_empty());
        for failure in failures {
            let message = failure.message();
            for required in ["UnknownFallback", "candidate=Probe::take", "phase=StrictFixed", "declared_parameters=", "caller=Probe::uses", "call=take", "actual_arguments="] {
                assert!(message.contains(required), "missing {required}: {message}");
            }
        }
        assert!(calls(&result.program, "take").is_empty(), "diagnostic context must never admit an unproven call");
    }
    #[test]
    fn applicable_invocation_does_not_acquire_rejection_diagnostic() {
        let result = resolve("class Probe { static int take(int x) { return x; } static int uses() { return take(7); } }");
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
        let selected = calls(&result.program, "take");
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].invocation.as_ref().unwrap().phase, InvocationPhase::StrictFixed);
    }
    fn calls(program:&Program,name:&str)->Vec<ResolvedCall>{
        let mut out=Vec::new();
        crate::semantic_analysis::walk_program_exprs(program,&mut |expr|if let Expr::Call{resolved:Some(call),..}=expr{
            if call.invocation.as_ref().is_some_and(|r|r.declaration.java_name==name){out.push(call.clone());}
        });out
    }
    #[test]
    fn invocation_unbounded_formal_contains_captured_argument_without_erasing_invariants(){
        let result=resolve("interface P<T,E extends Throwable>{T apply();} class Probe{static <T>T read(P<T,?> p,java.util.function.Supplier<T> fallback){return p.apply();} static <T>T forward(P<T,?> p,java.util.function.Supplier<T> fallback){return read(p,fallback);} static Object concrete(P<String,?> p,java.util.function.Supplier<String> fallback){return read(p,fallback);}}");
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let selected=calls(&result.program,"read");assert_eq!(selected.len(),2);
        assert!(selected.iter().all(ResolvedCall::invocation_is_consistent));
        assert!(selected.iter().all(|call|call.invocation.as_ref().unwrap().capture.is_some()));
        for source in [
            "interface P<T,E>{} class Probe{static <T>T read(P<T,?> p,java.util.function.Supplier<T> fallback){return null;}static Object bad(P<String,?> p,java.util.function.Supplier<Integer> fallback){return read(p,fallback);}}",
            "interface P<T,E>{} class Probe{static <T>T read(P<java.util.List<?>,T> p){return null;}static Object bad(P<java.util.List<String>,String> p){return read(p);}}",
            "interface P<T,E>{} class Probe{static <T>T read(P<T,? extends RuntimeException> p){return null;}static Object bad(P<String,?> p){return read(p);}}",
            "interface P<T,E>{} class Probe{static <T>T read(P<T,?> p,java.util.function.Supplier<T> fallback){return null;} static <T>T read(P<T,?> p,java.util.concurrent.Callable<T> fallback){return null;}static Object bad(P<String,?> p){return read(p,null);}}",
        ] {
            let result=resolve(source);assert!(result.diagnostics.has_errors(),"invariant mismatch must remain rejected: {source}");
            assert!(calls(&result.program,"read").is_empty());
        }
    }
    #[test]
    fn invocation_poly_compatibility_matches_original_java_cases(){
        let cases=[
            ("throw_only_supplier",include_str!("../tests/fixtures/invocation_phases/functional/throw_only_supplier/Probe.java"),true),
            ("local_supplier",include_str!("../tests/fixtures/invocation_phases/functional/local_supplier/Probe.java"),true),
            ("void_increment",include_str!("../tests/fixtures/invocation_phases/functional/void_increment/Probe.java"),true),
            ("void_assignment",include_str!("../tests/fixtures/invocation_phases/functional/void_assignment/Probe.java"),true),
            ("invalid_void_value",include_str!("../tests/fixtures/invocation_phases/functional/invalid_void_value/Probe.java"),false),
            ("invalid_void_block_value",include_str!("../tests/fixtures/invocation_phases/functional/invalid_void_block_value/Probe.java"),false),
            ("invalid_supplier_void",include_str!("../tests/fixtures/invocation_phases/functional/invalid_supplier_void/Probe.java"),false),
            ("overload_void_body",include_str!("../tests/fixtures/invocation_phases/functional/overload_void_body/Probe.java"),true),
            ("overload_value_block",include_str!("../tests/fixtures/invocation_phases/functional/overload_value_block/Probe.java"),true),
        ];
        for(name,source,valid)in cases{
            let result=resolve(source);
            assert_eq!(!result.diagnostics.has_errors(),valid,"{name}: {:?}",result.diagnostics);
            let selected=calls(&result.program,"f");
            if valid {
                assert_eq!(selected.len(),1,"{name}");assert!(selected[0].invocation_is_consistent());
                let target=&selected[0].invocation.as_ref().unwrap().argument_targets[0];
                if name=="overload_void_body"{assert!(matches!(target,JavaType::Named{name,..}if name.ends_with("Runnable")));}
                if name=="overload_value_block"{assert!(matches!(target,JavaType::Named{name,..}if name.ends_with("Supplier")));}
            }else{assert!(selected.is_empty(),"invalid callback cannot acquire a selected receipt");}
        }
    }
    #[test]
    fn invocation_all_expanded_lambda_tails_share_typed_targets(){
        let result=resolve("import java.util.function.Supplier; class Probe { static Supplier<String>[] saved; static void save(Supplier<String>... values){saved=values;} static void make(){save(()->\"a\",()->\"b\");} }");
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let selected=calls(&result.program,"save");assert_eq!(selected.len(),1);
        let call=&selected[0];assert!(call.invocation_is_consistent());
        let receipt=call.invocation.as_ref().unwrap();
        assert_eq!(receipt.phase,InvocationPhase::VariableArity);assert_eq!(receipt.argument_targets.len(),2);
        assert!(receipt.pending_poly_arguments.is_empty());
        assert_eq!(receipt.argument_targets[0],receipt.argument_targets[1]);
        assert!(receipt.argument_coercions.iter().all(|e|e.kind==crate::java_ir::JavaCoercionKind::LambdaAdaptation));
        for index in 0..2{assert_eq!(crate::java_signature::resolved_argument_storage_projection(call,index).unwrap().1,vec![0]);}
    }
    #[test]
    fn invocation_zero_tail_generic_specialization_and_caller_erasure_are_distinct(){
        let source="class Probe { static <T> T[] pack(T... values){return values;} static Object[] make(){return Probe.<String>pack();} static <Value extends java.lang.Number> Object[] relay(Value value){return Probe.<Value>pack(value);} }";
        let result=resolve(source);assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let selected=calls(&result.program,"pack");assert_eq!(selected.len(),2);
        let zero=selected.iter().find(|c|c.arg_coercions.is_empty()).unwrap();
        let receipt=zero.invocation.as_ref().unwrap();assert!(zero.invocation_is_consistent());
        assert!(receipt.generic_formal_argument(0),"declared generic tail needs specialization with zero actual elements");
        assert!(receipt.generic_argument_indices.is_empty());
        let InvocationLayout::ExpandedVarargs{component_type,erased_component_type,..}=&receipt.layout else{panic!("expanded zero-tail call")};
        assert!(crate::native_jdk_string::same_default_backend_owner(component_type,&JavaType::String,&crate::effective_facts::EffectiveFacts::new(&crate::stdlib::rust_stdlib_signature_facts())));
        assert!(crate::native_jdk_string::same_default_backend_owner(erased_component_type,&JavaType::String,&crate::effective_facts::EffectiveFacts::new(&crate::stdlib::rust_stdlib_signature_facts())));
        let caller=selected.iter().find(|c|!c.arg_coercions.is_empty()).unwrap();assert!(caller.invocation_is_consistent());
        let InvocationLayout::ExpandedVarargs{component_type,erased_component_type,..}=&caller.invocation.as_ref().unwrap().layout else{panic!("caller forwarding pack")};
        assert!(matches!(component_type,JavaType::Named{name,..}if !name.ends_with("Number")));
        assert!(matches!(erased_component_type,JavaType::Named{name,args}if name=="java.lang.Number"&&args.is_empty()));
    }
    #[test]
    fn invocation_mutated_or_pending_receipt_blocks_emission(){
        let mut result=resolve("class Target {static int f(long x){return 1;} static int f(Integer x){return 2;}} class Probe{static int make(int x){return Target.f(x);}}");
        assert!(!result.diagnostics.has_errors());
        let call=calls(&result.program,"f").pop().unwrap();assert!(call.invocation_is_consistent());
        let mut changed=call.clone();changed.arg_coercions[0].target=JavaType::Primitive(PrimitiveType::Double);assert!(!changed.invocation_is_consistent());
        let mut pending=call.clone();pending.invocation.as_mut().unwrap().pending_poly_arguments.push(0);assert!(!pending.invocation_is_consistent());
        fn invalidate(ty:&mut TypeDecl){for member in &mut ty.members{if let Member::Method(m)=member && m.name=="make" {
            let Stmt::Return(Some(Expr::Call{resolved:Some(call),..}))=&mut m.body.as_mut().unwrap().statements[0] else{panic!("fixture source make call")};
            call.invocation.as_mut().unwrap().validation_error=Some("test stale selected proof".into());
        }}}
        for ty in &mut result.program.types{invalidate(ty)}
        let lowered=crate::lower::lower_program_with_facts_already_canonical(&result.program,result.diagnostics,&crate::stdlib::rust_stdlib_signature_facts());
        assert!(lowered.diagnostics().iter().any(|d|d.code()=="invalid_selected_invocation"));
    }
    #[test]
    fn invocation_controlled_type_substitution_preserves_receipt_views(){
        let mut result=resolve("class Probe {static <T> T identity(T x){return x;} static <Item extends java.lang.Number> Item make(Item x){return identity(x);}}");
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        for ty in &mut result.program.types{for member in &mut ty.members{if let Member::Method(method)=member && method.name=="make"{crate::java_type_substitution::rename_method_parameter(method,0,"Changed".into());}}}
        let call=calls(&result.program,"identity").pop().unwrap();assert!(call.invocation_is_consistent());
        assert!(matches!(&call.arg_target_types[0],JavaType::Named{name,args}if name=="Changed"&&args.is_empty()));
        let receipt=call.invocation.as_ref().unwrap();assert!(receipt.caller_type_param_bounds.iter().any(|(n,_)|n=="Changed"));
        assert_eq!(receipt.declaration.type_params.len(),1,"callee declaration binder identity is retained");
    }
    #[test]
    fn invocation_unsupported_inference_does_not_drop_a_competitor(){
        let result=resolve("class Probe {static <T> int f(T a,T b){return 1;} static int f(Object a,String b){return 2;} static int make(Integer a,String b){return f(a,b);}}");
        assert!(!result.diagnostics.has_errors(),"declaration-dominated generic competitor needs no invocation LUB: {:?}",result.diagnostics);
        let selected=calls(&result.program,"f");let [call]=selected.as_slice()else{panic!("one selected overload")};
        assert!(call.invocation_is_consistent());let receipt=call.invocation.as_ref().unwrap();
        assert!(receipt.declaration.type_params.is_empty()&&receipt.substitutions.is_empty());
        assert_eq!(receipt.declaration.declared_params.len(),2);
        assert!(matches!(&receipt.declaration.declared_params[0].ty,JavaType::Named{name,args}if name.ends_with("Object")&&args.is_empty()));
        assert!(crate::native_jdk_string::owner(&receipt.declaration.declared_params[1].ty,&crate::effective_facts::EffectiveFacts::new(&crate::stdlib::rust_stdlib_signature_facts())).is_some());
        let result=resolve("class Probe {static <T> int g(T a,T b){return 1;} static int make(Integer a,String b){return g(a,b);}}");
        assert!(result.diagnostics.has_errors(),"actual unsupported LUB must not use a specificity-only bound witness");
        assert!(calls(&result.program,"g").is_empty());
        let result=resolve("class Probe {static int f(int[] xs){return 1;} static int f(long[] xs){return 2;} static int make(){return f(null);}}");
        assert!(result.diagnostics.has_errors(),"primitive array elements cannot widen during specificity");assert!(calls(&result.program,"f").is_empty());
    }
    #[test]
    fn invocation_numbers_field_and_fraction_constructor_contracts(){
        let result=resolve("class AbstractField<T>{AbstractField(){}} class Field extends AbstractField<Integer>{Field(){super();}} class Probe{static Field make(){return new Field();}}");
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let field=result.program.types.iter().find(|t|t.name=="Field").unwrap();
        let mut checked=false;
        for member in &field.members{if let Member::Constructor(c)=member{crate::semantic_analysis::walk_block_stmts(c.body.as_ref().unwrap(),&mut |stmt|if let Stmt::ConstructorInvocation{resolved:Some(c),..}=stmt{
            checked=true;assert!(c.invocation_is_consistent());assert_eq!(c.invocation.as_ref().unwrap().owner_substitutions.len(),1);
        });}}
        assert!(checked,"parameterized superclass constructor must keep its real owner frame");
        let result=resolve("class Problem extends RuntimeException{Problem(String message,Object... args){}} class Probe{static Problem make(){return new Problem(\"x\",1,2L);}}");
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let mut checked=false;
        crate::semantic_analysis::walk_program_exprs(&result.program,&mut |expr|if let Expr::New{resolved:Some(c),..}=expr{
            checked=true;assert!(c.invocation_is_consistent());let r=c.invocation.as_ref().unwrap();assert_eq!(r.phase,InvocationPhase::VariableArity);
            assert!(matches!(r.layout,InvocationLayout::ExpandedVarargs{fixed_count:1,..}));assert_eq!(r.argument_targets.len(),3);
            assert!(r.argument_coercions[1..].iter().all(|e|e.kind==crate::java_ir::JavaCoercionKind::BoxingWidening));
        });assert!(checked);
    }

// Insert into resolve_invocation.rs::tests, reusing resolve() and calls().
#[test]
fn invocation_context_reinstantiates_default_only_return_from_declaration() {
    let cases = [
        ("class Probe { static <T> T identity(T x){return x;} static String make(){return identity(null);} }",
         "identity", JavaType::String),
        ("class Probe { static <T> T[] pack(T... xs){return xs;} static String[] make(){return pack();} }",
         "pack", JavaType::Array(Box::new(JavaType::String))),
        // Argument evidence remains authoritative under a wider result context.
        ("class Probe { static <T> T identity(T x){return x;} static Object make(){return identity(\"x\");} }",
         "identity", JavaType::String),
    ];
    for (source,name,expected) in cases {
        let result=resolve(source);
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let selected=calls(&result.program,name);
        let [call]=selected.as_slice() else {panic!("one actual source call {name}");};
        fn same_native_return(actual:&JavaType,expected:&JavaType)->bool {
            if actual==expected{return true}
            if let (JavaType::Array(a),JavaType::Array(b))=(actual,expected){return same_native_return(a,b)}
            crate::native_jdk_string::same_default_backend_owner(actual,expected,&crate::effective_facts::EffectiveFacts::new(&crate::stdlib::rust_stdlib_signature_facts()))
        }
        assert!(same_native_return(&call.return_type,&expected),"{name} result must be re-instantiated from selected declaration: {:?}",call.return_type);
        assert!(call.invocation_is_consistent());
        assert!(call.invocation.as_ref().unwrap().validation_error.is_none());
    }
}

    #[test]
    fn invocation_audited_native_projection_shared_public_report(){
        let parsed=crate::parser::parse_java_source("class Probe {static void f(java.util.AbstractMap<String,Integer> value){}}");
        let symbols=source_symbols_from_program(&parsed.program);
        let method=parsed.program.types[0].members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        let actual=crate::parser::parse_hierarchy_type("java.util.HashMap<String,Integer>");
        let report=overload_applicability_report(&method.params,&[actual],&symbols);
        assert_eq!(report.phase(),Some(InvocationPhase::StrictFixed));
        assert_eq!(report.arguments().len(),1);
        let bad=crate::parser::parse_hierarchy_type("java.util.HashMap<Integer,String>");
        assert!(overload_applicability_report(&method.params,&[bad],&symbols).phase().is_none());
        let shadow=crate::parser::parse_java_source("class HashMap<K,V>{} class Probe {static void f(java.util.AbstractMap<String,Integer> value){}}");
        let symbols=source_symbols_from_program(&shadow.program);
        let actual=crate::parser::parse_hierarchy_type("HashMap<String,Integer>");
        assert!(overload_applicability_report(&method.params,&[actual],&symbols).phase().is_none());
    }
    #[test]
    fn invocation_source_native_parent_projection_keeps_declared_arguments(){
        let result=resolve("class Fixed<X> extends java.util.ArrayList<String>{} class Swapped<K,V> extends java.util.HashMap<V,K>{} class Probe {static <T>T f(java.util.Collection<T> value){return null;} static String make(Fixed<Integer> value){return f(value);} static <K,V>V g(java.util.Map<K,V> value){return null;} static String other(Swapped<String,Integer> value){return g(value);}}");
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        for name in ["f","g"]{
            let call=calls(&result.program,name).pop().unwrap();assert!(call.invocation_is_consistent());
            assert!(crate::native_jdk_string::owner(&call.return_type,&crate::effective_facts::EffectiveFacts::new(&crate::stdlib::rust_stdlib_signature_facts())).is_some(),"{name} projected return {:?}",call.return_type);
        }
        let result=resolve("class Fixed<X> extends java.util.ArrayList<String>{} class Probe {static void f(java.util.Collection<Integer> value){} static void make(Fixed<Integer> value){f(value);}}");
        assert!(result.diagnostics.has_errors(),"source child Integer must not replace parent's String");assert!(calls(&result.program,"f").is_empty());
        let result=resolve("class Fixed<X> extends java.util.ArrayList<String>{} class Probe {static void f(java.util.Collection<String> value){} static void make(Fixed<Integer> value){f(value);}}");
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    }

    #[test]
    fn diamond_projects_a_source_supplier_subinterface_to_its_jdk_parent() {
        let result = resolve(r#"
import java.util.function.Supplier;
interface Legacy<X> extends Supplier<String> {}
interface QualifiedLegacy<X> extends java.util.function.Supplier<String>, java.io.Serializable {}
class Holder<T> {
    Holder(java.util.function.Supplier<T> source) {}
    T read() { return null; }
}
class Probe {
    static String example(Legacy<Integer> source) { return new Holder<>(source).read(); }
    static String qualified(QualifiedLegacy<Integer> source) { return new Holder<>(source).read(); }
}
"#);
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
        let selected = calls(&result.program, "read");
        assert_eq!(selected.len(), 2);
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let effective = crate::effective_facts::EffectiveFacts::new(&facts);
        for call in selected {
            assert!(call.invocation_is_consistent());
            assert!(crate::native_jdk_string::owner(&call.return_type, &effective).is_some(),
                "projected return {:?}", call.return_type);
        }
    }

    #[test]
    fn diamond_projects_declared_iterator_elements_and_expected_view() {
        let result = resolve(r#"
import java.util.Iterator;
abstract class Imported<U> implements Iterator<String> {}
abstract class Qualified<U> implements java.util.Iterator<String>, java.io.Serializable {}
class Wrapper<T> implements Iterator<T> {
    Wrapper(Iterator<T> source) {}
    public boolean hasNext() { return false; }
    public T next() { return null; }
}
class Probe {
    static Wrapper<String> imported(Imported<Integer> source) { return new Wrapper<>(source); }
    static Iterator<String> qualified(Qualified<Integer> source) { return new Wrapper<>(source); }
    static Wrapper<String> explicit(Qualified<Integer> source) { return new Wrapper<String>(source); }
    static <T> T first(java.util.Iterator<T> source) { return source.next(); }
    static Object invokes(Qualified<Integer> source) { return first(source); }
}
"#);
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
        let selected = calls(&result.program, "first");
        let [first] = selected.as_slice() else { panic!("expected one generic Iterator call"); };
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let effective = crate::effective_facts::EffectiveFacts::new(&facts);
        assert!(first.invocation_is_consistent());
        assert!(crate::native_jdk_string::owner(&first.return_type, &effective).is_some());
        let mismatched = resolve(r#"
import java.util.Iterator;
abstract class Backing implements Iterator<String> {}
class Wrapper<T> implements Iterator<T> {
    Wrapper(Iterator<T> source) {}
    public boolean hasNext() { return false; }
    public T next() { return null; }
}
class Probe {
    static Iterator<Integer> bad(Backing source) { return new Wrapper<>(source); }
}
"#);
        assert!(mismatched.diagnostics.has_errors());
        let shadowed = resolve(r#"
interface Iterator<T> {}
abstract class Backing implements Iterator<String> {}
class Wrapper<T> {
    Wrapper(java.util.Iterator<T> source) {}
}
class Probe {
    static Wrapper<String> bad(Backing source) { return new Wrapper<>(source); }
}
"#);
        assert!(shadowed.diagnostics.has_errors());
    }

    #[test]
    fn invocation_native_sam_requires_exact_supported_owner(){
        let symbols=ProgramSymbols::default();let facts=crate::stdlib::rust_stdlib_signature_facts();
        let native=crate::parser::parse_hierarchy_type("java.util.function.Supplier<String>");
        let foreign=crate::parser::parse_hierarchy_type("vendor.Supplier<String>");
        assert!(sam(&native,&symbols,&facts).is_some());assert!(sam(&foreign,&symbols,&facts).is_none());
        let parsed=crate::parser::parse_java_source("interface Supplier<T>{T fetch(int x);}");
        let symbols=source_symbols_from_program(&parsed.program);
        let source=crate::parser::parse_hierarchy_type("Supplier<String>");
        assert_eq!(sam(&source,&symbols.symbols,&facts).unwrap().0.len(),1,"source SAM declaration retains its actual arity");
    }

}

#[cfg(test)]
mod native_math_poly_contracts {
    use super::*;

    fn program_symbols(source: &str) -> ProgramSymbols {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        (*source_symbols_from_program(&parsed.program).symbols).clone()
    }
    fn double() -> JavaType { JavaType::Primitive(PrimitiveType::Double) }
    fn reference(target: &str, method: &str) -> Expr {
        Expr::MethodReference { origin: Default::default(), target: target.into(), method: method.into(), receiver: None }
    }

    #[test]
    fn native_math_poly_exact_descriptor_preserves_selected_phase_and_conversion() {
        let symbols = program_symbols("class Host {}");
        let facts = FactSet::default();
        let env = TypeEnv::new();
        for (owner, method, descriptor) in [
            ("Math", "floor", NativePolyDescriptor::MathFloor),
            ("java.lang.Math", "ceil", NativePolyDescriptor::MathCeil),
        ] {
            let proof = native_static_poly_proof(owner, method, None, &[double()], &double(), "Host", &symbols, &env, &facts)
                .unwrap().unwrap();
            assert_eq!(proof.descriptor, descriptor);
            assert_eq!(proof.phase, InvocationPhase::StrictFixed);
            assert_eq!(proof.input.actual, double());
            assert_eq!(proof.input.target, double());
            assert_eq!(proof.result.actual, double());
            assert_eq!(proof.result.target, double());
            validate_poly(&reference(owner, method), &crate::parser::parse_hierarchy_type("DoubleUnaryOperator"), "Host", &symbols, &env, &facts).unwrap();
        }
        let proof = native_static_poly_proof("Math", "floor", None,
            &[JavaType::Primitive(PrimitiveType::Int)], &double(), "Host", &symbols, &env, &facts)
            .unwrap().unwrap();
        assert_eq!(proof.phase, InvocationPhase::StrictFixed);
        assert_ne!(proof.input.actual, proof.input.target);
        validate_poly(&reference("Math", "floor"), &crate::parser::parse_hierarchy_type("IntToDoubleFunction"), "Host", &symbols, &env, &facts).unwrap();
    }

    #[test]
    fn native_math_poly_rejects_wrong_arity_return_and_unproved_consumers() {
        let symbols = program_symbols("class Host {}");
        let facts = FactSet::default();
        let env = TypeEnv::new();
        for target in ["Supplier<Double>", "DoubleBinaryOperator", "DoubleToIntFunction", "DoubleConsumer", "DoubleFunction<Double>", "ToDoubleFunction<Double>"] {
            assert!(validate_poly(&reference("Math", "floor"), &crate::parser::parse_hierarchy_type(target), "Host", &symbols, &env, &facts).is_err(), "{target}");
        }
        let unknown = native_static_poly_proof("Math", "sqrt", None, &[double()], &double(), "Host", &symbols, &env, &facts).unwrap();
        assert!(unknown.is_none(), "other native descriptors remain unproven");
    }

    #[test]
    fn native_math_poly_source_owner_and_value_shadow_never_gain_native_proof() {
        let symbols = program_symbols("class Host { static class Math { static double floor(double x){return x+7;} } }");
        let facts = FactSet::default();
        let env = TypeEnv::new();
        assert!(native_static_poly_proof("Math", "floor", None, &[double()], &double(), "Host", &symbols, &env, &facts).unwrap().is_none());
        validate_poly(&reference("Math", "floor"), &crate::parser::parse_hierarchy_type("DoubleUnaryOperator"), "Host", &symbols, &env, &facts).unwrap();
        assert!(native_static_poly_proof("java.lang.Math", "floor", None, &[double()], &double(), "Host", &symbols, &env, &facts).unwrap().is_some(), "an unrelated nested Math does not capture an exact qualified platform owner");
        let mut value = env.clone();
        value.insert_local("Math", JavaType::Named {name:"java.lang.Math".into(),args:vec![]});
        assert!(native_static_poly_proof("Math", "floor", None, &[double()], &double(), "Host", &symbols, &value, &facts).unwrap().is_none());
        let mut imported = env.clone();
        let clean = program_symbols("class Host {}");
        imported.insert_static_type_alias("Math", "java.lang.Math");
        assert!(native_static_poly_proof("Math", "floor", None, &[double()], &double(), "Host", &clean, &imported, &facts).unwrap().is_some());
        imported.insert_static_type_alias("Math", "q.Math");
        assert!(native_static_poly_proof("Math", "floor", None, &[double()], &double(), "Host", &clean, &imported, &facts).unwrap().is_none());
    }

    #[test]
    fn native_math_poly_does_not_rescue_incompatible_source_method_reference() {
        let symbols = program_symbols("class Host { static class Math { static int floor(double x){return 7;} } }");
        let facts = FactSet::default();
        let env = TypeEnv::new();
        // Source int -> double remains a legitimate source adaptation.
        validate_poly(&reference("Math", "floor"), &crate::parser::parse_hierarchy_type("DoubleUnaryOperator"), "Host", &symbols, &env, &facts).unwrap();
        assert!(native_static_poly_proof("Math", "floor", None, &[double()], &double(), "Host", &symbols, &env, &facts).unwrap().is_none());
        let incompatible = program_symbols("class Host { static class Math { static boolean floor(double x){return true;} } }");
        assert!(validate_poly(&reference("Math", "floor"), &crate::parser::parse_hierarchy_type("DoubleUnaryOperator"), "Host", &incompatible, &env, &facts).is_err());
        let effectful = Expr::Call { origin: Default::default(),type_args:vec![],receiver:None,name:"create".into(),args:vec![],resolved:None};
        assert!(native_static_poly_proof("java.lang.Math", "floor", Some(&effectful), &[double()], &double(), "Host", &incompatible, &env, &facts).unwrap().is_none());
    }
}

#[cfg(test)]
#[path = "resolve_source_constructor_reference_tests.rs"]
mod source_constructor_reference_contracts;

#[path = "resolve_constructor_reference.rs"]
mod constructor_reference;
pub(crate) use constructor_reference::{SourceConstructorReferenceSelection, ArrayConstructorReferenceSelection};
pub(super) fn array_constructor_reference_selection(target:&str,functional:&JavaType,inputs:&[JavaType],current:&str,symbols:&ProgramSymbols,env:&TypeEnv,facts:&FactSet)->Result<Option<ArrayConstructorReferenceSelection>,String>{
    constructor_reference::select_array(target,functional,inputs,current,symbols,env,facts)
}
pub(super) fn source_constructor_reference_selection(
    target:&str, functional:&JavaType, inputs:&[JavaType], current:&str,
    symbols:&ProgramSymbols, env:&TypeEnv, facts:&FactSet,
)->Result<Option<SourceConstructorReferenceSelection>,String>{
    constructor_reference::select(target,functional,inputs,current,symbols,env,facts)
}

#[path = "resolve_constructor_owner_inference.rs"]
mod constructor_owner_inference;
pub(super) use constructor_owner_inference::constructors_with_diamond;

#[path="resolve_lambda_source_throws.rs"]
mod lambda_source_throws;

#[cfg(test)]
#[path="resolve_array_constructor_reference_tests.rs"]
mod array_constructor_reference_contracts;

#[cfg(test)]
mod capture_argument_conversion_contracts {
    use super::*;
    fn named(name: &str) -> JavaType { JavaType::Named { name:name.into(), args:vec![] } }
    fn symbols() -> ProgramSymbols { ProgramSymbols::default() }
    fn scope(upper: JavaType, lower: Option<JavaType>) -> TypeEnv {
        let mut env=TypeEnv::new();env.insert_inference_capture("CAP".to_string(),upper,lower);env
    }
    #[test]
    fn capture_null_accepts_selected_number_and_string_reference_uppers() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();let symbols=symbols();
        for upper in [named("java.lang.Number"),JavaType::String,JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int)))] {
            let env=scope(upper,None);
            assert!(matches!(argument_conversion(&JavaType::Unknown("null".into()),&named("CAP"),&env,&symbols,&facts).unwrap(),Some((OverloadArgumentConversion::NullToReference,_))));
        }
        let mut facts=facts;
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact { type_name:"java.lang.Number".into(),rust_type_name:"ForeignNumber".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride });
        assert!(argument_conversion(&JavaType::Unknown("null".into()),&named("CAP"),&scope(named("java.lang.Number"),None),&symbols,&facts).unwrap().is_none());
    }
    #[test]
    fn capture_lower_uses_reference_proof_and_preserves_boxing_phase_kind() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();let symbols=symbols();let env=scope(named("java.lang.Object"),Some(named("java.lang.Integer")));
        assert!(matches!(argument_conversion(&named("java.lang.Integer"),&named("CAP"),&env,&symbols,&facts).unwrap(),Some((OverloadArgumentConversion::ReferenceWidening,_))));
        assert!(matches!(argument_conversion(&JavaType::Primitive(PrimitiveType::Int),&named("CAP"),&env,&symbols,&facts).unwrap(),Some((OverloadArgumentConversion::BoxingWidening,_))));
        assert!(argument_conversion(&named("java.lang.Number"),&named("CAP"),&env,&symbols,&facts).unwrap().is_none());
        let nullable=JavaType::Nullable(Box::new(named("java.lang.Integer")));
        assert!(matches!(argument_conversion(&nullable,&named("CAP"),&env,&symbols,&facts).unwrap(),Some((OverloadArgumentConversion::ReferenceWidening,_))));
    }
    #[test]
    fn capture_upper_does_not_grant_writes_or_equate_distinct_captures() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();let symbols=symbols();let mut env=scope(named("java.lang.Object"),None);
        env.insert_inference_capture("OTHER".into(),named("java.lang.Object"),None);
        assert!(argument_conversion(&JavaType::String,&named("CAP"),&env,&symbols,&facts).unwrap().is_none());
        assert!(argument_conversion(&named("OTHER"),&named("CAP"),&env,&symbols,&facts).unwrap().is_none());
        assert!(matches!(argument_conversion(&named("CAP"),&named("CAP"),&env,&symbols,&facts).unwrap(),Some((OverloadArgumentConversion::Exact,_))));
        assert!(matches!(argument_conversion(&JavaType::Nullable(Box::new(named("CAP"))),&named("CAP"),&env,&symbols,&facts).unwrap(),Some((OverloadArgumentConversion::ReferenceWidening,_))));
        let mut ordinary=TypeEnv::new();ordinary.insert_type_param_bound("CAP".to_string(),named("java.lang.Object"));
        assert!(!matches!(argument_conversion(&JavaType::String,&named("CAP"),&ordinary,&symbols,&facts).unwrap(),Some((OverloadArgumentConversion::ReferenceWidening,_))));
    }
}

#[cfg(test)]
mod proper_argument_refutation_contracts {
    use super::*;
    fn prepared(source: &str) -> ResolvedProgram {
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
        crate::prepare_program_after_parse(&mut parsed.program,source);
        crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
        let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);binders.normalize(&mut parsed.program);
        normalize_native_optional_units(&mut[&mut parsed.program]);
        let owned=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
        let symbols=source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
        resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&crate::stdlib::rust_stdlib_signature_facts())
    }
    fn selected(result: &ResolvedProgram) -> Vec<ResolvedCall> {
        let mut calls=vec![];
        crate::semantic_analysis::walk_program_exprs(&result.program,&mut |expr| {
            if let Expr::Call{name,resolved:Some(call),..}=expr && name=="choose" { calls.push(call.clone()); }
        });calls
    }
    fn wrong_owner_source(reverse: bool) -> String {
        let mut declarations=vec![
            "static<T>T choose(Option o,java.util.function.Supplier<T>s){return s.get();}",
            "static<T>T choose(Option o,T v){return v;}",
            "static<T>T choose(Group g,java.util.function.Supplier<T>s){return s.get();}",
            "static<T>T choose(Group g,T v){return v;}",
        ];
        if reverse {declarations.reverse();}
        format!("class P{{static class Option{{}}static class Group{{}}{} static<T>T absent(Option o){{return choose(o,()->null);}}static<T>T supplied(Option o,T v){{return choose(o,()->v);}}}}",declarations.join(""))
    }
    fn assert_supplier_calls(source: &str) {
        let result=prepared(source);assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let calls=selected(&result);assert_eq!(calls.len(),2);
        for call in calls {
            assert!(call.invocation_is_consistent(),"{call:?}");
            let receipt=call.invocation.as_ref().unwrap();assert_eq!(receipt.phase,InvocationPhase::StrictFixed);
            assert!(receipt.pending_poly_arguments.is_empty());
            assert!(matches!(&receipt.declaration.declared_params[1].ty,JavaType::Named{name,..}if name.ends_with("Supplier")),"{receipt:?}");
            assert!(matches!(&receipt.declaration.declared_params[0].ty,JavaType::Named{name,..}if name.ends_with("Option")),"wrong owner competitor survived: {receipt:?}");
        }
    }
    #[test]
    fn proper_argument_refutes_wrong_owner_before_null_and_default_lambda_uncertainty() {
        assert_supplier_calls(&wrong_owner_source(false));
    }
    #[test]
    fn proper_argument_refutation_is_independent_of_overload_declaration_order() {
        assert_supplier_calls(&wrong_owner_source(true));
    }
    #[test]
    fn proper_argument_matching_owner_only_control_keeps_supplier_selection() {
        let source=wrong_owner_source(false)
            .replace("static<T>T choose(Group g,java.util.function.Supplier<T>s){return s.get();}","")
            .replace("static<T>T choose(Group g,T v){return v;}","");
        assert_supplier_calls(&source);
    }
    fn declaration(first: JavaType) -> InvocationDeclaration {
        InvocationDeclaration { rust_name:"choose".into(),declaring_type:"P".into(),java_name:"choose".into(),
            declared_params:vec![Param{name:"first".into(),source_name:"first".into(),ty:first,is_varargs:false,binding:None},Param{name:"poly".into(),source_name:"poly".into(),ty:JavaType::Named{name:"T".into(),args:vec![]},is_varargs:false,binding:None}],
            owner_type_params:vec![],owner_type_param_bounds:vec![],type_params:vec!["T".into()],type_param_bounds:vec![None] }
    }
    #[test]
    fn proper_first_argument_boxing_refutes_only_strict_phase() {
        let symbols=source_symbols_from_program(&Program::default());let facts=crate::stdlib::rust_stdlib_signature_facts();let scope=TypeEnv::new();
        let decl=declaration(JavaType::Named{name:"java.lang.Integer".into(),args:vec![]});
        let actual=[JavaType::Primitive(PrimitiveType::Int),JavaType::Unknown("lambda".into())];
        let result=JavaType::Named{name:"T".into(),args:vec![]};
        let frame=Some(MethodInference{result:&result,expected:None,expressions:None,final_inference:false});
        assert!(matches!(evaluate(&decl,&HashMap::new(),&HashMap::new(),&actual,&scope,&symbols.symbols,&facts,InvocationPhase::StrictFixed,frame),Ok(None)));
        assert!(evaluate(&decl,&HashMap::new(),&HashMap::new(),&actual,&scope,&symbols.symbols,&facts,InvocationPhase::LooseFixed,frame).is_err(),"loose boxing must retain unresolved poly rival rather than refute it");
    }
    #[test]
    fn unknown_proper_argument_cannot_refute_an_unproved_poly_competitor() {
        let symbols=source_symbols_from_program(&Program::default());let facts=crate::stdlib::rust_stdlib_signature_facts();let scope=TypeEnv::new();
        let result=JavaType::Named{name:"T".into(),args:vec![]};
        for (target,first) in [
            (JavaType::String,JavaType::Unknown("unresolved_actual".into())),
            (JavaType::String,JavaType::Named{name:"Box".into(),args:vec![JavaType::Unknown("nested_actual".into())]}),
            (JavaType::Unknown("unresolved_formal".into()),JavaType::String),
        ] {
            let decl=declaration(target);let actual=[first,JavaType::Unknown("lambda".into())];
            let evaluated=evaluate(&decl,&HashMap::new(),&HashMap::new(),&actual,&scope,&symbols.symbols,&facts,InvocationPhase::StrictFixed,Some(MethodInference{result:&result,expected:None,expressions:None,final_inference:false}));
            assert!(evaluated.is_err(),"unknown proper type cannot manufacture a refutation: {evaluated:?}");
        }
    }
    #[test]
    fn proper_argument_filter_does_not_use_return_target_to_choose_unrelated_sams() {
        let source="class P{interface Left{String get();}interface Right{Integer get();}static String choose(Left f){return null;}static Integer choose(Right f){return null;}static String run(){return choose(()->null);}}";
        let result=prepared(source);assert!(result.diagnostics.has_errors(),"expected return must not select between unrelated SAMs");
        assert!(selected(&result).is_empty());
    }
}

#[cfg(test)]
mod fixed_sam_result_consumption_contracts {
    use super::*;
    fn prepared(source: &str) -> ResolvedProgram {
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
        crate::prepare_program_after_parse(&mut parsed.program,source);
        crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
        let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);binders.normalize(&mut parsed.program);
        normalize_native_optional_units(&mut[&mut parsed.program]);
        let owned=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
        let symbols=source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
        resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&crate::stdlib::rust_stdlib_signature_facts())
    }
    fn calls(result: &ResolvedProgram,name: &str) -> Vec<ResolvedCall> {
        let mut out=vec![];
        crate::semantic_analysis::walk_program_exprs(&result.program,&mut|expr|if let Expr::Call{resolved:Some(call),..}=expr {
            if call.invocation.as_ref().is_some_and(|receipt|receipt.declaration.java_name==name){out.push(call.clone());}
        });out
    }
    fn certified(result: &ResolvedProgram,name: &str,count:usize)->Vec<ResolvedCall> {
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let out=calls(result,name);assert_eq!(out.len(),count);
        for call in &out {
            assert!(call.invocation_is_consistent(),"{call:?}");
            let receipt=call.invocation.as_ref().unwrap();
            assert!(receipt.structurally_valid()&&receipt.validation_error.is_none()&&receipt.pending_poly_arguments.is_empty(),"{receipt:?}");
        }out
    }
    #[test]
    fn fixed_consumer_block_keeps_side_effects_without_result_inference() {
        let result=prepared("class Opt{} class P{void take(java.util.function.Consumer<Opt> c){}void run(){int[]calls={0};Opt[]seen={null};take(o->{calls[0]++;seen[0]=o;});}}");
        certified(&result,"take",1);
        let mut assignment=false;
        crate::semantic_analysis::walk_program_exprs(&result.program,&mut|expr|if let Expr::Lambda{body:LambdaBody::Block(block),..}=expr {
            crate::semantic_analysis::walk_block_stmts(block,&mut|stmt|if matches!(stmt,Stmt::Assign{..}){assignment=true;});
        });
        assert!(assignment,"the actual side-effecting body is retained, not replaced by a result-only lambda");
    }
    #[test]
    fn explicit_consumer_parameter_still_infers_its_input_binder() {
        let result=prepared("class Opt{} class P{<T>void take(java.util.function.Consumer<T> c){}void run(){Opt[]seen={null};take((Opt o)->{seen[0]=o;});}}");
        let selected=certified(&result,"take",1);let receipt=selected[0].invocation.as_ref().unwrap();
        assert!(receipt.substitutions.iter().any(|(_,ty)|matches!(ty,JavaType::Named{name,args}if name.ends_with("Opt")&&args.is_empty())),"explicit input equation cannot be lost with the fixed result: {receipt:?}");
    }
    #[test]
    fn fixed_consumer_wrong_value_return_is_still_refused() {
        let result=prepared("class Opt{} class P{void take(java.util.function.Consumer<Opt> c){}void run(){Opt[]seen={null};take(o->{seen[0]=o;return 1;});}}");
        assert!(result.diagnostics.has_errors(),"finish_poly must reject a value return from a void block");
    }
    #[test]
    fn fixed_consumer_checked_throw_is_not_borrowed_from_caller() {
        let result=prepared("class Problem extends Exception{}class Opt{}class P{void take(java.util.function.Consumer<Opt> c){}void run()throws Problem{Opt[]seen={null};take(o->{seen[0]=o;throw new Problem();});}}");
        assert!(result.diagnostics.has_errors(),"caller throws does not grant Consumer.accept a checked throws clause");
    }
    #[test]
    fn supplier_result_variable_keeps_genuine_body_inference() {
        let result=prepared("class Opt{}class P{<T>T choose(java.util.function.Supplier<T>s){return s.get();}Opt run(){return choose(()->{Opt value=new Opt();return value;});}}");
        let selected=certified(&result,"choose",1);
        assert!(matches!(&selected[0].return_type,JavaType::Named{name,args}if name.ends_with("Opt")&&args.is_empty()),"the variable result is still inferred from the real block return");
    }
    #[test]
    fn discarded_generic_source_results_keep_valid_nominal_receipts() {
        let result=prepared("interface Action{void run()throws Throwable;}class Opt{}class Group{}class Token{}class P{void accept(Action a){}<T>T get(Opt o){return null;}<T>T get(Group g,java.util.function.Supplier<T>s){return s.get();}<T>T get(String text,Class<T>kind){return null;}void run(Opt o,Group g,java.util.function.Supplier<Token>s){accept(()->get(o));accept(()->get(g,s));accept(()->get(\"text\",Token.class));}}");
        certified(&result,"accept",3);certified(&result,"get",3);
    }
    #[test]
    fn discarded_generic_result_still_checks_actual_sam_throws() {
        let result=prepared("interface Action{void run();}class Problem extends Exception{}class P{void accept(Action a){}<T>T effect()throws Problem{throw new Problem();}void run()throws Problem{accept(()->effect());}}");
        assert!(result.diagnostics.has_errors(),"discarding the value cannot discard the checked invocation exception");
    }
    #[test]
    fn void_expression_lambda_requires_a_java_statement_expression() {
        let result=prepared("interface Action{void run();}class P{void accept(Action a){}void run(){accept(()->7);}}");
        assert!(result.diagnostics.has_errors(),"a scalar expression is not a void-compatible statement expression");
    }
}

#[cfg(test)]
mod caller_scope_snapshot_contracts {
    use super::*;
    const SOURCE: &str = r#"
interface Producer<T,E extends Throwable,F extends Throwable,G extends Throwable> {
    T apply(String value) throws E,F,G;
    default void audit() { Helper.touch(); }
}
class Helper { static void touch() {} }
"#;
    fn audit_call(program: &Program) -> &ResolvedCall {
        let owner = program.types.iter().find(|ty| ty.name == "Producer").unwrap();
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "audit" => Some(method), _ => None,
        }).unwrap();
        match &method.body.as_ref().unwrap().statements[0] {
            Stmt::Expr(Expr::Call { resolved: Some(call), .. }) => call,
            other => panic!("actual selected retained body call: {other:?}"),
        }
    }
    #[test]
    fn caller_bound_receipts_and_refresh_preserve_complete_declaration_snapshots() {
        let parsed = crate::parser::parse_java_source(SOURCE);
        assert!(!parsed.diagnostics.has_errors());
        let throwable = JavaType::Named { name: "Throwable".into(), args: vec![] };
        let expected: Vec<(String, JavaType)> = vec![("E".into(), throwable.clone()), ("F".into(), throwable.clone()),
            ("G".into(), throwable), ("T".into(), JavaType::Named { name: "Object".into(), args: vec![] })];
        let mut previous = None;
        // Each resolution constructs fresh scope HashMaps. Compare the actual
        // published receipt and entire declaration, not a sorted test copy.
        for _ in 0..8 {
            let result = resolve_program(&parsed.program, parsed.diagnostics.clone());
            assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
            let call = audit_call(&result.program);
            assert!(call.invocation_is_consistent());
            let receipt = call.invocation.as_ref().unwrap();
            assert!(receipt.structurally_valid());
            assert_eq!(receipt.caller_type_param_bounds, expected,
                "lexical bound publication must not depend on a scope's hash seed");
            let symbols = ProgramSymbols::from_program(&result.program);
            let refreshed = refresh_call(receipt, &HashMap::new(), &symbols, &result.facts)
                .expect("unchanged selected call remains applicable");
            assert_eq!(&refreshed, receipt.as_ref(),
                "reconstructing a scope must preserve the complete selected receipt");
            let owner = result.program.types.iter().find(|ty| ty.name == "Producer").unwrap();
            if let Some(previous) = &previous { assert_eq!(owner, previous,
                "full source snapshots must agree without ignoring retained bodies"); }
            previous = Some(owner.clone());
        }
    }
}

#[cfg(test)]
#[path = "resolve_selected_result_read_tests.rs"]
mod selected_result_read_contracts;
