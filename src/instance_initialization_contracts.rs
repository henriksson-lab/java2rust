use crate::java_ir::*;

#[test]
fn parser_keeps_instance_blocks_and_static_positions_in_declaration_order() {
    let parsed = crate::parser::parse_java_source("class Ordered { int a=1; { a++; } static { } int b=2; { b++; } Ordered(){} }");
    assert!(!parsed.diagnostics.has_errors());
    let owner=&parsed.program.types[0];
    assert!(matches!(&owner.members[..], [Member::Field(_),Member::InstanceInitializer(_),Member::Field(_),Member::InstanceInitializer(_),Member::Constructor(_)]));
    assert_eq!(owner.static_init_blocks[0].member_index,2);
    let blocks=owner.members.iter().filter_map(|m|if let Member::InstanceInitializer(i)=m {Some(i)}else{None}).collect::<Vec<_>>();
    assert!(blocks[0].span().end()<blocks[1].span().start());
    assert!(blocks.iter().all(|i|i.analysis_frame().original_type_context.is_none()));
    let phases=crate::constructor_plan::instance_field_initializer_statements(owner);
    assert!(matches!(&phases[..],[crate::constructor_plan::DelegatedConstructorTrailingStmt::OwnedStatement{..},crate::constructor_plan::DelegatedConstructorTrailingStmt::InstanceInitializer{..},crate::constructor_plan::DelegatedConstructorTrailingStmt::OwnedStatement{..},crate::constructor_plan::DelegatedConstructorTrailingStmt::InstanceInitializer{..}]));
}

#[test]
fn initializer_frames_have_exact_local_ids_and_never_enter_source_call_inventory() {
    let parsed=crate::parser::parse_java_source("class Scoped<T> { int field; { int n=1; do {} while(++n<3); field=n; } Scoped(int n){} }");
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    let owner=&resolved.program.types[0];
    let init=owner.members.iter().find_map(|m|if let Member::InstanceInitializer(i)=m {Some(i)}else{None}).unwrap();
    let frame=init.analysis_frame();
    assert!(frame.params.is_empty() && frame.original_type_context.is_none());
    let Stmt::VarDecl{binding:Some(id),..}=&init.body().statements[0] else{panic!("actual initializer binding")};
    let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&resolved.facts,&crate::facts::FactSet::default());
    let usage=semantic.usage.source_method_usage(owner,frame).unwrap();
    assert!(usage.type_params_in_scope().iter().any(|p|p==&owner.type_params[0]));
    assert_eq!(usage.binding_facts_for_declaration_id(id).unwrap().uses().iter().filter(|u|matches!(u,crate::usage::BindingUse::Mutated)).count(),1);
    let symbols=crate::resolve::source_symbols_from_program(&resolved.program);
    assert!(crate::resolve::resolve_source_call_with_types(None,&frame.name,&[],&owner.name,&symbols,&crate::types::TypeEnv::new(),&resolved.facts).is_none());
}

#[test]
fn initializer_effects_reach_direct_and_implicit_constructors_without_this_phase_duplication() {
    let parsed=crate::parser::parse_java_source("class Effects { static boolean fail; { if(fail) throw new RuntimeException(); } Effects(){this(1);} Effects(int n){} } class Implicit { { if(Effects.fail) throw new RuntimeException(); } }");
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    let graph=crate::usage::build_call_graph_with_facts(&resolved.program,&resolved.facts);
    let owner=&resolved.program.types[0];
    let init=owner.members.iter().find_map(|m|if let Member::InstanceInitializer(i)=m {Some(i)}else{None}).unwrap();
    let target=crate::usage::CallableKey::source_method_for_type(owner,init.analysis_frame());
    let edges=graph.edges().iter().filter(|e|e.callee()==&target).collect::<Vec<_>>();
    assert_eq!(edges.len(),1,"only direct-super constructor owns the initializer phase");
    let ctors=owner.members.iter().filter_map(|m|if let Member::Constructor(c)=m{Some(c)}else{None}).collect::<Vec<_>>();
    assert_eq!(edges[0].caller(),&crate::usage::CallableKey::source_constructor_for_type(owner,ctors.iter().copied().find(|c|c.params.len()==1).unwrap()));
    let implicit=&resolved.program.types[1];
    let init=implicit.members.iter().find_map(|m|if let Member::InstanceInitializer(i)=m {Some(i)}else{None}).unwrap();
    assert!(graph.edges().iter().any(|e|e.callee()==&crate::usage::CallableKey::source_method_for_type(implicit,init.analysis_frame()) && e.caller()==&crate::usage::CallableKey::constructor_identity(implicit.name.clone(),"new")));
}

#[test]
fn initializer_type_demand_stays_pending_and_anonymous_block_does_not_gain_ready() {
    let translated=crate::translate_source("class Pending { { String local=null; } }");
    assert!(translated.diagnostics.has_code("original_string_type_binding_pending"),"{:?}",translated.diagnostics);
    assert!(translated.rust.is_empty());
    for written in ["HashSet", "java.util.HashSet"] {
        let translated=crate::translate_source(&format!("import java.util.HashSet; class Pending {{ {{ {written} local=new {written}(); }} }}"));
        assert!(translated.diagnostics.has_code("original_string_type_binding_pending"), "{:?}", translated.diagnostics);
        assert!(translated.rust.is_empty());
    }

    let parsed=crate::parser::parse_java_source("class Base {} class Host { static Base make(){return new Base(){ { int value=1; } };} }");
    let method=parsed.program.types[1].members.iter().find_map(|m|if let Member::Method(f)=m {Some(f)}else{None}).unwrap();
    let Stmt::Return(Some(Expr::New{body:Some(body),..}))=&method.body.as_ref().unwrap().statements[0] else{panic!("anonymous body")};
    assert!(matches!(body[0],Member::InstanceInitializer(_)));
    assert!(!crate::anonymous_lifting::scope_a_snapshot_shape(body));
}

#[test]
fn initializer_rejects_return_and_constructor_invocation_without_entering_nested_callable_bodies() {
    for body in ["return;", "if(true){return;}", "super();", "this();"] {
        let parsed=crate::parser::parse_java_source(&format!("class Invalid {{ {{ {body} }} }}"));
        assert!(parsed.diagnostics.has_errors(), "{body}: {:?}", parsed.diagnostics);
        if body.contains("return") {
            assert!(parsed.diagnostics.has_code("invalid_instance_initializer_control"),"{body}: {:?}",parsed.diagnostics);
        }
    }
    let parsed=crate::parser::parse_java_source("class Valid { { java.util.function.IntSupplier supplier=()->{return 1;}; } }");
    assert!(!parsed.diagnostics.has_code("invalid_instance_initializer_control"),"{:?}",parsed.diagnostics);
}

#[test]
fn implicit_derived_constructor_cannot_silently_drop_an_ancestor_initializer() {
    let translated=crate::translate_source("class Parent<T> { int value; {value=15;} } class Child extends Parent<Integer> {} class Grandchild extends Child {}");
    assert!(translated.rust.contains("implicit derived constructor needs selected initializer-bearing ancestor replay"), "ancestor initialization must be executed or explicitly refused");
}

#[test]
fn field_initializer_calls_feed_constructor_effects_only_on_executed_instance_phase() {
    let parsed=crate::parser::parse_java_source("class Fields { static int staticOnly=fail(); int value=fail(); static int fail(){throw new IllegalStateException();} Fields(){this(1);} Fields(int n){} } class ImplicitFields { int value=Fields.fail(); }");
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    let graph=crate::usage::build_call_graph_with_facts(&resolved.program,&resolved.facts);
    let owner=&resolved.program.types[0];
    let target=crate::usage::CallableKey::FieldInitializer {type_name:crate::java_signature::JavaOwnerKey::source_type(owner),field_name:"value".into()};
    let edges=graph.edges().iter().filter(|edge|edge.callee()==&target).collect::<Vec<_>>();
    assert_eq!(edges.len(),1);
    let ctor=owner.members.iter().find_map(|member| match member {Member::Constructor(ctor) if ctor.params.len()==1=>Some(ctor),_=>None}).unwrap();
    assert_eq!(edges[0].caller(),&crate::usage::CallableKey::source_constructor_for_type(owner,ctor));
    let static_target=crate::usage::CallableKey::FieldInitializer {type_name:crate::java_signature::JavaOwnerKey::source_type(owner),field_name:"staticOnly".into()};
    assert!(!graph.edges().iter().any(|edge| edge.callee()==&static_target && edge.caller().constructor_identity_parts().is_some()));
    let implicit=&resolved.program.types[1];
    let target=crate::usage::CallableKey::FieldInitializer {type_name:crate::java_signature::JavaOwnerKey::source_type(implicit),field_name:"value".into()};
    assert!(graph.edges().iter().any(|edge|edge.callee()==&target && edge.caller()==&crate::usage::CallableKey::constructor_identity(implicit.name.clone(),"new")));
    let analysis=crate::exception_plan::plan_program_fallibility(&resolved.program,&graph,&resolved.facts);
    assert!(analysis.returns_result(&crate::usage::CallableKey::source_constructor_for_type(owner,ctor)));
    assert!(analysis.returns_result(&crate::usage::CallableKey::constructor_identity(implicit.name.clone(),"new")));
}
