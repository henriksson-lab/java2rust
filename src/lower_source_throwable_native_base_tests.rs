use super::*;

fn environment(ctx:LowerCtx<'static>) -> ShapeEnv {
    let owner=ctx.program.types.iter().find(|ty|ty.name=="P").unwrap();
    let method=ctx.current_method_decl.unwrap();
    shape_env_for_method(owner,method,ctx.signatures.required_method_signature(owner,method),ctx.signatures)
}

#[test]
fn qualified_source_field_receiver_uses_its_declared_native_base_without_field_donation() {
    let ctx=source_throwable::contracts::prepared(
        "class Fault extends Exception {Fault(){super(\"field\");}} class Holder {Fault value=new Fault();} class P {String value;static String run(Holder holder){return holder.value.getMessage();}}");
    let env=environment(ctx);
    let Stmt::Return(Some(Expr::Call{receiver:Some(receiver),resolved,..}))=
        &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0]
        else{panic!("qualified SOURCE field getter")};
    assert!(matches!(source_receiver_declared_java_type(receiver,&env,ctx),
        Some(JavaType::Named{name,..}) if name=="Fault"));
    let target=CallTargetPlan::FallbackReceiver{receiver,rust_name:"get_message".into()};
    assert_eq!(transitive_external_super_carrier_target_method(
        &target,Some(receiver),resolved.as_ref(),0,&env,ctx),Some("get_message".into()));
    let adapted=RustExpr::Var("actual_field_receiver".into());
    let lowered=lower_transitive_external_super_carrier_receiver_call(
        &target,Some(receiver),resolved.as_ref(),Some(&adapted),&[],&env,ctx).unwrap();
    assert!(emit::emit_expr(&lowered).contains("actual_field_receiver.__java_super.get_message()"));
}

#[test]
fn authenticated_source_cast_receiver_keeps_actual_carrier_for_native_access() {
    let ctx=source_throwable::contracts::prepared(
        "class Fault extends Exception {Fault(){super(\"fault\");}} final class Child extends Fault {} class P {static String run(Exception wrapper){return ((Fault)wrapper.getCause()).getMessage();}}");
    let env=environment(ctx);
    let Stmt::Return(Some(Expr::Call{receiver:Some(receiver),resolved,..}))=
        &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0]
        else{panic!("actual Java native accessor on SOURCE cast")};
    let Expr::Cast{ty,..}=receiver.as_ref() else{panic!("actual cast operand")};
    let ready=source_throwable::recovery_shape(ty,ctx).expect("complete SOURCE hierarchy");
    assert!(matches!(ready.dispatch,DispatchShape::ClosedEnum{..}));
    assert_eq!(source_receiver_declared_java_type(receiver,&env,ctx).as_ref(),Some(crate::types::without_nullable(ty)));
    let target=CallTargetPlan::FallbackReceiver{receiver,rust_name:"get_message".into()};
    assert_eq!(transitive_external_super_carrier_target_method(&target,Some(receiver),resolved.as_ref(),0,&env,ctx),Some("get_message".into()));
    let adapted_loan=RustExpr::Var("adapted_loan".into());
    let lowered=lower_transitive_external_super_carrier_receiver_call(&target,Some(receiver),resolved.as_ref(),Some(&adapted_loan),&[],&env,ctx).expect("native original-owner view");
    let RustExpr::Block{stmts,..}=lowered else{panic!("owning snapshot before native export")};
    let RustStmt::Let{value:Some(RustExpr::Call{args,..}),..}=&stmts[0] else{panic!("immediate clone must not hold a separate temporary loan")};
    assert!(matches!(args.as_slice(),[RustExpr::Var(name)] if name=="adapted_loan"),"nullable adaptation already supplies the exact enum loan: {args:?}");
}

#[test]
fn source_child_override_vetoes_native_view_through_base_union_fallback() {
    let ctx=source_throwable::contracts::prepared(
        "class Fault extends Exception {Fault(){super(\"base\");}} final class Child extends Fault {public String getMessage(){return \"override\";}} class P {static String run(Exception wrapper){return ((Fault)wrapper.getCause()).getMessage();}}");
    let env=environment(ctx);
    let Stmt::Return(Some(Expr::Call{receiver:Some(receiver),..}))=
        &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0]
        else{panic!("actual Java inherited virtual call")};
    let ty=source_receiver_declared_java_type(receiver,&env,ctx).unwrap();
    assert!(source_throwable::recovery_shape(&ty,ctx).is_some());
    // A Fault parameter may use a class-view ABI. Recovery from native cause
    // instead materializes the real owning Fault/Child enum admitted here.
    let actual=physical_call_value_shape(receiver,&env,ctx);
    assert!(matches!(actual.dispatch,DispatchShape::ClosedEnum{..}),"actual recovered receiver: {actual:?}");
    let base=ctx.program.types.iter().find(|ty|ty.name=="Fault").unwrap();
    assert!(!source_hierarchy_declares_instance_method(base,"get_message",0,ctx),"static base has only native inherited implementation");
    // The existing fallback lane permits absent call metadata. Static-source
    // ancestry alone must not bypass a real override in a dynamic variant.
    let target=CallTargetPlan::FallbackReceiver{receiver,rust_name:"get_message".into()};
    assert!(transitive_external_super_carrier_target_method(&target,Some(receiver),None,0,&env,ctx).is_none());
}

#[test]
fn fresh_source_constructor_receiver_reaches_its_inherited_native_carrier() {
    let ctx=source_throwable::contracts::prepared(
        "class Fault extends Exception {Fault(){super(\"fresh\");}} class P {static String run(){return new Fault().getMessage();}}");
    let env=environment(ctx);
    let Stmt::Return(Some(Expr::Call{receiver:Some(receiver),resolved,..}))=
        &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0]
        else{panic!("actual fresh SOURCE receiver")};
    assert!(matches!(source_receiver_declared_java_type(receiver,&env,ctx),
        Some(JavaType::Named{name,..}) if name=="Fault"));
    let target=CallTargetPlan::FallbackReceiver{receiver,rust_name:"get_message".into()};
    assert_eq!(transitive_external_super_carrier_target_method(
        &target,Some(receiver),resolved.as_ref(),0,&env,ctx),Some("get_message".into()));

    // An anonymous body cannot borrow this plain constructor's receiver proof.
    let mut anonymous=receiver.as_ref().clone();
    let Expr::New{body,..}=&mut anonymous else{panic!("actual constructor")};
    *body=Some(Vec::new());
    assert!(source_receiver_declared_java_type(&anonymous,&env,ctx).is_none());
}

#[test]
fn fresh_source_constructor_keeps_its_own_native_method_override() {
    let ctx=source_throwable::contracts::prepared(
        "class Fault extends Exception {Fault(){super(\"base\");} public String getMessage(){return \"override\";}} class P {static String run(){return new Fault().getMessage();}}");
    let env=environment(ctx);
    let Stmt::Return(Some(Expr::Call{receiver:Some(receiver),resolved,..}))=
        &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0]
        else{panic!("actual fresh SOURCE virtual call")};
    let target=CallTargetPlan::FallbackReceiver{receiver,rust_name:"get_message".into()};
    assert!(transitive_external_super_carrier_target_method(
        &target,Some(receiver),resolved.as_ref(),0,&env,ctx).is_none());
}

#[test]
fn fresh_source_receiver_uses_the_same_primary_owner_as_its_constructor() {
    let mut ctx=source_throwable::contracts::prepared(
        "class Fault extends Exception {Fault(){super(\"fresh\");}} class P {static String run(){return new Fault().getMessage();}}");
    ctx.support_local_type_program=Box::leak(Box::new(ctx.program.clone()));
    ctx.source_summary_type_program=Box::leak(Box::new(ctx.program.clone()));
    let env=environment(ctx);
    let Stmt::Return(Some(Expr::Call{receiver:Some(receiver),resolved,..}))=
        &ctx.current_method_decl.unwrap().body.as_ref().unwrap().statements[0]
        else{panic!("actual fresh SOURCE receiver")};
    assert!(SourceContextOwnerKey::new("Fault").find_context_type(ctx).is_none(),
        "ordinary lookup rejects distinct primary and summary allocations");
    assert!(find_preferred_emitted_context_type_by_key(ctx,"Fault").is_some());
    assert!(matches!(source_receiver_declared_java_type(receiver,&env,ctx),
        Some(JavaType::Named{name,..}) if name=="Fault"));
    let target=CallTargetPlan::FallbackReceiver{receiver,rust_name:"get_message".into()};
    assert_eq!(transitive_external_super_carrier_target_method(
        &target,Some(receiver),resolved.as_ref(),0,&env,ctx),Some("get_message".into()));
}
