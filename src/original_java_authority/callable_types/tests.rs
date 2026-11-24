use super::*;
const OPEN: &str = r#"import java.io.*; import java.nio.file.*; import java.util.*; import java.util.function.*; import org.apache.commons.cli.*;
class OpenBody {
 OpenBody(){ String[] args = new String[]{"constructor"}; }
 static String[] array(){ return new String[0]; }
 static String text(Object value){ return String.valueOf(value); }
 static Supplier<String[]> nested(){ return () -> new String[]{"lambda"}; }
 static String fresh(){ return new String("same"); }
 static Function<Object,String> ref(){ return String::valueOf; }
}"#;
struct Fixture {root:PathBuf,paths:Vec<PathBuf>,sources:Vec<String>,parsed:Vec<crate::parser::ParsedProgram>,environment:Arc<VerifiedOriginalEnvironment>}
impl Fixture {
 fn new(source:&str)->Self {
    let root=std::env::temp_dir().join(format!("owned-callable-body-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let sources=vec![source.to_string(),"package org.apache.commons.cli; public final class Marker {}".to_string()];
    let paths=vec![root.join("OpenBody.java"),root.join("Marker.java")];
    for(path,source)in paths.iter().zip(&sources){std::fs::write(path,source).unwrap();}
    let parsed=sources.iter().map(|source|{let p=crate::parser::parse_java_source(source);assert!(!p.diagnostics.has_errors(),"{:?}",p.diagnostics);p}).collect();
    let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:paths.clone(),encoding:OriginalEncoding::Utf8,workspace:root.join("analysis")}).unwrap());
    Self{root,paths,sources,parsed,environment}
 }
 fn context(&self,env:&Arc<VerifiedOriginalEnvironment>)->VerifiedOriginalTypeSelectionContext {
    let inputs=self.paths.iter().zip(&self.parsed).map(|(p,u)|(p.clone(),OriginalTypeUnitRole::Primary,u)).collect::<Vec<_>>();
    env.type_selection_context(&inputs).unwrap()
 }
 fn bind(&self,env:Option<&Arc<VerifiedOriginalEnvironment>>)->(Vec<Program>,Vec<String>){
    let context=env.map(|e|self.context(e));
    let mut programs=self.parsed.iter().map(|u|u.program.clone()).collect::<Vec<_>>();
    let ids=self.paths.iter().map(|p|(Some(p.as_path()),OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
    let mut units=programs.iter_mut().zip(&self.sources).map(|(p,s)|(p,s.as_str())).collect::<Vec<_>>();
    let pending=crate::original_string_type_binding::bind_raw_units_with_original_type_context(&mut units,context.as_ref().map(|context|crate::original_string_type_binding::OriginalTypeContextBinding{context,units:&ids}));
    (programs,pending)
 }
}
impl Drop for Fixture{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.root);}}
fn expression_types(program:&Program)->Vec<JavaType>{
 let mut result=Vec::new();crate::semantic_analysis::walk_program_exprs(program,&mut|expr|match expr{Expr::ArrayCreation{element_type,..}=>result.push(element_type.clone()),Expr::New{ty,..}=>result.push(ty.clone()),_=>{}});result
}
#[test]
fn exact_owned_named_method_constructor_and_lambda_sites_close_open_import_string_body(){
 let f=Fixture::new(OPEN);
 assert!(!f.bind(None).1.is_empty(),"unknown wildcard scopes remain pending without per-site owned observations");
 assert!(f.environment.callable_scopes.iter().any(|s|s.kind=="CONSTRUCTOR"));
 assert!(f.environment.callable_types.iter().any(|r|r.role=="QUALIFIER"&&r.slice=="String"&&r.provenance==InitializerTypeProvenance::TypeQualifier));
 let(programs,pending)=f.bind(Some(&f.environment));assert!(pending.is_empty(),"exact owned body sites: {pending:?}");
 let types=expression_types(&programs[0]);
 assert!(types.iter().filter(|ty|matches!(ty,JavaType::Named{name,args}if name=="java.lang.String"&&args.is_empty())).count()>=4,"actual constructor/array/lambda TYPE slots projected independently: {types:?}");
 assert!(!format!("{:?}",programs[0]).contains("__CoveredOriginalCallable"),"coverage placeholders never enter the program");
}
#[test]
fn value_qualifier_and_source_string_and_type_binder_cannot_borrow_native_selection(){
 let source=r#"import java.io.*; class OpenBody {
 static class String { static Object valueOf(Object value){return value;} }
 static String[] source(){return new String[0];}
 static Object qualifier(Object value){return String.valueOf(value);}
 static int value(){java.lang.String String="value";return String.length();}
 static <String> String binder(Object value){return (String)value;}
 }"#;
 let f=Fixture::new(source);let(programs,pending)=f.bind(Some(&f.environment));
 assert!(pending.is_empty(),"SOURCE/binder/VALUE cases consume their actual distinct observations: {pending:?}");
 let types=expression_types(&programs[0]);
 assert!(types.iter().any(|ty|matches!(ty,JavaType::Named{name,..}if name=="OpenBody.String")),"SOURCE String array remains SOURCE: {types:?}");
 let mut saw_value=false;let mut saw_binder=false;
 crate::semantic_analysis::walk_program_exprs(&programs[0],&mut|expr|match expr{
  Expr::Call{receiver:Some(r),name,..}if name=="length"=>saw_value=matches!(r.as_ref(),Expr::Var(name, _)if name=="String"),
  Expr::Cast{ty,..}=>saw_binder=matches!(ty,JavaType::Named{name,..}if name=="String"),_=>{}});
 assert!(saw_value&&saw_binder,"VALUE qualifier stays a value and method binder is not java.lang.String");
}
#[test]
fn missing_duplicate_wrong_site_and_foreign_module_rows_keep_body_pending(){
 let f=Fixture::new(OPEN);let index=f.environment.callable_types.iter().position(|r|r.role=="ARRAY_ELEMENT").unwrap();
 for mutation in 0..4 {
  let mut bad=(*f.environment).clone();let row=bad.callable_types[index].clone();
  match mutation{0=>{bad.callable_types.remove(index);},1=>bad.callable_types.push(row),2=>bad.callable_types[index].anchor_utf16.0+=1,_=>bad.callable_types[index].selected=bad.callable_types[index].selected.replace("module=java.base","module=foreign.module")}
  let env=Arc::new(bad);assert!(!f.bind(Some(&env)).1.is_empty(),"bad observation {mutation} cannot complete coverage");
 }
 let(programs,pending)=f.bind(Some(&f.environment));assert!(pending.is_empty());
 let native=expression_types(&programs[0]).into_iter().find(|ty|matches!(ty,JavaType::Named{name,..}if name=="java.lang.String")).unwrap();
 let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.lang.String".into(),rust_type_name:"JavaString".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
 assert!(crate::native_jdk_string::owner(&native,&crate::effective_facts::EffectiveFacts::new(&facts)).is_none(),"owned TYPE identity never overrides a custom backend");
}
#[test]
fn copied_origin_or_edited_body_cannot_reuse_original_callable_selection(){
 let f=Fixture::new(OPEN);let context=f.context(&f.environment);
 let inputs=f.paths.iter().zip(&f.sources).zip(&f.parsed).map(|((path,source),parsed)|OriginalTypeSelectionInput{path:Some(path.as_path()),role:OriginalTypeUnitRole::Primary,source,program:&parsed.program}).collect::<Vec<_>>();
 let census=context.validate_raw_units(&inputs).unwrap();let unit=census.unit(0).unwrap();
 let original=f.parsed[0].program.types[0].members.iter().find(|m|matches!(m,Member::Method(m)if m.name=="array")).unwrap();
 let mut stale=original.clone();if let Member::Method(m)=&mut stale{m.body.as_mut().unwrap().statements.push(Stmt::Return(None));}
 let names=std::collections::HashMap::new();
 let mut valid=original.clone();assert!(unit.bind_callable_body_types(&mut valid,original,&names).is_some(),"same real observation independently covers its exact raw original body");
 assert!(unit.bind_callable_body_types(&mut stale,original,&names).is_none(),"same original IDs and spans do not authorize changed raw body");
 assert!(matches!(stale,Member::Method(_)));
}
#[test]
fn local_class_body_or_shadow_never_borrows_enclosing_native_string_coverage(){
 let f=Fixture::new("import java.io.*; class OpenBody { static Object local(){ class String {} return new String[0]; } }");
 let(programs,pending)=f.bind(Some(&f.environment));
 let types=expression_types(&programs[0]);
 assert!(types.iter().all(|ty|!matches!(ty,JavaType::String)&&!matches!(ty,JavaType::Named{name,..}if name=="java.lang.String")),"local SOURCE String cannot become native through enclosing body proof: {types:?}");
 assert!(!pending.is_empty()||types.iter().any(|ty|matches!(ty,JavaType::Named{name,..}if name!="java.lang.String")),"a supported local owner must remain exact SOURCE, otherwise pending");
}
