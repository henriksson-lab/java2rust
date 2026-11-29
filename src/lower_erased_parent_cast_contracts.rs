//! Original-backed erased Object -> inherited carrier borrow/reuse contracts.
use super::*;
const SOURCE: &str = r#"
class P {
 abstract static class Base { int count; public int read(){return count;} }
 static class Child extends Base { public Child(){} }
 static Object make(){return new Child();}
 static int calls;
 static final IllegalStateException sentinel = new IllegalStateException("checked-nullable");
 static Object nullableChecked(boolean fail,boolean missing) {
  calls++;if(fail)throw sentinel;return missing?null:new Child();
 }
 static Base nullableTemporary(boolean fail,boolean missing){return (Base)nullableChecked(fail,missing);}
 static int nullableReuse(boolean missing){
  Object object=nullableChecked(false,missing);Base parent=(Base)object;
  return object==null?(parent==null?0:1):parent.read();
 }
 static int nullableContract(){
  calls=0;
  if(nullableTemporary(false,true)!=null||calls!=1)return 1;
  if(nullableTemporary(false,false)==null||calls!=2)return 2;
  try{nullableTemporary(true,false);return 3;}
  catch(IllegalStateException error){if(error!=sentinel||calls!=3)return 4;}
  return nullableReuse(true)+nullableReuse(false);
 }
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
    let (ctx, _, method) = context("absent");
    let text = method_text(ctx, method);
    assert!(
        text.contains("Option<P_BaseValue>"),
        "natural nullable target ABI: {text}"
    );
    assert!(
        text.contains(".map("),
        "null cast joins existing complete nullable carrier: {text}"
    );
    assert!(
        !text.contains("NullPointerException")
            && !text.contains("Java null receiver")
            && !text.contains("compile_error!"),
        "null must not dereference or be refused: {text}"
    );
    assert!(
        text.contains("let __java_erased_object_value = &object;"),
        "borrow nullable original: {text}"
    );
}

#[test]
fn original_nullable_erased_parent_cast_preserves_checked_null_present_and_live_alias() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    for name in ["nullable_temporary", "nullable_reuse", "nullable_contract"] {
        let (ctx, _, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", name);
        let text = method_text(ctx, method);
        assert!(!text.contains("compile_error!"), "{text}");
        if name == "nullable_temporary" {
            assert!(
                text.contains("Option<P_BaseValue>"),
                "full nullable ABI: {text}"
            );
            assert_eq!(
                text.matches("::nullable_checked(").count(),
                1,
                "producer once: {text}"
            );
            assert!(
                text.contains('?') && !text.contains("??"),
                "complete real failure once: {text}"
            );
            assert!(
                text.contains(".map("),
                "null bypasses present recovery: {text}"
            );
            assert!(
                !text.contains("NullPointerException") && !text.contains("Java null receiver"),
                "{text}"
            );
        }
        if name == "nullable_reuse" {
            assert!(
                text.contains("let __java_erased_object_value = &object;"),
                "{text}"
            );
            assert!(
                !text.contains("let __java_erased_object_value = object;"),
                "live nullable alias: {text}"
            );
        }
    }
}
