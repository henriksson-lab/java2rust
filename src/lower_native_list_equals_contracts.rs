//! Original-backed natural native List comparison diagnostics.
use super::*;

#[derive(Debug)]
struct Decision {
    stage: &'static str,
    detail: String,
}
thread_local! {
    static OBSERVED: std::cell::RefCell<Option<Vec<Decision>>> = const {
        std::cell::RefCell::new(None)
    };
}
struct Observe;
impl Observe {
    fn begin() -> Self {
        OBSERVED.with(|rows| assert!(rows.borrow_mut().replace(Vec::new()).is_none()));
        Self
    }
    fn take(self) -> Vec<Decision> {
        OBSERVED.with(|rows| rows.borrow_mut().take().unwrap())
    }
}
impl Drop for Observe {
    fn drop(&mut self) { OBSERVED.with(|rows| { rows.borrow_mut().take(); }); }
}
// detail MUST format values ALREADY selected by the natural code path. Never
// call lower_native_comparison_operand again to obtain diagnostic information.
pub(super) fn record(stage: &'static str, detail: impl FnOnce() -> String) {
    OBSERVED.with(|rows| {
        if let Some(rows) = rows.borrow_mut().as_mut() {
            rows.push(Decision { stage, detail: detail() });
        }
    });
}

const SOURCE: &str = r#"
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
class P {
    static final List<String> values = new ArrayList<>();
    static int events;
    static IllegalStateException sentinel = new IllegalStateException("sentinel");
    static List<String> get() { return values; }
    static boolean compare() { return get().equals(Arrays.asList("tail")); }
    static List<String> left(boolean missing) { events=events*10+1; return missing?null:get(); }
    static List<String> right(boolean fail) {
        events=events*10+2;
        if(fail) throw sentinel;
        return Arrays.asList("tail");
    }
    static boolean ordered(boolean missing, boolean fail) { return left(missing).equals(right(fail)); }
    static boolean nullArgument() { return get().equals(null); }
    static int run() {
        values.add("tail");
        if(!compare()) return 1;
        if(get()==Arrays.asList("tail")) return 2;
        if(get()!=get()) return 3;
        events=0;
        try { ordered(true,false); return 4; }
        catch(NullPointerException expected) { if(events!=12) return 5; }
        events=0;
        try { ordered(true,true); return 6; }
        catch(IllegalStateException expected) { if(expected!=sentinel||events!=12) return 7; }
        if(nullArgument()) return 8;
        return 0;
    }
}
"#;

#[test]
fn original_retained_list_equals_arrays_as_list_first_decline_diagnostic() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    for name in ["compare", "ordered"] {
        let (ctx, _uncompleted_env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", name);
        let owner = ctx.program.types.iter().find(|ty| Some(ty.name.as_str()) == ctx.current_type)
            .expect("actual original P owner");
        // Do not use _uncompleted_env to model locals. Full method entry
        // constructs the actual callable/local/refinement env of each read.
        let observe = Observe::begin();
        let function = lower_method(ctx.program, owner, method, ctx);
        let decisions = observe.take();
        let rust = emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] });
        eprintln!("LIST_EQUALS_DIAGNOSTIC method={name} original={:?} rust={rust}\n decisions={decisions:#?}", method.span);
        assert!(!decisions.is_empty(), "DIAGNOSTIC_NOT_WIRED: natural selector hooks required");
        if name == "compare" {
            // A pure syntax-only Vec/List packet is NOT the retained failure.
            assert!(decisions.iter().any(|row| row.stage == "comparison-entry"
                && row.detail.contains("shared: true")),
                "NONREPRODUCTION: no actual retained producer; no fullCLI fix claim: {decisions:#?}");
            assert!(decisions.iter().any(|row| row.stage.starts_with("refused-")
                || row.stage == "selected-value"),
                "must record an actual terminal natural decision, not inferred hypothetical refusal");
        }
    }
}


#[test]
fn original_list_equals_null_keeps_the_existing_early_receiver_check() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, _, method) = native_path_original_contracts::prepared_batch_method(batch, "P", "null_argument");
    let owner = ctx.program.types.iter().find(|ty| Some(ty.name.as_str()) == ctx.current_type).unwrap();
    let observe = Observe::begin();
    let function = lower_method(ctx.program, owner, method, ctx);
    let decisions = observe.take();
    let rust = emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] });
    assert!(decisions.is_empty(), "literal null is handled before container comparison: {decisions:?}");
    assert_eq!(rust.matches("P::get()").count(), 1, "receiver completes once: {rust}");
    assert!(rust.contains("NullPointerException") && rust.contains("; false"),
        "must check the Java receiver before returning false: {rust}");
    assert!(!rust.contains("compile_error!"), "{rust}");
}
