//! Implicit SOURCE active-use effects, in the existing callable graph domain.
use super::*;

/// A selected native initialization operation, not an already-ready marker or
/// proof that the original external class has an empty initializer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeInitializationDependency {
    CharsetBaseBootstrap,
    CharsetCoderBaseBootstrap(crate::native_charset_coder_provider::Kind),
    ChecksumBootstrap,
    ArrayListBaseBootstrap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InitializationStep {
    Source(String),
    Native(NativeInitializationDependency),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct InitializationEffects {
    owners: HashMap<String, CallableKey>,
    pub(super) ensures: HashSet<CallableKey>,
    pub(super) unresolved: HashMap<String,String>,
    dependencies: HashMap<String, Vec<InitializationStep>>,
    bodies: HashMap<String,CallableKey>,
}
pub(crate) fn ensure_key(owner: &TypeDecl) -> CallableKey {
    CallableKey::Method { type_name: JavaOwnerKey::source_type(owner), method_name: crate::class_initialization::ENSURE_NAME.into() }
}
fn types(program: &Program) -> Vec<&TypeDecl> {
    fn visit<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) { out.push(ty); for m in &ty.members {if let Member::Type(child)=m {visit(child,out);}} }
    let mut out=vec![]; for ty in &program.types {visit(ty,&mut out);} out
}
impl InitializationEffects {
    pub(super) fn dependencies_for(&self, owner: &str) -> &[InitializationStep] {
        self.dependencies.get(owner).map(Vec::as_slice).unwrap_or(&[])
    }
    pub(super) fn uses_checksum_bootstrap(&self) -> bool {
        self.dependencies.values().flatten().any(|step| {
            matches!(step, InitializationStep::Native(NativeInitializationDependency::ChecksumBootstrap))
        })
    }
    pub(super) fn required(&self, owner: &str) -> bool { self.owners.contains_key(owner) }
    pub(super) fn owner_key(&self,owner:&str)->Option<&CallableKey>{self.owners.get(owner)}
    pub(super) fn build(program: &Program, facts: &FactSet,
        constants: &crate::source_constant_plan::SourceConstantViews<'_>,
        prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    ) -> Self {
        use crate::class_initialization::plan::{plan_for_with_prepared_original_types_and_external_interfaces,InitializationDependency as Dependency};
        // A replay without owned hierarchy observations belongs to the
        // explicit compatibility lane. Present owned authority stays present
        // on validation failure and cannot retry raw name inference.
        let prepared = prepared.filter(|value| value.has_owned_hierarchy_authority());
        let mut result=Self::default();
        if let Err(reason)=constants.validate() {
            result.unresolved.insert("<constant-frame>".into(),format!("unproved SOURCE constant frame: {reason}"));
        }
        let owners=types(program);
        let mut dependencies = HashMap::<String, Vec<InitializationStep>>::new();
        let mut required=HashSet::new();
        for owner in &owners {
            match crate::class_initialization::requires_initialization_with_constants(owner, constants) {
                Ok(true)=>{required.insert(owner.name.clone());}
                Ok(false)=>{}
                Err(reason)=>{
                    required.insert(owner.name.clone());
                    result.unresolved.insert(owner.name.clone(),format!("unproved SOURCE constant classification: {reason}"));
                }
            }
            match plan_for_with_prepared_original_types_and_external_interfaces(owner,program,prepared,|name|
                crate::class_initialization::native_external_interface_descriptor_with_facts(name,facts)) {
                Ok(plan)=>for dependency in plan.dependencies {
                    // This is a finite executable bootstrap selected through
                    // the current owned SOURCE base layout and its native
                    // backends. Charset spelling alone grants no readiness.
                    if let Dependency::ExternalSuperclass(name) = &dependency
                        && let Some(layout) = facts.native_charset_base_layouts.lookup_embedded(owner, facts)
                        && layout.base_owner() == name
                    {
                        required.insert(owner.name.clone());
                        let bootstrap = match layout.coder_kind() {
                            Some(kind) => NativeInitializationDependency::CharsetCoderBaseBootstrap(kind),
                            None => NativeInitializationDependency::CharsetBaseBootstrap,
                        };
                        dependencies.entry(owner.name.clone()).or_default()
                            .push(InitializationStep::Native(bootstrap));
                        continue;
                    }
                    match dependency {
                        Dependency::SourceSuperclass(parent) | Dependency::DefaultMethodInterface(parent) => {
                            dependencies.entry(owner.name.clone()).or_default()
                                .push(InitializationStep::Source(parent.name.clone()));
                        }
                        Dependency::ExternalSuperclass(name)
                            if facts.native_array_list_parent_layouts.lookup(owner, facts)
                                .is_some_and(|layout| layout.base_owner() == name.as_str()) =>
                        {
                            required.insert(owner.name.clone());
                            dependencies.entry(owner.name.clone()).or_default().push(
                                InitializationStep::Native(NativeInitializationDependency::ArrayListBaseBootstrap),
                            );
                        }
                        Dependency::ExternalDefaultMethodInterface(name)
                            if name == crate::class_initialization::CHECKSUM_OWNER =>
                        {
                            required.insert(owner.name.clone());
                            dependencies.entry(owner.name.clone()).or_default().push(
                                InitializationStep::Native(NativeInitializationDependency::ChecksumBootstrap),
                            );
                        }
                        Dependency::ExternalSuperclass(name)|Dependency::ExternalDefaultMethodInterface(name)=>{
                            if crate::class_initialization::native_prerequisite_is_ready(&name)
                                || crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(&name,facts)
                            {continue;}
                            // Only finite native readiness or a proved empty
                            // initializer discharges it. Unknown is not absent.
                            required.insert(owner.name.clone());
                            result.unresolved.entry(owner.name.clone()).or_insert_with(||format!("unproved native initialization prerequisite {name}"));
                        }
                    }
                },
                Err(error)=>{required.insert(owner.name.clone());result.unresolved.insert(owner.name.clone(),format!("{error:?}"));}
            }
        }
        loop {
            let before=required.len();
            for (owner, parents) in &dependencies {
                if parents.iter().any(|step| {
                    matches!(step, InitializationStep::Source(parent) if required.contains(parent))
                }) {
                    required.insert(owner.clone());
                }
            }
            if before==required.len(){break;}
        }
        for owner in owners {if required.contains(&owner.name) {
            let key=ensure_key(owner); result.owners.insert(owner.name.clone(),key.clone());result.ensures.insert(key);
            if let Some(body)=crate::class_initialization::initializer(owner){result.bodies.insert(owner.name.clone(),CallableKey::source_method_for_type(owner,body));}
        }}
        result.dependencies=dependencies;
        result
    }
}
pub(super) fn install_plan_edges(graph:&mut CallGraph){
    for(owner,key)in graph.initialization.owners.clone(){
        if let Some(body)=graph.initialization.bodies.get(&owner){
            graph.nodes.insert(body.clone());graph.edges.push(CallGraphEdge{caller:key.clone(),callee:body.clone(),kind:CallGraphEdgeKind::DirectMethodCall});
        }
        for step in graph.initialization.dependencies_for(&owner) {
            if let InitializationStep::Source(parent) = step
                && let Some(parent) = graph.initialization.owners.get(parent)
            {
                graph.edges.push(CallGraphEdge{caller:key.clone(),callee:parent.clone(),kind:CallGraphEdgeKind::ClassInitialization});
            }
        }
    }
}
fn catches_initialization(catches:&[JavaType],facts:&FactSet)->bool {
    let error=JavaType::Named{name:"java.lang.Error".into(),args:vec![]};
    catches.iter().any(|catch|facts.hierarchy_subtype_policy(&error,catch).reaches()
        || (!crate::effective_facts::EffectiveFacts::new(facts).has_parsed_source_definition(catch)
            && matches!(catch,JavaType::Named{name,args} if args.is_empty() && crate::stdlib::is_known_java_subtype("java.lang.Error",name))))
}
pub(super) fn record_owner(owner:&str,graph:&mut CallGraph,context:&CallGraphBuildContext<'_>,facts:&FactSet) {
    if catches_initialization(&context.handled_catch_types,facts){return;}
    record_entry(owner,&context.current_callable,graph);
}
pub(super) fn record_entry(owner:&str,caller:&CallableKey,graph:&mut CallGraph) {
    let Some(ensure)=graph.initialization.owners.get(owner).cloned()else{return;};
    let edge=CallGraphEdge{caller:caller.clone(),callee:ensure,kind:CallGraphEdgeKind::ClassInitialization};
    graph.nodes.insert(edge.caller.clone());graph.nodes.insert(edge.callee.clone());
    if !graph.edges.contains(&edge){graph.edges.push(edge);}
}
fn field_owner(expr:&Expr,context:&CallGraphBuildContext<'_>)->Option<(String,String)> {
    match expr {
        // Every lexical value binding shadows a field, including ordinary
        // parameters and non-functional locals. is_callable_local tracks a
        // separate callback/storage property and is not Java lexical lookup.
        Expr::Var(name, _) if context.type_env.local_type(name).is_none()=>context.source_symbols.source_exact_lexical_field_identity(&context.current_type,name).map(|(o,n,_)|(o,n)),
        Expr::FieldAccess(receiver,name, _)=>{
            // Selection returns the declaration key used by OwnerIndex and
            // ConstantValue joins. The expression can retain Java camelCase
            // while that exact declaration has a normalized storage name.
            if let Some(scope)=context.source_symbols.scoped_type_prefix_bindings(&context.current_type,&context.program.imports)
                && let Some(field)=scope.source_static_field(receiver,name,&context.type_env){return Some((field.declaring_owner,field.java_name));}
            let ty=crate::types::infer_expr_type(receiver,&context.type_env);
            context.source_symbols.source_field_identity_for_receiver(&ty,name).map(|(owner,name,_)|(owner,name))
        }
        _=>None,
    }
}
pub(super) fn record_expression(expr:&Expr,graph:&mut CallGraph,context:&CallGraphBuildContext<'_>,facts:&FactSet) {
    if let Some((owner,name))=field_owner(expr,context)
        && let Some(ty)=context.constructor_owners.exact(&owner) {
        let mut fields=ty.members.iter().filter_map(|m|match m{Member::Field(f)if f.name==name=>Some(f),_=>None});
        if let Some(field)=fields.next(){
            if fields.next().is_some(){
                graph.initialization.unresolved.insert(owner.clone(),format!("ambiguous SOURCE field initialization trigger {name}"));
                record_owner(&owner,graph,context,facts);
            }else if field.modifiers.contains(&Modifier::Static) {
                match context.constants.java_constant_variable(ty,field) {
                    Ok(true)=>{},
                    Ok(false)=>record_owner(&owner,graph,context,facts),
                    Err(reason)=>{
                        graph.initialization.unresolved.insert(owner.clone(),format!("unproved SOURCE field constant classification {name}: {reason}"));
                        record_owner(&owner,graph,context,facts);
                    }
                }
            }
        }else{
            graph.initialization.unresolved.insert(owner.clone(),format!("missing exact SOURCE field initialization trigger {name}"));
            record_owner(&owner,graph,context,facts);
        }
    }
    match expr {
        Expr::Call{resolved:Some(call),..}if call.kind==crate::java_ir::CallKind::Static && call.invocation_is_consistent()=>{
            if let Some(owner)=context.constructor_owners.exact(&call.declaring_type){record_owner(&owner.name,graph,context,facts);}
        }
        Expr::New{origin,ty,resolved,..}=>{
            let selected=resolved.as_ref().filter(|c|c.invocation_is_consistent()).and_then(|c|context.constructor_owners.exact(&c.declaring_type))
                .or_else(|| {let JavaType::Named{name,..}=ty else{return None;};context.constructor_owners.written_new(&context.current_type,origin,name)});
            if let Some(owner)=selected {record_owner(&owner.name,graph,context,facts);}
        }
        _=>{}
    }
}

/// The raw execution body invokes the original field initializer producer;
/// copying its syntax must not register a second set of deferred callbacks.
pub(super) fn record_initializer_field(ty:&TypeDecl,ordinal:usize,statement:&Stmt,graph:&mut CallGraph,context:&CallGraphBuildContext<'_>)->bool {
    let steps=match crate::class_initialization::ordered_initializers_with_constants(ty,context.constants) {
        Ok(steps)=>steps,
        Err(reason)=>{
            graph.initialization.unresolved.insert(ty.name.clone(),format!("unproved resolved <clinit> layout at statement {ordinal}: {reason}"));
            return true;
        }
    };
    if !matches!(steps.get(ordinal),Some(crate::class_initialization::InitializationStep::Field(_))){return false;}
    let field=match crate::class_initialization::initializer_statement_field_with_constants(ty,ordinal,context.constants) {
        Ok(Some(field))=>field,
        result=>{
            let reason=result.err().unwrap_or_else(||"synthetic statement differs from original field".into());
            graph.initialization.unresolved.insert(ty.name.clone(),format!("unproved resolved <clinit>/field initializer join at statement {ordinal}: {reason}"));
            return true;
        }
    };
    // The checked own-field store has the same active-use completion as its
    // accessor. Keep that Rust Result ABI even though same-thread recursion
    // makes this particular ensure succeed while the initializer is executing.
    record_entry(&ty.name,&context.current_callable,graph);
    let callee=CallableKey::FieldInitializer{type_name:JavaOwnerKey::source_type(ty),field_name:field.name.clone()};
    graph.nodes.insert(callee.clone());
    graph.edges.push(CallGraphEdge{caller:context.current_callable.clone(),callee,kind:CallGraphEdgeKind::DirectMethodCall});
    let Stmt::Assign{value,..}=statement else{return true;};
    let mut originals=Vec::new();let mut copies=Vec::new();
    crate::semantic_analysis::walk_expr(field.initializer.as_ref().expect("field producer"),&mut|expr|if let Expr::Lambda{body,..}=expr{originals.push(SourceLambdaBodyKey::for_lambda(body));});
    crate::semantic_analysis::walk_expr(value,&mut|expr|if let Expr::Lambda{body,..}=expr{copies.push(SourceLambdaBodyKey::for_lambda(body));});
    for(original,copied)in originals.into_iter().zip(copies){
        if let Some((creator,callable))=graph.source_lambda_frame.as_ref().and_then(|frame|frame.callables.get(&original.domain_key())).and_then(|pair|pair.clone()){
            graph.record_source_lambda_site(copied,&creator,&callable);
        }else{
            graph.initialization.unresolved.insert(ty.name.clone(),format!("unproved original field callback identity at statement {ordinal}"));
        }
    }
    let mut anonymous=Vec::new();
    crate::semantic_analysis::walk_expr(field.initializer.as_ref().unwrap(),&mut|expr|if let Expr::New{body:Some(members),..}=expr{
        for member in members {
            let method=match member {Member::Method(method)|Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl{frame:method,..})=>method,_=>continue};
            let site=method as *const crate::java_ir::MethodDecl as usize;
            anonymous.push(graph.source_lambda_frame.as_ref().and_then(|frame|frame.anonymous_callables.get(&site)).and_then(|pair|pair.clone()));
        }
    });
    let mut ordinal=0;
    crate::semantic_analysis::walk_expr(value,&mut|expr|if let Expr::New{body:Some(members),..}=expr{
        for member in members {
            let method=match member {Member::Method(method)|Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl{frame:method,..})=>method,_=>continue};
            if let Some(Some((creator,callable)))=anonymous.get(ordinal){graph.record_source_anonymous_method_site(method,creator,callable);}
            else {graph.initialization.unresolved.insert(ty.name.clone(),format!("unproved original field anonymous identity at statement {ordinal}"));}
            ordinal+=1;
        }
    });
    true
}

#[cfg(test)]
#[path="usage_class_initialization_tests.rs"]
mod tests;

#[cfg(test)]
#[path="usage_owned_constant_tests.rs"]
mod owned_constant_tests;
