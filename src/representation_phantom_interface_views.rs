//! Invariant physical forwarding views for interface binders which occur in no
//! callable ABI. This never converts a dependent value or copies its payload.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PhantomInterfaceViewPlan {
    pub(crate) phantom_indices: Vec<usize>,
    pub(crate) adapter_name: String,
    pub(crate) trait_name: String,
    pub(crate) arity: usize,
}
impl PhantomInterfaceViewPlan {
    /// Adapter arguments in declaration order; relevant axes must be EXACTLY
    /// equal. Changed phantom axes have separate From/To type parameters.
    pub(crate) fn adapter_type_arguments(&self, from: &[String], to: &[String]) -> Option<Vec<String>> {
        if from.len()!=self.arity || to.len()!=self.arity { return None; }
        let mut out=Vec::new();
        for i in 0..self.arity {
            out.push(from[i].clone());
            if self.phantom_indices.contains(&i) { out.push(to[i].clone()); }
            else if from[i]!=to[i] { return None; }
        }
        Some(out)
    }
    fn names(&self) -> (Vec<String>,Vec<String>,Vec<String>) {
        let mut all=Vec::new(); let mut from=Vec::new(); let mut to=Vec::new();
        for i in 0..self.arity {
            if self.phantom_indices.contains(&i) {
                let f=format!("__JavaPhantomFrom{i}");let t=format!("__JavaPhantomTo{i}");
                all.extend([f.clone(),t.clone()]);from.push(f);to.push(t);
            } else {let k=format!("__JavaPhantomKeep{i}");all.push(k.clone());from.push(k.clone());to.push(k);}
        }
        (all,from,to)
    }
}

fn complete_source_parents(program:&Program, interface:&TypeDecl, path:&mut HashSet<String>)->bool {
    if !path.insert(interface.name.clone()) { return false; }
    let ok=interface.extends.iter().chain(&interface.implements).all(|written| {
        let JavaType::Named{name,args}=crate::parser::parse_hierarchy_type(written) else{return false};
        let Some(parent)=find_type_decl_for_owner_context(program,&interface.name,&name) else{return false};
        // Parent lookup may fall back to a simple name; that is no proof of
        // a complete source callable family for a qualified foreign parent.
        let exact = if name.contains('.') {
            parent.name==name || parent.source_names.as_ref().is_some_and(|n|n.canonical==name)
        } else {
            parent.name==name && interface.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())
                .zip(parent.source_names.as_ref().and_then(|n|n.original_declaration.as_ref()))
                .is_some_and(|(a,b)|a.original_source_arc()==b.original_source_arc())
        };
        exact && parent.kind==TypeKind::Interface && parent.type_params.len()==args.len()
            && complete_source_parents(program,parent,path)
    });
    path.remove(&interface.name);ok
}

pub(crate) fn phantom_interface_view_plan(program:&Program,interface:&TypeDecl,signatures:&SignaturePlan)->Option<PhantomInterfaceViewPlan> {
    if interface.kind!=TypeKind::Interface || interface.type_params.is_empty()
        || interface.type_param_bounds.iter().any(Option::is_some)
        || !complete_source_parents(program,interface,&mut HashSet::new()) {return None;}
    let contracts=specialized_interface_instance_contracts(program,interface,&HashMap::new());
    if contracts.is_empty() {return None;}
    let mut used=HashSet::new();
    for c in &contracts {
        if !c.method.type_params.is_empty() || c.method.type_param_bounds.iter().any(Option::is_some)
            || c.owner.type_param_bounds.iter().any(Option::is_some) {return None;}
        let sig=signatures.method_signature(c.owner,c.method)?;
        if sig.params().len()!=c.param_types.len() {return None;}
        let shapes=specialized_interface_method_param_shapes(c.owner,c.method,Some(&c.param_types),program,signatures);
        if shapes.len()!=c.param_types.len() {return None;}
        let result=if c.return_type==JavaType::Void {None} else {
            Some(trait_method_return_shape_plan(c.owner,c.method,program,signatures)?)
        };
        for (i,p) in interface.type_params.iter().enumerate() {
            if c.param_types.iter().chain(std::iter::once(&c.return_type)).any(|t|java_type_mentions_type_param(t,p))
                || shapes.iter().any(|s|java_type_mentions_type_param(&s.java_ty,p))
                || result.as_ref().is_some_and(|s|java_type_mentions_type_param(&s.java_ty,p))
            {used.insert(i);}
        }
    }
    let phantom_indices=(0..interface.type_params.len()).filter(|i|!used.contains(i)).collect::<Vec<_>>();
    if phantom_indices.is_empty(){return None;}
    Some(PhantomInterfaceViewPlan{phantom_indices,adapter_name:format!("__JavaPhantomView{}",rust_name_for_java_named_type(&interface.name)),trait_name:rust_name_for_java_named_type(&interface.name),arity:interface.type_params.len()})
}

fn rendered_methods(program:&Program,interface:&TypeDecl,signatures:&SignaturePlan,facts:&FactSet,exceptions:&ProgramExceptionPlan,representations:&RepresentationPlan,plan:&PhantomInterfaceViewPlan)->Option<Vec<String>> {
    let (_,from,to)=plan.names();let trait_name=&plan.trait_name;
    let substitutions=|args:&[String]|interface.type_params.iter().cloned().zip(args.iter().map(|n|JavaType::Named{name:n.clone(),args:vec![]})).collect::<HashMap<_,_>>();
    let source=substitutions(&from);let target=substitutions(&to);let mut methods=Vec::new();
    for c in specialized_interface_instance_contracts(program,interface,&HashMap::new()) {
        let render=|mapping:&HashMap<String,JavaType>| {
            let params=c.param_types.iter().map(|t|crate::resolve::substitute_method_type_variables(t,mapping)).collect::<Vec<_>>();
            let returned=crate::resolve::substitute_method_type_variables(&c.return_type,mapping);
            let shape=specialized_interface_method_return_shape(c.owner,c.method,&returned,program,signatures,representations);
            let owners=c.owner.type_params.iter().map(|p| {
                let identity=JavaType::Named{name:p.clone(),args:vec![]};
                let actual=c.owner_substitutions.get(p).unwrap_or(&identity);
                (p.clone(),crate::resolve::substitute_method_type_variables(actual,mapping))
            }).collect();
            trait_method_signature_with_receiver_and_return_shape_and_params(c.owner,c.method,signatures,facts,
                trait_method_exception_plan(c.owner,c.method,program,exceptions),
                trait_method_receiver_plan(c.owner,c.method,program,signatures,representations),shape,program,Some(&params),representations,Some(&owners))
        };
        let source_sig=render(&source);let target_sig=render(&target);
        // Includes rendered where clauses, physical slots, receiver and Result
        // effect. A hidden physical dependency is not phantom permission.
        if source_sig!=target_sig || source_sig.contains("where ") {return None;}
        let signature=target_sig.trim().strip_suffix(';')?;
        let name=c.method.rust_name.clone().unwrap_or_else(||crate::parser::to_snake_case(&c.method.name));
        let receiver=match trait_method_receiver_plan(c.owner,c.method,program,signatures,representations).unwrap_or(ReceiverPlan::Shared) {
            ReceiverPlan::Mutable=>"&mut *self.__java_inner",ReceiverPlan::Shared=>"&*self.__java_inner",ReceiverPlan::None=>return None,
        };
        let args=c.method.params.iter().map(|p|rust_identifier_token(&p.name)).collect::<Vec<_>>();
        let comma=if args.is_empty(){""}else{", "};
        methods.push(format!("{signature} {{ {trait_name}::<{}>::{name}({receiver}{comma}{}) }}",from.join(", "),args.join(", ")));
    }
    Some(methods)
}

pub(crate) fn phantom_interface_view_is_emittable(program:&Program,interface:&TypeDecl,signatures:&SignaturePlan,facts:&FactSet,exceptions:&ProgramExceptionPlan,representations:&RepresentationPlan)->bool {
    phantom_interface_view_plan(program,interface,signatures).is_some_and(|p|rendered_methods(program,interface,signatures,facts,exceptions,representations,&p).is_some())
}

pub(super) fn phantom_interface_view_adapter_item(interface:&TypeDecl,program:&Program,signatures:&SignaturePlan,facts:&FactSet,exceptions:&ProgramExceptionPlan,representations:&RepresentationPlan)->Option<String> {
    let plan=phantom_interface_view_plan(program,interface,signatures)?;
    let mut methods=rendered_methods(program,interface,signatures,facts,exceptions,representations,&plan)?;
    let (all,from,to)=plan.names();let name=&plan.adapter_name;let trait_name=&plan.trait_name;
    let source=format!("{trait_name}<{}>",from.join(", "));let target=format!("{trait_name}<{}>",to.join(", "));
    let bounds=all.iter().map(|n|format!("{n}: 'static")).collect::<Vec<_>>().join(", ");let args=all.join(", ");
    methods.extend([
        format!("fn as_any(&self) -> &dyn std::any::Any {{ <dyn {source}>::as_any(&*self.__java_inner) }}"),
        format!("fn __java_reference_identity(&self) -> *const () {{ <dyn {source}>::__java_reference_identity(&*self.__java_inner) }}"),
        format!("fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> {{ <dyn {source}>::clone_any(&*self.__java_inner) }}"),
        format!("fn clone_box(&self) -> std::boxed::Box<dyn {target}> {{ std::boxed::Box::new(std::clone::Clone::clone(self)) }}"),
    ]);
    Some(format!("pub struct {name}<{bounds}> {{ __java_inner: std::boxed::Box<dyn {source}>, __java_marker: std::marker::PhantomData<fn() -> ({})> }}\nimpl<{bounds}> Clone for {name}<{args}> {{ fn clone(&self) -> Self {{ Self {{ __java_inner: <dyn {source}>::clone_box(&*self.__java_inner), __java_marker: std::marker::PhantomData }} }} }}\nimpl<{bounds}> {name}<{args}> {{ pub fn new(__java_inner: std::boxed::Box<dyn {source}>) -> Self {{ Self {{ __java_inner, __java_marker: std::marker::PhantomData }} }} }}\nimpl<{bounds}> {target} for {name}<{args}> {{\n{}\n}}",to.join(", "),methods.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn solved(source:&str)->(Program,FactSet,RepresentationPlan,SignaturePlan) {
        let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
        crate::prepare_program_after_parse(&mut parsed.program,source);
        crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
        let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);binders.normalize(&mut parsed.program);
        crate::resolve::normalize_native_optional_units(&mut[&mut parsed.program]);
        let owned=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
        let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&crate::stdlib::rust_stdlib_signature_facts());
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&resolved.facts,&FactSet::default());
        let reps=crate::representation::plan_representations(&resolved.program,&semantic.facts);
        let signatures=crate::signature::solve_signatures_with_facts(&resolved.program,&reps,&semantic.usage,&semantic.facts);
        (resolved.program,semantic.facts,reps,signatures)
    }
    #[test]
    fn phantom_interface_view_keeps_relevant_axis_and_independent_hidden_axes() {
        let(p,_,_,s)=solved("interface Like<T,A,R>{R get();}");let ty=&p.types[0];
        let plan=phantom_interface_view_plan(&p,ty,&s).expect("two independent unused axes");
        assert_eq!(plan.phantom_indices,vec![0,1]);
        let from=vec!["Object".into(),"NonCloneHeader".into(),"String".into()];
        let to=vec!["Object".into(),"ErasedHeader".into(),"String".into()];
        assert_eq!(plan.adapter_type_arguments(&from,&to),Some(vec!["Object".into(),"Object".into(),"NonCloneHeader".into(),"ErasedHeader".into(),"String".into()]));
        let mut wrong=to;wrong[2]="DifferentResult".into();assert!(plan.adapter_type_arguments(&from,&wrong).is_none());
    }
    #[test]
    fn phantom_interface_view_inherited_and_default_inputs_are_not_hidden() {
        let(p,_,_,s)=solved("interface Parent<A>{void accept(A value);} interface Child<T,A,R> extends Parent<A>{default R get(){return null;}}");
        let child=p.types.iter().find(|t|t.name=="Child").unwrap();
        let plan=phantom_interface_view_plan(&p,child,&s).unwrap();assert_eq!(plan.phantom_indices,vec![0]);
    }
    #[test]
    fn phantom_interface_view_rejects_nested_collector_dependencies_and_generic_methods() {
        let(p,_,_,s)=solved("interface Sup<X>{X get();} interface Fn<X,Y>{Y apply(X value);} interface Collector<T,A,R>{Sup<A> supplier();Fn<A,R> finisher();void add(A state,T value);}");
        let ty=p.types.iter().find(|t|t.name=="Collector").unwrap();assert!(phantom_interface_view_plan(&p,ty,&s).is_none());
        let(p,_,_,s)=solved("interface Generic<A,B>{<X> X echo(X value);}");assert!(phantom_interface_view_plan(&p,&p.types[0],&s).is_none());
    }
    #[test]
    fn phantom_interface_view_requires_actual_signatures_and_complete_source_parents() {
        let(p,_,_,_)=solved("interface Like<T,A,R>{R get();}");
        assert!(phantom_interface_view_plan(&p,&p.types[0],&SignaturePlan::default()).is_none());
        let(p,_,_,s)=solved("interface Like<T,A,R>{R get();}");let mut q=p.clone();q.types[0].extends=Some("MissingParent".into());
        assert!(phantom_interface_view_plan(&q,&q.types[0],&s).is_none());
        let(p,_,_,s)=solved("interface Parent<A>{} interface Like<T,A,R>{R get();}");
        let mut wrong=p.clone();wrong.types[0].name="r.Parent".into();
        wrong.types[0].source_names.as_mut().unwrap().canonical="r.Parent".into();
        wrong.types[1].extends=Some("q.Parent<A>".into());
        assert!(phantom_interface_view_plan(&wrong,&wrong.types[1],&s).is_none(),"foreign qualified parent is not same-leaf source permission");
        let(p,_,_,s)=solved("interface Bound<T,A extends T,R>{R get();}");assert!(phantom_interface_view_plan(&p,&p.types[0],&s).is_none());
    }
    #[test]
    fn phantom_interface_view_emits_header_forwarding_without_payload_clone_bounds() {
        let(p,f,r,s)=solved("interface Like<T,A,R>{R get();}");
        let item=phantom_interface_view_adapter_item(&p.types[0],&p,&s,&f,&ProgramExceptionPlan::default(),&r).expect("same full callable ABI");
        assert!(item.contains("__JavaPhantomViewLike"),"{item}");
        assert!(item.contains("__java_inner: std::boxed::Box<dyn Like<__JavaPhantomFrom0, __JavaPhantomFrom1, __JavaPhantomKeep2>>"),"{item}");
        assert!(item.contains("Like::<__JavaPhantomFrom0, __JavaPhantomFrom1, __JavaPhantomKeep2>::get("),"{item}");
        assert!(item.contains("-> __JavaPhantomKeep2"),"relevant generic result stays in the same frame: {item}");
        assert!(item.contains("::__java_reference_identity(&*self.__java_inner)"),"{item}");
        assert!(item.contains("::clone_any(&*self.__java_inner)"),"{item}");
        assert!(!item.contains(": Clone")&&!item.contains("impl From<"),"{item}");
    }
}
