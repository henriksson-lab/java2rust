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
    emission_declaration_owner: &'a TypeDecl,
    crossed_owner_views: bool,
}
fn canonical(owner:&TypeDecl)->Option<&str>{Some(&owner.source_names.as_ref()?.canonical)}
fn unique_current_owner<'a>(owner:&TypeDecl,program:&'a Program,
    facts:&crate::facts::FactSet,prepared:Option<&PreparedOriginalTypeReplay>,
    require_owned_derivation:bool)->Option<&'a TypeDecl>{
    let name=canonical(owner)?;let types=all_types(program);
    let mut matches=types.iter().filter(|(ty,_)|canonical(ty)==Some(name));
    let(ty,_)=matches.next()?;
    if matches.next().is_some() || ty.source_names!=owner.source_names{return None;}
    let valid=if require_owned_derivation {
        source_emission_owner_views_have_owned_derivation(owner,ty,program,facts,prepared)
    }else{source_emission_owner_views_match(owner,ty,program,facts,prepared)};
    if !valid{return None;}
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
    facts:&crate::facts::FactSet,prepared:Option<&PreparedOriginalTypeReplay>,
)->Option<SelectedSourceBodyReplay<'a>>{
    select_body_in_validated_views(emitted_owner,emitted_method,program,support_contexts,facts,prepared,false)
}
fn select_body_in_validated_views<'a>(
    emitted_owner:&'a TypeDecl,emitted_method:&'a MethodDecl,program:&'a Program,
    support_contexts:&[&Program],facts:&crate::facts::FactSet,
    prepared:Option<&PreparedOriginalTypeReplay>,require_owned_derivation:bool,
)->Option<SelectedSourceBodyReplay<'a>>{
    let current=unique_current_owner(emitted_owner,program,facts,prepared,require_owned_derivation)?;
    let crossed_owner_views=require_owned_derivation || !same_source_header(emitted_owner,current);
    let(declaration_owner,declaration_method)=select_body_in_owner(current,emitted_method,program,support_contexts)?;
    let emission_declaration_owner=if crossed_owner_views {
        let(owner,method)=select_body_in_owner(emitted_owner,emitted_method,program,support_contexts)?;
        if owner.source_names!=declaration_owner.source_names || method!=declaration_method {return None;}
        owner
    }else{declaration_owner};
    Some(SelectedSourceBodyReplay{emitted_owner,emitted_method,declaration_owner,
        declaration_method,emission_declaration_owner,crossed_owner_views})
}
fn select_body_in_owner<'a>(current:&'a TypeDecl,emitted_method:&MethodDecl,
    program:&'a Program,support_contexts:&[&Program])->Option<(&'a TypeDecl,&'a MethodDecl)>{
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
    Some((*declaration_owner,*declaration_method))
}
impl SelectedSourceBodyReplay<'_>{
    pub(crate) fn declaration_owner(&self)->&TypeDecl{self.declaration_owner}
    fn matches_declaration_owner(&self,owner:&TypeDecl)->bool{
        if self.crossed_owner_views {
            owner==self.declaration_owner || owner==self.emission_declaration_owner
        }else{
            owner.source_names==self.declaration_owner.source_names
                &&same_source_header(owner,self.declaration_owner)
        }
    }
    pub(crate) fn matches_lexical_hint(&self,owner:Option<&TypeDecl>)->bool{
        match owner {
            Some(owner)=>self.matches_declaration_owner(owner),
            None=>self.emitted_owner.source_names==self.declaration_owner.source_names,
        }
    }
    pub(crate) fn matches_method_contract(&self,owner:&TypeDecl,method:&MethodDecl)->bool{
        self.matches_declaration_owner(owner)
            &&method==self.declaration_method
    }
}
impl<'a> SelectedSourceBodyReplay<'a>{
    pub(crate) fn replay_factory(&self,site:&'a KnownSourceFactorySite,expression:&'a Expr,
        program:&'a Program,facts:&crate::facts::FactSet,prepared:Option<&PreparedOriginalTypeReplay>,support_contexts:&[&Program])
        ->Option<ReplayedKnownFactory<'a>>{
        // Require this exact full current owner/body view at every use. A
        // declaration pointer or retained view cannot bless a different AST.
        // Keep the actual emitted view: canonicalizing then forgetting it
        // would let a later replay bypass the independent two-view proof.
        let replay=select_body_in_validated_views(self.emitted_owner,self.emitted_method,
            program,support_contexts,facts,prepared,self.crossed_owner_views)?;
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

    fn owned_emission_views_fixture()->(PathBuf,crate::facts::FactSet,
        PreparedOriginalTypeReplay,Program,TypeDecl){
        // A second real abstract declaration gives the asymmetric canonical
        // surface checks a parameter contract; nextLong() itself is unchanged.
        let base=include_str!("../../tests/fixtures/inherited_factory_header/Base.java")
            .replace("long nextLong();","long nextLong(); long checked(long value);");
        let sources=[base.as_str(),
            include_str!("../../tests/fixtures/inherited_factory_header/Item.java"),
            include_str!("../../tests/fixtures/inherited_factory_header/Support.java")];
        let root=std::env::temp_dir().join(format!("java2rust-owned-emission-views-{}-{}",
            std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let paths=[root.join("Base.java"),root.join("Item.java"),root.join("Support.java")];
        for(path,source)in paths.iter().zip(sources){std::fs::write(path,source).unwrap();}
        let parsed=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
        assert!(parsed.iter().all(|unit|!unit.diagnostics.has_errors()));
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:paths.to_vec(),
            encoding:OriginalEncoding::Utf8,workspace:root.join("owned"),
        }).unwrap());
        let typed_units=paths.iter().cloned().zip(&parsed).map(|(path,unit)|(path,Role::Primary,unit)).collect::<Vec<_>>();
        let typed=environment.type_selection_context(&typed_units).unwrap();
        let identities=paths.iter().map(|path|(Some(path.as_path()),Role::Primary)).collect::<Vec<_>>();
        let mut programs=parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
        let receipt={let mut units=programs.iter_mut().zip(sources).map(|(unit,source)|(unit,source)).collect::<Vec<_>>();
            crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
                &mut units,Some(OriginalTypeContextBinding{context:&typed,units:&identities})).unwrap()};
        for(unit,source)in programs.iter_mut().zip(sources){crate::prepare_program_after_parse(unit,source);}
        {let mut units=programs.iter_mut().collect::<Vec<_>>();crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
            for unit in &mut units{binders.normalize(unit);}crate::resolve::normalize_native_optional_units(&mut units);}
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        facts.source_spliterator_ancestry=crate::java_spliterator_plan::collect_original_units(&programs.iter().collect::<Vec<_>>());
        let mut namespace=Program::default();for unit in &programs{crate::merge_program_context(&mut namespace,unit.clone());}
        let prepared=receipt.seal_prepared(&namespace,&programs.iter().collect::<Vec<_>>(),PreparedNamespaceMerge::Empty).unwrap();
        let symbols=crate::resolve::source_symbols_from_prepared_original_types(&namespace,prepared.clone()).unwrap();
        let complete=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&namespace,Default::default(),&symbols,&facts);
        let single=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&programs[1],Default::default(),&symbols,&facts);
        assert!(!complete.diagnostics.has_errors(),"{:?}",complete.diagnostics);
        assert!(!single.diagnostics.has_errors(),"{:?}",single.diagnostics);
        let raw=single.program.types.into_iter().find(|ty|canonical(ty)==Some("p.Item")).unwrap();
        (root,facts,prepared,complete.program,raw)
    }
    fn stream_method(owner:&TypeDecl)->&MethodDecl{
        let mut methods=owner.members.iter().filter_map(|member|match member{
            Member::Method(method)if method.name=="stream"=>Some(method),_=>None});
        let first=methods.next().unwrap();assert!(methods.next().is_none());first
    }
    fn current_item_mut(program:&mut Program)->&mut TypeDecl{
        program.types.iter_mut().find(|ty|canonical(ty)==Some("p.Item")).unwrap()
    }
    fn inherited_next_long_mut(owner:&mut TypeDecl)->&mut MethodDecl{
        owner.members.iter_mut().find_map(|member|match member{
            Member::Method(method)if method.name=="nextLong"=>Some(method),_=>None}).unwrap()
    }
    #[test]
    fn cross_view_owned_source_header_selects_actual_body_and_replays_factory(){
        let(root,facts,prepared,current,raw)=owned_emission_views_fixture();
        let canonical_owner=all_types(&current).into_iter().find(|(ty,_)|canonical(ty)==Some("p.Item")).unwrap().0;
        assert!(!same_source_header(&raw,canonical_owner),"real per-file view lacks the global inherited abstract contract");
        assert_eq!(stream_method(&raw),stream_method(canonical_owner),"the emitted method itself is unchanged");
        assert!(select_body_for_emission(&raw,stream_method(&raw),&current,&[&current],&facts,None).is_none(),"cross-view replay requires actual prepared authority");
        let body=select_body_for_emission(&raw,stream_method(&raw),&current,&[&current],&facts,Some(&prepared)).unwrap();
        assert!(body.matches_lexical_hint(None));assert!(body.matches_lexical_hint(Some(&raw)));
        assert!(body.matches_method_contract(&raw,stream_method(&raw)));
        let Stmt::Return(Some(expr))=stream_method(&raw).body.as_ref().unwrap().statements.last().unwrap()else{panic!("factory return")};
        let sites=&facts.source_spliterator_ancestry.declarations["p.Item"].known_factory_sites;
        assert_eq!(sites.len(),1);
        let birth=body.replay_factory(&sites[0],expr,&current,&facts,Some(&prepared),&[&current]).unwrap();
        assert_eq!(canonical(birth.provider),Some("p.Support.Cursor"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cross_view_owned_source_header_rejects_forged_canonical_surface(){
        let(root,facts,prepared,current,raw)=owned_emission_views_fixture();
        for mode in 0..12{
            let mut changed=current.clone();
            match mode{
                0=>inherited_next_long_mut(current_item_mut(&mut changed)).return_type=JavaType::Primitive(crate::java_ir::PrimitiveType::Int),
                1=>inherited_next_long_mut(current_item_mut(&mut changed)).original_type_context=None,
                2=>{let context=stream_method(&raw).original_type_context.clone();inherited_next_long_mut(current_item_mut(&mut changed)).original_type_context=context;},
                3=>{let method=inherited_next_long_mut(current_item_mut(&mut changed)).clone();current_item_mut(&mut changed).members.push(Member::Method(method));},
                4=>{let duplicate=current_item_mut(&mut changed).clone();changed.types.push(duplicate);},
                5=>inherited_next_long_mut(current_item_mut(&mut changed)).modifiers.push(crate::java_ir::Modifier::Static),
                6=>{let foreign=changed.types.iter().find(|ty|canonical(ty)==Some("p.Base")).unwrap().source_names.as_ref().unwrap().original_declaration.clone();current_item_mut(&mut changed).source_names.as_mut().unwrap().original_declaration=foreign;},
                7=>{let own=current_item_mut(&mut changed).members.iter_mut().find_map(|member|match member{Member::Method(method)if method.name=="split"=>Some(method),_=>None}).unwrap();own.modifiers.push(crate::java_ir::Modifier::InheritedContract);},
                8=>{let own=current_item_mut(&mut changed).members.iter_mut().find_map(|member|match member{Member::Method(method)if method.name=="stream"=>Some(method),_=>None}).unwrap();own.body.as_mut().unwrap().statements.clear();},
                9=>{let parent=changed.types.iter_mut().find(|ty|canonical(ty)==Some("p.Base")).unwrap();inherited_next_long_mut(parent).return_type=JavaType::Primitive(crate::java_ir::PrimitiveType::Int);},
                mode=>{let method=current_item_mut(&mut changed).members.iter_mut().find_map(|member|match member{Member::Method(method)if method.name=="checked"=>Some(method),_=>None}).unwrap();assert!(method.modifiers.contains(&crate::java_ir::Modifier::InheritedContract));assert_eq!(method.params.len(),1);if mode==10{method.params[0].ty=JavaType::Primitive(crate::java_ir::PrimitiveType::Int);}else{method.params[0].is_varargs=!method.params[0].is_varargs;}},
            }
            assert!(select_body_for_emission(&raw,stream_method(&raw),&changed,&[&changed],&facts,Some(&prepared)).is_none(),"forged canonical surface {mode}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cross_view_owned_source_header_retains_raw_view_and_rechecks_replay(){
        let(root,facts,prepared,current,raw)=owned_emission_views_fixture();
        let method=stream_method(&raw);let body=select_body_for_emission(&raw,method,&current,&[&current],&facts,Some(&prepared)).unwrap();
        let Stmt::Return(Some(expr))=method.body.as_ref().unwrap().statements.last().unwrap()else{panic!("factory return")};
        let site=&facts.source_spliterator_ancestry.declarations["p.Item"].known_factory_sites[0];
        let mut changed=current.clone();inherited_next_long_mut(current_item_mut(&mut changed)).return_type=JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
        assert!(body.replay_factory(site,expr,&changed,&facts,Some(&prepared),&[&changed]).is_none(),"a retained raw view cannot bless a changed current namespace");
        let mut omitted=current.clone();*current_item_mut(&mut omitted)=raw.clone();
        assert!(body.replay_factory(site,expr,&omitted,&facts,None,&[&omitted]).is_none(),"a previously cross-view receipt cannot shed its owned authority requirement when headers become equal");
        for mode in 0..5{
            let mut changed=raw.clone();
            match mode{
                0=>{let m=changed.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.name=="stream"=>Some(m),_=>None}).unwrap();m.body.as_mut().unwrap().statements.clear();},
                1=>{let m=changed.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.name=="stream"=>Some(m),_=>None}).unwrap();m.original_type_context=None;},
                2=>{let duplicate=stream_method(&changed).clone();changed.members.push(Member::Method(duplicate));},
                3=>changed.source_names.as_mut().unwrap().original_declaration=None,
                _=>{let context=current.types.iter().find(|ty|canonical(ty)==Some("p.Base")).unwrap().members.iter().find_map(|member|match member{Member::Method(m)=>m.original_type_context.clone(),_=>None}).unwrap();let m=changed.members.iter_mut().find_map(|member|match member{Member::Method(m)if m.name=="stream"=>Some(m),_=>None}).unwrap();m.original_type_context=Some(context);},
            }
            assert!(select_body_for_emission(&changed,method,&current,&[&current],&facts,Some(&prepared)).is_none(),"changed emitted view {mode}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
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
        let body=select_body_for_emission(child,&method,&current,&[&current],&facts,Some(&prepared)).unwrap();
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
        let mut changed=method.clone();changed.body.as_mut().unwrap().statements.insert(0,Stmt::Expr(Expr::Literal(Literal::Int(123))));assert!(select_body_for_emission(child,&changed,&current,&[&current],&facts,Some(&prepared)).is_none());
        let mut changed=method.clone();changed.original_type_context=None;assert!(select_body_for_emission(child,&changed,&current,&[&current],&facts,Some(&prepared)).is_none());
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
