use super::*;

fn resolved(source:&str)->(Program,FactSet){
    let parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    // Resolver facts contain capture/type metadata. The graph's checked-call
    // boundary also consumes the real source declaration effects supplied by
    // production analysis; recover those from this exact resolved program.
    let declarations=crate::resolve::declaration_facts_from_program(&resolved.program);
    let mut facts=resolved.facts;
    facts.method_effect_facts.extend(declarations.method_effect_facts);
    (resolved.program,facts)
}
fn owner<'a>(program:&'a Program,name:&str)->&'a TypeDecl{program.types.iter().find(|ty|ty.name==name).unwrap()}
fn method<'a>(ty:&'a TypeDecl,name:&str)->&'a crate::java_ir::MethodDecl{ty.members.iter().find_map(|m|match m{Member::Method(method)if method.name==name=>Some(method),_=>None}).unwrap()}
fn init_edges<'a>(graph:&'a CallGraph,key:&CallableKey)->Vec<&'a CallGraphEdge>{graph.edges.iter().filter(|edge|edge.caller()==key&&edge.kind()==CallGraphEdgeKind::ClassInitialization).collect()}

#[test]
fn static_entry_default_constructor_and_active_uses_share_synthetic_ensure_identity(){
    let(program,facts)=resolved("class Target {static int value=1;static int read(){return value;}} class Caller {int get(){return Target.value;} void put(){Target.value=7;} Target make(){return new Target();} int call(){return Target.read();}}");
    let graph=build_call_graph_with_facts(&program,&facts);
    let target=owner(&program,"Target");let ensure=ensure_key(target);
    assert!(graph.class_initialization_ensures().any(|key|key==&ensure));
    let static_key=CallableKey::source_method_for_type(target,method(target,"read"));
    assert!(init_edges(&graph,&static_key).iter().any(|edge|edge.callee()==&ensure));
    let default_ctor=CallableKey::constructor_identity(target.name.clone(),"new");
    assert!(init_edges(&graph,&default_ctor).iter().any(|edge|edge.callee()==&ensure));
    let caller=owner(&program,"Caller");
    let fallibility=crate::exception_plan::plan_program_fallibility(&program,&graph,&facts);
    for name in ["get","put","make","call"]{
        let key=CallableKey::source_method_for_type(caller,method(caller,name));
        assert!(init_edges(&graph,&key).iter().any(|edge|edge.callee()==&ensure),"missing active use {name}: {:?}",graph.edges());
        assert!(fallibility.returns_result(&key));
    }
    let raw=CallableKey::source_method_for_type(target,crate::class_initialization::initializer(target).unwrap());
    assert!(graph.edges.iter().any(|edge|edge.caller()==&ensure&&edge.callee()==&raw));
}

#[test]
fn constant_class_literal_and_array_uses_do_not_initialize_the_named_class(){
    let(program,facts)=resolved("class Target {static final int CONSTANT=7;static int value=1;} class Caller {int constant(){return Target.CONSTANT;} Class<?> token(){return Target.class;} Target[] array(){return new Target[1];}}");
    let graph=build_call_graph_with_facts(&program,&facts);let ensure=ensure_key(owner(&program,"Target"));let caller=owner(&program,"Caller");
    for name in ["constant","token","array"]{
        let key=CallableKey::source_method_for_type(caller,method(caller,name));
        assert!(!init_edges(&graph,&key).iter().any(|edge|edge.callee()==&ensure),"non-active use {name}");
    }
}

#[test]
fn checked_exception_boundary_cannot_swallow_implicit_initialization_error(){
    let(program,facts)=resolved("class Target {static int value=1;static int read() throws java.io.IOException {return value;}} class Caller {int narrow(){try{return Target.read();}catch(Exception error){return 1;}} int broad(){try{return Target.read();}catch(Throwable error){return 2;}} int errorfield(){try{return Target.value;}catch(Error error){return 3;}}}");
    let graph=build_call_graph_with_facts(&program,&facts);let ensure=ensure_key(owner(&program,"Target"));let caller=owner(&program,"Caller");
    let narrow=CallableKey::source_method_for_type(caller,method(caller,"narrow"));
    assert!(graph.edges.iter().any(|edge|edge.caller()==&narrow&&edge.kind()==CallGraphEdgeKind::HandledExceptionBoundary),"real declared checked call is locally handled");
    assert!(init_edges(&graph,&narrow).iter().any(|edge|edge.callee()==&ensure));
    let fallibility=crate::exception_plan::plan_program_fallibility(&program,&graph,&facts);
    assert!(fallibility.returns_result(&narrow));
    for name in ["broad","errorfield"]{
        let key=CallableKey::source_method_for_type(caller,method(caller,name));
        assert!(!init_edges(&graph,&key).iter().any(|edge|edge.callee()==&ensure),"real Error-domain catch {name}");
    }
}

#[test]
fn resolved_static_field_lambda_keeps_original_field_callable_identity(){
    let(program,facts)=resolved("interface Read {int read();} class Target {static int value=1;} class Holder {static Read callback=()->Target.value;}");
    let holder=owner(&program,"Holder");
    let method=crate::class_initialization::initializer(holder).unwrap();
    let field=crate::class_initialization::initializer_statement_field(holder,0).expect("resolved source field/clinit join");
    let Expr::Lambda{body:original,..}=field.initializer.as_ref().unwrap()else{panic!("field lambda");};
    let Stmt::Assign{value:Expr::Lambda{body:copy,..},..}=&method.body.as_ref().unwrap().statements[0]else{panic!("clinit field copy");};
    let graph=build_call_graph_with_facts(&program,&facts);
    let field_key=CallableKey::FieldInitializer{type_name:JavaOwnerKey::source_type(holder),field_name:field.name.clone()};
    let raw_key=CallableKey::source_method_for_type(holder,method);
    assert!(graph.edges.iter().any(|edge|edge.caller()==&raw_key&&edge.callee()==&field_key));
    let frame=graph.source_lambda_frame.as_ref().unwrap();
    let original=frame.callables.get(&SourceLambdaBodyKey::for_lambda(original).domain_key()).unwrap().as_ref().unwrap();
    let copy=frame.callables.get(&SourceLambdaBodyKey::for_lambda(copy).domain_key()).unwrap().as_ref().unwrap();
    assert_eq!(original,copy,"synthetic execution must not invent a second callback owner");
    assert_eq!(original.0,field_key);
    let target=ensure_key(owner(&program,"Target"));
    assert!(init_edges(&graph,&original.1).iter().any(|edge|edge.callee()==&target));
    assert!(!init_edges(&graph,&field_key).iter().any(|edge|edge.callee()==&target),"deferred body is not invoked when field stores callback");
}

#[test]
fn static_method_and_constructor_references_put_initialization_on_invocation_contract(){
    let(program,facts)=resolved("interface Read {int read();} interface Make {Target make();} class Target {static int value=1;static int read(){return value;}} class Caller {Read read(){return Target::read;} Make make(){return Target::new;}}");
    let graph=build_call_graph_with_facts(&program,&facts);let target=ensure_key(owner(&program,"Target"));let caller=owner(&program,"Caller");
    for name in ["read","make"]{
        let creator=CallableKey::source_method_for_type(caller,method(caller,name));
        assert!(!init_edges(&graph,&creator).iter().any(|edge|edge.callee()==&target));
    }
    // SOURCE functional values use their selected SAM method as invocation
    // contract. Native callback parameters and lexical lambdas have other key
    // variants; neither is the declaration selected by these SOURCE fixtures.
    for (interface,member) in [("Read","read"),("Make","make")] {
        let source=owner(&program,interface);
        let invocation=CallableKey::source_method_for_type(source,method(source,member));
        assert!(init_edges(&graph,&invocation).iter().any(|edge|edge.callee()==&target),"selected SOURCE {interface}.{member} invocation owns target initialization");
    }
}

#[test]
fn unproved_external_prerequisites_are_recorded_and_never_inferred_infallible(){
    let(program,facts)=resolved("class Plain extends java.util.ArrayList<Object> {} class Child extends Plain {}");
    let graph=build_call_graph_with_facts(&program,&facts);
    assert!(graph.class_initialization_required("Plain"));
    assert!(!graph.class_initialization_unresolved().is_empty());
    let plan=crate::exception_plan::plan_program_fallibility(&program,&graph,&facts);
    assert!(plan.returns_result(&ensure_key(owner(&program,"Child"))));
}

#[test]
fn finite_native_object_readiness_does_not_invent_source_initialization_work(){
    let(program,facts)=resolved("class Plain {} class Child extends Plain {}");
    let graph=build_call_graph_with_facts(&program,&facts);
    assert!(!graph.class_initialization_required("Plain"));
    assert!(!graph.class_initialization_required("Child"));
    assert!(graph.class_initialization_unresolved().is_empty());
}

#[test]
fn ordinary_constructor_parameters_and_locals_shadow_static_initialization_fields(){
    let(program,facts)=resolved("class Target {static int value=1;} class Child extends Target {Child(int value){if(value==0){}} int parameter(int value){return value;} int local(){int value=2;return value;} int actual(){return value;} int restored(){{int value=2;}return value;}} class Outer {static int initialized=1;static class Cause {} Object parameter(Object cause){return cause;} Object local(){Object cause=null;return cause;}}");
    let graph=build_call_graph_with_facts(&program,&facts);
    assert!(graph.class_initialization_unresolved().is_empty(),
        "lexical cause bindings must not become the nested Cause type selector: {:?}",graph.class_initialization_unresolved());
    let child=owner(&program,"Child");
    let target=ensure_key(owner(&program,"Target"));
    for name in ["parameter","local"] {
        let caller=CallableKey::source_method_for_type(child,method(child,name));
        assert!(!init_edges(&graph,&caller).iter().any(|edge|edge.callee()==&target),
            "lexical binding {name} must not actively use inherited static value");
    }
    let ctor=child.members.iter().find_map(|member|match member{Member::Constructor(ctor)=>Some(ctor),_=>None}).unwrap();
    let caller=CallableKey::source_constructor_for_type(child,ctor);
    assert!(!init_edges(&graph,&caller).iter().any(|edge|edge.callee()==&target),
        "constructor entry ensures Child; reading its parameter must not add a direct Target active-use edge");
    for name in ["actual","restored"] {
        let caller=CallableKey::source_method_for_type(child,method(child,name));
        assert!(init_edges(&graph,&caller).iter().any(|edge|edge.callee()==&target),
            "real static field read after lexical scope {name} must retain its initialization effect");
    }
}

#[test]
fn nested_same_leaf_static_fields_and_source_error_catches_do_not_share_authority(){
    let(program,facts)=resolved("class Error extends java.lang.Error {} class A {static class Target {static int value=1;} int read(){try{return Target.value;}catch(Error narrow){return 0;}}} class B {static class Target {static int value=2;} int read(){return Target.value;}}");
    let graph=build_call_graph_with_facts(&program,&facts);
    let mut selected=Vec::new();
    for name in ["A","B"]{
        let source=owner(&program,name);
        let target=source.members.iter().find_map(|m|match m{Member::Type(ty)=>Some(ty),_=>None}).unwrap();
        let ensure=ensure_key(target);
        let caller=CallableKey::source_method_for_type(source,method(source,"read"));
        assert!(init_edges(&graph,&caller).iter().any(|edge|edge.callee()==&ensure),"SOURCE Error is a narrow subtype, not the entire java.lang.Error domain");
        selected.push(ensure);
    }
    assert_ne!(selected[0],selected[1]);
}
