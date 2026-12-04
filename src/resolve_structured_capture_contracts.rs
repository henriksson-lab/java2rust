//! Capture accumulation and lexical scopes must agree for every statement family.
use super::*;

fn analyze(source:&str)->(Program,Vec<CaptureOwner>) {
    let parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let mut program=parsed.program;
    assign_local_binding_ids(&mut program);
    let mut analyzer=CaptureAnalyzer::default();
    for ty in &program.types { analyzer.analyze_top_level_type(ty); }
    (program,analyzer.owners)
}
fn method<'a>(program:&'a Program,name:&str)->&'a MethodDecl {
    program.types[0].members.iter().find_map(|member|match member {
        Member::Method(method) if method.name==name=>Some(method),_=>None,
    }).unwrap()
}
fn lambda_for<'a>(owners:&'a[CaptureOwner],name:&str)->&'a CaptureOwner {
    let candidates=owners.iter().filter(|owner|owner.kind==CaptureOwnerKind::Lambda
        && matches!(&owner.origin,CaptureOrigin::Method{method_name,..} if method_name==name)).collect::<Vec<_>>();
    assert_eq!(candidates.len(),1);
    candidates[0]
}

#[test]
fn structured_lambda_operands_retain_actual_outer_binding_ids() {
    let source=r#"import java.util.function.Supplier;
class C {
 static class Resource implements AutoCloseable { public void close(){} }
 static Resource open(String value){return new Resource();}
 static void use(Object value){} static boolean check(String value){return false;}
 static int number(String value){return 0;} static void step(String value){}
 static String[] parts(String value){return new String[0];}
 Supplier<String> f(String resource, String tried, String caught, String finalized,
     String condition, String whiled, String done, String initialized, String tested,
     String updated, String iterated, String iterable, String selected, String cased,
     String blocked, String labeled, String checked, String yes, String no, String result) {
   return () -> {
     try(Resource r=open(resource)){use(tried);}
     catch(Exception error){use(caught);use(error);}
     finally{use(finalized);}
     while(check(condition)){use(whiled);break;}
     do{use(done);}while(check(condition));
     for(int i=number(initialized);check(tested);step(updated)){use(iterated);break;}
     for(String item:parts(iterable)){use(item);}
     switch(number(selected)){case 0:use(cased);break;default:break;}
     {use(blocked);} label:{use(labeled);break label;}
     if(check(checked)){use(yes);}else{use(no);}
     return result;
   };
 }
}"#;
    let(program,owners)=analyze(source);
    let expected=method(&program,"f").params.iter().map(|param|param.binding.clone().unwrap()).collect::<HashSet<_>>();
    let actual=lambda_for(&owners,"f").captures.iter().map(|capture|capture.binding.clone().expect("outer parameter binding")).collect::<HashSet<_>>();
    assert_eq!(actual,expected);
    let method=method(&program,"f");
    let Stmt::Return(Some(Expr::Lambda{params,body,..}))=&method.body.as_ref().unwrap().statements[0] else {panic!("lambda");};
    let queried=captures_for_lambda(params,body,method.params.iter().map(|param|
        (param.name.as_str(),&param.ty,param.binding.clone().unwrap())));
    assert_eq!(queried.iter().map(|capture|capture.binding.clone().unwrap()).collect::<HashSet<_>>(),expected,
        "lowering and declaration analysis must consume the same capture walker");
}

#[test]
fn structured_scope_locals_do_not_become_creator_captures() {
    let source=r#"import java.util.function.Supplier;
class C {
 static class Resource implements AutoCloseable { public void close(){} }
 static Resource open(String value){return new Resource();}
 static void use(Object value){} static String[] parts(String value){return new String[0];}
 Supplier<String> f(String outer) {
   return () -> {
     try(Resource resource=open(outer)){use(resource);}
     catch(Exception error){use(error);}
     finally{use(outer);}
     for(int index=0;index<1;index++){use(index);}
     for(String item:parts(outer)){use(item);}
     switch(0){case 0:String local=outer;use(local);break;default:break;}
     return outer;
   };
 }
}"#;
    let(program,owners)=analyze(source);
    let binding=method(&program,"f").params[0].binding.as_ref().unwrap();
    let captures=&lambda_for(&owners,"f").captures;
    assert_eq!(captures.len(),1,"resource/catch/loop/switch locals are not creator captures: {captures:?}");
    assert_eq!(captures[0].binding.as_ref(),Some(binding));
    assert_eq!(captures[0].name,"outer");
}

#[test]
fn try_resources_do_not_leak_into_catch_finally_or_following_scope() {
    let source=r#"import java.util.function.Supplier;
class C {
 Object resource;
 static class Resource implements AutoCloseable { public void close(){} }
 static Resource open(){return new Resource();} static void use(Object value){}
 Supplier<String> f() {
   return () -> {
     try(Resource resource=open()){use(resource);}
     catch(Exception error){use(resource);use(error);}
     finally{use(resource);}
     use(resource);
     return "ok";
   };
 }
}"#;
    let(_,owners)=analyze(source);
    let captures=&lambda_for(&owners,"f").captures;
    assert_eq!(captures.len(),1,"only the actual enclosing object is captured: {captures:?}");
    assert_eq!(captures[0].source,CaptureSource::This);
}

#[test]
fn constructor_arguments_keep_enclosing_capture_and_nested_owner() {
    let source=r#"import java.util.function.Supplier;
class C {
 static class Parent { Parent(String value){} }
 Supplier<Object> f(String value) {
   return () -> {
     class Local extends Parent { Local(){super(value);} }
     return new Local();
   };
 }
}"#;
    let(program,owners)=analyze(source);
    let binding=method(&program,"f").params[0].binding.as_ref().unwrap();
    let local=owners.iter().find(|owner|owner.kind==CaptureOwnerKind::LocalClass).unwrap();
    assert!(local.captures.iter().any(|capture|capture.binding.as_ref()==Some(binding)));
    assert!(owners.iter().any(|owner|owner.kind==CaptureOwnerKind::Lambda));
}

#[test]
fn catch_parameter_binding_is_preserved_for_a_nested_callback() {
    let source=r#"import java.util.function.Supplier;
class C {
 Supplier<String> f() {
   try { throw new Exception(); }
   catch(Exception error){return () -> error.getMessage();}
 }
}"#;
    let(program,owners)=analyze(source);
    let Stmt::Try{catches,..}=&method(&program,"f").body.as_ref().unwrap().statements[0] else {panic!("try");};
    let binding=catches[0].binding.as_ref().unwrap();
    let captures=&lambda_for(&owners,"f").captures;
    assert_eq!(captures.len(),1);
    assert_eq!(captures[0].binding.as_ref(),Some(binding));
}
