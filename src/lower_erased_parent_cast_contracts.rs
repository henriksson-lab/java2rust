//! Original-backed erased Object -> inherited carrier borrow/reuse contracts.
use super::*;
const SOURCE: &str = r#"
class P {
 abstract static class Base { int count; public int read(){return count;} }
 static class Child extends Base { public Child(){} }
 static Object make(){return new Child();}
 static int calls;
 static Object checked(boolean fail) throws Exception {
  calls++;if(fail)throw new Exception("checked");return new Child();
 }
 static int reuse(Object object){Base parent=(Base)object;return parent.read()+(object==null?1:0);}
 static Base temporary(boolean fail)throws Exception{return (Base)checked(fail);}
 static Base absent(){Object object=null;return (Base)object;}
 static int run(){return reuse(make());}
}
"#;
fn context(name: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    native_path_original_contracts::prepared_batch_method(batch, "P", name)
}
fn method_text(ctx: LowerCtx, method: &MethodDecl) -> String {
    let owner = ctx
        .program
        .types
        .iter()
        .find(|ty| Some(ty.name.as_str()) == ctx.current_type)
        .unwrap();
    emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(
            ctx.program,
            owner,
            method,
            ctx,
        ))],
    })
}
#[test]
fn original_erased_parent_cast_borrows_live_object_before_carrier_recovery() {
    let (ctx, _, method) = context("reuse");
    let text = method_text(ctx, method);
    eprintln!("ERASED_PARENT_REUSE {text}");
    assert!(!text.contains("compile_error!"), "{text}");
    assert!(
        !text.contains("let __java_erased_object_value = object;"),
        "recovery must not consume a reusable Object: {text}"
    );
    assert!(
        text.contains("let __java_erased_object_value = &object;"),
        "selected helper binds a borrow of original transport: {text}"
    );
    assert!(
        text.contains("downcast_ref") || text.contains("java_erased_object_downcast_ref"),
        "{text}"
    );
}
#[test]
fn original_erased_parent_cast_keeps_checked_temporary_alive_and_completes_once() {
    let (ctx, _, method) = context("temporary");
    let text = method_text(ctx, method);
    eprintln!("ERASED_PARENT_TEMPORARY {text}");
    assert!(!text.contains("compile_error!"), "{text}");
    assert_eq!(text.matches("::checked(").count(), 1, "getter once: {text}");
    assert!(
        text.contains('?') && !text.contains("??"),
        "actual checked completion: {text}"
    );
    assert!(
        text.contains("let __java_erased_object_value = &"),
        "temporary owner lives through block recovery: {text}"
    );
}
#[test]
fn original_erased_parent_cast_reports_actual_null_plan_without_false_parity_claim() {
    let (ctx, env, method) = context("absent");
    let statement = &method.body.as_ref().unwrap().statements[0];
    let text = method_text(ctx, method);
    // Actual null local must be inferred through full method scope. This
    // observational control records the existing behavior rather than inventing
    // a required carrier or silently asserting Java-null casts already work.
    eprintln!("ERASED_PARENT_NULL original_first={statement:?} initial_env={env:?} emitted={text}");
    assert!(
        !text.contains("compile_error!"),
        "natural cast plan required: {text}"
    );
    eprintln!(
        "ERASED_PARENT_NULL null_deref={} optional_map={}",
        text.contains("NullPointerException") || text.contains("Java null receiver"),
        text.contains(".map(")
    );
}
