//! Actual prepared invocations: candidate applicability, caller binders and
//! receiver-instantiated native schemas. No string-only codegen assertions.
use super::*;
use crate::java_ir::{InvocationLayout, InvocationPhase};
fn prepared(source:&str, facts:&FactSet)->ResolvedProgram {
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
    crate::prepare_program_after_parse(&mut parsed.program,source);
    crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);binders.normalize(&mut parsed.program);
    normalize_native_optional_units(&mut[&mut parsed.program]);
    let owned=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
    resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,facts)
}
fn calls(result:&ResolvedProgram,method:&str,called:&str)->Vec<ResolvedCall>{
    let owner=result.program.types.iter().find(|t|t.name=="P").unwrap();
    let body=owner.members.iter().find_map(|m|match m{Member::Method(m)if m.name==method=>m.body.as_ref(),_=>None}).unwrap();
    let mut out=vec![];crate::semantic_analysis::walk_block_exprs(body,&mut|e|if let Expr::Call{name,resolved,..}=e{if name==called{out.push(resolved.clone().unwrap_or_else(||panic!("unresolved {called}: {:?}",result.diagnostics)));}});out
}
fn certified(call:&ResolvedCall){let r=call.invocation.as_ref().unwrap();assert!(r.validation_error.is_none()&&r.pending_poly_arguments.is_empty());assert!(r.structurally_valid()&&call.invocation_is_consistent(),"{call:?}");}
#[test]
fn proved_non_sam_rival_does_not_block_real_supplier_overload(){
    let source="import java.util.function.Supplier; class P { String pick(String x,String d){return pick(x,()->d);} String pick(String x,Supplier<String>d){return d.get();} String run(){return pick(\"x\",()->\"y\");}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
    let cs=calls(&r,"run","pick");assert_eq!(cs.len(),1);certified(&cs[0]);assert!(matches!(&cs[0].arg_target_types[1],JavaType::Named{name,args}if name.ends_with("Supplier")&&args.len()==1));
}
#[test]
fn generic_supplier_and_default_rivals_keep_rigid_nested_caller_binder(){
    let source="interface Sup<X>{X get();}class P{<T>T pick(String x,Sup<T>d){return d.get();}<T>T pick(String x,T d){return d;}<T>T fromSupplier(String x,Sup<T>d){return pick(x,d);}<T>T fromLambda(String x){return pick(x,()->null);}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
    for method in ["fromSupplier","fromLambda"]{let cs=calls(&r,method,"pick");assert_eq!(cs.len(),1);certified(&cs[0]);assert!(matches!(&cs[0].arg_target_types[1],JavaType::Named{name,args}if name=="Sup"&&args.len()==1),"{:?}",cs[0]);let receipt=cs[0].invocation.as_ref().unwrap();assert!(receipt.substitutions.iter().any(|(_,t)|receipt.caller_type_param_bounds.iter().any(|(name,_)|matches!(t,JavaType::Named{name:n,args}if args.is_empty()&&n==name))));}
}
#[test]
fn functional_expected_result_targets_a_generic_poly_argument_after_selection(){
    let source="interface Sup<X>{X get();}class P{static<T>T identity(T value){return value;}Sup<String> make(){return identity(()->\"ok\");}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);let cs=calls(&r,"make","identity");assert_eq!(cs.len(),1);certified(&cs[0]);assert!(matches!(&cs[0].return_type,JavaType::Named{name,args}if name=="Sup"&&args.len()==1));
}
#[test]
fn unrelated_functional_competitors_remain_ambiguous(){
    let source="interface F{String get();}interface G{String get();}class P{String pick(F f){return f.get();}String pick(G g){return g.get();}String run(){return pick(()->\"x\");}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(r.diagnostics.has_errors(),"unrelated SAMs cannot be chosen by order");
}
#[test]
fn canonical_native_string_nested_results_remain_known(){
    let source="class P{void take(java.lang.String x){}java.lang.String strip(java.lang.String x){return x;}void run(java.lang.String token){take(strip(token.substring(1)));}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);for name in ["take","strip"]{for c in calls(&r,"run",name){certified(&c);assert!(!c.arg_target_types.iter().any(|t|matches!(t,JavaType::Unknown(_))));}}
}
#[test]
fn builtin_iterator_read_uses_actual_owner_argument(){
    let source="import java.util.*;class Item{}class P{void take(Item x){}void run(List<Item> values){Iterator<Item> it=values.iterator();take(it.next());}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);let cs=calls(&r,"run","take");assert_eq!(cs.len(),1);certified(&cs[0]);assert!(matches!(&cs[0].invocation.as_ref().unwrap().argument_coercions[0].actual,JavaType::Named{name,args}if name=="Item"&&args.is_empty()));
}

#[test]
fn destination_cannot_reselect_a_less_specific_return_overload(){
    let prefix="interface F<X,Y>{Y apply(X x);}interface U<X>extends F<X,X>{}class P{";
    for (overload,run,valid) in [
        ("String pick(F<String,String> f){return \"less\";}Integer pick(U<String> f){return null;}","String run(){return pick(x->x);}",false),
        ("String pick(F<String,String> f){return \"less\";}Integer pick(U<String> f){return null;}","Integer run(){return pick(x->x);}",true),
        ("String pick(F<String,String> f){return \"less\";}<T extends Number>T pick(U<String> f){return null;}","String run(){return pick(x->x);}",false),
    ]{
        let r=prepared(&format!("{prefix}{overload}{run}}}"),&crate::stdlib::rust_stdlib_signature_facts());
        assert_eq!(!r.diagnostics.has_errors(),valid,"{:?}",r.diagnostics);
        if valid{for c in calls(&r,"run","pick"){certified(&c);assert!(matches!(&c.arg_target_types[0],JavaType::Named{name,..}if name=="U"));}}
    }
}
#[test]
fn widened_generic_result_does_not_impose_unequal_owner_equality(){
    let source="class Box<T>{}class P{static<T>Box<T> box(T x){return new Box<T>();}Object run(){return box(\"ok\");}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);for c in calls(&r,"run","box"){certified(&c);assert!(matches!(&c.return_type,JavaType::Named{name,args}if name=="Box"&&args.len()==1));}
}
#[test]
fn unsupported_native_sam_competitor_is_not_mistaken_for_nonfunctional(){
    let source="class P{String pick(java.util.function.Supplier<String> s){return s.get();}String pick(java.util.concurrent.Callable<String> c)throws Exception{return c.call();}String run()throws Exception{return pick(()->\"x\");}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(r.diagnostics.has_errors(),"real unrelated SAM competitor must not be discarded");
}
#[test]
fn explicit_generic_api_effects_keep_authority_over_builtin_schema(){
    let parsed=crate::parser::parse_java_source("class P{}");let symbols=source_symbols_from_program(&parsed.program);
    let receiver=JavaType::Named{name:"Iterator".into(),args:vec![JavaType::Primitive(PrimitiveType::Int)]};
    for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack]{
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        let mut selected=facts.external_api_effect_facts.iter().find(|e|e.receiver_type.as_deref()==Some("Iterator")&&e.method_name=="next"&&e.arg_count==Some(0)).unwrap().clone();
        selected.provenance=provenance;selected.return_type=Some(JavaType::String);facts.external_api_effect_facts.push(selected);
        assert_eq!(external_fact_method_return_type_for_call(Some(&receiver),"next",&[],&ResolverExternalFacts::new(&facts),&symbols.symbols),Some(JavaType::String));
    }
}
#[test]
fn string_and_iterator_custom_backends_do_not_gain_builtin_schemas(){
    let parsed=crate::parser::parse_java_source("class P{}");let symbols=source_symbols_from_program(&parsed.program);
    let string=JavaType::Named{name:"java.lang.String".into(),args:vec![]};
    let iterator=JavaType::Named{name:"Iterator".into(),args:vec![JavaType::Primitive(PrimitiveType::Int)]};
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.lang.String".into(),rust_type_name:"CustomString".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
    assert!(matches!(external_fact_method_return_type_for_call(Some(&string),"substring",&[JavaType::Primitive(PrimitiveType::Int)],&ResolverExternalFacts::new(&facts),&symbols.symbols),Some(JavaType::Unknown(_))));
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"Iterator".into(),rust_type_name:"CustomIterator".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
    assert_ne!(external_fact_method_return_type_for_call(Some(&iterator),"next",&[],&ResolverExternalFacts::new(&facts),&symbols.symbols),Some(JavaType::Primitive(PrimitiveType::Int)));
}
#[test]
fn void_sam_statement_expression_is_not_a_result_inference_equation(){
    let source="interface Action{void run();}class P{int value(){return 1;}void accept(Action a){}void run(){accept(()->value());}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);for c in calls(&r,"run","accept"){certified(&c);}
}
#[test]
fn fully_qualified_string_rival_is_a_proved_class_not_an_unknown_sam(){
    let source="import java.util.function.Supplier;class P{java.lang.String pick(java.lang.String d){return d;}java.lang.String pick(Supplier<java.lang.String>d){return d.get();}java.lang.String run(){return pick(()->\"x\");}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);for c in calls(&r,"run","pick"){certified(&c);assert!(matches!(&c.arg_target_types[0],JavaType::Named{name,..}if name.ends_with("Supplier")));}
}
#[test]
fn source_string_and_iterator_keep_their_own_result_schemas(){
    let source="package p;class String{int substring(int n){return n;}}class Iterator<T>{String next(){return new String();}}class P{void take(int n){}int run(String x){take(x.substring(1));return x.substring(2);}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);for c in calls(&r,"run","substring"){certified(&c);assert_eq!(c.return_type,JavaType::Primitive(PrimitiveType::Int));assert!(c.declaring_type.ends_with("String"));}
}
#[test]
fn fixed_native_primitive_and_void_sams_use_full_poly_validation(){
    let source="class P{void take(java.util.function.Consumer<String> c){}int step(java.util.function.IntUnaryOperator f){return f.applyAsInt(1);}void run(){take(x->x.length());step(x->x+1);}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);for name in ["take","step"]{for c in calls(&r,"run",name){certified(&c);}}
}
#[test]
fn direct_result_destination_is_an_upper_bound_not_an_argument_equality(){
    let source="interface Sup<X>{X get();}class P{<T>T pick(Sup<T>s){return s.get();}Object objectResult(Sup<String>s){return pick(s);}CharSequence sequenceResult(Sup<String>s){return pick(s);}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);for name in ["objectResult","sequenceResult"]{for c in calls(&r,name,"pick"){certified(&c);assert!(matches!(c.return_type,JavaType::String)|matches!(&c.return_type,JavaType::Named{name,args}if name=="java.lang.String"&&args.is_empty()),"{c:?}");}}
}

fn inferred_external(receiver:JavaType,method:&str,args:Vec<Expr>,facts:&FactSet)->JavaType {
    let parsed=crate::parser::parse_java_source("class P{}");let source=source_symbols_from_program(&parsed.program);
    let mut env=TypeEnv::new();env.insert_local("receiver",receiver);
    let expr=Expr::Call{ origin: Default::default(),receiver:Some(Box::new(Expr::Var("receiver".into(), Default::default()))),name:method.into(),type_args:vec![],args,resolved:None};
    infer_resolver_expr_type_with_facts(&expr,"P",&source.symbols,&env,&ResolverExternalFacts::new(facts))
}
#[test]
fn selected_pack_and_constructor_schemas_cannot_resurrect_via_legacy_fallback(){
    use crate::facts::{ExternalLibraryPackFact,ExternalLibraryMode,ExternalApiCoverage,ExternalStringAbi,ExternalCrateConstructorMappingFact};
    let base=crate::stdlib::rust_stdlib_signature_facts();
    for (owner,method,args,types)in [
        ("java.lang.String","substring",vec![Expr::Literal(crate::java_ir::Literal::Int(1))],vec![JavaType::String,JavaType::Named{name:"java.lang.String".into(),args:vec![]}]),
        ("java.util.Iterator","next",vec![],vec![JavaType::Named{name:"java.util.Iterator".into(),args:vec![JavaType::String]},JavaType::Named{name:"Iterator".into(),args:vec![JavaType::String]}]),
    ] {
        for constructor in [false,true] {
            let mut facts=base.clone();
            if constructor {
                facts.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact{pack_name:None,type_name:owner.into(),arg_count:1,rust_type_name:Some("MappedBackend".into()),rust_name:"create".into(),provenance:FactProvenance::UserOverride});
                assert_eq!(facts.external_crate_rust_type_name_for(owner),Some("MappedBackend"));
            } else {
                facts.external_library_packs.push(ExternalLibraryPackFact{pack_name:"mapped-schema".into(),package_prefix:owner.rsplit_once('.').unwrap().0.into(),mode:ExternalLibraryMode::RustCrateMapping,coverage:ExternalApiCoverage::Mapped,rust_target:Some("mapped_backend".into()),string_abi:ExternalStringAbi::Utf16,provenance:FactProvenance::UserOverride});
                assert!(facts.external_rust_crate_mapping_pack_for_type(owner).is_some());
            }
            for ty in &types {
                for receiver in [ty.clone(),JavaType::Nullable(Box::new(ty.clone()))] {
                    assert!(!matches!(inferred_external(receiver.clone(),method,args.clone(),&base),JavaType::Unknown(_)),"default backend control {receiver:?}");
                    assert!(matches!(inferred_external(receiver.clone(),method,args.clone(),&facts),JavaType::Unknown(_)),"selected backend must remain terminal Pending: {receiver:?}");
                }
            }
        }
    }
}
#[test]
fn typed_effect_selection_uses_actual_arguments_for_intrinsic_and_qualified_string(){
    use crate::facts::{ExternalApiEffectFact,ExternalApiRole,TypePattern,ReceiverMutabilityFact};
    let expected=JavaType::Named{name:"java.lang.String".into(),args:vec![]};
    let types=[JavaType::String,expected.clone()];
    for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
        let provider=|pattern,result|ExternalApiEffectFact{method_name:"substring".into(),receiver_type:Some("java.lang.String".into()),arg_count:Some(1),parameter_patterns:Some(vec![pattern]),role:ExternalApiRole::Getter,receiver_mutability:ReceiverMutabilityFact::ReadOnly,return_type:result,return_nullability:NullabilityState::MaybeNull,thrown:vec![],provenance};
        let unrelated=provider(TypePattern::exact("boolean"),Some(JavaType::Void));
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.external_api_effect_facts.push(unrelated.clone());
        let arg=vec![Expr::Literal(crate::java_ir::Literal::Int(1))];
        for ty in &types {for receiver in [ty.clone(),JavaType::Nullable(Box::new(ty.clone()))] {
            assert_eq!(inferred_external(receiver,"substring",arg.clone(),&facts),JavaType::String,"unrelated typed provider cannot veto the default schema");
        }}
        facts.external_api_effect_facts.push(provider(TypePattern::exact("int"),Some(expected.clone())));
        facts.external_api_effect_facts.push(unrelated);
        for ty in &types {for receiver in [ty.clone(),JavaType::Nullable(Box::new(ty.clone()))] {
            assert_eq!(inferred_external(receiver,"substring",arg.clone(),&facts),expected,"actual typed provider remains selected before native recipe");
        }}
        let mut unknown=crate::stdlib::rust_stdlib_signature_facts();
        unknown.external_api_effect_facts.push(provider(TypePattern::exact("int"),None));
        for ty in &types {for receiver in [ty.clone(),JavaType::Nullable(Box::new(ty.clone()))] {
            assert!(matches!(inferred_external(receiver,"substring",arg.clone(),&unknown),JavaType::Unknown(_)),"explicit unknown result must not fall through to native metadata");
        }}
    }
}
#[test]
fn proved_builtin_schemas_outrank_selected_weak_fallback_metadata(){
    use crate::facts::{ExternalApiEffectFact,ExternalApiRole,TypePattern,ReceiverMutabilityFact};
    for (owner,method,patterns,args,types)in [
        ("java.lang.String","substring",vec![TypePattern::exact("int")],vec![Expr::Literal(crate::java_ir::Literal::Int(1))],vec![JavaType::String,JavaType::Named{name:"java.lang.String".into(),args:vec![]}]),
        ("java.util.Iterator","next",vec![],vec![],vec![JavaType::Named{name:"java.util.Iterator".into(),args:vec![JavaType::String]}]),
    ]{
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        facts.external_api_effect_facts.push(ExternalApiEffectFact{method_name:method.into(),receiver_type:Some(owner.into()),arg_count:Some(args.len()),parameter_patterns:Some(patterns),role:ExternalApiRole::Unknown,receiver_mutability:ReceiverMutabilityFact::Unknown,return_type:Some(JavaType::Unknown("weak-analysis".into())),return_nullability:NullabilityState::Unknown,thrown:vec![],provenance:FactProvenance::ConservativeFallback});
        let arg_types=args.iter().map(|_|JavaType::Primitive(PrimitiveType::Int)).collect::<Vec<_>>();
        assert_eq!(facts.external_api_effect_for_call(Some(owner),method,&arg_types).unwrap().provenance,FactProvenance::ConservativeFallback,"test actually selects the weak indexed row before the authoritative builtin schema");
        for ty in types{for receiver in [ty.clone(),JavaType::Nullable(Box::new(ty))]{assert_eq!(inferred_external(receiver,method,args.clone(),&facts),JavaType::String);}}
    }
}
#[test]
fn shared_value_and_stored_supplier_prove_declaration_specificity_without_a_value_lub(){
    let source="import java.util.function.Supplier;class Item{}class P{static<T>T get(boolean p,T value,T fallback){return p?value:fallback;}static<T>T get(boolean p,T value,Supplier<T>fallback){return p?value:fallback.get();}Item run(Item value,Supplier<Item>fallback){return get(false,value,fallback);}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);let cs=calls(&r,"run","get");assert_eq!(cs.len(),1);let c=&cs[0];certified(c);
    assert!(matches!(&c.arg_target_types[2],JavaType::Named{name,args}if name.ends_with("Supplier")&&args==&vec![JavaType::Named{name:"Item".into(),args:vec![]}]));
    assert_eq!(c.return_type,JavaType::Named{name:"Item".into(),args:vec![]},"the selected actual invocation keeps Item; Object was a specificity witness only");
    assert!(c.invocation.as_ref().unwrap().substitutions.iter().any(|(_,ty)|ty==&c.return_type));
}
#[test]
fn invocation_bounds_are_not_replaced_by_specificity_witnesses(){
    let source="import java.util.function.Supplier;class Bound{}class Item{}class P{static<T extends Bound>T get(T value,Supplier<T>fallback){return value;}Item run(Item value,Supplier<Item>fallback){return get(value,fallback);}}";
    let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(r.diagnostics.has_errors(),"an unrelated Item cannot satisfy the actual invocation bound");
}

fn native_leaf(ty:&JavaType,leaf:&str)->bool {
    match ty {JavaType::String=>leaf=="String",JavaType::Named{name,args}=>args.is_empty()&&(name==leaf||name==&format!("java.lang.{leaf}")),_=>false}
}
fn array_component(ty:&JavaType)->&JavaType {if let JavaType::Array(t)=ty{t}else{panic!("array result: {ty:?}")}}

#[test]
fn selected_result_uppers_preserve_declared_bounds_and_argument_witnesses(){
    let r=prepared("class P{static<T extends Number>T empty(){return null;}static<T extends Number>T[] bounded(T...xs){return xs;}static<T>T[] pack(T...xs){return xs;}Object direct(){return empty();}Object[] widerBound(){return bounded();}CharSequence[] widerArgument(){return pack(\"x\");}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
    for (method,callee,leaf,array)in[("direct","empty","Number",false),("widerBound","bounded","Number",true),("widerArgument","pack","String",true)]{
        let cs=calls(&r,method,callee);assert_eq!(cs.len(),1);let c=&cs[0];certified(c);
        assert!(native_leaf(if array{array_component(&c.return_type)}else{&c.return_type},leaf),"{c:?}");
        let receipt=c.invocation.as_ref().unwrap();assert!(receipt.substitutions.iter().any(|(_,ty)|native_leaf(ty,leaf)));
    }
}
#[test]
fn selected_result_array_constraints_keep_zero_tail_receipt_and_nested_components(){
    let r=prepared("class P{static<T>T[] pack(T...xs){return xs;}static<T>T[][] nested(T[]...xs){return xs;}String[] empty(){return pack();}String[][] nestedEmpty(){return nested();}int[][] primitiveRows(){return pack();}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
    for (method,callee)in[("empty","pack"),("nestedEmpty","nested"),("primitiveRows","pack")]{
        let cs=calls(&r,method,callee);assert_eq!(cs.len(),1);let c=&cs[0];certified(c);let receipt=c.invocation.as_ref().unwrap();
        assert_eq!(receipt.phase,InvocationPhase::VariableArity);assert!(receipt.argument_targets.is_empty()&&receipt.argument_coercions.is_empty());
        assert_eq!(receipt.instantiated_params.len(),1);assert_eq!(receipt.instantiated_params[0].ty,c.return_type);
        let InvocationLayout::ExpandedVarargs{fixed_count,component_type,erased_component_type}=&receipt.layout else{panic!("real zero-tail packing")};
        assert_eq!(*fixed_count,0);assert_eq!(component_type,array_component(&c.return_type));assert_eq!(component_type,erased_component_type);
        if method=="empty"{assert!(native_leaf(component_type,"String"));}
        if method=="nestedEmpty"{assert!(native_leaf(array_component(component_type),"String"));}
        if method=="primitiveRows"{assert_eq!(array_component(component_type),&JavaType::Primitive(PrimitiveType::Int));}
    }
}
#[test]
fn selected_result_null_varargs_keep_fixed_and_expanded_phase(){
    let r=prepared("class P{static<T>T[] pack(T...xs){return xs;}String[] nullArray(){return pack(null);}String[] castArray(){return pack((String[])null);}String[] oneNull(){return pack((String)null);}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
    for method in["nullArray","castArray","oneNull"]{
        let cs=calls(&r,method,"pack");assert_eq!(cs.len(),1);let c=&cs[0];certified(c);let receipt=c.invocation.as_ref().unwrap();assert_eq!(receipt.argument_targets.len(),1);
        assert!(native_leaf(array_component(&c.return_type),"String"));
        if method=="oneNull"{assert_eq!(receipt.phase,InvocationPhase::VariableArity);assert!(matches!(receipt.layout,InvocationLayout::ExpandedVarargs{fixed_count:0,..}));assert!(native_leaf(&receipt.argument_targets[0],"String"));}
        else{assert_eq!(receipt.phase,InvocationPhase::StrictFixed);assert_eq!(receipt.layout,InvocationLayout::Fixed);assert!(matches!(receipt.argument_targets[0],JavaType::Array(_)));}
    }
}
#[test]
fn selected_result_uppers_preserve_rigid_caller_and_erased_bound(){
    let r=prepared("class P{static<T>T[] pack(T...xs){return xs;}<A extends Number>A[] relay(){return pack();}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);let cs=calls(&r,"relay","pack");assert_eq!(cs.len(),1);let c=&cs[0];certified(c);let receipt=c.invocation.as_ref().unwrap();
    let component=array_component(&c.return_type);assert!(receipt.caller_type_param_bounds.iter().any(|(name,bound)|matches!(component,JavaType::Named{name:n,args}if n==name&&args.is_empty())&&native_leaf(bound,"Number")),"{c:?}");
    let InvocationLayout::ExpandedVarargs{component_type,erased_component_type,..}=&receipt.layout else{panic!("expanded")};assert_eq!(component_type,component);assert!(native_leaf(erased_component_type,"Number"));
}
#[test]
fn selected_result_uppers_reject_incompatible_or_primitive_array_components(){
    for source in[
        "class P{static<T>T[] pack(T...xs){return xs;}String[] bad(){return pack((Object)\"x\");}}",
        "class P{static<T extends Number>T[] pack(T...xs){return xs;}String[] bad(){return pack();}}",
        "class P{static<T>T[] pack(T...xs){return xs;}int[] bad(){return pack();}}",
    ]{let r=prepared(source,&crate::stdlib::rust_stdlib_signature_facts());assert!(r.diagnostics.has_errors(),"destination cannot override argument/bound/reference component: {source}");}
}
#[test]
fn selected_result_invariant_generic_arguments_do_not_become_covariant(){
    let r=prepared("class Box<T>{}class P{static<T>Box<T> box(T value){return null;}Box<String> good(){return box(null);}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);let cs=calls(&r,"good","box");assert_eq!(cs.len(),1);certified(&cs[0]);assert!(matches!(&cs[0].return_type,JavaType::Named{name,args}if name=="Box"&&args.len()==1&&native_leaf(&args[0],"String")));
    let r=prepared("class Box<T>{}class P{static<T>Box<T> box(T value){return null;}Box<Object> bad(){return P.<String>box(\"x\");}}",&crate::stdlib::rust_stdlib_signature_facts());assert!(r.diagnostics.has_errors(),"invariant explicit witness cannot widen");
}
#[test]
fn selected_result_direct_primitive_assignment_boxes_only_the_binder_upper(){
    let r=prepared("class P{static<T>T empty(){return null;}int value(){return empty();}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);let cs=calls(&r,"value","empty");assert_eq!(cs.len(),1);certified(&cs[0]);assert!(native_leaf(&cs[0].return_type,"Integer"));
}

#[test]
fn selected_result_primitive_assignment_preserves_unboxing_widening_and_bounds(){
    let r=prepared("class P{static<T>T id(T x){return x;}static<T extends Integer>T bounded(){return null;}static<T extends Number>T number(){return null;}long widen(){return id(1);}double wideDouble(){return id(1);}double boundedDouble(){return bounded();}double numberDouble(){return number();}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
    for (method,callee,leaf)in[("widen","id","Integer"),("wideDouble","id","Integer"),("boundedDouble","bounded","Integer"),("numberDouble","number","Double")]{let cs=calls(&r,method,callee);assert_eq!(cs.len(),1);certified(&cs[0]);assert!(native_leaf(&cs[0].return_type,leaf),"{:?}",cs[0]);}
    let r=prepared("class P{static<T>T id(T x){return x;}double bad(){return id(true);}}",&crate::stdlib::rust_stdlib_signature_facts());assert!(r.diagnostics.has_errors(),"Boolean must not unbox to a numeric destination");
}
#[test]
fn selected_result_f_bound_is_checked_after_candidate_substitution(){
    let r=prepared("class P{static<T extends Comparable<T>>T empty(){return null;}static<T extends Comparable<T>>T[] pack(T...xs){return xs;}String value(){return empty();}String[] array(){return pack();}}",&crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(),"{:?}",r.diagnostics);
    for (method,callee)in[("value","empty"),("array","pack")]{let cs=calls(&r,method,callee);assert_eq!(cs.len(),1);certified(&cs[0]);let result=if method=="array"{array_component(&cs[0].return_type)}else{&cs[0].return_type};assert!(native_leaf(result,"String"));}
}

fn captured_class_argument(call: &ResolvedCall, index: usize) -> &JavaType {
    let JavaType::Named { name, args } = &call.arg_target_types[index] else {
        panic!("Class argument must retain its nominal parameter: {call:?}")
    };
    assert!(name.ends_with("Class") && args.len() == 1, "{call:?}");
    assert!(matches!(&args[0], JavaType::Wildcard(_)), "source wildcard must be restored without losing its certified capture: {call:?}");
    &args[0]
}

#[test]
fn captured_class_result_to_object_replays_the_selected_generic_overload() {
    let source = "class P{static<T>T createValue(String s,Class<T>c){return null;}static Object createValue(String s,Object c){return createValue(s,(Class<?>)c);}Object run(String s,Class<?>c){return createValue(s,c);}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    let cs = calls(&r, "run", "createValue");
    assert_eq!(cs.len(), 1);
    let c = &cs[0]; certified(c);
    assert!(native_leaf(&c.return_type, "Object"), "{c:?}");
    assert_eq!(c.invocation.as_ref().unwrap().declaration.type_params.len(), 1);
    assert!(matches!(captured_class_argument(c, 1), JavaType::Wildcard(None)));
    let owner = r.program.types.iter().find(|t| t.name == "P").unwrap();
    let legacy = owner.members.iter().find_map(|m| match m {
        Member::Method(m) if m.name == "createValue" && m.type_params.is_empty() => m.body.as_ref(),
        _ => None,
    }).expect("actual nongeneric Object overload");
    let mut selected = vec![];
    crate::semantic_analysis::walk_block_exprs(legacy, &mut |e| {
        if let Expr::Call { name, resolved: Some(c), .. } = e {
            if name == "createValue" { selected.push(c.clone()); }
        }
    });
    assert_eq!(selected.len(), 1); certified(&selected[0]);
    assert_eq!(selected[0].invocation.as_ref().unwrap().declaration.type_params.len(), 1);
    assert!(native_leaf(&selected[0].return_type, "Object"));
    captured_class_argument(&selected[0], 1);
}

#[test]
fn captured_converter_result_keeps_wildcard_targets_in_return_and_ternary() {
    let source = "interface Converter<A,E extends Throwable>{A apply(String s)throws E;}class P{static<T>Converter<T,?> getConverter(Class<T>c){return null;}Converter<?,?> direct(Class<?>c){return getConverter(c);}Converter<?,?> conditional(Class<?>c,Converter<?,?>fallback){return fallback==null?getConverter(c):fallback;}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    for method in ["direct", "conditional"] {
        let cs = calls(&r, method, "getConverter"); assert_eq!(cs.len(), 1);
        let c = &cs[0]; certified(c); captured_class_argument(c, 0);
        assert!(matches!(&c.return_type, JavaType::Named { name, args }
            if name == "Converter" && args.len() == 2
            && matches!(&args[0], JavaType::Wildcard(None))
            && matches!(&args[1], JavaType::Wildcard(None))), "{c:?}");
    }
}

#[test]
fn captured_extends_and_super_results_expose_their_actual_readable_upper() {
    let source = "class P{static<T>T read(Class<T>c){return null;}Number upper(Class<? extends Number>c){return read(c);}Object lower(Class<? super Integer>c){return read(c);}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    for (method, leaf, extends) in [("upper", "Number", true), ("lower", "Object", false)] {
        let cs = calls(&r, method, "read"); assert_eq!(cs.len(), 1);
        let c = &cs[0]; certified(c); assert!(native_leaf(&c.return_type, leaf), "{c:?}");
        match captured_class_argument(c, 0) {
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound))) if extends => assert!(native_leaf(bound, "Number")),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) if !extends => assert!(native_leaf(bound, "Integer")),
            other => panic!("capture direction changed: {other:?}"),
        }
    }
}

#[test]
fn captured_default_arguments_keep_null_and_proved_super_lower_witnesses() {
    let source = "class P{static<T>T choose(Class<T>c,T fallback){return fallback;}Number upper(Class<? extends Number>c){return choose(c,null);}Object lower(Class<? super Integer>c,Integer fallback){return choose(c,fallback);}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    for (method, leaf) in [("upper", "Number"), ("lower", "Object")] {
        let cs = calls(&r, method, "choose"); assert_eq!(cs.len(), 1);
        let c = &cs[0]; certified(c); captured_class_argument(c, 0);
        assert_eq!(c.arg_coercions.len(), 2); assert!(native_leaf(&c.return_type, leaf), "{c:?}");
        if method == "upper" { assert!(matches!(&c.arg_coercions[1].actual, JavaType::Unknown(name) if name == "null")); }
        else { assert!(native_leaf(&c.arg_coercions[1].actual, "Integer")); }
    }
}

#[test]
fn captured_result_context_cannot_invent_a_write_or_narrower_value_witness() {
    for source in [
        "class P{static<T>T choose(Class<T>c,T x){return x;}Number bad(Class<? extends Number>c,Integer x){return choose(c,x);}}",
        "class P{static<T>T choose(Class<T>c,T x){return x;}Object bad(Class<? super Integer>c,Number x){return choose(c,x);}}",
        "class P{static<T>T read(Class<T>c){return null;}String bad(Class<?>c){return read(c);}}",
        "class P{static<T>T read(Class<T>c){return null;}Integer bad(Class<? super Integer>c){return read(c);}}",
    ] {
        let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
        assert!(r.diagnostics.has_errors(), "destination must not overwrite the captured argument's identity/bounds: {source}");
    }
}

#[test]
fn captured_distinct_wildcard_arguments_are_not_equated_by_result_replay() {
    let good = "class P{static<A,B>Object independent(Class<A>a,Class<B>b){return null;}Object run(Class<?>a,Class<?>b){return independent(a,b);}}";
    let r = prepared(good, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    let cs = calls(&r, "run", "independent"); assert_eq!(cs.len(), 1); certified(&cs[0]);
    assert_eq!(cs[0].invocation.as_ref().unwrap().substitutions.len(), 2);
    captured_class_argument(&cs[0], 0); captured_class_argument(&cs[0], 1);
    let bad = "class P{static<T>T same(Class<T>a,Class<T>b){return null;}Object bad(Class<?>a,Class<?>b){return same(a,b);}}";
    let r = prepared(bad, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(r.diagnostics.has_errors(), "two separate Class<?> arguments introduce distinct captures, despite identical restored wildcard syntax");
}

#[test]
fn captured_argument_does_not_default_an_independent_contextual_result_binder() {
    let source = "class P{static<T,U>T empty(Class<U>tag){return null;}static<T extends Number,U>T bounded(Class<U>tag){return null;}String value(Class<?>tag){return empty(tag);}Object bound(Class<?>tag){return bounded(tag);}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    for (method, callee, leaf) in [("value", "empty", "String"), ("bound", "bounded", "Number")] {
        let cs = calls(&r, method, callee); assert_eq!(cs.len(), 1);
        let c = &cs[0]; certified(c); captured_class_argument(c, 0);
        assert!(native_leaf(&c.return_type, leaf), "{c:?}");
        assert!(c.invocation.as_ref().unwrap().substitutions.iter().any(|(_, ty)| native_leaf(ty, leaf)), "{c:?}");
    }
}

#[test]
fn captured_replay_preserves_separate_rigid_generic_caller_forwarding() {
    let source = "class P{static<T>T read(Class<T>c){return null;}<T>T relay(Class<T>c){return read(c);}<A extends Number>A bounded(Class<A>c){return read(c);}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    for method in ["relay", "bounded"] {
        let cs = calls(&r, method, "read"); assert_eq!(cs.len(), 1);
        let c = &cs[0]; certified(c);
        let JavaType::Named { args, .. } = &c.arg_target_types[0] else { panic!("Class carrier: {c:?}") };
        assert_eq!(args, &vec![c.return_type.clone()], "Class invariance retains the caller variable, not Object");
        let receipt = c.invocation.as_ref().unwrap();
        assert!(receipt.caller_type_param_bounds.iter().any(|(name, bound)| {
            matches!(&c.return_type, JavaType::Named { name: actual, args } if actual == name && args.is_empty())
                && native_leaf(bound, if method == "bounded" { "Number" } else { "Object" })
        }), "{c:?}");
    }
}

fn captured_independent_pair_call() -> ResolvedCall {
    // This same valid Java snippet is independently strict-javac checked by
    // the distinct-wildcard regression's original-source preparation.
    let source = "class P{static<A,B>Object independent(Class<A>a,Class<B>b){return null;}Object run(Class<?>a,Class<?>b){return independent(a,b);}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    let cs = calls(&r, "run", "independent"); assert_eq!(cs.len(), 1);
    certified(&cs[0]);
    let capture = cs[0].invocation.as_ref().unwrap().capture.as_ref().expect("real captured selection");
    assert_eq!(capture.rows.len(), 2);
    assert_ne!(capture.rows[0].id, capture.rows[1].id);
    cs.into_iter().next().unwrap()
}

#[test]
fn captured_receipt_rejects_collapsed_distinct_wildcard_coordinate_proofs() {
    let mut c = captured_independent_pair_call();
    let receipt = c.invocation.as_mut().unwrap();
    let capture = receipt.capture.as_mut().unwrap();
    assert_eq!((capture.rows[0].actual_index, capture.rows[0].type_argument_index), (0, 0));
    assert_eq!((capture.rows[1].actual_index, capture.rows[1].type_argument_index), (1, 0));
    let removed_id = capture.rows[1].id.clone();
    let removed = JavaType::Named { name: removed_id.clone(), args: vec![] };
    let survivor = JavaType::Named { name: capture.rows[0].id.clone(), args: vec![] };
    // Keep every restored public actual/target/substitution unchanged. A
    // validator checking only listed rows would otherwise miss this attack.
    capture.semantic_actuals[1] = capture.semantic_actuals[0].clone();
    let mut replaced = 0;
    for (_, ty) in &mut capture.semantic_substitutions {
        if *ty == removed { *ty = survivor.clone(); replaced += 1; }
    }
    assert_eq!(replaced, 1, "the real second method binder used its own capture");
    capture.rows.remove(1);
    receipt.caller_type_param_bounds.retain(|(name, _)| name != &removed_id);
    assert!(!c.invocation_is_consistent(), "one private capture cannot certify two separate wildcard coordinates: {c:?}");
}

#[test]
fn captured_receipt_rejects_changed_original_or_actual_argument_positions() {
    let original = captured_independent_pair_call();
    for mutation in ["original", "actual-coordinate", "type-coordinate", "coercion-position"] {
        let mut c = original.clone();
        let receipt = c.invocation.as_mut().unwrap();
        match mutation {
            "original" => receipt.capture.as_mut().unwrap().rows[0].original =
                JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(Box::new(JavaType::Named {
                    name: "java.lang.Number".into(), args: vec![],
                })))),
            "actual-coordinate" => receipt.capture.as_mut().unwrap().rows[1].actual_index = 0,
            "type-coordinate" => receipt.capture.as_mut().unwrap().rows[1].type_argument_index = 1,
            "coercion-position" => {
                receipt.argument_coercions[0].arg_index = 1;
                c.arg_coercions[0].arg_index = 1;
            }
            _ => unreachable!(),
        }
        assert!(!c.invocation_is_consistent(), "changed {mutation} must invalidate the original proof: {c:?}");
    }
}

#[test]
fn native_list_remove_schema_preserves_the_selected_index_element_or_object_boolean() {
    let source = "import java.util.List; class Item {} class P { void item(Item x){} void flag(boolean x){} void run(List<Item> values){item(values.remove(values.indexOf(null)));flag(values.remove(1L));flag(values.remove(Integer.valueOf(1)));}}";
    let r = prepared(source, &crate::stdlib::rust_stdlib_signature_facts());
    assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    let items = calls(&r, "run", "item"); assert_eq!(items.len(), 1);
    for call in items {
        certified(&call);
        assert!(matches!(&call.arg_coercions[0].actual, JavaType::Named { name, args } if name == "Item" && args.is_empty()), "{call:?}");
    }
    let flags = calls(&r, "run", "flag"); assert_eq!(flags.len(), 2);
    for call in flags { certified(&call); assert_eq!(call.arg_coercions[0].actual, JavaType::Primitive(PrimitiveType::Boolean)); }
}

#[test]
fn list_schemas_keep_source_selected_provider_and_backend_authority() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let source = "class List<E>{long indexOf(Object q){return 1L;}String remove(long n){return null;}}class P{String run(List<String> values){return values.remove(values.indexOf(null));}}";
    let r = prepared(source, &facts); assert!(!r.diagnostics.has_errors(), "{:?}", r.diagnostics);
    let indices = calls(&r,"run","indexOf"); assert_eq!(indices.len(), 1);
    for call in indices { certified(&call); assert_eq!(call.return_type,JavaType::Primitive(PrimitiveType::Long)); }
    let removals = calls(&r,"run","remove"); assert_eq!(removals.len(), 1);
    for call in removals { certified(&call); assert!(matches!(call.return_type,JavaType::String)); }
    let parsed = crate::parser::parse_java_source("class P{}"); let symbols = source_symbols_from_program(&parsed.program);
    let receiver = JavaType::Named { name:"java.util.List".into(),args:vec![JavaType::String] };
    let mut selected = facts.external_api_effect_facts.iter().find(|e|e.method_name=="next"&&e.arg_count==Some(0)).unwrap().clone();
    selected.receiver_type=Some("java.util.List".into()); selected.method_name="indexOf".into(); selected.arg_count=Some(1); selected.parameter_patterns=None;
    selected.return_type=Some(JavaType::Primitive(PrimitiveType::Long)); selected.provenance=FactProvenance::UserOverride;
    let mut overridden=facts.clone(); overridden.external_api_effect_facts.push(selected);
    assert_eq!(external_fact_method_return_type_for_call(Some(&receiver),"indexOf",&[JavaType::String],&ResolverExternalFacts::new(&overridden),&symbols.symbols),Some(JavaType::Primitive(PrimitiveType::Long)));
    let mut replaced=facts;
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact { type_name:"java.util.List".into(),rust_type_name:"ForeignList".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride });
    assert!(matches!(external_fact_method_return_type_for_call(Some(&receiver),"indexOf",&[JavaType::String],&ResolverExternalFacts::new(&replaced),&symbols.symbols),Some(JavaType::Unknown(_))));
}
