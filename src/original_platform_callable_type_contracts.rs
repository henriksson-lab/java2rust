//! Finite platform expression TYPEs keep their own callable-site observations.
use super::*;
use crate::original_java_authority::{OriginalEncoding,OwnedOriginalAnalysisRequest,VerifiedOriginalEnvironment};
use std::{path::PathBuf,sync::Arc,collections::HashMap};
struct Fixture{root:PathBuf,path:PathBuf,source:String,parsed:crate::parser::ParsedProgram,environment:Arc<VerifiedOriginalEnvironment>}
impl Fixture{
    fn new(name:&str,source:&str)->Self{
        let root=std::env::temp_dir().join(format!("platform-callable-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let path=root.join(name);std::fs::write(&path,source).unwrap();
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis")}).unwrap());
        Self{root,path,source:source.into(),parsed,environment}
    }
    fn context(&self)->VerifiedOriginalTypeSelectionContext{self.environment.type_selection_context(&[(self.path.clone(),OriginalTypeUnitRole::Primary,&self.parsed)]).unwrap()}
    fn bind(&self,context:Option<&VerifiedOriginalTypeSelectionContext>)->Result<Program,Vec<String>>{
        let mut current=self.parsed.program.clone();let identities=[(Some(self.path.as_path()),OriginalTypeUnitRole::Primary)];
        bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut current,self.source.as_str())],context.map(|context|OriginalTypeContextBinding{context,units:&identities}))?;Ok(current)
    }
    fn names(&self)->HashMap<String,Option<String>>{self.parsed.program.types.iter().filter_map(|ty|ty.source_names.as_ref().map(|n|(n.binary.clone(),Some(n.canonical.clone())))).collect()}
}
impl Drop for Fixture{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.root);}}
#[test]
fn wildcard_platform_body_types_use_exact_cast_instanceof_and_catch_sites(){
    let source=include_str!("../tests/fixtures/native_coder_values/CoderValuesProbe.java");
    crate::original_java_authority::take_callable_type_diagnostics();
    let fixture=Fixture::new("CoderValuesProbe.java",source);let context=fixture.context();
    let current=fixture.bind(Some(&context)).unwrap_or_else(|errors|panic!("actual unchanged API caller must bind: {errors:?}; exact TYPE stages: {:#?}",crate::original_java_authority::take_callable_type_diagnostics()));
    let mut operands=Vec::new();
    for ty in &current.types{crate::semantic_analysis::walk_type_exprs(ty,&mut|expr|match expr{Expr::Cast{ty,..}|Expr::InstanceOf{ty,..}=>operands.push(ty.clone()),_=>{}});}
    for name in ["CoderResult","CodingErrorAction","MalformedInputException","UnmappableCharacterException"] {
        assert!(operands.iter().any(|ty|*ty==nominal(format!("java.nio.charset.{name}"))),"real {name} expression TYPE sites");
        assert!(!operands.iter().any(|ty|*ty==nominal(name.into())),"no unresolved short TYPE {name}");
    }
    let mut local_count=0;let mut catch_count=0;
    for owner in &current.types{for member in &owner.members{if let Member::Method(method)=member{if let Some(body)=&method.body{crate::semantic_analysis::walk_block_stmts(body,&mut|stmt|match stmt{
        Stmt::VarDecl{name,ty,..}if matches!(name.as_str(),"malformed"|"unmappable")=>{assert_eq!(ty,&nominal("java.nio.charset.CoderResult".into()));local_count+=1;},
        Stmt::Try{catches,..}=>for catch in catches{if catch.name=="closed_null"{assert_eq!(catch.types,vec![nominal("java.nio.charset.MalformedInputException".into())]);catch_count+=1;}},_=>{}});}}}}
    assert_eq!(local_count,2,"multi-declarator local receipts remain separate");assert_eq!(catch_count,1,"actual catch has its own TYPE receipt");
    assert!(!format!("{current:?}").contains("platform-body-"),"temporary body masks cannot be published");
    assert!(fixture.bind(None).is_err(),"without owned body observations the wildcard caller remains refused");
}
#[test]
fn platform_body_projection_refuses_wrong_frames_edits_and_preserves_source_binders(){
    let source=r#"import java.nio.charset.*;
class CoderResult {}
class Scope {
 Object probe(Object value){return (java.nio.charset.CoderResult)value;}
 Object other(Object value){return (CoderResult)value;}
 <CodingErrorAction> Object binder(Object value){return (CodingErrorAction)value;}
 String text(Object value){return (String)value;}
 Object loops(Object value){for(int length:new int[]{1}){value=value;} for(int length:new int[]{2}){value=value;} return (java.nio.charset.CoderResult)value;}
}"#;
    let fixture=Fixture::new("Scope.java",source);let context=fixture.context();
    let input=OriginalTypeSelectionInput{path:Some(fixture.path.as_path()),role:OriginalTypeUnitRole::Primary,source,program:&fixture.parsed.program};
    let census=context.validate_raw_units(&[input]).unwrap();let unit=census.unit(0).unwrap();let names=fixture.names();
    let owner=fixture.parsed.program.types.iter().find(|t|t.name=="Scope").unwrap();
    let find=|name:&str|owner.members.iter().find(|m|matches!(m,Member::Method(method)if method.name==name)).unwrap();
    let original=find("probe");let mut current=original.clone();
    assert!(unit.bind_platform_callable_body_types(&mut current,original,&names,"java.nio.charset.CoderResult").is_some());
    assert!(unit.restore_platform_callable_body_types(&mut current,original,&names,"java.nio.charset.CoderResult",true));
    let mut wrong=original.clone();assert!(unit.bind_platform_callable_body_types(&mut wrong,find("other"),&names,"java.nio.charset.CoderResult").is_none());
    let mut edited=original.clone();if let Member::Method(m)=&mut edited{m.body.as_mut().unwrap().statements.push(Stmt::Return(None));}
    assert!(unit.bind_platform_callable_body_types(&mut edited,original,&names,"java.nio.charset.CoderResult").is_none(),"old origin cannot authorize edited values");
    let loops=find("loops");let mut loop_current=loops.clone();
    let Member::Method(loop_method)=&loop_current else{unreachable!()};
    let repeated=loop_method.body.as_ref().unwrap().statements.iter().filter(|s|matches!(s,Stmt::EnhancedFor{source_var_name,origin,..}if source_var_name=="length"&&origin.original_site().is_none())).count();
    assert_eq!(repeated,2,"same names have separate native TYPE sites without VALUE origins");
    assert!(unit.bind_platform_callable_body_types(&mut loop_current,loops,&names,"java.nio.charset.CoderResult").is_some());
    assert!(unit.restore_platform_callable_body_types(&mut loop_current,loops,&names,"java.nio.charset.CoderResult",true));
    for change in ["name","type","iterable"] {
        let mut edited=loops.clone();let Member::Method(m)=&mut edited else{unreachable!()};
        let Stmt::EnhancedFor{var_name,source_var_name,var_type,iterable,..}=&mut m.body.as_mut().unwrap().statements[0]else{panic!("actual loop")};
        match change {"name"=>{*var_name="other".into();*source_var_name="other".into();},"type"=>*var_type=JavaType::Primitive(PrimitiveType::Long),_=>*iterable=Expr::Literal(Literal::Null)};
        assert!(unit.bind_platform_callable_body_types(&mut edited,loops,&names,"java.nio.charset.CoderResult").is_none(),"old loop TYPE cannot donate {change}: {edited:?}");
    }
    let source_prefix=Fixture::new("Check.java",r#"package p; class CoderResult {static int code(){return 1;}} class Check {static int probe(){return CoderResult.code();}}"#);
    let prefix_context=source_prefix.context();
    let prefix_input=OriginalTypeSelectionInput{path:Some(source_prefix.path.as_path()),role:OriginalTypeUnitRole::Primary,source:&source_prefix.source,program:&source_prefix.parsed.program};
    let prefix_census=prefix_context.validate_raw_units(&[prefix_input]).unwrap();let prefix_unit=prefix_census.unit(0).unwrap();
    let prefix_owner=source_prefix.parsed.program.types.iter().find(|t|t.name=="Check").unwrap();
    let raw=prefix_owner.members.iter().find(|m|matches!(m,Member::Method(m)if m.name=="probe")).unwrap();
    let mut renamed=raw.clone();
    let Member::Method(m)=&mut renamed else{unreachable!()};
    let Stmt::Return(Some(Expr::Call{receiver:Some(receiver),..}))=&mut m.body.as_mut().unwrap().statements[0]else{panic!("raw SOURCE qualifier")};
    *receiver=Box::new(Expr::Var("p.CoderResult".into(),receiver.value_origin().cloned().unwrap_or_default()));
    assert!(prefix_unit.bind_platform_callable_body_types(&mut renamed,raw,&source_prefix.names(),"java.nio.charset.CoderResult").is_none(),"a SOURCE canonical qualifier was never published by the controlled projector");
    let bound=fixture.bind(Some(&context)).unwrap();let owner=bound.types.iter().find(|t|t.name=="Scope").unwrap();
    for (name,expected)in[("other",nominal("CoderResult".into())),("binder",nominal("CodingErrorAction".into())),("text",nominal("java.lang.String".into()))]{
        let method=owner.members.iter().find_map(|m|if let Member::Method(m)=m{(m.name==name).then_some(m)}else{None}).unwrap();
        let Stmt::Return(Some(Expr::Cast{ty,..}))=&method.body.as_ref().unwrap().statements[0]else{panic!("actual cast")};
        if name=="binder"{assert_ne!(ty,&nominal("java.nio.charset.CodingErrorAction".into()));}else{assert_eq!(ty,&expected);}
    }
}

const ZERO_CATCH_SOURCE:&str=r#"import java.nio.charset.*;
class ZeroCatch {
 static Object first, second;
 Object prior(Object value) {
   if(value instanceof String) return (String)value;
   if(value instanceof CodingErrorAction) return (CodingErrorAction)value;
   return (CoderResult)value;
 }
 Object other(Object value) {return value;}
 Object origins() {return first==second?first:second;}
 Object caught(Object value) {
   try {return (CoderResult)value;}
   catch(RuntimeException problemCode) {return problemCode;}
 }
}"#;
fn zero_member<'a>(fixture:&'a Fixture,name:&str)->&'a Member{
    fixture.parsed.program.types[0].members.iter().find(|member|matches!(member,Member::Method(method)if method.name==name)).unwrap()
}
#[test]
fn platform_zero_catch_normalization_preserves_prior_type_projections(){
    let fixture=Fixture::new("ZeroCatch.java",ZERO_CATCH_SOURCE);let context=fixture.context();
    let input=OriginalTypeSelectionInput{path:Some(fixture.path.as_path()),role:OriginalTypeUnitRole::Primary,source:&fixture.source,program:&fixture.parsed.program};
    let census=context.validate_raw_units(&[input]).unwrap();let unit=census.unit(0).unwrap();let names=fixture.names();
    let raw=zero_member(&fixture,"prior");let mut current=raw.clone();
    assert!(unit.bind_callable_body_types(&mut current,raw,&names).is_some(),"actual earlier owned String projection");
    for family in ["java.nio.charset.CodingErrorAction","java.nio.charset.CoderResult"]{
        assert!(unit.bind_platform_callable_body_types(&mut current,raw,&names,family).is_some(),"prior independent TYPE rewrites remain admissible: {family}");
        assert!(unit.restore_platform_callable_body_types(&mut current,raw,&names,family,true));
    }
    let mut operands=Vec::new();let mut program=fixture.parsed.program.clone();
    *program.types[0].members.iter_mut().find(|member|matches!(member,Member::Method(method)if method.name=="prior")).unwrap()=current;
    crate::semantic_analysis::walk_type_exprs(&program.types[0],&mut|expr|if let Expr::Cast{ty,..}|Expr::InstanceOf{ty,..}=expr{operands.push(ty.clone());});
    for owner in ["java.lang.String","java.nio.charset.CodingErrorAction","java.nio.charset.CoderResult"]{
        assert!(operands.contains(&nominal(owner.into())),"real earlier/current projection {owner}: {operands:?}");
    }
    assert!(!format!("{program:?}").contains("platform-body-type"),"no masks published");
    // Nonzero unrelated camel-case catches still take the original full plan.
    let raw=zero_member(&fixture,"caught");let mut current=raw.clone();
    assert!(unit.bind_platform_callable_body_types(&mut current,raw,&names,"java.nio.charset.CoderResult").is_some());
    assert!(unit.restore_platform_callable_body_types(&mut current,raw,&names,"java.nio.charset.CoderResult",true));
}

#[test]
fn platform_zero_catch_normalization_preserves_current_frame_refusal(){
    let fixture=Fixture::new("ZeroCatch.java",ZERO_CATCH_SOURCE);let context=fixture.context();
    let input=OriginalTypeSelectionInput{path:Some(fixture.path.as_path()),role:OriginalTypeUnitRole::Primary,source:&fixture.source,program:&fixture.parsed.program};
    let census=context.validate_raw_units(&[input]).unwrap();let unit=census.unit(0).unwrap();let names=fixture.names();let raw=zero_member(&fixture,"prior");
    let assert_refused=|mut current:Member,original:&Member|{
        let before=current.clone();
        assert!(unit.bind_platform_callable_body_types(&mut current,original,&names,"java.nio.charset.CoderResult").is_none());
        assert_eq!(current,before,"failed normalization must publish nothing");
    };
    let mut edited=raw.clone();let Member::Method(method)=&mut edited else{unreachable!()};method.body.as_mut().unwrap().statements.push(Stmt::Return(None));
    assert_refused(edited,raw);
    assert_refused(raw.clone(),zero_member(&fixture,"other"));
    // A catch inserted into current cannot borrow immutable zero-catch evidence.
    let Member::Method(caught)=zero_member(&fixture,"caught")else{unreachable!()};
    let mut inserted=raw.clone();let Member::Method(method)=&mut inserted else{unreachable!()};
    method.body.as_mut().unwrap().statements.push(caught.body.as_ref().unwrap().statements[0].clone());
    assert_refused(inserted,raw);
    // Native value equality ignores FIELD metadata; full current image does not.
    let origins=zero_member(&fixture,"origins");let mut transplanted=origins.clone();let Member::Method(method)=&mut transplanted else{unreachable!()};
    let Stmt::Return(Some(Expr::Ternary{condition,..}))=&mut method.body.as_mut().unwrap().statements[0]else{panic!("actual field comparison")};
    let Expr::Binary{left,right,..}=condition.as_mut()else{panic!("actual field comparison")};
    let Expr::Var(_,left_origin)=left.as_ref()else{panic!("actual first FIELD")};let origin=left_origin.clone();
    let Expr::Var(_,right_origin)=right.as_mut()else{panic!("actual second FIELD")};
    assert_ne!(origin.field_selection_site(),right_origin.field_selection_site(),"distinct immutable FIELD occurrences");*right_origin=origin;
    assert_eq!(&transplanted,origins,"legacy Native value equality remains unchanged");assert_refused(transplanted,origins);
    let Member::Method(method)=raw else{unreachable!()};
    for role in [Some("CAST"),None]{
        let environment=Arc::new(OriginalTypeSelectionUnit::test_without_callable_observation(
            &fixture.environment,&fixture.path,(method.span.start(),method.span.end()),role).expect("actual owned observation"));
        if let Ok(context)=environment.type_selection_context(&[(fixture.path.clone(),OriginalTypeUnitRole::Primary,&fixture.parsed)]){
            assert!(fixture.bind(Some(&context)).is_err(),"missing TYPE role/scope cannot mint zero-catch authority: {role:?}");
        }
    }
    let stale_source=fixture.source.replace("return value;","return null;");let stale=crate::parser::parse_java_source(&stale_source);
    let input=OriginalTypeSelectionInput{path:Some(fixture.path.as_path()),role:OriginalTypeUnitRole::Primary,source:&stale_source,program:&stale.program};
    assert!(context.validate_raw_units(&[input]).is_err(),"old source census cannot certify a new original body");
}
