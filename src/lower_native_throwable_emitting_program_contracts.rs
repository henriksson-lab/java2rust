//! Constructor selection for the actual named emitting body remains separate
//! from a support program's compiler-derived local capture declarations.
use super::*;
use super::super::native_path_original_contracts::{prepared_original_batch,prepared_batch_method};

const SOURCE:&str=r#"class ThrowableEmissionProbe {
    static final Error SIGNAL=new Error("signal");
    public static void main(String[] args){throw new Error("main");}
    static void other(){throw new Error("other");}
    static int local(){class Local {int seen;} Local value=new Local();return value.seen;}
}"#;

#[test]
fn native_throwable_new_uses_exact_emitting_program_when_capture_support_is_unpublished() {
    let batch=prepared_original_batch(vec![("ThrowableEmissionProbe.java",SOURCE)]);
    let (ctx,env,method)=prepared_batch_method(batch,"ThrowableEmissionProbe","main");
    let Stmt::Throw(expr)=&method.body.as_ref().unwrap().statements[0]else{panic!("actual main Error site")};
    let prepared=ctx.prepared_original_types.unwrap();
    assert!(prepared.constructor_body_scope(ctx.program).unwrap().is_some());
    assert!(prepared.constructor_body_scope(ctx.support_local_type_program).unwrap().is_none(),
        "capture support has no constructor replay merely from its constant continuation");
    assert!(ctx.support_local_type_program.types.iter().any(|owner|owner.original_declaration.as_ref().is_some_and(|id|id.original_name()=="Local")));
    assert!(with_new_operation(expr,ctx,|_|()).unwrap().is_some());
    let text=emit::emit_expr(&lower_expr(expr,&env,ctx));
    assert!(text.contains("JavaException") && !text.contains("compile_error!"),"{text}");
    let owner=ctx.program.types.iter().find(|owner|owner.name=="ThrowableEmissionProbe").unwrap();
    let field=owner.members.iter().find_map(|member|match member {
        Member::Field(field) if field.name=="SIGNAL"=>Some(field),_=>None,
    }).unwrap();
    let field_expr=field.initializer.as_ref().unwrap();
    let field_ctx=LowerCtx {current_method:None,current_method_decl:None,
        current_field_initializer:Some((owner,field)),..ctx};
    assert!(with_new_operation(field_expr,field_ctx,|_|()).unwrap().is_some());
    assert!(with_new_operation(field_expr,ctx,|_|()).is_err(),"a field site cannot donate a main-method frame");
    let (other,_,_)=prepared_batch_method(batch,"ThrowableEmissionProbe","other");
    assert!(with_new_operation(expr,other,|_|()).is_err(),"another method cannot borrow the genuine main site");
    let mut changed_expr=expr.clone();
    let Expr::New {args,..}=&mut changed_expr else{unreachable!()};
    args[0]=Expr::Literal(Literal::String("edited".into()));
    assert!(with_new_operation(&changed_expr,ctx,|_|()).is_err(),"unchanged origin cannot authorize changed operands");
    let mut changed_method=method.clone();
    changed_method.body.as_mut().unwrap().statements.push(Stmt::Return(None));
    assert!(with_new_operation(expr,LowerCtx {current_method_decl:Some(&changed_method),..ctx},|_|()).is_err(),
        "even an original site inside an edited emitting body needs controlled replay");
    let without_primary=LowerCtx {program:ctx.support_local_type_program,..ctx};
    assert!(with_new_operation(expr,without_primary,|_|()).is_err(),"neither unregistered snapshot supplies a body scope");
    let independent_support=LowerCtx {program:ctx.support_local_type_program,support_local_type_program:ctx.program,..ctx};
    assert!(with_new_operation(expr,independent_support,|_|()).unwrap().is_some(),
        "an alternative must independently prove the complete same emitting body and exact site");
}
