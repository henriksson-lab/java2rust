//! Targeted binding of complete actual owned initializer TYPE roles. A complete
//! selection and an exact raw member are required; no uniform class proof is
//! accepted. The current-program publication is a separate private known-pass
//! operation, not an accept-arbitrary-body API.
use super::*;
use crate::java_ir::*;
use join::{InitializerSelection,TypePosition};
use mut_paths::SiteMut;
#[derive(Clone,PartialEq)]
pub(crate) struct InitializerTypeContext {
    pub(super) selection:Arc<InitializerSelection>,
    pub(super) execution:OwnedAnalysisExecution,
    pub(super) environment:Arc<VerifiedOriginalEnvironment>,
    pub(super) source_names:BTreeMap<String,Option<String>>,
    pub(super) bound_body:Block,
    pub(super) program:Option<Arc<super::transport::InitializerProgramContext>>,
    pub(super) aliases:Vec<InitializerQualifierAlias>,
    pub(super) imports:Vec<ImportDecl>,
}
#[derive(Clone,PartialEq,Debug)]
pub(super) struct InitializerQualifierAlias {pub path:super::paths::BodyPath,pub token:String,pub owner:String}
static NEXT_QUALIFIER:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
fn next_alias()->Option<String>{
    NEXT_QUALIFIER.fetch_update(std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed,|n|n.checked_add(1)).ok()
        .map(|n|format!("\0original-initializer-type:{n}"))
}
impl std::fmt::Debug for InitializerTypeContext {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        f.debug_struct("InitializerTypeContext").field("original",&self.selection.id)
            .field("type_roles",&self.selection.types.len()).field("qualifier_roles",&self.selection.qualifiers.len())
            .field("published",&self.program.is_some()).finish()
    }
}
pub(crate) struct OriginalInitializerTypeSelection<'a> {pub(super) selection:&'a InitializerSelection,pub(super) environment:&'a Arc<VerifiedOriginalEnvironment>,pub(super) names:BTreeMap<String,Option<String>>}
impl<'a> OriginalInitializerTypeSelection<'a> {
    pub(crate) fn bind(self,current:&mut InstanceInitializerDecl)->Result<(),String>{
        if current!=&self.selection.original
            ||!crate::original_java_authority::exact_block_image(current.body(),self.selection.original.body())
        {return Err("initializer is not its exact original selected body".into());}
        let names=self.names;
        let mut changes=BTreeMap::new();
        for role in &self.selection.types {
            let selected=project(&role.written,&role.selected,&self.selection.lexical_binders,&names)
                .ok_or("initializer TYPE graph cannot be projected without loss")?;
            if changes.insert((role.path.clone(),role.position.clone()),(role.written.clone(),selected)).is_some(){return Err("duplicate initializer TYPE target".into());}
        }
        let mut aliases=Vec::new();
        for qualifier in &self.selection.qualifiers {
            if qualifier.type_qualifier {
                let graph=qualifier.selected.as_ref().ok_or("initializer TYPE qualifier has no selected graph")?;
                qualifier_owner(graph,&names).ok_or("initializer TYPE qualifier needs a complete owner/binder/generic projection")?;
            }
            if qualifier.type_qualifier&&matches!(qualifier.original,Expr::Var(_, _)) {
                let graph=qualifier.selected.as_ref().ok_or("initializer TYPE qualifier has no selected graph")?;
                let owner=qualifier_owner(graph,&names).ok_or("initializer TYPE qualifier owner is unproved")?;
                aliases.push(InitializerQualifierAlias{path:qualifier.path.clone(),token:next_alias().ok_or("initializer qualifier identity space exhausted")?,owner});
            }
        }
        let mut alias_used=std::collections::BTreeSet::new();
        let mut candidate=current.body().clone();let mut used=std::collections::BTreeSet::new();let failed=std::cell::Cell::new(false);
        mut_paths::sites_mut(&mut candidate,&mut|path,site|{
            let mut apply=|position:TypePosition,slot:&mut JavaType|{
                if let Some((original,selected))=changes.get(&(path.clone(),position.clone())) {
                    if slot!=original||!used.insert((path.clone(),position)){failed.set(true);}else{*slot=selected.clone();}
                }
            };
            match site {
                SiteMut::Local(Stmt::VarDecl{ty,..})=>apply(TypePosition::Local,ty),
                SiteMut::Expression(expr)=>{
                    if let Some(alias)=aliases.iter().find(|alias|alias.path==path) {
                        let original=self.selection.qualifiers.iter().find(|q|q.path==path&&q.type_qualifier).expect("alias minted only from this exact original role");
                        let receiver=match expr {Expr::Call{receiver:Some(value),..}|Expr::FieldAccess(value,_, _)=>Some(value.as_mut()),Expr::MethodReference{receiver:Some(value),..}=>Some(value.as_mut()),_=>None};
                        if let Some(receiver)=receiver {if receiver==&original.original&&alias_used.insert(path.clone()){*receiver=Expr::Var(alias.token.clone(), receiver.value_origin().cloned().unwrap_or_default());}else{failed.set(true);}}else{failed.set(true);}
                    }
                    match expr{
                    Expr::Cast{ty,..}=>apply(TypePosition::Cast,ty),
                    Expr::InstanceOf{ty,..}=>apply(TypePosition::InstanceOf,ty),
                    Expr::ArrayCreation{element_type,..}=>apply(TypePosition::ArrayElement,element_type),
                    Expr::New{ty,..}=>apply(TypePosition::NewOwner,ty),
                    Expr::ClassLiteral(ty, _)=>apply(TypePosition::ClassLiteral,ty),
                    Expr::Call{type_args,..}=>for(i,ty)in type_args.iter_mut().enumerate(){apply(TypePosition::CallWitness(i),ty);},
                    _=>{},
                    }
                },_=>{},
            }
        });
        if failed.get()||used.len()!=changes.len()||alias_used.len()!=aliases.len(){return Err("initializer TYPE target coverage is incomplete".into());}
        *current.body_mut()=candidate.clone();
        current.original_initializer_context=Some(Arc::new(InitializerTypeContext{
            selection:Arc::new(self.selection.clone()),execution:self.environment.execution.clone(),environment:self.environment.clone(),source_names:names,bound_body:candidate,program:None,aliases,imports:crate::parser::parse_java_source(&self.selection.id.unit).program.imports,
        }));
        Ok(())
    }
}
pub(in crate::original_java_authority) fn project(written:&JavaType,selected:&OriginalJavaTypeSelection,binders:&BTreeMap<String,String>,source_names:&BTreeMap<String,Option<String>>)->Option<JavaType>{
    use OriginalJavaTypeSelection as Selected;
    if !selected_type_matches_declared_shape(written,selected){return None;}
    match (written,selected) {
        (JavaType::Array(a),Selected::Array(b))=>Some(JavaType::Array(Box::new(project(a,b,binders,source_names)?))),
        (JavaType::String|JavaType::Named{..},Selected::TypeVariable{identity})=>{
            let name=binders.get(identity)?;
            let written_name=match written{JavaType::String=>"String",JavaType::Named{name,args}if args.is_empty()=>name.as_str(),_=>return None};
            (written_name==name).then(||JavaType::Named{name:name.clone(),args:vec![]})
        },
        (JavaType::String|JavaType::Named{..},Selected::Declared{binary_name,origin,enclosing,arguments,..})=>{
            // Generic enclosing owners have already failed shape validation;
            // do not erase them while interpreting an inner declaration.
            if enclosing.as_deref().is_some_and(|owner|matches!(owner,Selected::Declared{arguments,..}if !arguments.is_empty())){return None;}
            let args=match written{JavaType::Named{args,..}=>args.as_slice(),JavaType::String=>&[],_=>unreachable!()};
            let args=args.iter().zip(arguments).map(|(a,b)|project(a,b,binders,source_names)).collect::<Option<Vec<_>>>()?;
            let name=match origin{
                OriginalSelectedTypeOrigin::Source=>source_names.get(binary_name)?.as_ref()?.clone(),
                OriginalSelectedTypeOrigin::Class=>{
                    if !implemented_platform_module_matches(selected){return None;}
                    binary_name.replace('$',".")
                },
            };
            Some(JavaType::Named{name,args})
        },
        (JavaType::Primitive(_),Selected::Primitive(_))|(JavaType::Void,Selected::Void)=>Some(written.clone()),
        (JavaType::Wildcard(None),Selected::Wildcard{upper:None,lower:None})=>Some(written.clone()),
        (JavaType::Wildcard(Some(WildcardBound::Extends(a))),Selected::Wildcard{upper:Some(b),lower:None})=>Some(JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(project(a,b,binders,source_names)?))))),
        (JavaType::Wildcard(Some(WildcardBound::Super(a))),Selected::Wildcard{upper:None,lower:Some(b)})=>Some(JavaType::Wildcard(Some(WildcardBound::Super(Box::new(project(a,b,binders,source_names)?))))),
        _=>None,
    }
}

pub(crate) fn has_exact_raw_binding(init:&InstanceInitializerDecl)->bool {
    let Some(context)=&init.original_initializer_context else{return false;};
    if context.program.is_some()||init.original_initializer.as_deref()!=Some(&context.selection.id){return false;}
    let mut expected=context.selection.original.clone();*expected.body_mut()=context.bound_body.clone();
    init.frame==expected.frame&&init.original_initializer==expected.original_initializer
        &&crate::original_java_authority::exact_block_image(init.body(),expected.body())
}
pub(super) fn raw_ancestor_expression(value:&Expr,environment:&Arc<VerifiedOriginalEnvironment>,selections:&[InitializerSelection])->Option<Expr>{
    let mut result=value.clone();let mut valid=true;
    super::tree::mutate_expression(&mut result,&mut|init|if let Some(context)=&init.original_initializer_context{
        if !has_exact_raw_binding(init)||context.execution!=environment.execution
            ||selections.iter().filter(|selected|*selected==context.selection.as_ref()
                &&crate::original_java_authority::exact_block_image(selected.original.body(),context.selection.original.body())).count()!=1 {valid=false;return;}
        *init=context.selection.original.clone();
    });valid.then_some(result)
}
pub(super) fn raw_ancestor_member(value:&Member,environment:&Arc<VerifiedOriginalEnvironment>,selections:&[InitializerSelection])->Option<Member>{
    let mut result=value.clone();let mut valid=true;
    super::tree::mutate_member(&mut result,&mut|init|if let Some(context)=&init.original_initializer_context{
        if !has_exact_raw_binding(init)||context.execution!=environment.execution
            ||selections.iter().filter(|selected|*selected==context.selection.as_ref()
                &&crate::original_java_authority::exact_block_image(selected.original.body(),context.selection.original.body())).count()!=1 {valid=false;return;}
        *init=context.selection.original.clone();
    });valid.then_some(result)
}

fn implemented_platform_module_matches(graph:&OriginalJavaTypeSelection)->bool{
    let OriginalJavaTypeSelection::Declared{binary_name,module,origin:OriginalSelectedTypeOrigin::Class,..}=graph else{return true;};
    (!matches!(binary_name.as_str(),"java.lang.String"|"java.util.HashSet"|"java.util.Date"|"java.net.URL"|"java.util.Optional"|"java.util.OptionalInt"|"java.util.OptionalLong"|"java.util.OptionalDouble")
        && !crate::original_string_type_binding::qualified_only_throwable_nominal_families().chain(crate::original_string_type_binding::coder_value_nominal_families()).any(|name|name==binary_name))||module=="java.base"
}
pub(in crate::original_java_authority) fn qualifier_owner(graph:&OriginalJavaTypeSelection,names:&BTreeMap<String,Option<String>>)->Option<String>{
    let OriginalJavaTypeSelection::Declared{binary_name,origin,arguments,enclosing,..}=graph else{return None;};
    if !arguments.is_empty()||!implemented_platform_module_matches(graph)
        ||enclosing.as_deref().is_some_and(|owner|matches!(owner,OriginalJavaTypeSelection::Declared{arguments,..}if !arguments.is_empty())){return None;}
    match origin{OriginalSelectedTypeOrigin::Source=>names.get(binary_name)?.clone(),OriginalSelectedTypeOrigin::Class=>Some(binary_name.replace('$',"."))}
}

#[cfg(test)]
mod date_platform_module_contracts {
    use super::*;
    #[test]
    fn original_date_class_graph_requires_its_actual_java_base_module() {
        let declared = |name: &str, module: &str| OriginalJavaTypeSelection::Declared {
            binary_name: name.into(), module: module.into(), origin: OriginalSelectedTypeOrigin::Class,
            enclosing: None, arguments: vec![],
        };
        assert!(implemented_platform_module_matches(&declared("java.util.Date", "java.base")));
        assert!(!implemented_platform_module_matches(&declared("java.util.Date", "java.sql")));
        assert!(!implemented_platform_module_matches(&declared("java.util.Date", "foreign.module")));
        for name in crate::original_string_type_binding::qualified_only_throwable_nominal_families() {
            assert!(implemented_platform_module_matches(&declared(name, "java.base")));
            assert!(!implemented_platform_module_matches(&declared(name, "foreign.module")));
        }
        // This name check grants no native Date backend to the distinct SQL owner.
        assert!(implemented_platform_module_matches(&declared("java.sql.Date", "java.sql")));
    }
}
