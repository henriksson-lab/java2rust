//! Physical completion follows the selected typed facade, not Java throws or
//! a second name/arity lookup. This fixture adds no effect/Result fallback.
use super::*;
use crate::facts::{CallableKey,ExternalRustReturnTypeFact,FacadeAbiFact,FacadeSlot,FactProvenance,ReceiverAbi,ResultAbi,Staticness};
fn selected(result:ResultAbi,nullable:bool)->(LowerCtx<'static>,ShapeEnv,Expr){
    let mut facts=FactSet::default();facts.disable_builtin_external_packs=true;
    facts.facade_abi_facts.push(FacadeAbiFact{
        key:CallableKey::method_with_params("java.lang.Character","charValue",Staticness::Instance,vec![]),
        rust_path:"custom::code_unit".into(),receiver:ReceiverAbi::FreeFunction,args:vec![],return_slot:FacadeSlot::Owned,
        result,borrow_source:None,borrowed_return_recovery:None,provenance:FactProvenance::UserOverride,
    });
    assert!(facts.external_rust_result_facts.is_empty()&&facts.external_api_effect_facts.is_empty());
    assert!(facts.facade_abi_for_external_method("java.lang.Character","charValue",0).is_none(),"this is the actual typed-key vs arity-query loss");
    let java=crate::parser::parse_hierarchy_type("java.lang.Character");
    let java=if nullable{crate::types::nullable_java_type(java)}else{java};
    let mut env=ShapeEnv::new();env.insert_param_shape_with_java_type("ch",RustSlotShape::for_storage(java.clone()),java);
    let call=Expr::Call{ origin: Default::default(),receiver:Some(Box::new(Expr::Var("ch".into(), Default::default()))),name:"charValue".into(),type_args:vec![],args:vec![],resolved:None};
    let base=tests::lower_test_ctx_with_facts(facts);
    (LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..base},env,call)
}

#[test]
fn selected_typed_facade_result_wrapper_controls_actual_call_completion(){
    for result in [ResultAbi::ResultWrapped,ResultAbi::Plain]{
        let (ctx,env,call)=selected(result,false);
        let Expr::Call{receiver,name,args,resolved,..}=&call else{unreachable!()};
        let CallExprPlan::Target(target)=plan_call_expr_with_lower_context(receiver.as_deref(),name,args,resolved.as_ref(),ctx,&env)else{panic!("actual facade selection")};
        assert!(matches!(&target,CallTargetPlan::ExternalFacadeReceiver{result_abi,..}if *result_abi==result));
        let needs_result=result==ResultAbi::ResultWrapped;
        assert_eq!(source_call_target_result_abi(&target,receiver.as_deref(),None,0,&env,None,ctx),Some(needs_result));
        assert_eq!(slot_expr_needs_result_propagation(&call,&env,ctx),needs_result,"selected recipe precedes known Character/arity fallback");
        let lowered=lower_expr(&call,&env,ctx);let text=emit::emit_expr(&lowered);
        assert_eq!(text.matches("custom::code_unit(").count(),1,"{text}");
        assert_eq!(crate::coercion::expr_is_result_propagated(&lowered),needs_result,"{text}");
        if needs_result{assert!(text.ends_with('?'),"{text}");}else{assert!(!text.contains('?'),"plain provider ABI must not acquire a question mark: {text}");}
    }
}

#[test]
fn selected_typed_facade_completion_is_independent_of_receiver_nullability(){
    for result in [ResultAbi::ResultWrapped,ResultAbi::Plain]{
        let (ctx,env,call)=selected(result,true);
        let Expr::Call{receiver,name,args,resolved,..}=&call else{unreachable!()};
        let CallExprPlan::Target(target)=plan_call_expr_with_lower_context(receiver.as_deref(),name,args,resolved.as_ref(),ctx,&env)else{panic!("actual nullable facade selection")};
        assert!(matches!(&target,CallTargetPlan::ExternalFacadeReceiver{result_abi,..}if *result_abi==result));
        assert_eq!(slot_expr_needs_result_propagation(&call,&env,ctx),result==ResultAbi::ResultWrapped);
        let lowered=adapt_external_facade_receiver_slot(&target,receiver.as_deref().unwrap(),RustExpr::Var("ch".into()),&env,ctx).expect("nullable receiver needs its actual Java null boundary");
        let text=emit::emit_expr(&lowered);assert!(text.contains("ch"));assert_ne!(text,"ch","primitive non-null RESULT never proves the RECEIVER non-null");
    }
}

#[test]
fn owned_facade_null_check_recovers_the_selected_value_after_presence(){
    let (ctx,env,call)=selected(ResultAbi::ResultWrapped,true);
    let Expr::Call{receiver,name,args,resolved,..}=&call else{unreachable!()};
    let CallExprPlan::Target(target)=plan_call_expr_with_lower_context(receiver.as_deref(),name,args,resolved.as_ref(),ctx,&env)else{panic!("selected facade")};
    let lowered=adapt_external_facade_receiver_slot(&target,receiver.as_deref().unwrap(),RustExpr::Var("ch".into()),&env,ctx).unwrap();
    let text=emit::emit_expr(&lowered);
    assert_eq!(text.matches("ok_or_else").count(),1,"Java null check exactly once: {text}");
    assert!(text.contains("clone")||text.contains("copied")||text.contains('*'),"by-value ABI cannot receive the checked shared reference: {text}");
    let mut source=infer_expr_shape_with_context(receiver.as_deref().unwrap(),&env,ctx.expr_shape_context());
    source.java_ty=source.optional_element_type().unwrap();source.ownership=OwnershipShape::Owned;
    assert!(!emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&source,ctx.facts,ctx.representations)).starts_with('&'));
}

#[test]
fn completed_facade_char_success_is_widened_after_both_error_boundaries(){
    for mode in [ResultPropagationMode::Propagate,ResultPropagationMode::UncaughtPanic]{
        let (base,env,call)=selected(ResultAbi::ResultWrapped,false);let ctx=LowerCtx{result_propagation_mode:mode,..base};
        let slot=Slot::Return(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)));
        let lowered=lower_external_call_expr_for_slot(&call,&env,&slot,ctx,&ExprRefinements::default()).unwrap();
        assert_eq!(lowered.actual().java_ty(),Some(&JavaType::Primitive(PrimitiveType::Char)),"producer success is char, not destination int");
        let value=lower_expr_for_slot(&call,&env,slot,ctx);let text=emit::emit_expr(&value);
        assert_eq!(text.matches("custom::code_unit(").count(),1,"{text}");
        assert!(text.contains(".as_u16() as i32"),"Java primitive widening follows Result completion: {text}");
        if mode==ResultPropagationMode::Propagate{assert!(crate::coercion::expr_is_result_propagated(&value));}
        else{assert!(crate::coercion::rust_expr_is_result_panic_recovered(&value));assert_eq!(text.matches("unwrap_or_else").count(),1,"{text}");}
    }
}

fn scalar_fact(provenance:FactProvenance,slot:FacadeSlot)->ExternalRustReturnTypeFact {
    ExternalRustReturnTypeFact {
        receiver_type:Some("java.lang.Character".into()),method_name:"charValue".into(),arg_count:Some(0),
        rust_type_name:"u16".into(),return_slot:slot,borrowed_return_recovery:None,provenance,
    }
}

#[test]
fn selected_explicit_scalar_preserves_java_char_and_provider_u16_after_completion(){
    for result in [ResultAbi::Plain,ResultAbi::ResultWrapped] {
        for mode in [ResultPropagationMode::Propagate,ResultPropagationMode::UncaughtPanic] {
            let (base,env,call)=selected(result,false);
            let mut facts=base.facts.clone();
            facts.external_rust_return_type_facts.push(scalar_fact(FactProvenance::UserOverride,FacadeSlot::Owned));
            assert!(facts.external_api_effect_facts.is_empty()&&facts.external_rust_result_facts.is_empty(),
                "physical result has no invented Java exception or effect seed");
            assert_eq!(facts.external_rust_return_type_for_receiver(Some("java.lang.Character"),"charValue",Some(0))
                .map(|fact|fact.rust_type_name.as_str()),Some("u16"));
            let ctx=LowerCtx{result_propagation_mode:mode,..tests::lower_test_ctx_with_facts(facts)};
            let slot=Slot::Return(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)));
            let lowered=lower_external_call_expr_for_slot(&call,&env,&slot,ctx,&ExprRefinements::default()).unwrap();
            assert!(matches!(lowered.actual(),LoweredType::RustScalar{java_shape,rust_type_name}
                if java_shape.java_ty==JavaType::Primitive(PrimitiveType::Char)&&rust_type_name=="u16"),
                "Java success and selected physical scalar are independent: {:?}",lowered.actual());
            let plan=plan_lowered_slot_conversion(lowered.actual(),slot.clone(),ctx.facts);
            assert!(matches!(plan.conversion(),crate::conversion_plan::SlotConversionPlan::RustScalarCast(policy)
                if policy.rust_type_name()=="u16"&&policy.target_primitive()==PrimitiveType::Int));
            let value=lower_expr_for_slot(&call,&env,slot,ctx);let text=emit::emit_expr(&value);
            assert_eq!(text.matches("custom::code_unit(").count(),1,"{text}");
            assert!(text.contains(".try_into().unwrap()"),"selected u16 fits every Java int destination: {text}");
            assert!(!text.contains(".as_u16()"),"a u16 is not the builtin JavaCodeUnit wrapper: {text}");
            if result==ResultAbi::ResultWrapped {
                if mode==ResultPropagationMode::Propagate {assert!(crate::coercion::expr_is_result_propagated(&value),"{text}");}
                else {assert!(crate::coercion::rust_expr_is_result_panic_recovered(&value),"{text}");assert_eq!(text.matches("unwrap_or_else").count(),1,"{text}");}
            } else {
                assert!(!crate::coercion::expr_is_result_propagated(&value)&&!crate::coercion::rust_expr_is_result_panic_recovered(&value),"plain physical scalar is not a Result: {text}");
            }
        }
    }
}

#[test]
fn selected_scalar_rejects_conflicting_slots_and_keeps_existing_optional_recipe(){
    for (return_slot,scalar_slot,result) in [
        (FacadeSlot::Owned,FacadeSlot::Borrowed,ResultAbi::ResultWrapped),
        (FacadeSlot::CrateHandle("OtherChar".into()),FacadeSlot::Owned,ResultAbi::ResultWrapped),
        (FacadeSlot::Owned,FacadeSlot::Owned,ResultAbi::OptionWrapped),
    ] {
        let (base,env,call)=selected(result,false);let mut facts=base.facts.clone();
        facts.facade_abi_facts[0].return_slot=return_slot;
        facts.external_rust_return_type_facts.push(scalar_fact(FactProvenance::UserOverride,scalar_slot));
        let ctx=tests::lower_test_ctx_with_facts(facts);
        let Expr::Call{receiver,name,args,resolved,..}=&call else{unreachable!()};
        let CallExprPlan::Target(target)=plan_call_expr_with_lower_context(receiver.as_deref(),name,args,resolved.as_ref(),ctx,&env) else{panic!("selected facade")};
        assert!(selected_facade_primitive_success_lowered_type(&target,args,resolved.as_ref(),&env,ctx).is_err());
        let slot=Slot::Return(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)));
        let lowered=lower_external_call_expr_for_slot(&call,&env,&slot,ctx,&ExprRefinements::default()).unwrap();
        assert!(emit::emit_expr(lowered.expr()).contains("selected facade primitive scalar conflicts"),"conflicting provider facts must not silently become builtin char");
    }
    let (ctx,env,call)=selected(ResultAbi::OptionWrapped,false);
    let Expr::Call{receiver,name,args,resolved,..}=&call else{unreachable!()};
    let CallExprPlan::Target(target)=plan_call_expr_with_lower_context(receiver.as_deref(),name,args,resolved.as_ref(),ctx,&env) else{panic!("selected optional facade")};
    let actual=selected_facade_primitive_success_lowered_type(&target,args,resolved.as_ref(),&env,ctx).unwrap().unwrap();
    assert!(matches!(actual,LoweredType::Slot(shape)if shape.optional_element_type()==Some(JavaType::Primitive(PrimitiveType::Char))),
        "without a conflicting explicit scalar, the established optional return recipe remains intact");
}

#[test]
fn selected_user_provider_does_not_borrow_a_previous_pack_scalar_backend(){
    for provider in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
        let (base,env,call)=selected(ResultAbi::ResultWrapped,false);let mut facts=base.facts.clone();
        facts.facade_abi_facts[0].provenance=provider;
        facts.external_rust_return_type_facts.push(scalar_fact(FactProvenance::ExternalLibraryPack,FacadeSlot::Owned));
        let ctx=tests::lower_test_ctx_with_facts(facts);
        let Expr::Call{receiver,name,args,resolved,..}=&call else{unreachable!()};
        let CallExprPlan::Target(target)=plan_call_expr_with_lower_context(receiver.as_deref(),name,args,resolved.as_ref(),ctx,&env) else{panic!("selected provider")};
        let actual=selected_facade_primitive_success_lowered_type(&target,args,resolved.as_ref(),&env,ctx).unwrap().unwrap();
        if provider==FactProvenance::ExternalLibraryPack {
            assert!(matches!(actual,LoweredType::RustScalar{rust_type_name,..}if rust_type_name=="u16"));
        } else {
            assert!(matches!(actual,LoweredType::Slot(shape)if shape.java_ty==JavaType::Primitive(PrimitiveType::Char)),
                "a user provider without an explicit user scalar must not inherit an old pack's u16 ABI");
        }
    }
}
