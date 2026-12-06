//! Actual owned SOURCE equality emission; native execution is a separate gate.
use super::*;

const SOURCE:&str=r#"class P {
    String value;
    static int evaluations;
    static String left(Exception error) { evaluations = evaluations * 10 + 1; return error.getMessage(); }
    static String right(Exception error) { evaluations = evaluations * 10 + 2; return error.getMessage(); }
    static boolean local(Exception error,String original) {
        if (original == null) return false;
        else return error.getMessage() == original;
    }
    boolean field(Exception error) {
        if (value == null) return false;
        else return error.getMessage() == value;
    }
    static boolean calls(Exception first,Exception second) { return left(first) == right(second); }
}"#;

fn emitted_method(batch:&'static PreparedOriginalBatch,name:&str)->String {
    let (ctx,_,method)=prepared_batch_method(batch,"P",name);
    let owner=ctx.program.types.iter().find(|ty|ty.name==ctx.current_type.unwrap()).unwrap();
    let function=lower_method(ctx.program,owner,method,ctx);
    emit::emit_file(&RustFile{items:vec![RustItem::Function(function)]})
}

#[test]
fn owned_native_text_identity_refines_local_reads_but_keeps_field_shells(){
    let batch=prepared_original_batch(vec![("P.java",SOURCE)]);
    let local=emitted_method(batch,"local");
    assert!(local.contains("java_reference_equals("),"native header identity path: {local}");
    assert!(local.contains("original.as_ref().unwrap()"),"actual nonnull nullable local read: {local}");
    assert!(!local.contains("unwrap().as_ref()"),"required String loan cannot acquire another Option map: {local}");
    assert!(!local.contains("__java_identity_text|"),"completed owners are not copied through a second optional snapshot: {local}");
    let (ctx,env,method)=prepared_batch_method(batch,"P","field");
    let Stmt::If{else_block:Some(else_block),..}=method.body.as_ref().unwrap().statements.last().unwrap()else{panic!("actual field guard")};
    let Stmt::Return(Some(Expr::Binary{left,right,..}))=&else_block.statements[0]else{panic!("actual field equality")};
    let field=if matches!(right.as_ref(),Expr::Var(..)){right.as_ref()}else{left.as_ref()};
    let Expr::Var(name,_)=field else{panic!("bare SOURCE field")};
    let shape=equality_operand_shape(field,&env,ctx,ctx.expr_shape_context());
    let refined=refine_equality_operand_shape(field,shape.clone(),&env,ctx,&ExprRefinements::default().with_non_null_local(name));
    assert!(shape.optional_element_type().is_some(),"actual field storage remains nullable");
    assert_eq!(shape,refined,"a branch proof does not unwrap field storage");
    let field=emitted_method(batch,"field");
    assert!(field.contains("java_reference_equals("),"{field}");
    assert!(!field.contains("unwrap().as_ref()"),"{field}");
    for text in [&local,&field]{
        assert!(!text.contains("JavaString::from_payload"),"identity must retain the original String allocation: {text}");
        assert!(!text.contains("scalar_string("),"identity cannot scalarize UTF-16: {text}");
    }
}

#[test]
fn owned_native_text_identity_completes_checked_operands_once_left_to_right(){
    let batch=prepared_original_batch(vec![("P.java",SOURCE)]);
    let text=emitted_method(batch,"calls");
    assert!(text.contains("java_reference_equals("),"{text}");
    for call in ["P::left(","P::right("]{
        assert_eq!(text.matches(call).count(),1,"each effectful source producer executes once: {text}");
    }
    assert!(text.find("P::left(").unwrap()<text.find("P::right(").unwrap(),"complete LHS before RHS: {text}");
    assert!(text.find("P::right(").unwrap()<text.find("java_reference_equals(").unwrap(),"both owning snapshots precede identity: {text}");
    assert!(!text.contains("??"),"checked calls complete once: {text}");
    assert!(!text.contains("__java_identity_text|"),"no second map over a completed optional owner: {text}");
    assert!(!text.contains("JavaString::from_payload"),"no fresh payload owner: {text}");
    assert!(!text.contains("compile_error!"),"{text}");
}
