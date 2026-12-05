//! Checked native array casts must own a fallible callable ABI before emission.
//! These tests replay original source and solved signatures, rather than forcing
//! a Result mode on an isolated expression that the real method cannot return.
use super::native_path_original_contracts::{
    PreparedOriginalBatch, prepared_batch_method, prepared_original_batch,
};
use super::*;

fn owner_and_method(
    batch: &'static PreparedOriginalBatch,
    owner_name: &str,
    method_name: &str,
) -> (LowerCtx<'static>, &'static TypeDecl, &'static MethodDecl) {
    let (ctx, _, method) = prepared_batch_method(batch, owner_name, method_name);
    let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap())
        .expect("the actual owning source implementation");
    assert!(
        owner
            .members
            .iter()
            .any(|member| matches!(member, Member::Method(found) if std::ptr::eq(found, method)))
    );
    (ctx, owner, method)
}

fn lower_result_method(ctx: LowerCtx<'_>, owner: &TypeDecl, method: &MethodDecl) -> String {
    assert!(
        ctx.exceptions
            .method_plan(owner, method)
            .wrap_returns_in_result(),
        "actual callable exception plan, not a forced body mode: {}::{}",
        owner.name,
        method.name
    );
    let key = crate::usage::CallableKey::source_method_for_type(owner, method);
    assert!(
        ctx.callable_analysis.callable_returns_result(&key),
        "actual callgraph/signature contract: {}::{}",
        owner.name,
        method.name
    );
    let function = lower_method(ctx.program, owner, method, ctx);
    assert!(
        matches!(&function.return_type,
        Some(RustType::Generic { base, args }) if base == "Result" && args.len() == 2
            && matches!(&args[1], RustType::Named(name) if name == "JavaException")),
        "the whole emitted method must retain its Result boundary: {:?}",
        function.return_type
    );
    emit::emit_file(&RustFile {
        items: vec![RustItem::Function(function)],
    })
}

#[test]
fn original_cast_only_array_methods_own_result_boundaries_before_lowering() {
    let batch = prepared_original_batch(vec![(
        "castorigin/NativeImplicitCastProbe.java",
        include_str!("../tests/fixtures/NativeImplicitCastProbe.java"),
    )]);
    for name in ["bytes", "chars"] {
        let (ctx, owner, method) =
            owner_and_method(batch, "castorigin.NativeImplicitCastProbe", name);
        assert_eq!(
            owner.source_names.as_ref().unwrap().binary,
            "castorigin.NativeImplicitCastProbe"
        );
        let text = lower_result_method(ctx, owner, method);
        let signature = text.split('{').next().unwrap();
        assert!(
            signature.contains("Result<") && signature.contains("std::sync::Arc"),
            "{text}"
        );
        assert!(
            text.contains("java_erased_array_cast_clone_result::<") && text.contains("?"),
            "{text}"
        );
        assert!(
            !text.contains("uncaught Java exception") && !text.contains("compile_error!"),
            "{text}"
        );
    }
}

const EFFECTS_SOURCE: &str = r#"
package arraycasteffects;
class ArrayCastEffects {
    static byte[] checked(Object value) { return (byte[]) value; }
    static char[] characters(Object value) { return (char[]) value; }
    static byte[] forwarded(Object value) { return checked(value); }
    static byte[] handled(Object value) {
        try { return (byte[]) value; }
        catch (ClassCastException expected) { return null; }
    }
    static byte[] handledRuntime(Object value) {
        try { return (byte[]) value; }
        catch (RuntimeException expected) { return null; }
    }
    static byte[] handledException(Object value) {
        try { return (byte[]) value; }
        catch (Exception expected) { return null; }
    }
    static byte[] handledThrowable(Object value) {
        try { return (byte[]) value; }
        catch (Throwable expected) { return null; }
    }
    static byte[] unrelated(Object value) {
        try { return (byte[]) value; }
        catch (IllegalArgumentException other) { return null; }
    }
    static byte[] caughtForward(Object value) {
        try { return forwarded(value); }
        catch (ClassCastException expected) { return null; }
    }
    static byte[] nullValue() { return (byte[]) null; }
    static byte[] same(byte[] value) { return (byte[]) value; }
    static long numeric(int value) { return (long) value; }
    static void nullableInputs() {
        checked(null); characters(null); forwarded(null); handled(null);
        handledRuntime(null); handledException(null); handledThrowable(null);
        unrelated(null); caughtForward(null); same(null);
    }
}
"#;

#[test]
fn original_array_cast_effects_reach_forwarders_and_respect_scoped_handlers() {
    use crate::exception_plan::{FallibilityReason, plan_program_fallibility_with_cast_context};
    let batch = prepared_original_batch(vec![(
        "arraycasteffects/ArrayCastEffects.java",
        EFFECTS_SOURCE,
    )]);
    let (base, _, _) = owner_and_method(batch, "arraycasteffects.ArrayCastEffects", "checked");
    let effects = plan_program_fallibility_with_cast_context(
        base.program,
        base.call_graph,
        base.facts,
        Some(base.signatures),
        Some(base.representations),
    );
    for name in ["checked", "characters", "unrelated"] {
        let (ctx, owner, method) =
            owner_and_method(batch, "arraycasteffects.ArrayCastEffects", name);
        let key = crate::usage::CallableKey::source_method_for_type(owner, method);
        let callable = effects.callable(&key).expect("actual source callable");
        assert!(
            callable
                .reasons()
                .contains(&FallibilityReason::ClassCastThrow),
            "{name}: {callable:?}"
        );
        let text = lower_result_method(ctx, owner, method);
        assert!(
            !text.contains("uncaught Java exception") && !text.contains("compile_error!"),
            "{text}"
        );
    }
    let (ctx, owner, method) =
        owner_and_method(batch, "arraycasteffects.ArrayCastEffects", "forwarded");
    let key = crate::usage::CallableKey::source_method_for_type(owner, method);
    let callable = effects.callable(&key).unwrap();
    assert!(
        callable
            .reasons()
            .contains(&FallibilityReason::PropagatedFromCallee),
        "{callable:?}"
    );
    let text = lower_result_method(ctx, owner, method);
    assert!(
        text.contains("ArrayCastEffects::checked(") && text.contains("?"),
        "{text}"
    );
    assert!(
        !text.contains("uncaught Java exception") && !text.contains("compile_error!"),
        "{text}"
    );

    for name in [
        "handled",
        "handled_runtime",
        "handled_exception",
        "handled_throwable",
    ] {
        let (ctx, owner, method) =
            owner_and_method(batch, "arraycasteffects.ArrayCastEffects", name);
        let key = crate::usage::CallableKey::source_method_for_type(owner, method);
        let callable = effects.callable(&key).unwrap();
        assert!(
            !callable
                .reasons()
                .contains(&FallibilityReason::ClassCastThrow),
            "{name}: {callable:?}"
        );
        let function = lower_method(ctx.program, owner, method, ctx);
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(function)],
        });
        assert!(
            text.contains("Err(expected) if expected.is_instance"),
            "actual source handler for {name}: {text}"
        );
        assert!(
            text.contains("java_erased_array_cast_clone_result::<") && text.contains("?"),
            "{text}"
        );
        assert!(!text.contains("compile_error!"), "{text}");
    }
    let (ctx, owner, method) =
        owner_and_method(batch, "arraycasteffects.ArrayCastEffects", "caught_forward");
    let function = lower_method(ctx.program, owner, method, ctx);
    let text = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(function)],
    });
    assert!(
        text.contains("ArrayCastEffects::forwarded(") && text.contains("?"),
        "{text}"
    );
    assert!(
        text.contains("Err(expected) if expected.is_instance"),
        "{text}"
    );
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn original_null_identity_and_numeric_casts_do_not_gain_class_cast_effects() {
    use crate::exception_plan::{FallibilityReason, plan_program_fallibility_with_cast_context};
    let batch = prepared_original_batch(vec![(
        "arraycasteffects/ArrayCastEffects.java",
        EFFECTS_SOURCE,
    )]);
    let (base, _, _) = owner_and_method(batch, "arraycasteffects.ArrayCastEffects", "checked");
    let effects = plan_program_fallibility_with_cast_context(
        base.program,
        base.call_graph,
        base.facts,
        Some(base.signatures),
        Some(base.representations),
    );
    for name in ["null_value", "same", "numeric"] {
        let (ctx, owner, method) =
            owner_and_method(batch, "arraycasteffects.ArrayCastEffects", name);
        let key = crate::usage::CallableKey::source_method_for_type(owner, method);
        let callable = effects.callable(&key).expect("actual source callable");
        assert!(
            !callable
                .reasons()
                .contains(&FallibilityReason::ClassCastThrow),
            "{name}: {callable:?}"
        );
        let function = lower_method(ctx.program, owner, method, ctx);
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(function)],
        });
        assert!(!text.contains("compile_error!"), "{text}");
    }
}
