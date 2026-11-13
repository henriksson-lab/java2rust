//! PRIVATE compositional replay prototype. A selected inherited body is not
//! relabeled as a declaration of its physical receiver. This view only maps
//! current source structure; KnownSourceFactorySite still proves owned syntax,
//! source scope, provider constructor and current TYPE derivation independently.
use super::*;

pub(crate) struct SelectedSourceBodyReplay<'a> {
    emitted_owner: &'a TypeDecl,
    emitted_method: &'a MethodDecl,
    declaration_owner: &'a TypeDecl,
    declaration_method: &'a MethodDecl,
}
fn canonical(owner:&TypeDecl)->Option<&str>{Some(&owner.source_names.as_ref()?.canonical)}
fn unique_current_owner<'a>(owner:&TypeDecl,program:&'a Program)->Option<&'a TypeDecl>{
    let name=canonical(owner)?;let types=all_types(program);
    let mut matches=types.iter().filter(|(ty,_)|canonical(ty)==Some(name));
    let(ty,_)=matches.next()?;
    if matches.next().is_some() || ty.source_names!=owner.source_names || !same_source_header(ty,owner){return None;}
    Some(*ty)
}
fn specialized_for_emission(program:&Program,target:&TypeDecl,
    inherited:&crate::inherited_members::InheritedInstanceMethodRef<'_>,
    support_contexts:&[&Program])->Option<MethodDecl>{
    // The production specialization historically defaults missing bindings to
    // empty. That absence is not evidence for a derived replay capability.
    crate::inherited_members::source_ancestor_type_arguments(program,target,inherited.declaring_ty())?;
    let method=crate::inherited_members::specialized_inherited_method_for_type(program,target,inherited);
    let mut method=crate::inherited_members::method_with_synthesized_source_wildcard_params(
        &method,target,support_contexts);
    method.rust_name=Some(inherited.rust_name().to_owned());Some(method)
}
/// Select the unique actual source body before looking up ANY factory site.
/// No arity/name-only origin inference and no mutable facts cache is used.
/// The final original-Java proof remains in replay_factory below.
pub(crate) fn select_body_for_emission<'a>(
    emitted_owner:&'a TypeDecl, emitted_method:&'a MethodDecl,
    program:&'a Program,support_contexts:&[&Program],
)->Option<SelectedSourceBodyReplay<'a>>{
    let current=unique_current_owner(emitted_owner,program)?;
    let mut candidates=Vec::new();
    for member in &current.members {
        if let Member::Method(method)=member {
            if method.span==emitted_method.span && method.original_type_context==emitted_method.original_type_context
                && crate::inherited_members::method_with_synthesized_source_wildcard_params(
                    method,current,support_contexts)==*emitted_method
                && crate::inherited_members::method_with_synthesized_source_wildcard_params(
                    method,current,&[program])==*emitted_method {
                candidates.push((current,method));
            }
        }
    }
    let selected=crate::inherited_members::checked_inherited_instance_method_selection(current,program);
    if !selected.issues.is_empty(){return None;}
    for inherited in selected.methods{
        let declaration=inherited.method();
        if declaration.span!=emitted_method.span || declaration.original_type_context!=emitted_method.original_type_context {continue;}
        if declaration.body.is_none() || declaration.modifiers.contains(&crate::java_ir::Modifier::Abstract){continue;}
        let Some(expected)=specialized_for_emission(program,current,&inherited,support_contexts)else{continue;};
        // Metadata/signatures use the support-only frame. Extra lowering
        // contexts must reconstruct that identical callable before admission.
        let Some(canonical)=specialized_for_emission(program,current,&inherited,&[program])else{continue;};
        if expected==canonical && &expected==emitted_method {
            candidates.push((inherited.declaring_ty(),declaration));
        }
    }
    let [(declaration_owner,declaration_method)]=candidates.as_slice()else{return None;};
    if declaration_method.original_type_context.is_none(){return None;}
    Some(SelectedSourceBodyReplay{emitted_owner,emitted_method,
        declaration_owner:*declaration_owner,declaration_method:*declaration_method})
}
impl SelectedSourceBodyReplay<'_>{
    pub(crate) fn declaration_owner(&self)->&TypeDecl{self.declaration_owner}
    pub(crate) fn matches_lexical_hint(&self,owner:Option<&TypeDecl>)->bool{
        match owner {
            Some(owner)=>owner.source_names==self.declaration_owner.source_names
                &&same_source_header(owner,self.declaration_owner),
            None=>self.emitted_owner.source_names==self.declaration_owner.source_names,
        }
    }
    pub(crate) fn matches_method_contract(&self,owner:&TypeDecl,method:&MethodDecl)->bool{
        owner.source_names==self.declaration_owner.source_names
            &&same_source_header(owner,self.declaration_owner)
            &&method==self.declaration_method
    }
}
impl<'a> SelectedSourceBodyReplay<'a>{
    pub(crate) fn replay_factory(&self,site:&'a KnownSourceFactorySite,expression:&'a Expr,
        program:&'a Program,facts:&crate::facts::FactSet,prepared:Option<&PreparedOriginalTypeReplay>,support_contexts:&[&Program])
        ->Option<ReplayedKnownFactory<'a>>{
        // Require this exact full current owner/body view at every use. A
        // declaration pointer or retained view cannot bless a different AST.
        let current=unique_current_owner(self.emitted_owner,program)?;
        let replay=select_body_for_emission(current,self.emitted_method,program,support_contexts)?;
        if replay.declaration_owner.source_names!=self.declaration_owner.source_names
            || replay.declaration_method!=self.declaration_method {return None;}
        let Stmt::Return(Some(current_return))=self.emitted_method.body.as_ref()?.statements.last()?else{return None;};
        if current_return!=expression{return None;}
        let caller=canonical(self.declaration_owner)?;
        if site.callable.owner()!=caller{return None;}
        let ancestry=&facts.source_spliterator_ancestry;
        let emitted=canonical(self.emitted_owner)?;
        if ancestry.blocked_owners.contains(emitted)||ancestry.blocked_original_owners.contains(emitted){return None;}
        if self.emitted_owner.source_names==self.declaration_owner.source_names {
            return site.replay_with_original_types(expression,self.declaration_owner,
                self.declaration_method,program,facts,prepared);
        }
        let prepared=prepared?; // derived bodies always require real owned TYPE/census context
        if !prepared.matches_current_declaration_census(program){return None;}
        let owned=derive_original_header_context_with_original_types(facts,true,Some(prepared))?;
        let owners=all_types(&owned.program);
        let mut expected=owners.iter().filter(|(ty,_)|canonical(ty)==Some(emitted));
        let(owner,_)=expected.next()?;
        if expected.next().is_some() || !same_source_header_with_owned_derivation(
            self.emitted_owner,owner,program,&owned,facts){return None;}
        // The genuine original declaration is replayed unchanged. Current
        // construction is mapped only after exact controlled body derivation.
        // Existing replay retains original imports/context/body/params/return,
        // New source range/stable arguments and exact resolved ctor guards.
        site.replay_with_original_types(expression,self.declaration_owner,
            self.declaration_method,program,facts,Some(prepared))
    }
}
/// Semantic metadata inventory, not original authority. These exact transforms
/// are also validated by select_body_for_emission and by the emitting consumer.
/// The caller must still replay an owned original site before recording effects
/// or nullable-return aliases. No cloned site is inserted into child facts.
pub(crate) fn effective_methods_for_metadata<'a>(program:&'a Program,sites:&[&KnownSourceFactorySite])
    ->Vec<(&'a TypeDecl,MethodDecl)>{
    let mut methods=Vec::new();
    if sites.is_empty(){return methods;}
    let relevant=|method:&MethodDecl|sites.iter().any(|site|site.caller_start==method.span.start()&&site.caller_end==method.span.end()&&site.original_context==method.original_type_context);
    for(owner,_)in all_types(program){
        for member in &owner.members{if let Member::Method(method)=member{if relevant(method){methods.push((owner,crate::inherited_members::method_with_synthesized_source_wildcard_params(method,owner,&[program])));}}}
        let selected=crate::inherited_members::checked_inherited_instance_method_selection(owner,program);
        if !selected.issues.is_empty(){continue;}
        for inherited in selected.methods{
            if !relevant(inherited.method()){continue;}
            if let Some(method)=specialized_for_emission(program,owner,&inherited,&[program]){methods.push((owner,method));}
        }
    }
    methods
}

#[cfg(test)]
mod inherited_factory_replay_contracts {
    use super::*;
    use crate::original_java_authority::{OwnedOriginalAnalysisRequest,OriginalEncoding,
        OriginalTypeUnitRole as Role,VerifiedOriginalEnvironment};
    use crate::original_string_type_binding::{OriginalTypeContextBinding,PreparedNamespaceMerge};
    use std::{path::PathBuf,sync::Arc};
    #[test]
    fn selected_inherited_body_composes_original_site_and_current_constructor_without_relabel(){
        let source=include_str!("../../tests/fixtures/InheritedManagedFactoryProbe.java");
        let root=std::env::temp_dir().join(format!("inherited-source-factory-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let path=root.join("InheritedManagedFactoryProbe.java");std::fs::write(&path,source).unwrap();
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let env=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned"),
        }).unwrap());
        let typed=env.type_selection_context(&[(path.clone(),Role::Primary,&parsed)]).unwrap();
        let mut program=parsed.program.clone();let identities=[(Some(path.as_path()),Role::Primary)];
        let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut[(&mut program,source)],Some(OriginalTypeContextBinding{context:&typed,units:&identities})).unwrap();
        crate::prepare_program_after_parse(&mut program,source);
        {let mut units=[&mut program];crate::qualify_duplicate_program_type_names(&mut units);let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);binders.normalize(units[0]);crate::resolve::normalize_native_optional_units(&mut units);}
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.source_spliterator_ancestry=crate::java_spliterator_plan::collect_original_units(&[&program]);
        let prepared=receipt.seal_prepared(&program,&[&program],PreparedNamespaceMerge::Empty).unwrap();
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&program,prepared.clone()).unwrap();
        let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&program,Default::default(),&symbols,&facts);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let current=crate::program_with_synthetic_local_capture_types(resolved.program,&resolved.facts);
        let owners=all_types(&current);
        let child=owners.iter().find(|(ty,_)|canonical(ty)==Some("InheritedManagedFactoryProbe.Child")).unwrap().0;
        let api=owners.iter().find(|(ty,_)|canonical(ty)==Some("InheritedManagedFactoryProbe.Api")).unwrap().0;
        assert!(facts.source_spliterator_ancestry.declarations[canonical(child).unwrap()].known_factory_sites.is_empty(),"original child never owns a copied factory site");
        let sites=&facts.source_spliterator_ancestry.declarations[canonical(api).unwrap()].known_factory_sites;assert_eq!(sites.len(),1);
        let inherited=crate::inherited_members::inherited_instance_method_refs_for_type(child,&current).into_iter().find(|m|m.method().name=="make").unwrap();
        let method=specialized_for_emission(&current,child,&inherited,&[&current]).unwrap();
        let Stmt::Return(Some(expr))=method.body.as_ref().unwrap().statements.last().unwrap()else{panic!("real returned factory");};
        assert!(sites[0].replay_with_original_types(expr,child,&method,&current,&facts,Some(&prepared)).is_none(),"old original-owner checks remain strict");
        let body=select_body_for_emission(child,&method,&current,&[&current]).unwrap();
        assert!(body.matches_lexical_hint(Some(api)));assert!(!body.matches_lexical_hint(None));assert!(body.matches_method_contract(api,inherited.method()));
        let original_method=inherited.method();
        let id=original_method.original_type_context.as_ref().unwrap().named_declaration_at(original_method.span,"method_declaration").unwrap();
        let raw=prepared.selected_original_method(id).unwrap();
        let owner_key=crate::java_signature::JavaOwnerKey::resolved_source(canonical(api).unwrap().to_owned());
        assert_ne!(crate::java_signature::JavaCallableKey::source_method_for_owner(owner_key.clone(),raw.method),
            crate::java_signature::JavaCallableKey::source_method_for_owner(owner_key,original_method),
            "raw short source parameter and resolved qualified parameter need independent original resolution");
        let birth=body.replay_factory(&sites[0],expr,&current,&facts,Some(&prepared),&[&current]).unwrap();
        assert_eq!(canonical(birth.provider),Some("InheritedManagedFactoryProbe.Cursor"));
        let protocol_keys = ["tryAdvance", "forEachRemaining", "trySplit"].map(|name| {
            let mut methods = birth.provider.members.iter().filter_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            });
            let method = methods.next().expect("actual inherited fixture protocol method");
            assert!(methods.next().is_none());
            JavaCallableKey::source_method_for_type(birth.provider, method)
        });
        assert!(selected_original_bodies_match_with_original_types(
            &protocol_keys, "InheritedManagedFactoryProbe.Item", &current, &facts, Some(&prepared),
        ), "actual provider bodies bind native Objects/Consumer in Cursor's saved scope, despite Child helper TYPE shadows");
        assert!(!selected_original_bodies_match_with_original_types(
            &protocol_keys, "InheritedManagedFactoryProbe.Item", &current, &facts, None,
        ), "legacy global TYPE veto remains conservative without saved original authority");
        assert!(std::ptr::eq(birth.construction,match expr{Expr::Call{args,..}=>&args[0],_=>unreachable!()}),"consumer receives actual mapped current construction, never original replacement code");
        assert!(body.replay_factory(&sites[0],expr,&current,&facts,None,&[&current]).is_none(),"facts-only fallback cannot bootstrap inherited derivation");
        let mut changed=method.clone();changed.body.as_mut().unwrap().statements.insert(0,Stmt::Expr(Expr::Literal(Literal::Int(123))));assert!(select_body_for_emission(child,&changed,&current,&[&current]).is_none());
        let mut changed=method.clone();changed.original_type_context=None;assert!(select_body_for_emission(child,&changed,&current,&[&current]).is_none());
        let mut constructor=expr.clone();if let Expr::Call{args,..}=&mut constructor{if let Expr::New{resolved:Some(selected),..}=&mut args[0]{selected.rust_name.push_str("_wrong");}}
        assert!(body.replay_factory(&sites[0],&constructor,&current,&facts,Some(&prepared),&[&current]).is_none());
        let effective=effective_methods_for_metadata(&current,&sites.iter().collect::<Vec<_>>());assert!(effective.iter().any(|(owner,m)|canonical(owner)==canonical(child)&&m.name=="make"),"effect/nullability aliases include actual selected inherited callable");
        assert!(facts.source_spliterator_ancestry.declarations[canonical(child).unwrap()].known_factory_sites.is_empty());
        // Exercise the actual solver boundary as well as the original-body
        // replay: a direct root has no flattened superclass certificate.
        let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&program);
        let mut external=facts.clone();
        external.original_anonymous_class_context=Some(env.anonymous_class_context(&[(path.clone(),&parsed)]).unwrap());
        external.original_object_equals_context=Some(env.object_equals_context(&[(path.clone(),&parsed)]).unwrap());
        let build=crate::build_batch_translation_context(program.clone(),Program::default(),true,&external,&emission,None,std::time::Instant::now(),Some(prepared.clone()));
        let context=&build.context;
        let provider=context.signatures.native_contract_inventory().source_spliterator_plans.iter()
            .find(|plan|plan.ancestry.original_owner=="InheritedManagedFactoryProbe.Cursor").expect("actual solved source provider");
        assert!(provider.current_storage.shared()&&provider.current_storage.is_implemented());
        assert!(provider.flattened_state_base.is_none(),"this is direct state, never fabricated inherited replay");
        let split=provider.selected_operation(crate::java_spliterator_plan::SpliteratorOperation::Split).unwrap();
        let solved=context.signatures.method_signature_by_java_key(&split.declaration).expect("actual selected Split signature");
        assert!(matches!(solved.return_shape().unwrap().view,crate::slot_shape::ViewShape::SourceSpliteratorWrite(_)),"direct root must obtain a solved write ABI, not a manually marked plan: {:?}",solved.return_shape());
        let mut exact_external=crate::facts::FactSet::default();
        exact_external.original_anonymous_class_context=external.original_anonymous_class_context.clone();
        exact_external.original_object_equals_context=external.original_object_equals_context.clone();
        let exact=crate::translate_source_with_facts_and_original_type_context(source,&exact_external,
            crate::OriginalTypeSelectionBinding{context:&typed,units:&identities});
        assert!(!exact.diagnostics.has_errors(),"{:?}",exact.diagnostics);
        let cursor=exact.rust.split("impl InheritedManagedFactoryProbe_Cursor {").nth(1)
            .expect("actual source provider implementation").split("\n}\n").next().unwrap();
        for method in ["try_advance","try_advance_with_outer","for_each_remaining","for_each_remaining_with_outer"] {
            let start=cursor.find(&format!("fn {method}("))
                .or_else(||cursor.find(&format!("fn {method}<"))).expect("actual provider method");
            let tail=&cursor[start..];let open=tail.find('{').unwrap();let mut depth=0;
            let end=tail[open..].char_indices().find_map(|(index,ch)|{
                match ch{'{'=>depth+=1,'}'=>depth-=1,_=>{}}
                (depth==0).then_some(open+index+1)
            }).unwrap();
            let body=&tail[open..end];
            assert_eq!(body.matches("as Box<dyn InheritedManagedFactoryProbe_Item>").count(),1,
                "one completed concrete-to-interface upcast per original value construction in {method}: {body}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
