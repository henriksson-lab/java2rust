//! Selected Java declared throws belong to the SAM invocation domain, not the
//! surrounding caller and not the physical Rust Result wrapper.
use super::*;

fn prepared(source: &str) -> ResolvedProgram {
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program,source)]).expect("actual raw original TYPE census");
    crate::prepare_program_after_parse(&mut parsed.program,source);
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    binders.normalize(&mut parsed.program);
    normalize_native_optional_units(&mut [&mut parsed.program]);
    let owned=census.seal_prepared(&parsed.program,&[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
    resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,
        &symbols,&crate::stdlib::rust_stdlib_signature_facts())
}
fn selected_cells(program: &Program, method_name: &str) -> Vec<Option<crate::java_ir::ResolvedConstructor>> {
    let host=program.types.iter().find(|ty|ty.name=="Host").expect("real Host owner");
    let method=host.members.iter().find_map(|m|match m {
        Member::Method(m)if m.name==method_name=>Some(m),_=>None,
    }).unwrap();
    let mut calls=Vec::new();
    crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(),&mut |expr| {
        if let Expr::New{ty:JavaType::Named{name,..},resolved,..}=expr {
            if name=="Cell" {calls.push(resolved.clone());}
        }
    });calls
}
fn assert_refused(result: &ResolvedProgram, method: &str) {
    let calls=selected_cells(&result.program,method);assert_eq!(calls.len(),1,"{method}");
    assert!(calls[0].as_ref().is_none_or(|call|call.invocation.as_ref().is_none_or(|receipt|
        !receipt.structurally_valid()||!call.invocation_is_consistent())),
        "checked throw cannot be certified by the lambda's value result or caller throws: {:?}",calls[0]);
}
fn assert_certified(result: &ResolvedProgram, method: &str) {
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let calls=selected_cells(&result.program,method);assert_eq!(calls.len(),1);
    let call=calls[0].as_ref().expect("selected source Cell constructor");
    let receipt=call.invocation.as_deref().expect("source invocation proof");
    assert!(receipt.structurally_valid()&&call.invocation_is_consistent(),"{call:?}");
    assert!(receipt.validation_error.is_none()&&receipt.pending_poly_arguments.is_empty(),"{receipt:?}");
    assert_eq!(receipt.argument_targets.len(),1);
    assert!(matches!(&receipt.argument_targets[0],JavaType::Named{name,args}if name=="Sup"&&!args.is_empty()));
}

#[test]
fn checked_constructor_lambda_cannot_implement_nonthrowing_sam_explicit_or_diamond() {
    let result=prepared(r#"
      class Problem extends Exception {}
      interface Sup<X>{X get();}
      class Joiner{Joiner()throws Problem{}}
      class Cell<A>{Cell(Sup<A> s){}}
      class Host{
        Cell<Joiner> explicit()throws Problem{return new Cell<Joiner>(()->new Joiner());}
        Cell<?> diamond()throws Problem{return new Cell<>(()->new Joiner());}
      }
    "#);
    assert_refused(&result,"explicit");assert_refused(&result,"diamond");
}

#[test]
fn checked_constructor_lambda_is_permitted_by_actual_sam_declared_throws() {
    let result=prepared(r#"
      class Problem extends Exception {}
      interface Sup<X>{X get()throws Problem;}
      class Joiner{Joiner()throws Problem{}}
      class Cell<A>{Cell(Sup<A> s){}}
      class Host{Cell<?> good(){return new Cell<>(()->new Joiner());}}
    "#);
    assert_certified(&result,"good");
}

#[test]
fn unchecked_constructor_lambda_remains_valid_for_nonthrowing_sam() {
    let result=prepared(r#"
      interface Sup<X>{X get();}
      class Joiner{Joiner()throws RuntimeException{}}
      class Cell<A>{Cell(Sup<A> s){}}
      class Host{Cell<?> good(){return new Cell<>(()->new Joiner());}}
    "#);
    assert_certified(&result,"good");
}

#[test]
fn checked_constructor_lambda_rejects_unrelated_sam_exception_substitution() {
    let result=prepared(r#"
      class Problem extends Exception {} class Other extends Exception {}
      interface Sup<X,E extends Exception>{X get()throws E;}
      class Joiner{Joiner()throws Problem{}}
      class Cell<A,E extends Exception>{Cell(Sup<A,E> s){}}
      class Host{
        Cell<Joiner,Problem> good(){return new Cell<>(()->new Joiner());}
        Cell<Joiner,Other> bad(){return new Cell<>(()->new Joiner());}
      }
    "#);
    // The program intentionally also contains an invalid method, so inspect
    // each actual selected proof rather than demanding no global diagnostic.
    let good=selected_cells(&result.program,"good");assert_eq!(good.len(),1);
    let call=good[0].as_ref().expect("actual permitted generic SAM owner");
    let receipt=call.invocation.as_deref().unwrap();
    assert!(receipt.structurally_valid()&&call.invocation_is_consistent(),"{call:?}");
    assert!(receipt.pending_poly_arguments.is_empty());
    assert!(matches!(&receipt.argument_targets[0],JavaType::Named{name,args}
        if name=="Sup"&&args.len()==2&&args[1]==JavaType::Named{name:"Problem".into(),args:vec![]}));
    assert_refused(&result,"bad");
}

#[test]
fn checked_source_call_lambda_does_not_borrow_enclosing_method_throws_permission() {
    let result=prepared(r#"
      class Problem extends Exception {}
      interface Sup<X>{X get();}
      class Joiner{}
      class Factory{static Joiner create()throws Problem{return new Joiner();}}
      class Cell<A>{Cell(Sup<A> s){}}
      class Host{Cell<?> bad()throws Problem{return new Cell<>(()->Factory.create());}}
    "#);
    assert_refused(&result,"bad");
}


#[test]
fn lambda_multi_catch_rethrow_does_not_discard_other_checked_alternatives() {
    let result=prepared(r#"
      class Problem extends Exception {} class Other extends Exception {}
      interface Act {void run()throws Problem;}
      class Factory {static void fail()throws Problem,Other {}}
      class Cell<A>{Cell(Act task){}}
      class Host {Cell<Object> bad(){return new Cell<Object>(()->{
        try {Factory.fail();}catch(Problem|Other e){throw e;}
      });}}
    "#);
    assert_refused(&result,"bad");
}

#[test]
fn lambda_literal_null_throw_is_an_unchecked_jvm_exception() {
    let result=prepared(r#"
      interface Act {void run();}
      class Cell<A>{Cell(Act task){}}
      class Host {Cell<Object> good(){return new Cell<Object>(()->{throw null;});}}
    "#);
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let calls=selected_cells(&result.program,"good");assert_eq!(calls.len(),1);
    let call=calls[0].as_ref().unwrap();
    assert!(call.invocation_is_consistent()&&call.invocation.as_ref().unwrap().structurally_valid(),"{call:?}");
}

#[test]
fn lambda_single_catch_handles_source_declared_checked_exception() {
    let result=prepared(r#"
      class Problem extends Exception {}
      interface Act {void run();}
      class Factory {static void fail()throws Problem {}}
      class Cell<A>{Cell(Act task){}}
      class Host {Cell<Object> good(){return new Cell<Object>(()->{
        try {Factory.fail();}catch(Problem e){}
      });}}
    "#);
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let calls=selected_cells(&result.program,"good");assert_eq!(calls.len(),1);
    let call=calls[0].as_ref().unwrap();
    assert!(call.invocation_is_consistent()&&call.invocation.as_ref().unwrap().structurally_valid(),"{call:?}");
}
