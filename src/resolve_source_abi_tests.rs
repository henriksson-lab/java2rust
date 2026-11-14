use super::*;

fn prepared(source:&str)->(SourceSymbols,Program){
    let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
    crate::prepare_program_after_parse(&mut parsed.program,source);
    crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
    let catalog=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);catalog.normalize(&mut parsed.program);
    normalize_native_optional_units(&mut[&mut parsed.program]);
    let owned=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
    let result=resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);(symbols,result.program)
}
const COPY:&str="package p; class Thing {int state;Thing(int x){state=x;}Thing(Thing value){this(value,0);}Thing(Thing value,int ignored){state=value.state;}static Thing pass(Thing value){return value;}} class Probe{Thing copy(Thing x){return new Thing(x);}}";
#[test]
fn declared_member_abi_keeps_canonical_formals_and_exact_emitted_ctor_name(){
    let(symbols,program)=prepared(COPY);
    let constructors=symbols.symbols.constructors_for("Thing");
    let target=constructors.iter().find(|c|c.params.len()==2).unwrap();
    assert_eq!(target.rust_name,"new_thing_int");
    assert!(matches!(&target.params[0].ty,JavaType::Named{name,..}if name=="p.Thing"),"Java matching still uses owning-unit canonical identity");
    let ty=program.types.iter().find(|t|t.name=="Thing").unwrap();
    let names=ty.members.iter().filter_map(|m|if let Member::Constructor(c)=m{c.rust_name.clone()}else{None}).collect::<HashSet<_>>();
    let mut selected=0;
    for m in &ty.members{if let Member::Constructor(c)=m{crate::semantic_analysis::walk_block_stmts(c.body.as_ref().unwrap(),&mut|stmt|if let Stmt::ConstructorInvocation{resolved:Some(call),..}=stmt{
        selected+=1;assert_eq!(call.rust_name,"new_thing_int");assert!(names.contains(&call.rust_name));assert!(call.invocation_is_consistent());
    });}}
    assert_eq!(selected,1);
}
#[test]
fn declared_member_abi_rejects_foreign_changed_and_duplicated_current_views(){
    let(symbols,program)=prepared(COPY);let ty=program.types.iter().find(|t|t.name=="Thing").unwrap();
    let naming=symbols.abi_naming.for_program(&program);assert!(naming.params_for_type(ty).iter().any(Option::is_some));
    let mut duplicate=program.clone();duplicate.types.push(ty.clone());let naming=symbols.abi_naming.for_program(&duplicate);
    assert!(naming.params_for_type(ty).iter().all(Option::is_none),"duplicate physical owners do not acquire two naming leases");
    let mut foreign=ty.clone();foreign.source_names.as_mut().unwrap().canonical="q.Thing".into();
    assert!(symbols.abi_naming.params_for_type(&foreign).iter().all(Option::is_none));
    let mut changed=ty.clone();let(index,ctor)=changed.members.iter_mut().enumerate().find_map(|(i,m)|if let Member::Constructor(c)=m{(c.params.len()==2).then_some((i,c))}else{None}).unwrap();
    ctor.params[0].is_varargs=true;
    assert!(symbols.abi_naming.params_for_type(&changed)[index].is_none());
    let mut copied=ty.clone();let constructor=copied.members.iter().find(|m|matches!(m,Member::Constructor(c)if c.params.len()==2)).unwrap().clone();copied.members.push(constructor);
    let count=symbols.abi_naming.params_for_type(&copied).into_iter().filter(Option::is_some).count();
    assert!(count<copied.members.iter().filter(|m|matches!(m,Member::Method(_)|Member::Constructor(_))).count());
}
#[test]
fn declared_member_abi_does_not_downgrade_mismatched_prepared_input(){
    let(symbols,_)=prepared(COPY);let source=crate::parser::parse_java_source("package p;class Other{Other(Other value){}}").program;
    let auth=source_abi::InputMembers::capture(&source,symbols.prepared_original_types.as_deref());
    let naming=source_abi::Naming::from_views(auth,&source,&source);
    assert!(naming.params_for_type(&source.types[0]).iter().all(Option::is_none));
}
#[test]
fn declared_member_abi_packaged_enum_alias_constructor_uses_its_declared_symbol(){
    let(symbols,program)=prepared("package p;enum Norm{A(1),ALIAS(A);final int state;Norm(int state){this.state=state;}Norm(Norm alias){state=alias.state;}}");
    let constructors=symbols.symbols.constructors_for("Norm");
    let target=constructors.iter().find(|c|matches!(&c.params[0].ty,JavaType::Named{..})).unwrap();
    assert_eq!(target.rust_name,"new_norm");assert!(matches!(&target.params[0].ty,JavaType::Named{name,..}if name=="p.Norm"));
    let owner=program.types.iter().find(|t|t.name=="Norm").unwrap();
    assert!(owner.members.iter().any(|m|matches!(m,Member::Constructor(c)if c.rust_name.as_deref()==Some("new_norm"))));
}
#[test]
fn declared_member_abi_inherited_interface_overloads_retain_parent_slot(){
    let(symbols,program)=prepared("package p;class Value{} interface Root<T>{default T f(T x){return x;}} interface Child extends Root<Value>{default int f(int x){return x;}} class Impl implements Child{} class Use{Value go(Impl i,Value x){return i.f(x);}int goInt(Impl i){return i.f(1);}}");
    let child=program.types.iter().find(|t|t.name=="Child").unwrap();
    let method=child.members.iter().find_map(|m|if let Member::Method(m)=m{(m.name=="f").then_some(m)}else{None}).unwrap();
    let selected=symbols.symbols.methods_for_hierarchy("Child").into_iter().find(|m|m.declaring_type=="Child"&&m.java_name=="f").unwrap();
    assert_eq!(method.rust_name.as_deref(),Some(selected.rust_name.as_str()));
    let mut count=0;crate::semantic_analysis::walk_program_exprs(&program,&mut|e|if let Expr::Call{resolved:Some(call),..}=e{
        if call.invocation.as_ref().is_some_and(|r|r.declaration.java_name=="f"){assert!(call.invocation_is_consistent());count+=1;}
    });assert_eq!(count,2);
}
#[test]
fn prepared_source_parent_presence_rejects_unproved_wrapper(){
    let(symbols,mut program)=prepared("package p;class Item{} class Peer{}");
    assert!(symbols.current_prepared_source_aliases_diagnostic(&program).is_ok());
    let index=program.types.iter().position(|t|t.name=="Item").unwrap();let item=program.types.remove(index);
    let mut wrapper=crate::parser::parse_java_source("class Wrapper{}").program.types.remove(0);
    wrapper.source_names=None;wrapper.members.push(Member::Type(item));program.types.push(wrapper);
    assert!(matches!(symbols.current_prepared_source_aliases_diagnostic(&program),Err(CurrentPreparedSourceAliasRejection::ChangedDeclarationParent{owner})if owner=="Item"));
}

#[test]
fn declared_member_abi_specialized_default_keeps_original_collision_recipe(){
    let(_,program)=prepared("package p;class Value{} interface Root<T>{default T f(T x){return x;}} interface Child extends Root<Value>{default int f(){return 0;}} class Impl implements Child{} class Use{Value go(Child c,Value x){return c.f(x);}int n(Child c){return c.f();}}");
    let child=program.types.iter().find(|t|t.name=="Child").unwrap();
    let direct=child.members.iter().find_map(|m|if let Member::Method(m)=m{(m.name=="f"&&m.params.is_empty()).then_some(m)}else{None}).unwrap();
    let inherited=crate::inherited_members::inherited_instance_method_refs_for_type(child,&program);
    let parent=inherited.iter().find(|m|m.declaring_type()=="Root"&&m.method().name=="f").unwrap();
    assert_ne!(direct.rust_name.as_deref(),Some(parent.rust_name()),"the zero-arg child and reference-arg parent have distinct emitted slots");
    let specialized=crate::inherited_members::specialized_inherited_method_for_type(&program,child,parent);
    assert!(matches!(&specialized.params[0].ty,JavaType::Named{name,..}if name=="Value"||name=="p.Value"));
    assert_eq!(specialized.original_type_context,parent.method().original_type_context,"specialization retains parent declaration provenance");
    assert_eq!(specialized.span,parent.method().span);
    assert!(specialized.body.is_some());
    assert!(!parent.rust_name().contains("p_value"),"inherited collision recipe is chosen from original declaration, not rederived from specialized canonical args");
}

#[test]
fn declared_member_abi_qualified_override_uses_one_physical_source_owner(){
    let(symbols,program)=prepared("package p;class Value{} class Base{Value f(Value x){return x;}int f(int x){return x;}}class Child extends Base{@Override Value f(p.Value x){return x;}}");
    let expected=symbols.symbols.methods_for_hierarchy("Base").into_iter().find(|m|m.java_name=="f"&&matches!(&m.params[0].ty,JavaType::Named{..})).unwrap().rust_name;
    let child=program.types.iter().find(|t|t.name=="Child").unwrap();
    let actual=child.members.iter().find_map(|m|if let Member::Method(m)=m{(m.name=="f").then_some(m)}else{None}).unwrap();
    assert_eq!(actual.rust_name.as_deref(),Some(expected.as_str()));
    assert!(matches!(&actual.params[0].ty,JavaType::Named{name,..}if name=="p.Value"),"canonical qualified Java declaration stays intact");
}

#[test]
fn declared_member_abi_opposite_override_qualification_keeps_same_slot(){
    let(symbols,program)=prepared("package p;class Value{} class Base{Value f(p.Value x){return x;}int f(int x){return x;}}class Child extends Base{@Override Value f(Value x){return x;}}");
    let expected=symbols.symbols.methods_for_hierarchy("Base").into_iter().find(|m|m.java_name=="f"&&matches!(&m.params[0].ty,JavaType::Named{..})).unwrap().rust_name;
    let child=program.types.iter().find(|t|t.name=="Child").unwrap();
    let actual=child.members.iter().find_map(|m|if let Member::Method(m)=m{(m.name=="f").then_some(m)}else{None}).unwrap();
    assert_eq!(actual.rust_name.as_deref(),Some(expected.as_str()));
}
#[test]
fn declared_member_abi_distinct_packaged_source_owners_never_collapse(){
    let sources=["package a;public class Other{}","package b;public class Other{}","package client;class Host{void f(a.Other x){}void f(b.Other x){}}"];
    let mut units=sources.iter().map(|s|crate::parser::parse_java_source(s).program).collect::<Vec<_>>();
    let mut context=units.remove(0);for p in units{crate::merge_program_context(&mut context,p)}
    let symbols=source_symbols_from_program(&context);
    let methods=symbols.symbols.methods_for_hierarchy("client.Host").into_iter().filter(|m|m.java_name=="f").collect::<Vec<_>>();
    assert_eq!(methods.len(),2);assert_ne!(methods[0].rust_name,methods[1].rust_name);assert_ne!(methods[0].params[0].ty,methods[1].params[0].ty);
    let primary=crate::parser::parse_java_source(sources[2]);
    let output=resolve_program_with_source_symbols_and_facts(&primary.program,primary.diagnostics,&symbols,&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    for m in &output.program.types[0].members{if let Member::Method(m)=m{
        let corresponding=methods.iter().find(|s|s.params[0].ty==m.params[0].ty).unwrap();assert_eq!(m.rust_name.as_deref(),Some(corresponding.rust_name.as_str()));
    }}
}
#[test]
fn declared_member_abi_never_projects_declared_binder_to_source_class(){
    let(symbols,program)=prepared("package p;class T{}class Host{<T>T f(T x){return x;}int f(int x){return x;}}");
    let symbol=symbols.symbols.methods_for_hierarchy("Host").into_iter().find(|m|m.java_name=="f"&&!m.method_type_params.is_empty()).unwrap();
    assert!(matches!(&symbol.params[0].ty,JavaType::Named{name,args}if args.is_empty()&&name==&symbol.method_type_params[0]));
    let owner=program.types.iter().find(|t|t.name=="Host").unwrap();
    let declared=owner.members.iter().find_map(|m|if let Member::Method(m)=m{(!m.type_params.is_empty()).then_some(m)}else{None}).unwrap();
    assert_eq!(declared.rust_name.as_deref(),Some(symbol.rust_name.as_str()));
}

#[test]
fn declared_member_abi_recomputes_stale_cache_only_under_owned_naming_lease(){
    let(symbols,program)=prepared(COPY);
    let mut owner=program.types.iter().find(|t|t.name=="Thing").unwrap().clone();
    let constructor=owner.members.iter_mut().find_map(|m|if let Member::Constructor(c)=m{(c.params.len()==2).then_some(c)}else{None}).unwrap();
    let canonical=constructor.params.clone();constructor.rust_name=Some("new_stale".into());
    let mut diagnostics=DiagnosticBag::new();let counts=ProgramMethodCounts::new();
    assign_type_rust_names_with_source_symbols(&mut owner,&mut diagnostics,&counts,&symbols.symbols,Some(&symbols.abi_naming));
    let constructor=owner.members.iter().find_map(|m|if let Member::Constructor(c)=m{(c.params.len()==2).then_some(c)}else{None}).unwrap();
    assert_eq!(constructor.rust_name.as_deref(),Some("new_thing_int"));assert_eq!(constructor.params,canonical,"canonical semantic signature restored");
    // The same helper without the original member naming lease retains the
    // old synthetic/context policy; this fix grants no raw-program receipt.
    let mut unproved=owner.clone();for m in &mut unproved.members{if let Member::Constructor(c)=m{if c.params.len()==2{c.rust_name=Some("new_context_recipe".into())}}}
    assign_type_rust_names_with_source_symbols(&mut unproved,&mut diagnostics,&counts,&symbols.symbols,None);
    assert!(unproved.members.iter().any(|m|matches!(m,Member::Constructor(c)if c.params.len()==2&&c.rust_name.as_deref()==Some("new_context_recipe"))));
}
