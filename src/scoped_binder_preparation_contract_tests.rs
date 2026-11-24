//! Exercise the real complete-census first alpha pass, not a hand-built alias.
use super::*;
use crate::java_ir::{FieldDecl,MethodDecl};
fn prepare(sources:&[&str])->(Vec<Program>,Vec<String>){
    let mut programs=sources.iter().map(|s|{let p=parser::parse_java_source(s);assert!(!p.diagnostics.has_errors());p.program}).collect::<Vec<_>>();
    let scopes=scoped_type_parameters::original_scopes_for_programs(&programs.iter().collect::<Vec<_>>());
    let mut names=BTreeSet::new();if let Ok(scope)=&scopes{scope.reserve_identifiers(&mut names);}
    let mut pending=Vec::new();
    for (p,source) in programs.iter_mut().zip(sources){pending.extend(prepare_program_after_parse_with_scopes(p,source,&scopes,&mut names));}
    (programs,pending)
}
fn ty_named(t:&JavaType)->&str{if let JavaType::Named{name,..}=t{name}else{panic!("named type: {t:?}")}}
fn root<'a>(ps:&'a [Program],name:&str)->&'a TypeDecl{ps.iter().flat_map(|p|&p.types).find(|t|t.name==name).unwrap()}
fn method<'a>(t:&'a TypeDecl,name:&str)->&'a MethodDecl{t.members.iter().find_map(|m|if let Member::Method(m)=m{(m.name==name).then_some(m)}else{None}).unwrap()}
fn first_local(m:&MethodDecl)->&TypeDecl{m.body.as_ref().unwrap().statements.iter().find_map(|s|if let Stmt::LocalType(t)=s{Some(t)}else{None}).unwrap()}
fn saved_field(t:&TypeDecl)->&FieldDecl{t.members.iter().find_map(|m|if let Member::Field(f)=m{(f.name=="saved").then_some(f)}else{None}).unwrap()}
fn anonymous_saved(m:&MethodDecl)->JavaType{
    let mut out=None;
    semantic_analysis::walk_block_exprs(m.body.as_ref().unwrap(),&mut |e|if let Expr::New{body:Some(ms),..}=e{
        if let Some(f)=ms.iter().find_map(|m|if let Member::Field(f)=m{(f.name=="saved").then_some(f)}else{None}){out=Some(f.ty.clone());}
    });out.expect("actual anonymous body field")
}
#[test]
fn whole_census_alpha_preserves_outer_binders_in_local_and_anonymous_bodies(){
    let (programs,pending)=prepare(&["class Token{} class Outer<Token>{Token f(Token x){class Local{Token saved=x;} Object anon=new Object(){Token saved=x;};return x;}}"]);
    assert!(pending.is_empty(),"{pending:?}");let outer=root(&programs,"Outer");let fresh=&outer.type_params[0];assert_ne!(fresh,"Token");
    let f=method(outer,"f");assert_eq!(ty_named(&f.params[0].ty),fresh);
    assert_eq!(ty_named(&saved_field(first_local(f)).ty),fresh);
    assert_eq!(ty_named(&anonymous_saved(f)),fresh);
}
#[test]
fn whole_census_alpha_method_and_constructor_headers_use_outer_scope_bodies_use_members(){
    let source="class Token{} class Base<A>{public static class Token{}} class Outer<Token>{<Token> Object f(Token x){class Local extends Base<Token>{Token saved=new Base.Token();} return new Base<Token>(){Token saved=new Base.Token();};} <Token> Outer(Token x){class Local extends Base<Token>{Token saved=new Base.Token();} Object a=new Base<Token>(){Token saved=new Base.Token();};}}";
    let (programs,pending)=prepare(&[source]);assert!(pending.is_empty(),"{pending:?}");let outer=root(&programs,"Outer");let f=method(outer,"f");let fresh=&f.type_params[0];assert_ne!(fresh,"Token");
    let local=first_local(f);let parent=parser::parse_hierarchy_type(local.extends.as_ref().unwrap());let JavaType::Named{args,..}=parent else{panic!("parent")};assert_eq!(ty_named(&args[0]),fresh);
    assert_eq!(ty_named(&saved_field(local).ty),"Token","inherited nominal was not an enclosing binder");assert_eq!(ty_named(&anonymous_saved(f)),"Token");
    let ctor=outer.members.iter().find_map(|m|if let Member::Constructor(c)=m{Some(c)}else{None}).unwrap();assert_ne!(ctor.type_params[0],"Token");
    let local=ctor.body.as_ref().unwrap().statements.iter().find_map(|s|if let Stmt::LocalType(t)=s{Some(t)}else{None}).unwrap();assert_eq!(ty_named(&saved_field(local).ty),"Token");
    let JavaType::Named{args,..}=parser::parse_hierarchy_type(local.extends.as_ref().unwrap())else{panic!("ctor parent")};assert_eq!(ty_named(&args[0]),&ctor.type_params[0]);
}
#[test]
fn whole_census_alpha_nested_callable_duplicate_without_nominal_still_has_scope(){
    let (programs,pending)=prepare(&["class Host{<T>void f(){class Local{<T>T g(T x){return x;}}}}"]);assert!(pending.is_empty(),"{pending:?}");
    let f=method(root(&programs,"Host"),"f");let g=method(first_local(f),"g");assert_eq!(f.type_params,["T"]);assert_ne!(g.type_params[0],"T");assert_eq!(ty_named(&g.return_type),&g.type_params[0]);
}
#[test]
fn whole_census_alpha_reserves_foreign_names_and_never_requires_second_rename(){
    let sources=["class Host<Object>{<Object>Object f(Object x){return x;} <Object>Host(Object x){} class Inner<Object>{Object value;}}", "class ObjectType{} class ObjectMethod{} class ObjectConstructor{} class ObjectType2{}"];
    let (mut programs,pending)=prepare(&sources);assert!(pending.is_empty(),"{pending:?}");let host=root(&programs,"Host");let reserved=["ObjectType","ObjectMethod","ObjectConstructor","ObjectType2"];
    assert!(!reserved.contains(&host.type_params[0].as_str()));let f=method(host,"f");assert!(!reserved.contains(&f.type_params[0].as_str()));
    let ctor=host.members.iter().find_map(|m|if let Member::Constructor(c)=m{Some(c)}else{None}).unwrap();assert!(!reserved.contains(&ctor.type_params[0].as_str()));
    let once=programs.clone();let catalog={let mut ps=programs.iter_mut().collect::<Vec<_>>();scoped_type_parameters::BinderCatalog::collect_many(&mut ps)};
    for p in &mut programs{assert!(catalog.normalize(p).is_empty());}assert_eq!(programs,once,"known first pass is a fixed point, not fresh-name recertification");
}
#[test]
fn whole_census_alpha_static_record_and_enum_do_not_rescue_source_sameleaf(){
    for declaration in ["record Local(Token saved){}","enum Local{VALUE;Token saved;}"]{
        let source=format!("class Token{{}} class Outer<Token>{{void f(){{{declaration}}}}}");let (_,pending)=prepare(&[&source]);assert!(!pending.is_empty(),"inaccessible enclosing binder must not become global SOURCE Token: {declaration}");
    }
    let (_,pending)=prepare(&["class Token{} class Outer<Token>{static int safe(){return 1;}}"]);assert!(pending.is_empty(),"unavailable but unused binder does not reject a static helper: {pending:?}");
}
#[test]
fn whole_census_alpha_type_receiver_changes_but_actual_value_receiver_does_not(){
    let source="class Token{static String toString(int x){return \"wrong\";}} class Host<Token extends java.lang.Integer>{String typeCall(){return Token.toString(1);} String valueCall(java.lang.Integer Token){return Token.toString();}}";
    let (programs,pending)=prepare(&[source]);assert!(pending.is_empty(),"{pending:?}");let host=root(&programs,"Host");let mut type_root=None;let mut value_root=None;
    for (name,out) in [("typeCall",&mut type_root),("valueCall",&mut value_root)]{semantic_analysis::walk_block_exprs(method(host,name).body.as_ref().unwrap(),&mut |e|if let Expr::Call{receiver:Some(receiver),name,..}=e{if name=="toString"{if let Expr::Var(root, _)=receiver.as_ref(){*out=Some(root.clone());}}});}
    assert_eq!(type_root.as_deref(),Some(host.type_params[0].as_str()));assert_eq!(value_root.as_deref(),Some("Token"));
}
#[test]
fn whole_census_alpha_static_unused_and_declaration_only_stale_are_distinct(){
    let mut p=parser::parse_java_source("class Token{} class Outer<Token>{}").program;let scopes=scoped_type_parameters::original_scopes_for_programs(&[&p]).unwrap();
    p.types[1].type_params[0]="Forged".into();
    let receipt=scopes.class_rename(&p.types[1],0);
    let pending=java_type_substitution::rename_class_parameter_in_original_scope(&mut p.types[1],0,"Fresh".into(),&types::TypeEnv::new(),receipt);
    assert!(!pending.is_empty(),"a stale root is refused even with no body use");
}

#[test]
fn whole_census_alpha_stale_declaration_without_body_reports_production_diagnostic(){
    let mut parsed=parser::parse_java_source("class Token{} class Outer<Token>{}");
    assert!(!parsed.diagnostics.has_errors());
    parsed.program.types[1].extends=Some("unproved.Foreign".into());
    let symbols=resolve::source_symbols_from_program(&parsed.program);
    let resolved=resolve::resolve_program_with_source_symbols(&parsed.program,parsed.diagnostics,&symbols);
    assert!(resolved.diagnostics.has_code("original_binder_body_scope_pending"),"a stale declaration must fail through the real source-symbol/resolver diagnostic path even with no body use: {:?}",resolved.diagnostics);
}
