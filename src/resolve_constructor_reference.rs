//! Java applicability of a SOURCE constructor reference. This is not an
//! allocation, source-header or native-backend permission.
use super::*;

#[derive(Debug, Clone)]
pub(crate) enum ConstructorReferenceResult {
    Value(JavaCoercionEvidence),
    Discard,
}

#[derive(Debug, Clone)]
pub(crate) struct SourceConstructorReferenceSelection {
    constructor: ResolvedConstructor,
    result: ConstructorReferenceResult,
    declared_throws: Vec<JavaType>,
}
impl SourceConstructorReferenceSelection {
    pub(crate) fn into_constructor(self) -> ResolvedConstructor {
        // The typed New callback consumer performs this same result conversion
        // and retains the ordinary constructor's physical/effect obligations.
        if let ConstructorReferenceResult::Value(evidence) = self.result {
            debug_assert_eq!(evidence.actual, self.constructor.constructed_type);
        }
        let _ = self.declared_throws;
        self.constructor
    }
}

fn nest_root<'a>(owner: &'a str, symbols: &'a ProgramSymbols) -> Option<&'a str> {
    let mut owner = symbols.source_type_name(owner);
    if !symbols.kind_by_type.contains_key(owner) || symbols.current_unique_original_owner(owner).is_none() { return None; }
    let mut seen = HashSet::new();
    while let Some(parent) = symbols.outer_by_type.get(owner) {
        if !seen.insert(owner) { return None; }
        if symbols.current_unique_original_owner(parent).is_none() { return None; }
        owner = parent;
    }
    Some(owner)
}
fn same_nest(a: &str, b: &str, symbols: &ProgramSymbols) -> bool {
    matches!((nest_root(a,symbols),nest_root(b,symbols)),(Some(a),Some(b)) if a==b)
}
fn same_package(a: &str, b: &str, symbols: &ProgramSymbols) -> bool {
    matches!((symbols.package_by_owner.get(symbols.source_type_name(a)),symbols.package_by_owner.get(symbols.source_type_name(b))),(Some(a),Some(b)) if a==b)
}
fn accessible(modifiers: &[Modifier], owner: &str, current: &str, symbols: &ProgramSymbols) -> bool {
    if modifiers.contains(&Modifier::Public) { return true; }
    if modifiers.contains(&Modifier::Private) { return same_nest(owner,current,symbols); }
    // A protected constructor reference is not a super-constructor invocation.
    // Cross-package protected access needs a separate, explicit Java proof.
    same_package(owner,current,symbols)
}
fn original_java_name(owner: &str, symbols: &ProgramSymbols) -> Option<String> {
    let mut cursor=owner;
    let mut names=vec![];
    let mut seen=HashSet::new();
    loop {
        if !seen.insert(cursor) {return None;}
        names.push(symbols.current_unique_original_owner(cursor)?.original_name().to_owned());
        let Some(parent)=symbols.outer_by_type.get(cursor) else {break;};
        cursor=parent;
    }
    names.reverse();
    let package=symbols.package_by_owner.get(cursor)?;
    let name=names.join(".");
    Some(if package.is_empty(){name}else{format!("{package}.{name}")})
}
fn written_source_binding(name:&str, owner:&str, current:&str, symbols:&ProgramSymbols, env:&TypeEnv)->bool {
    if symbols.current_unique_original_owner(owner).is_none() {return false;}
    let first=name.split('.').next().unwrap_or(name);
    if let Some(scope)=env.scoped_type_prefix_bindings()
        && matches!(scope.get(first),Some(Some(_))) {
        // The private scope product came from real Java TYPE imports; a stale
        // symbol association cannot reuse that publication in a new frame.
        return scope.symbols.current_unique_original_owner(owner)==symbols.current_unique_original_owner(owner)
            && scope.symbols.current_unique_original_owner(scope.symbols.source_type_name(&scope.lexical_owner))==symbols.current_unique_original_owner(symbols.source_type_name(current));
    }
    if env.active_local_type_owner(first).is_some() {return false;} // enclosing/capture recipe not established here
    if symbols.lexical_source_type_name(name,current).as_deref()==Some(owner) {return true;}
    let Some(original)=original_java_name(owner,symbols) else{return false;};
    if original==name {return true;}
    if same_package(owner,current,symbols) {
        let package=&symbols.package_by_owner[owner];
        let relative=if package.is_empty(){original.as_str()}else{original.strip_prefix(&format!("{package}." )).unwrap_or("")};
        return relative==name;
    }
    false
}
fn owner_is_constructible(owner: &str, current: &str, symbols: &ProgramSymbols) -> Result<(),String> {
    if !matches!(symbols.kind_by_type.get(owner),Some(TypeKind::Class|TypeKind::Record)) {
        return Err("refuted source constructor-reference target is not a class/record".into());
    }
    let modifiers=symbols.declaration_modifiers_by_type.get(owner).ok_or("unproven constructor owner declaration")?;
    if modifiers.contains(&Modifier::Abstract) { return Err("refuted abstract constructor-reference target".into()); }
    if symbols.outer_by_type.contains_key(owner) && !modifiers.contains(&Modifier::Static) {
        return Err("unproven enclosing-instance capture for constructor reference".into());
    }
    let mut cursor=owner;
    let mut seen=HashSet::new();
    loop {
        if !seen.insert(cursor) { return Err("unproven cyclic constructor-reference owner".into()); }
        symbols.current_unique_original_owner(cursor).ok_or("unproven current constructor-reference owner association")?;
        let modifiers=symbols.declaration_modifiers_by_type.get(cursor).ok_or("unproven constructor owner access")?;
        if !accessible(modifiers,cursor,current,symbols) { return Err("refuted inaccessible constructor-reference owner".into()); }
        let Some(parent)=symbols.outer_by_type.get(cursor) else { break; };
        cursor=parent;
    }
    Ok(())
}

pub(super) fn sam_throws(target: &JavaType, symbols: &ProgramSymbols, facts: &FactSet) -> Result<Vec<JavaType>,String> {
    let Some(method)=symbols.source_functional_interface_method(target) else {
        // sam() admits only the guarded standard java.lang/util/function
        // descriptors here; those declare no checked throws. It does not
        // admit Callable or an arbitrary external same-leaf interface.
        return sam(target,symbols,facts).map(|_|vec![]).ok_or("unproven SAM throws descriptor".into());
    };
    let JavaType::Named{name,..}=target else { return Err("unproven source SAM owner".into()); };
    let mut todo=vec![symbols.source_type_name(name).to_owned()];
    let mut visited=HashSet::new();
    let mut declarations=0;
    while let Some(owner)=todo.pop() {
        if !visited.insert(owner.clone()) {continue;}
        for candidate in symbols.methods_by_type.get(&owner).into_iter().flatten() {
            if candidate.java_name==method.java_name && !candidate.is_static && !candidate.inherited_contract
                && symbols.source_method_body_contracts.get(&(owner.clone(),candidate.rust_name.clone()))
                    .is_some_and(|contract|matches!(contract,Some((true,_)))) { declarations+=1; }
        }
        if let Some(parent)=symbols.extends_by_type.get(&owner) {todo.push(symbols.source_type_name(parent).to_owned());}
        for parent in symbols.implements_by_type.get(&owner).into_iter().flatten() {todo.push(symbols.source_type_name(parent).to_owned());}
    }
    if declarations>1 {return Err("unproven inherited SAM throws intersection".into());}
    let substitutions=functional_interface_type_substitutions(target,symbols);
    Ok(method.declared_throws.iter().map(|ty| {
        let qualified=symbols.member_type_in_owner(ty,&method.declaring_type,&method.method_type_params);
        substitute_method_type_variables(&qualified,&substitutions)
    }).collect())
}
pub(super) fn check_throws(thrown: &[JavaType], permitted: &[JavaType], env: &TypeEnv, symbols: &ProgramSymbols, facts: &FactSet) -> Result<(),String> {
    let rigid=env.type_parameter_names().into_iter().filter_map(|name|env.type_param_bound(&name).cloned().map(|bound|(name,bound))).collect();
    let throwable=JavaType::Named{name:"java.lang.Throwable".into(),args:vec![]};
    for target in permitted {
        if !matches!(subtype(target,&throwable,&rigid,symbols,facts,0),Proof::Yes) {
            return Err("unproven SAM declared Throwable bound".into());
        }
    }
    for actual in thrown {
        let throwable=JavaType::Named{name:"java.lang.Throwable".into(),args:vec![]};
        if !matches!(subtype(actual,&throwable,&rigid,symbols,facts,0),Proof::Yes) {
            return Err(format!("unproven constructor-reference Throwable bound {actual:?}"));
        }
        if permitted.iter().any(|target|matches!(subtype(actual,target,&rigid,symbols,facts,0),Proof::Yes)) {continue;}
        let unchecked=["java.lang.RuntimeException","java.lang.Error"].into_iter().any(|name| {
            let target=JavaType::Named{name:name.into(),args:vec![]};
            matches!(subtype(actual,&target,&rigid,symbols,facts,0),Proof::Yes)
        });
        if !unchecked {return Err(format!("unproven checked constructor-reference throw {actual:?} is not permitted by the SAM"));}
    }
    Ok(())
}

pub(super) fn select(
    target: &str, functional: &JavaType, inputs: &[JavaType], current: &str,
    symbols: &ProgramSymbols, env: &TypeEnv, facts: &FactSet,
) -> Result<Option<SourceConstructorReferenceSelection>,String> {
    let JavaType::Named{name,args}=crate::parser::parse_hierarchy_type(target) else {return Ok(None);};
    if env.is_type_parameter_name(&name) {return Err("refuted type-variable constructor reference".into());}
    let first=name.split('.').next().unwrap_or(&name);
    if env.local_type_prefix_blocks(first) || env.scoped_type_prefix_bindings().is_some_and(|scope|scope.get(first)==Some(None)) {
        return Err("unproven blocked constructor-reference TYPE prefix".into());
    }
    let Some(owner)=symbols.source_type_name_in_body(&name,current,env) else {return Ok(None);};
    if !symbols.kind_by_type.contains_key(&owner) {return Ok(None);}
    if !written_source_binding(&name,&owner,current,symbols,env) {return Err("unproven exact Java SOURCE constructor-reference binding".into());}
    owner_is_constructible(&owner,current,symbols)?;
    let (sam_inputs,result)=sam(functional,symbols,facts).ok_or("unproven constructor-reference functional descriptor")?;
    if sam_inputs.len()!=inputs.len() || sam_inputs.iter().zip(inputs).any(|(a,b)|!invariant_equal(a,b,symbols,facts)) {
        return Err("unproven constructor-reference SAM input replay".into());
    }
    let mut candidates=symbols.constructors_for_new_in_body(&name,current,env);
    candidates.retain(|ctor|accessible(&ctor.modifiers,&ctor.declaring_type,current,symbols));
    let mut seen=HashMap::<String,&ConstructorSymbol>::new();
    let mut refs=vec![];
    for candidate in &candidates {
        if !params_accept_arg_count(&candidate.params,inputs.len()) {continue;}
        let key=constructor_signature_key(candidate);
        if let Some(previous)=seen.get(&key) {
            if **previous!=*candidate { return Err("unproven conflicting source constructor declarations".into()); }
            continue;
        }
        seen.insert(key,candidate);refs.push(candidate);
    }
    let constructed=JavaType::Named{name:owner.clone(),args};
    let Some((selected,receipt))=constructors(&refs,inputs,symbols,facts,Some(&constructed),env)? else {
        return Err("refuted source constructor-reference applicability or access".into());
    };
    if selected.implicit_default && symbols.extends_by_type.contains_key(&owner) {
        return Err("unproven default constructor-reference superclass contract".into());
    }
    if !receipt.structurally_valid() {return Err("unproven selected constructor-reference invocation".into());}
    let mut substitutions=receipt.owner_substitutions.iter().cloned().collect::<HashMap<_,_>>();
    substitutions.extend(receipt.substitutions.iter().cloned());
    let declared_throws=selected.declared_throws.iter().map(|ty| {
        let qualified=symbols.member_type_in_owner(ty,&selected.declaring_type,&selected.type_params);
        substitute_method_type_variables(&qualified,&substitutions)
    }).collect::<Vec<_>>();
    check_throws(&declared_throws,&sam_throws(functional,symbols,facts)?,env,symbols,facts)?;
    let result_mode=if result==JavaType::Void {ConstructorReferenceResult::Discard} else {
        let Some((conversion,_))=argument_conversion(&constructed,&result,env,symbols,facts)? else {
            return Err("refuted source constructor-reference result conversion".into());
        };
        if matches!(conversion,OverloadArgumentConversion::UnknownFallback|OverloadArgumentConversion::GenericInference|OverloadArgumentConversion::LambdaToFunctionalInterface|OverloadArgumentConversion::MethodReferenceToFunctionalInterface) {
            return Err("unproven source constructor-reference result conversion".into());
        }
        ConstructorReferenceResult::Value(JavaCoercionEvidence{arg_index:0,actual:constructed.clone(),target:result,kind:java_coercion_kind_from_overload_conversion(conversion)})
    };
    let constructor=ResolvedConstructor{declaring_type:selected.declaring_type.clone(),rust_name:selected.rust_name.clone(),constructed_type:constructed,params:receipt.instantiated_params.clone(),arg_coercions:receipt.argument_coercions.clone(),invocation:Some(Box::new(receipt))};
    Ok(Some(SourceConstructorReferenceSelection{constructor,result:result_mode,declared_throws}))
}
