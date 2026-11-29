//! Original-backed nullable array result diagnostics through full method lowering.
use super::*;

thread_local! {
    static OBSERVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
struct Observation;
impl Observation {
    fn begin() -> Self { OBSERVE.with(|value| assert!(!value.replace(true))); Self }
}
impl Drop for Observation {
    fn drop(&mut self) { OBSERVE.with(|value| value.set(false)); }
}
pub(super) fn record(
    stage: &str, expr: &Expr, env: &ShapeEnv, actual: &RustSlotShape,
    target: &RustSlotShape, ctx: LowerCtx,
) {
    if !OBSERVE.with(|value| value.get()) { return; }
    let Expr::ArrayAccess(array, _) = expr else { return; };
    let parent = infer_expr_shape_with_context(array, env, ctx.expr_shape_context());
    let indexed = indexed_read_shape_for_access_with_representations(&parent, ctx.facts, ctx.representations);
    eprintln!("NULL_CHILD_BRANCH stage={stage} owner={:?} method={:?} expr={expr:#?} generic_actual={actual:#?} parent={parent:#?} indexed_actual={indexed:#?} target={target:#?} direct_match={}",
        ctx.current_type, ctx.current_method,
        optional_argument_already_matches_target(actual, target, ctx));
}

#[test]
fn original_nullable_array_child_ternary_full_method_diagnostic() {
    for string in ["String", "java.lang.String"] {
        let source = format!(r#"
class P {{
 static {string}[] data = new {string}[] {{ null }};
 static {string}[] source() {{ return data; }}
 static {string} borrowed({string}[] values) {{
   return values == null ? null : values[0];
 }}
 static {string} owned() {{
   final {string}[] values = source();
   return values == null ? null : values[0];
 }}
}}
"#);
        let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", &source)]);
        for name in ["borrowed", "owned"] {
            let (ctx, _env, method) = native_path_original_contracts::prepared_batch_method(batch, "P", name);
            let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
            let signature = ctx.signatures.required_method_signature(owner, method);
            let target = signature.return_shape().unwrap();
            assert!(target.optional_element_type().is_some(), "natural nullable producer target: {target:#?}");
            // Full method entry constructs normal method/local/refinement,
            // liveness and return environments. Do not insert a guessed local
            // shape into the returned preparation environment.
            let observation = Observation::begin();
            let function = lower_method(ctx.program, owner, method, ctx);
            drop(observation);
            let text = emit::emit_file(&crate::rust_ir::RustFile {
                items: vec![crate::rust_ir::RustItem::Function(function)],
            });
            eprintln!("NULL_CHILD_DIAGNOSTIC spelling={string} owner={} method={name} return={target:#?} params={:#?} locals={:#?} text={text}",
                owner.name, signature.params(), signature.locals());
            assert!(!text.contains("compile_error!"), "meaningful admitted method rather than refusal: {text}");
            // R1 measured the short-name/owned case stripping None when its
            // actual java.lang.String spelling differed from target String.
            assert!(!text.contains("expect(\"Java null receiver\")"),
                "nullable indexed return must retain None: {text}");
            eprintln!("NULL_CHILD_DIAGNOSTIC spelling={string} method={name} eager_child_expect={}",
                text.contains("expect(\"Java null receiver\")"));
        }
    }
}
