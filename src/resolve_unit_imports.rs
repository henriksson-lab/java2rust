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
        let programs=if prepared.is_some() {
            let parsed=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
            if parsed.iter().any(|p|p.diagnostics.has_errors()){return Self::default()}
            if prepared.is_some_and(|p|input!=p.namespace()){return Self::default()}
            parsed.into_iter().map(|p|p.program).collect::<Vec<_>>()
        } else {
            let Some(units)=crate::original_string_type_binding::exact_raw_unit_images(input,crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput) else{return Self::default()};
            let mut programs=Vec::new();
            for source in &sources {let Some((_,program))=units.iter().find(|(text,_)|text==source) else{return Self::default()};programs.push(program.clone());}
            programs
        };
        let mut out=Self{units:sources.into_iter().zip(programs.iter()).map(|(source,p)|(source,p.imports.clone(),p.package.clone().unwrap_or_default())).collect(),members:HashSet::new()};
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
        for(unit,p)in programs.iter().enumerate(){
            for ty in &p.types{record(ty,unit,&mut out)}
            crate::semantic_analysis::walk_program_exprs(p,&mut |expr|if let Expr::New{body:Some(members),..}=expr{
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
        // Unlike a missing name, an ambiguous nearest member must block import
        // fallback. Keep the original identity index's tombstones for this query.
        let identities=source_type_identity_aliases(&namespace);
        fn lexical(name:&str,owner:&str,symbols:&ProgramSymbols,identities:&SourceTypeIdentityAliases)->Option<Option<String>>{
            let mut parts=name.split('.');let first=parts.next()?;
            for scope in symbols.lexical_type_scope(owner){
                let selected=if let Some(member)=symbols.raw_member_types.get(&scope).and_then(|members|members.get(first)){
                    Some(member.clone())
                }else if identities.unknown_inherited.contains(&scope){
                    Some(None)
                }else if let Some(member)=identities.member_bindings.get(&scope).and_then(|members|members.get(first)){
                    Some(member.clone())
                }else if symbols.original_declarations_by_type.get(&scope).is_some_and(|id|id.original_name()==first){
                    Some(Some(scope.clone()))
                }else{None};
                if let Some(selected)=selected{
                    let Some(mut selected)=selected else{return Some(None)};
                    if symbols.current_original_type_owner(&selected).is_none(){return Some(None)}
                    for part in parts{
                        let Some(member)=symbols.member_type_owner(&selected,part)else{return Some(None)};
                        if symbols.current_original_type_owner(&member).is_none(){return Some(None)}
                        selected=member;
                    }
                    return Some(Some(selected));
                }
            }
            None
        }
        fn ty(value:&mut JavaType,owner:&str,binders:&[String],aliases:&HashMap<String,String>,symbols:&ProgramSymbols,canonical:&HashMap<String,Option<String>>,identities:&SourceTypeIdentityAliases){
            match value {
                JavaType::Named{name,args}=>{
                    let first=name.split('.').next().unwrap_or(name).to_string();
                    let mut current=Some(owner);let mut binder=binders.iter().any(|b|b==&first);
                    while let Some(scope)=current {
                        binder|=symbols.type_params_for(scope).is_some_and(|ps|ps.contains(&first));
                        current=symbols.outer_by_type.get(scope).map(String::as_str);
                    }
                    if !binder{
                        match lexical(name,owner,symbols,identities){
                            Some(Some(selected))=>{
                                if let Some(Some(selected))=canonical.get(&selected){*name=selected.clone();}
                                else{*value=JavaType::Unknown(format!("unproved lexical SOURCE type {owner}::{name}"));return;}
                            }
                            Some(None)=>{*value=JavaType::Unknown(format!("ambiguous lexical SOURCE type {owner}::{name}"));return;}
                            None=>if let Some(import)=aliases.get(&first){
                                let candidate=format!("{}{}",import,&name[first.len()..]);
                                if symbols.source_type_kind(&candidate).is_some(){*name=candidate;}
                            },
                        }
                    }
                    for arg in args{ty(arg,owner,binders,aliases,symbols,canonical,identities)}
                }
                JavaType::Array(t)|JavaType::Nullable(t)=>ty(t,owner,binders,aliases,symbols,canonical,identities),
                JavaType::Wildcard(Some(WildcardBound::Extends(t)|WildcardBound::Super(t)))=>ty(t,owner,binders,aliases,symbols,canonical,identities),
                JavaType::Intersection(ts)=>for t in ts{ty(t,owner,binders,aliases,symbols,canonical,identities)},_=>{},
            }
        }
        fn walk(decl:&mut TypeDecl,scopes:&MemberScopes,symbols:&ProgramSymbols,canonical:&HashMap<String,Option<String>>,identities:&SourceTypeIdentityAliases){
            let owner=decl.source_names.as_ref().map(|n|symbols.source_type_name(&n.canonical).to_string()).unwrap_or_else(||decl.name.clone());
            for member in &mut decl.members{match member{
                Member::Method(m)=>if let Some(unit)=scopes.unit_for(m.original_type_context.as_ref(),m.span,false){
                    let aliases=scopes.aliases(unit,symbols,canonical);
                    ty(&mut m.return_type,&owner,&m.type_params,&aliases,symbols,canonical,identities);
                    for p in &mut m.params{ty(&mut p.ty,&owner,&m.type_params,&aliases,symbols,canonical,identities)}
                    for b in m.type_param_bounds.iter_mut().flatten(){ty(b,&owner,&m.type_params,&aliases,symbols,canonical,identities)}
                },
                Member::Constructor(c)=>if let Some(unit)=scopes.unit_for(c.original_type_context.as_ref(),c.span,true){
                    let aliases=scopes.aliases(unit,symbols,canonical);
                    for p in &mut c.params{ty(&mut p.ty,&owner,&c.type_params,&aliases,symbols,canonical,identities)}
                    for b in c.type_param_bounds.iter_mut().flatten(){ty(b,&owner,&c.type_params,&aliases,symbols,canonical,identities)}
                },
                Member::Type(t)=>walk(t,scopes,symbols,canonical,identities),_=>{},
            }}
        }
        for declaration in &mut program.types{walk(declaration,self,&symbols,&canonical,&identities)}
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
        let scopes=crate::scoped_type_parameters::original_scopes_for_programs(&parsed.iter().map(|p|&p.program).collect::<Vec<_>>());
        let mut names=std::collections::BTreeSet::new();if let Ok(scopes)=&scopes{scopes.reserve_identifiers(&mut names);}
        for(p,s)in parsed.iter_mut().zip(sources){
            let pending=crate::prepare_program_after_parse_with_scopes(&mut p.program,s,&scopes,&mut names);
            assert!(pending.is_empty(),"actual complete-census preparation: {pending:?}");
        }
        {
            let mut units=parsed.iter_mut().map(|p|&mut p.program).collect::<Vec<_>>();
            crate::qualify_duplicate_program_type_names(&mut units);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
            for unit in &mut units{assert!(binders.normalize(unit).is_empty());}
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
    fn scoped_symbols(sources:&[&str])->SourceSymbols{
        let saved=prepared(sources);
        source_symbols_from_prepared_original_types(saved.namespace(),std::sync::Arc::clone(&saved)).unwrap()
    }
    fn source_method<'a>(symbols:&'a SourceSymbols,owner:&str,name:&str)->&'a MethodSymbol{
        let owner=symbols.symbols.current_original_type_owner(owner).expect("current original owner");
        let selected=symbols.symbols.methods_by_type[owner].iter().filter(|m|m.java_name==name).collect::<Vec<_>>();
        assert_eq!(selected.len(),1);selected[0]
    }
    fn assert_source_type(symbols:&SourceSymbols,ty:&JavaType,expected:&str){
        let JavaType::Named{name,..}=ty else{panic!("expected SOURCE type, got {ty:?}")};
        assert_eq!(symbols.symbols.current_original_type_owner(name),symbols.symbols.current_original_type_owner(expected));
        assert!(symbols.symbols.current_original_type_owner(name).is_some());
    }
    #[test]
    fn scoped_formals_inherited_context_actual_calls_and_qualified_equivalents(){
        for (formal,import) in [("Context",""),("Base.Context",""),("Context","import p.Base.Context;")]{
            let source=format!("package p; {import} class Base {{public static class Context {{int value;}} int hasData(Context c){{return c.value;}}}} class Child extends Base {{private static boolean validateCharacter(long mask,{formal} c){{return mask==c.value;}} int decode(Context c){{return validateCharacter(1L,c)?hasData(c):0;}}}} class Sibling {{private final Base.Context context=new Base.Context(); int call(Child child){{return child.decode(context);}}}}");
            let saved=prepared(&[&source]);let symbols=source_symbols_from_prepared_original_types(saved.namespace(),std::sync::Arc::clone(&saved)).unwrap();
            assert_source_type(&symbols,&source_method(&symbols,"p.Child","validateCharacter").params[1].ty,"p.Base.Context");
            assert_source_type(&symbols,&source_method(&symbols,"p.Child","decode").params[0].ty,"p.Base.Context");
            let resolved=resolve_program_after_original_type_interpretation(saved.namespace().clone(),DiagnosticBag::new(),&symbols,&FactSet::default());
            assert!(!resolved.diagnostics.has_errors(),"actual prepared calls: {:?}",resolved.diagnostics);
            let mut selected=0;
            crate::semantic_analysis::walk_program_exprs(&resolved.program,&mut |e|if let Expr::Call{name,resolved:Some(receipt),..}=e{
                if name=="validateCharacter"||name=="decode"{assert!(receipt.invocation.is_some()&&receipt.invocation_is_consistent());selected+=1;}
            });
            assert_eq!(selected,2,"actual target receipts, not alias-only assertions");
        }
    }
    #[test]
    fn scoped_formals_inherited_member_beats_import_and_unrelated_sameleaf(){
        let sources=["package p; public class Base {public static class Context {}}", "package q; public class Context {}", "package p; import q.Context; class Child extends Base {Context f(Context x){return x;}}"];
        for sources in [sources.to_vec(),sources.into_iter().rev().collect()]{
            let symbols=scoped_symbols(&sources);
            let method=source_method(&symbols,"p.Child","f");
            assert_source_type(&symbols,&method.params[0].ty,"p.Base.Context");
            assert_source_type(&symbols,&method.return_type,"p.Base.Context");
            assert_ne!(symbols.symbols.current_original_type_owner("p.Base.Context"),symbols.symbols.current_original_type_owner("q.Context"));
        }
    }
    #[test]
    fn scoped_formals_nearest_ambiguous_member_blocks_import_fallback(){
        let symbols=scoped_symbols(&["package p; interface Left {class Context{}} interface Right {class Context{}}", "package q; public class Context{}", "package p; import q.Context; class Child implements Left,Right {Context f(Context x){return x;}}"]);
        let method=source_method(&symbols,"p.Child","f");
        assert!(matches!(&method.params[0].ty,JavaType::Unknown(reason)if reason.contains("ambiguous lexical SOURCE type")));
        assert!(matches!(&method.return_type,JavaType::Unknown(_)));
    }
    #[test]
    fn scoped_formals_class_method_and_enclosing_binders_keep_identity(){
        let symbols=scoped_symbols(&["package p; class Base {public static class Context{}} class Child<Context> extends Base {Context f(Context x){return x;}} class Other extends Base {<Context> Context g(Context x){return x;}} class Outer<Context>{class Inner {Context h(Context x){return x;}}}"]);
        for (owner,name,method_binder) in [("p.Child","f",false),("p.Other","g",true),("p.Outer.Inner","h",false)]{
            let method=source_method(&symbols,owner,name);let JavaType::Named{name:parameter,..}=&method.params[0].ty else{panic!("binder")};
            assert_eq!(&method.return_type,&method.params[0].ty);
            assert_ne!(symbols.symbols.current_original_type_owner(parameter),symbols.symbols.current_original_type_owner("p.Base.Context"));
            if method_binder{assert!(method.method_type_params.contains(parameter));}
            else{assert!(method.owner_type_params.contains(parameter)||symbols.symbols.lexical_type_scope(symbols.symbols.current_original_type_owner(owner).unwrap()).iter().any(|scope|symbols.symbols.type_params_for(scope).is_some_and(|ps|ps.contains(parameter))));}
        }
    }
    #[test]
    fn scoped_formals_recurse_arrays_generic_arguments_and_constructor_params(){
        let symbols=scoped_symbols(&["package p; class Box<T>{} class Base {public static class Context{}} class Child extends Base {Child(Context[] xs){} Box<Context[]> f(Box<Context[]> x){return x;} Context[][] g(Context[][] x){return x;}}"]);
        let method=source_method(&symbols,"p.Child","f");
        let JavaType::Named{args,..}=&method.params[0].ty else{panic!("generic")};
        let JavaType::Array(element)=&args[0]else{panic!("array argument")};assert_source_type(&symbols,element,"p.Base.Context");
        let method=source_method(&symbols,"p.Child","g");let JavaType::Array(outer)=&method.return_type else{panic!("array")};let JavaType::Array(inner)=outer.as_ref()else{panic!("nested array")};assert_source_type(&symbols,inner,"p.Base.Context");
        let owner=symbols.symbols.current_original_type_owner("p.Child").unwrap();let ctor=&symbols.symbols.constructors_by_type[owner][0];
        let JavaType::Array(element)=&ctor.params[0].ty else{panic!("constructor array")};assert_source_type(&symbols,element,"p.Base.Context");
    }

    #[test]
    fn scoped_formals_inherited_member_shadows_outer_binder_only_in_body(){
        let symbols=scoped_symbols(&["package p; class Base<T>{public static class Context{}} class Outer<Context>{class Inner extends Base<Context>{Context f(Context x){return x;} <Context> Context own(Context x){return x;}} static class StaticInner extends Base<Object>{Context g(Context x){return x;}}}"]);
        for (owner,name) in [("p.Outer.Inner","f"),("p.Outer.StaticInner","g")]{
            let method=source_method(&symbols,owner,name);assert_source_type(&symbols,&method.params[0].ty,"p.Base.Context");assert_source_type(&symbols,&method.return_type,"p.Base.Context");
        }
        let outer=symbols.symbols.current_original_type_owner("p.Outer").unwrap();let binder=&symbols.symbols.type_params_for(outer).unwrap()[0];
        let inner=symbols.symbols.current_original_type_owner("p.Outer.Inner").unwrap();
        let JavaType::Named{args,..}=&symbols.symbols.extends_type_by_type[inner]else{panic!("generic parent")};
        assert_eq!(&args[0],&JavaType::Named{name:binder.clone(),args:vec![]},"class header still sees enclosing binder");
        let own=source_method(&symbols,"p.Outer.Inner","own");let JavaType::Named{name,..}=&own.params[0].ty else{panic!("method binder")};assert!(own.method_type_params.contains(name));
    }

}
