//! Actual prepared-source constructor owner inference contracts. No native SAM
//! or native method-reference proof is used to stand in for owner inference.
use super::*;

const PREFIX: &str = r#"
interface Sup<X> { X get(); }
interface Fn<X,Y> { Y apply(X value); }
class Joiner { String text() { return "ok"; } }
"#;
const CELL: &str = "class Cell<A> { Cell(Sup<A> supplier, Fn<A,String> finish) {} }";

fn prepared(source: &str) -> ResolvedProgram {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program, source)],
    ).expect("actual raw original TYPE census");
    crate::prepare_program_after_parse(&mut parsed.program, source);
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    binders.normalize(&mut parsed.program);
    normalize_native_optional_units(&mut [&mut parsed.program]);
    let owned = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput)
        .expect("same actual prepared namespace");
    let symbols = source_symbols_from_prepared_original_types(&parsed.program, owned)
        .expect("actual current source symbols");
    resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &crate::stdlib::rust_stdlib_signature_facts(),
    )
}
fn method<'a>(program: &'a Program, name: &str) -> &'a MethodDecl {
    let owner = program.types.iter().find(|ty| ty.name == "Host").expect("real Host owner");
    owner.members.iter().find_map(|m| match m {
        Member::Method(m) if m.name == name => Some(m), _ => None,
    }).expect("actual Host method")
}
fn news(program: &Program, name: &str) -> Vec<(bool, Option<crate::java_ir::ResolvedConstructor>)> {
    let mut out = Vec::new();
    crate::semantic_analysis::walk_block_exprs(method(program, name).body.as_ref().unwrap(), &mut |expr| {
        if let Expr::New { ty: JavaType::Named { name, .. }, infer_type_arguments, resolved, .. } = expr {
            if name == "Cell" || name == "CollectorCell" {
                out.push((*infer_type_arguments, resolved.clone()));
            }
        }
    });
    out
}
fn named(name: &str) -> JavaType { JavaType::Named { name: name.into(), args: vec![] } }
fn owner_args(call: &crate::java_ir::ResolvedConstructor) -> &[JavaType] {
    let JavaType::Named { args, .. } = &call.constructed_type else { panic!("non-nominal constructor result: {call:?}"); };
    args
}
fn certified(call: &crate::java_ir::ResolvedConstructor) -> &crate::java_ir::SelectedInvocation {
    let receipt = call.invocation.as_deref().expect("selected source constructor receipt");
    assert!(receipt.validation_error.is_none(), "{receipt:?}");
    assert!(receipt.pending_poly_arguments.is_empty(), "poly completion cannot remain provisional: {receipt:?}");
    assert!(receipt.structurally_valid() && call.invocation_is_consistent(), "{call:?}");
    assert_eq!(receipt.declaration.declaring_type, call.declaring_type);
    assert_eq!(receipt.instantiated_params, call.params);
    assert_eq!(receipt.argument_targets.len(), 2, "both source SAM arguments are checked");
    receipt
}
fn owner_binding<'a>(receipt: &'a crate::java_ir::SelectedInvocation, index: usize) -> &'a JavaType {
    let key = &receipt.declaration.owner_type_params[index];
    &receipt.owner_substitutions.iter().find(|(name, _)| name == key)
        .unwrap_or_else(|| panic!("missing owner substitution for {key}: {receipt:?}")).1
}
fn assert_joiner_call(call: &crate::java_ir::ResolvedConstructor) {
    let receipt = certified(call);
    assert_eq!(owner_args(call), &[named("Joiner")], "fresh inferred owner is not its Object default");
    assert_eq!(owner_binding(receipt, 0), &named("Joiner"));
    assert!(matches!(&receipt.argument_targets[0], JavaType::Named { name, args }
        if name == "Sup" && args == &[named("Joiner")]), "{receipt:?}");
    assert!(matches!(&receipt.argument_targets[1], JavaType::Named { name, args }
        if name == "Fn" && args.first() == Some(&named("Joiner"))), "{receipt:?}");
}

#[test]
fn diamond_owner_sam_constraints_reach_return_variable_assignment_and_ternary_contexts() {
    let source = format!("{PREFIX}{CELL} class Host {{
        Cell<?> direct() {{ return new Cell<>(()->new Joiner(), a->a.text()); }}
        Cell<?> variable() {{ Cell<?> value=new Cell<>(()->new Joiner(), a->a.text()); return value; }}
        Cell<?> assignment() {{ Cell<?> value=null; value=new Cell<>(()->new Joiner(), a->a.text()); return value; }}
        Cell<?> conditional(boolean b) {{ return b ? new Cell<>(()->new Joiner(), a->a.text()) : new Cell<>(()->new Joiner(), a->a.text()); }}
    }}");
    let result = prepared(&source);
    assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
    for (name, count) in [("direct",1),("variable",1),("assignment",1),("conditional",2)] {
        let calls = news(&result.program, name); assert_eq!(calls.len(), count, "{name}");
        for (diamond, call) in calls { assert!(diamond); assert_joiner_call(call.as_ref().expect(name)); }
    }
}

#[test]
fn diamond_owner_projects_collector_wildcard_hierarchy_without_defaulting_accumulator() {
    let source = format!("{PREFIX}
      interface Like<T,A,R> {{}}
      class CollectorCell<T,A,R> implements Like<T,A,R> {{ CollectorCell(Sup<A> s, Fn<A,R> f) {{}} }}
      class Host {{ Like<Object,?,String> make() {{return new CollectorCell<>(()->new Joiner(), a->a.text());}} }}");
    let result=prepared(&source);assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let calls=news(&result.program,"make");assert_eq!(calls.len(),1);assert!(calls[0].0);
    let call=calls[0].1.as_ref().expect("actual selected CollectorCell constructor");let receipt=certified(call);
    let JavaType::Named{args:expected,..}=&method(&result.program,"make").return_type else {panic!("expected real Like target")};
    assert_eq!(owner_args(call).len(),3);
    assert_eq!(&owner_args(call)[0],&expected[0]);
    assert_eq!(&owner_args(call)[2],&expected[2]);
    assert_eq!(&owner_args(call)[1],&named("Joiner"));
    assert_eq!(owner_binding(receipt,1),&named("Joiner"));
    assert_eq!(owner_binding(receipt,0),&owner_args(call)[0]);
    assert_eq!(owner_binding(receipt,2),&owner_args(call)[2]);
    assert!(matches!(&receipt.argument_targets[0],JavaType::Named{name,args}if name=="Sup"&&args==&[named("Joiner")]));
    assert!(matches!(&receipt.argument_targets[1],JavaType::Named{name,args}if name=="Fn"&&args==&vec![named("Joiner"),owner_args(call)[2].clone()]));
}

#[test]
fn diamond_owner_can_instantiate_to_rigid_caller_binder_without_replacing_it() {
    let source=format!("{PREFIX}{CELL} class Host {{ <A> Cell<A> make(A x) {{return new Cell<>(()->x,a->\"ok\");}} }}");
    let result=prepared(&source);assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let caller=method(&result.program,"make");let rigid=&caller.params[0].ty;
    let calls=news(&result.program,"make");assert_eq!(calls.len(),1);let call=calls[0].1.as_ref().unwrap();
    let receipt=certified(call);assert_eq!(owner_args(call),&[rigid.clone()]);assert_eq!(owner_binding(receipt,0),rigid);
    assert!(matches!(&receipt.argument_targets[0],JavaType::Named{name,args}if name=="Sup"&&args==&[rigid.clone()]));
}

#[test]
fn diamond_owner_does_not_solve_rigid_caller_binder_from_unrelated_concrete_supplier() {
    let source=format!("{PREFIX}{CELL} class Host {{ <A> Cell<A> bad() {{return new Cell<>(()->new Joiner(),a->\"ok\");}} }}");
    let result=prepared(&source);let calls=news(&result.program,"bad");assert_eq!(calls.len(),1);
    assert!(calls[0].1.as_ref().is_none_or(|call|call.invocation.as_ref().is_none_or(|receipt|
        !receipt.structurally_valid() || !call.invocation_is_consistent())),
        "a rigid caller A cannot be replaced by Joiner: {:?}",calls[0]);
}

#[test]
fn explicit_owner_and_raw_constructor_syntax_are_not_diamond_owner_variables() {
    let source=format!("{PREFIX}{CELL} class Host {{
      Cell<Object> explicit() {{return new Cell<Object>(()->new Joiner(),a->\"ok\");}}
      Cell raw() {{return new Cell(()->new Joiner(),a->\"ok\");}}
    }}");
    let result=prepared(&source);
    let explicit=news(&result.program,"explicit");assert_eq!(explicit.len(),1);assert!(!explicit[0].0);
    let call=explicit[0].1.as_ref().expect("valid explicit owner constructor");let receipt=certified(call);
    let JavaType::Named{args:expected,..}=&method(&result.program,"explicit").return_type else {panic!("expected explicit target")};
    assert_eq!(owner_args(call),expected);assert_eq!(owner_binding(receipt,0),&expected[0]);
    let raw=news(&result.program,"raw");assert_eq!(raw.len(),1);assert!(!raw[0].0);
    // Raw erasure may remain explicitly unproved. It must never acquire a
    // diamond Joiner owner witness simply from this argument body's type.
    if let Some(call)=&raw[0].1 {assert_ne!(owner_args(call),&[named("Joiner")]);}
}

#[test]
fn diamond_owner_rejects_supplier_that_violates_declared_owner_bound() {
    let source=format!("{PREFIX} class Bound {{}} class Cell<A extends Bound> {{Cell(Sup<A> s,Fn<A,String> f){{}}}}
      class Host {{Cell<?> bad() {{return new Cell<>(()->new Joiner(),a->\"ok\");}}}}");
    let result=prepared(&source);let calls=news(&result.program,"bad");assert_eq!(calls.len(),1);
    assert!(calls[0].1.as_ref().is_none_or(|call|call.invocation.as_ref().is_none_or(|r|!r.structurally_valid()||!call.invocation_is_consistent())),"{:?}",calls[0]);
}

#[test]
fn constructor_binder_shadowing_owner_name_keeps_the_two_substitution_domains_separate() {
    let source=format!("{PREFIX} class Cell<A> {{ <A> Cell(Sup<A> s,Fn<A,String> f){{}} }}
      class Host {{Cell<String> make() {{return new Cell<>(()->new Joiner(),a->a.text());}}}}");
    let result=prepared(&source);assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let calls=news(&result.program,"make");assert_eq!(calls.len(),1);let call=calls[0].1.as_ref().unwrap();let receipt=certified(call);
    assert_eq!(receipt.declaration.owner_type_params.len(),1);assert_eq!(receipt.declaration.type_params.len(),1);
    let JavaType::Named{args:expected,..}=&method(&result.program,"make").return_type else {panic!("expected Cell<String> target")};
    assert_eq!(owner_args(call),expected,"class A follows Cell<String>, not ctor-local A");
    assert_eq!(owner_binding(receipt,0),&owner_args(call)[0]);
    assert!(matches!(&receipt.argument_targets[0],JavaType::Named{name,args}if name=="Sup"&&args==&[named("Joiner")]));
    let ctor_key=&receipt.declaration.type_params[0];assert!(receipt.substitutions.iter().any(|(key,value)|key==ctor_key&&value==&named("Joiner")),"{receipt:?}");
}


#[test]
fn diamond_owner_refutes_primitive_poly_overload_without_poisoning_functional_candidate() {
    let source=format!("{PREFIX} class Cell<A> {{ Cell(int value) {{}} Cell(Sup<A> supplier) {{}} }}
      class Host {{ Cell<?> make() {{return new Cell<>(()->new Joiner());}} }}");
    let result=prepared(&source);
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let calls=news(&result.program,"make");assert_eq!(calls.len(),1);
    let call=calls[0].1.as_ref().expect("actual functional constructor selected");
    let receipt=call.invocation.as_deref().unwrap();
    assert!(receipt.structurally_valid()&&call.invocation_is_consistent(),"{call:?}");
    assert!(receipt.pending_poly_arguments.is_empty());
    assert_eq!(owner_args(call),&[named("Joiner")]);
    assert!(matches!(&receipt.argument_targets[..],[JavaType::Named{name,args}] if name=="Sup"&&args==&[named("Joiner")]));
    assert!(matches!(&receipt.declaration.declared_params[..],[Param{ty:JavaType::Named{name,..},..}] if name=="Sup"),"{receipt:?}");
}

#[test]
fn diamond_owner_uses_explicit_lambda_parameter_as_invariant_input_constraint() {
    let source=format!("{PREFIX} class Cell<A> {{Cell(Fn<A,String> finish){{}}}}
      class Host {{ Cell<?> make() {{return new Cell<>((Joiner a)->a.text());}} }}");
    let result=prepared(&source);
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let calls=news(&result.program,"make");assert_eq!(calls.len(),1);
    let call=calls[0].1.as_ref().expect("explicit lambda parameter infers owner");
    let receipt=call.invocation.as_deref().unwrap();
    assert!(receipt.structurally_valid()&&call.invocation_is_consistent(),"{call:?}");
    assert_eq!(owner_args(call),&[named("Joiner")]);
    assert!(matches!(&receipt.argument_targets[..],[JavaType::Named{name,args}] if name=="Fn"&&args.first()==Some(&named("Joiner"))));
}

#[test]
fn explicit_lambda_parameter_cannot_narrow_context_fixed_diamond_owner() {
    let source=format!("{PREFIX} class Cell<A> {{Cell(Fn<A,String> finish){{}}}}
      class Host {{ Cell<Object> bad() {{return new Cell<>((Joiner a)->a.text());}} }}");
    let result=prepared(&source);let calls=news(&result.program,"bad");assert_eq!(calls.len(),1);
    assert!(calls[0].1.as_ref().is_none_or(|call|call.invocation.as_ref().is_none_or(|r|!r.structurally_valid()||!call.invocation_is_consistent())),"{:?}",calls[0]);
}
