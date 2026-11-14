//! Declaration signature imports belong to the original member's unit, not the
//! merged support program or the call site's imports. Capture before rewrites.
use super::*;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct MemberScopes {
    units: Vec<(Arc<str>,Vec<crate::java_ir::ImportDecl>,String)>,
    members: HashSet<(usize,usize,usize,bool)>,
}
impl MemberScopes {
    pub(super) fn capture(input:&Program,prepared:Option<&crate::original_string_type_binding::PreparedOriginalTypeUnits>)->Self {
        let mut sources=Vec::<Arc<str>>::new();
        fn sources_for(ty:&TypeDecl,out:&mut Vec<Arc<str>>){
            if let Some(id)=ty.source_names.as_ref().and_then(|n|n.original_declaration.as_ref()){
                let source=id.original_source_arc();if !out.contains(&source){out.push(source)}
            }
            for m in &ty.members{if let Member::Type(t)=m{sources_for(t,out)}}
        }
        for ty in &input.types{sources_for(ty,&mut sources)}
        if sources.is_empty(){return Self::default()}
        let parsed=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
        if parsed.iter().any(|p|p.diagnostics.has_errors()){return Self::default()}
        if prepared.is_some_and(|p|input!=p.namespace()){return Self::default()}
        if prepared.is_none() {
            let mut merged=parsed[0].program.clone();
            for p in &parsed[1..]{crate::merge_program_context(&mut merged,p.program.clone());}
            // Whole legacy input equality proves both body/header association
            // and exact unit import/package composition. Stale contexts cannot
            // retain old import authority after a caller mutates its imports.
            if merged!=*input{return Self::default()}
        }
        let mut out=Self{units:sources.into_iter().zip(parsed.iter()).map(|(source,p)|(source,p.program.imports.clone(),p.program.package.clone().unwrap_or_default())).collect(),members:HashSet::new()};
        fn record(ty:&TypeDecl,unit:usize,out:&mut MemberScopes){
            for member in &ty.members{match member{
                Member::Method(m)=>{out.members.insert((unit,m.span.start(),m.span.end(),false));if let Some(body)=&m.body{locals(body,unit,out)}},
                Member::Constructor(c)=>{out.members.insert((unit,c.span.start(),c.span.end(),true));if let Some(body)=&c.body{locals(body,unit,out)}},
                Member::Type(t)=>record(t,unit,out),_=>{},
            }}
        }
        fn locals(body:&Block,unit:usize,out:&mut MemberScopes){
            crate::semantic_analysis::walk_block_stmts(body,&mut |s|if let Stmt::LocalType(t)=s{record(t,unit,out)});
        }
        for(unit,p)in parsed.iter().enumerate(){
            for ty in &p.program.types{record(ty,unit,&mut out)}
            crate::semantic_analysis::walk_program_exprs(&p.program,&mut |expr|if let Expr::New{body:Some(members),..}=expr{
                for m in members{match m{Member::Method(m)=>{out.members.insert((unit,m.span.start(),m.span.end(),false));},Member::Type(t)=>record(t,unit,&mut out),_=>{}}}
            });
        }
        out
    }
    fn unit_for(&self,context:Option<&Arc<crate::original_java_authority::OriginalSyntaxIndex>>,span:crate::diagnostics::Span,constructor:bool)->Option<usize>{
        let context=context?;if !context.valid_original_syntax(){return None}
        let unit=self.units.iter().position(|(source,_,_)|source.as_ref()==context.original_source_text())?;
        self.members.contains(&(unit,span.start(),span.end(),constructor)).then_some(unit)
    }
    fn aliases(&self,unit:usize,symbols:&ProgramSymbols,canonical:&HashMap<String,Option<String>>)->HashMap<String,String>{
        let mut values=HashMap::<String,Option<String>>::new();
        for import in &self.units[unit].1 {
            if import.is_static||import.is_wildcard||symbols.source_type_kind(&import.path).is_none(){continue}
            let name=import.path.rsplit('.').next().unwrap().to_string();let physical=symbols.source_type_name(&import.path);
            let Some(Some(target))=canonical.get(physical)else{continue};let target=target.clone();
            values.entry(name).and_modify(|old|{if old.as_ref()!=Some(&target){*old=None}}).or_insert(Some(target));
        }
        // Single imports have precedence even when their external owner is
        // absent from the source namespace. Never let a same-package source
        // leaf capture an explicitly imported native or external declaration.
        let explicit=self.units[unit].1.iter().filter(|i|!i.is_static&&!i.is_wildcard)
            .filter_map(|i|i.path.rsplit('.').next()).collect::<HashSet<_>>();
        for ((package,leaf),physical) in &symbols.top_level_by_package {
            if package!=&self.units[unit].2||explicit.contains(leaf.as_str()){continue}
            let Some(physical)=physical else{continue};
            let Some(Some(target))=canonical.get(physical)else{continue};
            values.entry(leaf.clone()).or_insert_with(||Some(target.clone()));
        }
        values.into_iter().filter_map(|(n,t)|t.map(|t|(n,t))).collect()
    }
    pub(super) fn qualify(&self,program:&mut Program){
        if self.units.is_empty(){return}
        // Build only the declaration namespace on a copy. The real signature
        // slots are qualified BEFORE the broad nested-name pass, retaining a
        // canonical owner so peers a.Outer/b.Outer cannot capture Outer.Item.
        let mut namespace=program.clone();qualify_nested_type_names(&mut namespace);
        let symbols=ProgramSymbols::from_program(&namespace);
        let mut canonical=HashMap::<String,Option<String>>::new();
        fn names(ty:&TypeDecl,out:&mut HashMap<String,Option<String>>){
            if let Some(names)=&ty.source_names {
                let value=names.canonical.clone();
                out.entry(ty.name.clone()).and_modify(|old|if old.as_ref()!=Some(&value){*old=None}).or_insert(Some(value));
            }
            for m in &ty.members{if let Member::Type(t)=m{names(t,out)}}
        }
        for declaration in &namespace.types{names(declaration,&mut canonical)}
        fn ty(value:&mut JavaType,owner:&str,binders:&[String],aliases:&HashMap<String,String>,symbols:&ProgramSymbols){
            match value {
                JavaType::Named{name,args}=>{
                    let first=name.split('.').next().unwrap_or(name).to_string();
                    let mut current=Some(owner);let mut binder=binders.iter().any(|b|b==&first);
                    while let Some(scope)=current {
                        binder|=symbols.type_params_for(scope).is_some_and(|ps|ps.contains(&first));
                        current=symbols.outer_by_type.get(scope).map(String::as_str);
                    }
                    if !binder&&let Some(import)=aliases.get(&first){
                        // A lexical/inherited member type wins over a single
                        // import. A global same-leaf top-level alias does not.
                        let lexical=symbols.lexical_source_type_name(name,owner);
                        let nested=lexical.as_ref().is_some_and(|key|symbols.outer_by_type.contains_key(key));
                        if !nested {
                            let candidate=format!("{}{}",import,&name[first.len()..]);
                            if symbols.source_type_kind(&candidate).is_some(){*name=candidate;}
                        }
                    }
                    for arg in args{ty(arg,owner,binders,aliases,symbols)}
                }
                JavaType::Array(t)|JavaType::Nullable(t)=>ty(t,owner,binders,aliases,symbols),
                JavaType::Wildcard(Some(WildcardBound::Extends(t)|WildcardBound::Super(t)))=>ty(t,owner,binders,aliases,symbols),
                JavaType::Intersection(ts)=>for t in ts{ty(t,owner,binders,aliases,symbols)},_=>{},
            }
        }
        fn walk(decl:&mut TypeDecl,scopes:&MemberScopes,symbols:&ProgramSymbols,canonical:&HashMap<String,Option<String>>){
            let owner=decl.source_names.as_ref().map(|n|symbols.source_type_name(&n.canonical).to_string()).unwrap_or_else(||decl.name.clone());
            for member in &mut decl.members{match member{
                Member::Method(m)=>if let Some(unit)=scopes.unit_for(m.original_type_context.as_ref(),m.span,false){
                    let aliases=scopes.aliases(unit,symbols,canonical);
                    ty(&mut m.return_type,&owner,&m.type_params,&aliases,symbols);
                    for p in &mut m.params{ty(&mut p.ty,&owner,&m.type_params,&aliases,symbols)}
                    for b in m.type_param_bounds.iter_mut().flatten(){ty(b,&owner,&m.type_params,&aliases,symbols)}
                },
                Member::Constructor(c)=>if let Some(unit)=scopes.unit_for(c.original_type_context.as_ref(),c.span,true){
                    let aliases=scopes.aliases(unit,symbols,canonical);
                    for p in &mut c.params{ty(&mut p.ty,&owner,&c.type_params,&aliases,symbols)}
                    for b in c.type_param_bounds.iter_mut().flatten(){ty(b,&owner,&c.type_params,&aliases,symbols)}
                },
                Member::Type(t)=>walk(t,scopes,symbols,canonical),_=>{},
            }}
        }
        for declaration in &mut program.types{walk(declaration,self,&symbols,&canonical)}
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_string_type_binding::{bind_raw_units_with_receipt,PreparedNamespaceMerge};
    fn raw(sources:&[&str])->Program {
        let mut parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
        assert!(parsed.iter().all(|p|!p.diagnostics.has_errors()));
        let mut result=parsed.remove(0).program;
        for p in parsed{crate::merge_program_context(&mut result,p.program)}result
    }
    fn prepared(sources:&[&str])->std::sync::Arc<crate::original_string_type_binding::PreparedOriginalTypeUnits>{
        let mut parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
        let receipt={let mut units=parsed.iter_mut().zip(sources).map(|(p,s)|(&mut p.program,*s)).collect::<Vec<_>>();bind_raw_units_with_receipt(&mut units).unwrap()};
        for(p,s)in parsed.iter_mut().zip(sources){crate::prepare_program_after_parse(&mut p.program,s);}
        {
            let mut units=parsed.iter_mut().map(|p|&mut p.program).collect::<Vec<_>>();
            crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
            for unit in &mut units{binders.normalize(unit)}
            crate::resolve::normalize_native_optional_units(&mut units);
        }
        let mut namespace=Program::default();for p in &parsed{crate::merge_program_context(&mut namespace,p.program.clone())}
        let inputs=parsed.iter().map(|p|&p.program).collect::<Vec<_>>();
        receipt.seal_prepared(&namespace,&inputs,PreparedNamespaceMerge::Empty).unwrap()
    }
    fn check(program:&Program,prepared:Option<&crate::original_string_type_binding::PreparedOriginalTypeUnits>,expected:&str){
        let scopes=MemberScopes::capture(program,prepared);assert!(!scopes.units.is_empty(),"original input authority");
        let mut current=program.clone();scopes.qualify(&mut current);qualify_nested_type_names(&mut current);
        let symbols=ProgramSymbols::from_program(&current);
        let host=current.types.iter().find(|t|t.source_names.as_ref().is_some_and(|n|n.canonical=="client.Host")).unwrap();
        let method=host.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        for value in [&method.return_type,&method.params[0].ty]{
            let JavaType::Named{name,..}=value else{panic!("source signature {value:?}")};
            assert_eq!(symbols.source_type_name(name),symbols.source_type_name(expected),"actual canonical source identity: {name}");
        }
    }
    #[test]
    fn signature_imports_original_a170_raw_and_prepared_owner_identity(){
        let cases=[
            ([include_str!("../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/a/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/b/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/qualified_member_with_peer/client/Host.java")],"a.Outer.Item"),
            ([include_str!("../tests/fixtures/invocation_phases/signature_imports/explicit_nested_member_with_peer/a/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/explicit_nested_member_with_peer/b/Outer.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/explicit_nested_member_with_peer/client/Host.java")],"a.Outer.Item"),
            ([include_str!("../tests/fixtures/invocation_phases/signature_imports/type_on_demand_same_package/a/Container.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/type_on_demand_same_package/client/Container.java"),include_str!("../tests/fixtures/invocation_phases/signature_imports/type_on_demand_same_package/client/Host.java")],"client.Container"),
        ];
        for(sources,expected)in cases{
            check(&raw(&sources),None,expected);
            let saved=prepared(&sources);check(saved.namespace(),Some(&saved),expected);
        }
    }
    #[test]
    fn signature_imports_prepared_mismatch_and_stale_legacy_have_no_authority(){
        let sources=["package a; public class Item {}","package client; import a.Item; class Host {Item f(Item x){return x;}}"];
        let saved=prepared(&sources);let mut stale=saved.namespace().clone();stale.imports.clear();
        assert!(MemberScopes::capture(&stale,Some(&saved)).units.is_empty());
        // An otherwise valid legacy input must not be used to downgrade a
        // mismatched explicit prepared receipt.
        let other=raw(&["package a; public class Item {int value;}",sources[1]]);
        assert_ne!(&other,saved.namespace());
        assert!(MemberScopes::capture(&other,Some(&saved)).units.is_empty());
        let mut stale=raw(&sources);stale.imports.clear();assert!(MemberScopes::capture(&stale,None).units.is_empty());
    }
    #[test]
    fn signature_imports_external_single_import_blocks_same_package_leaf(){
        let sources=["package client; class List {}","package client; import java.util.List; class Host {List f(List x){return x;}}"];
        let mut program=raw(&sources);let scopes=MemberScopes::capture(&program,None);scopes.qualify(&mut program);
        let host=program.types.iter().find(|t|t.source_names.as_ref().is_some_and(|n|n.canonical=="client.Host")).unwrap();
        let method=host.members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        assert!(!matches!(&method.params[0].ty,JavaType::Named{name,..}if name=="client.List"));
    }
}
