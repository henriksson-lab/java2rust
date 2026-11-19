//! The original Java argument and the adapted generic formal are different
//! physical producers when invocation conversion boxes a primitive.
use super::*;

pub(super) fn prepared(source:&str)->LowerCtx<'static>{
    prepared_with_facts(source, &FactSet::default())
}

/// Preserve the default harness while allowing callers to supply authenticated
/// original-source capabilities before resolution, analysis and signature solve.
pub(super) fn prepared_with_facts(source:&str, supplied:&FactSet)->LowerCtx<'static>{
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
    crate::prepare_program_after_parse(&mut parsed.program,source);
    crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);binders.normalize(&mut parsed.program);
    crate::resolve::normalize_native_optional_units(&mut[&mut parsed.program]);
    let owned=receipt.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
    let external=crate::effective_external_facts_with_stdlib(supplied,None);
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,crate::diagnostics::DiagnosticBag::new(),&symbols,&external);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    let mut semantic=crate::semantic_analysis::analyze_program_with_config(&resolved.program,&resolved.facts,&external,crate::semantic_analysis_config_from_facts(&external));
    semantic.facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&resolved.program,&semantic.usage,&resolved.facts);
    let lease=symbols.current_prepared_source_aliases(&resolved.program);
    let representations=crate::representation::plan_representations_with_prepared_source_aliases(&resolved.program,&semantic.facts,lease.as_ref());
    let signatures=crate::signature::solve_signatures_with_facts(&resolved.program,&representations,&semantic.usage,&semantic.facts);
    let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&resolved.program);
    let program=Box::leak(Box::new(resolved.program));let owner=program.types.iter().find(|t|t.name=="P").unwrap();
    let method=owner.members.iter().find_map(|m|if let Member::Method(m)=m{(m.name=="run").then_some(m)}else{None}).unwrap();
    let facts: &'static FactSet=Box::leak(Box::new(semantic.facts));
    let external_index=Box::leak(Box::new(facts.external_lookup_index()));
    LowerCtx{program,support_local_type_program:program,current_type:Some(&owner.name),current_method_decl:Some(method),
        facts,external_index,representations:Box::leak(Box::new(representations)),source_symbols:Box::leak(Box::new(symbols)),
        signatures:Box::leak(Box::new(signatures)),source_emission:Box::leak(Box::new(std::sync::Arc::new(emission))),
        liveness:Box::leak(Box::new(crate::liveness::LivenessAnalysis::for_body(method.body.as_ref().unwrap()))),..tests::lower_test_ctx_with_facts(FactSet::default())}
}
/// Mint original Object and raw-collection authority from this exact Java
/// source unit. Nothing is injected into the solved context afterwards.
pub(super) fn prepared_with_original_facts(source:&str)->LowerCtx<'static>{
    use crate::original_java_authority::{OriginalEncoding,OwnedOriginalAnalysisRequest,VerifiedOriginalEnvironment};
    let parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let root=std::env::temp_dir().join(format!("java2rust-physical-identity-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    // All fixtures in this harness use package-private owner P. One exact unit
    // contains all support interfaces/classes, just like the prepared parser.
    let file=root.join("P.java");std::fs::write(&file,source).unwrap();
    let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
        jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
    }).unwrap());
    let mut facts=FactSet::default();
    facts.java_string_identity_representation=true;
    facts.original_object_equals_context=Some(environment.object_equals_context(&[(file.clone(),&parsed)]).unwrap());
    facts.original_object_hash_context=Some(environment.object_hash_context(&[(file.clone(),&parsed)]).unwrap());
    facts.original_raw_collection_context=Some(environment.raw_collection_context(&[(file,&parsed)]).unwrap());
    let prepared=prepared_with_facts(source,&facts);
    std::fs::remove_dir_all(root).unwrap();
    prepared
}

fn input(ctx:LowerCtx<'static>)->(&'static Expr,ShapeEnv){
    let owner=ctx.program.types.iter().find(|t|t.name=="P").unwrap();let method=ctx.current_method_decl.unwrap();
    let signature=ctx.signatures.required_method_signature(owner,method);
    let env=shape_env_for_method(owner,method,signature,ctx.signatures);
    let Stmt::Return(Some(expr))=&method.body.as_ref().unwrap().statements[0]else{panic!("actual return")};(expr,env)
}
fn selected(expr:&Expr)->&ResolvedCall{
    let Expr::Call{resolved:Some(call),..}=expr else{panic!("actual selected source call")};
    assert!(call.invocation_is_consistent());let receipt=call.invocation.as_ref().unwrap();
    assert!(receipt.structurally_valid()&&receipt.pending_poly_arguments.is_empty());call
}

#[test]
fn boxed_generic_result_uses_the_selected_integer_carrier_before_widening(){
    for (java,target)in[("long",PrimitiveType::Long),("double",PrimitiveType::Double)]{
        let source=format!("class P{{static<T>T id(T value){{return value;}}static {java} run(){{return id(7);}}}}");
        let ctx=prepared(&source);let(expr,env)=input(ctx);let call=selected(expr);let receipt=call.invocation.as_ref().unwrap();
        assert_eq!(receipt.argument_coercions[0].kind,crate::java_ir::JavaCoercionKind::Boxing);
        assert_eq!(crate::effective_facts::EffectiveFacts::new(ctx.facts).native_boxed_number_primitive(&receipt.argument_targets[0]),Some(PrimitiveType::Int));
        assert!(source_method_type_param_return_argument_shape(expr,&env,ctx).is_none(),"raw int must not describe the result after boxing");
        let actual=physical_call_value_shape(expr,&env,ctx);
        assert_eq!(crate::effective_facts::EffectiveFacts::new(ctx.facts).native_boxed_number_primitive(&actual.java_ty),Some(PrimitiveType::Int),"{actual:?}");
        let slot=Slot::Return(RustSlotShape::for_storage(JavaType::Primitive(target)));
        let lowered=lower_source_receiver_call_expr_for_slot(expr,&env,&slot,ctx,&ExprRefinements::default()).unwrap();
        assert_eq!(crate::effective_facts::EffectiveFacts::new(ctx.facts).native_boxed_number_primitive(lowered.actual().java_ty().unwrap()),Some(PrimitiveType::Int));
        let plan=crate::conversion_plan::shape_coercion_plan_with_facts(&actual,slot_target_shape(&slot).unwrap(),ctx.facts);
        let Some(crate::conversion_plan::NumericReferenceCoercion::Unbox{followup})=plan.numeric_reference()else{panic!("boxed success must unbox before widening: {plan:?}")};
        assert_eq!(followup.actual().java_ty,JavaType::Primitive(PrimitiveType::Int));assert_eq!(followup.target().java_ty,JavaType::Primitive(target));
        let output=emit::emit_expr(&lower_expr_for_slot(expr,&env,slot,ctx));
        assert_eq!(output.matches("P::id(").count(),1,"{output}");assert_eq!(output.matches("JavaBoxedInteger::value_of(").count(),1,"{output}");assert_eq!(output.matches("primitive_value()").count(),1,"{output}");
        assert!(output.contains(if target==PrimitiveType::Long{"as i64"}else{"as f64"}),"{output}");
    }
}
#[test]
fn boxing_widening_cannot_reuse_the_raw_primitive_result_shape(){
    let ctx=prepared("class P{static<T>T id(T value){return value;}static Number run(){return P.<Number>id(7);}}");let(expr,env)=input(ctx);let call=selected(expr);
    assert_eq!(call.invocation.as_ref().unwrap().argument_coercions[0].kind,crate::java_ir::JavaCoercionKind::BoxingWidening);
    assert!(source_method_type_param_return_argument_shape(expr,&env,ctx).is_none());
    let actual=physical_call_value_shape(expr,&env,ctx);assert!(!matches!(actual.java_ty,JavaType::Primitive(_)),"{actual:?}");
}
#[test]
fn generic_reference_identity_keeps_complete_nested_storage_shapes(){
    let ctx=prepared("import java.util.List;class P{static<T>T id(T value){return value;}static List<String[]> run(List<String[]> values){return id(values);}}");let(expr,env)=input(ctx);let call=selected(expr);
    assert_eq!(call.invocation.as_ref().unwrap().argument_coercions[0].kind,crate::java_ir::JavaCoercionKind::Identity);
    let Expr::Call{args,..}=expr else{unreachable!()};let original=physical_call_value_shape(&args[0],&env,ctx);
    let result=source_method_type_param_return_argument_shape(expr,&env,ctx).expect("identity-compatible retained child recovery remains available");
    assert_eq!(result.native_allocation,original.native_allocation);assert_eq!(result.nested_native_allocations,original.nested_native_allocations);assert_eq!(result.erased_reference_storage,original.erased_reference_storage);assert_eq!(result.nested_collection_views,original.nested_collection_views);
}
#[test]
fn nullable_generic_integer_success_is_checked_then_unboxed_once(){
    let base=prepared("class P{static<T>T id(T value){return value;}static long run(Integer value){return id(value);}static long nullableEntry(){return run(null);}}");let(expr,env)=input(base);selected(expr);
    let owner=base.program.types.iter().find(|t|t.name=="P").unwrap();
    let method=base.current_method_decl.unwrap();
    let signature=base.signatures.required_method_signature(owner,method);
    assert!(signature.params()[0].shape().optional_element_type().is_some(),"real run(null) ingress must reach the solved parameter slot");
    let Expr::Call{args,..}=expr else{unreachable!()};
    let input_shape=physical_call_value_shape(&args[0],&env,base);
    assert!(input_shape.optional_element_type().is_some(),"the actual id argument must carry the nullable input: {input_shape:?}");
    let result_shape=source_method_type_param_return_argument_shape(expr,&env,base).expect("identity-compatible nullable carrier");
    assert!(result_shape.optional_element_type().is_some(),"generic result must retain actual nullable storage: {result_shape:?}");
    for mode in[ResultPropagationMode::Propagate,ResultPropagationMode::UncaughtPanic]{
        let ctx=LowerCtx{result_propagation_mode:mode,..base};let value=lower_expr_for_slot(expr,&env,Slot::Return(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long))),ctx);let output=emit::emit_expr(&value);
        assert_eq!(output.matches("P::id(").count(),1,"{output}");assert_eq!(output.matches("primitive_value()").count(),1,"{output}");
        assert!(output.contains("NullPointerException")||output.contains("Java null receiver"),"{output}");
        if mode==ResultPropagationMode::Propagate {
            assert!(output.contains("ok_or_else"),"{output}");
            assert!(!output.contains(".expect("),"{output}");
        } else {
            assert!(output.contains("expect("),"{output}");
        }
        // Full Java execution checks the NPE/completion order. A mapped
        // Option may textually contain its unbox before its final null check
        // without ever invoking that unbox on None.
    }
}
#[test]
fn source_and_custom_backend_names_do_not_restore_the_primitive_shortcut(){
    let ctx=prepared("class Integer{int value;}class P{static<T>T id(T value){return value;}static Integer run(Integer value){return id(value);}}");let(expr,env)=input(ctx);selected(expr);
    let actual=physical_call_value_shape(expr,&env,ctx);
    assert_eq!(crate::effective_facts::EffectiveFacts::new(ctx.facts).native_boxed_number_primitive(&actual.java_ty),None,"SOURCE Integer is not a native unboxing permission");
    assert!(!matches!(actual.java_ty,JavaType::Primitive(_)));
    let base=prepared("class P{static<T>T id(T value){return value;}static long run(){return id(7);}}");let(expr,env)=input(base);
    for provenance in[crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack]{
        let mut facts=base.facts.clone();facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.lang.Integer".into(),rust_type_name:"i32".into(),reference_identity_method:None,provenance});
        let facts: &'static FactSet=Box::leak(Box::new(facts));
        let external_index=Box::leak(Box::new(facts.external_lookup_index()));
        let ctx=LowerCtx{facts,external_index,..base};
        assert!(source_method_type_param_return_argument_shape(expr,&env,ctx).is_none(),"a custom scalar spelling cannot certify raw-argument transport");
    }
}
