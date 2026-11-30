use super::*;

const SOURCE: &str = r#"
import java.util.Objects;
import java.util.function.IntUnaryOperator;
class Actor implements IntUnaryOperator {
 int calls;
 public int applyAsInt(int value){return value;}
 public boolean equals(Object other){calls++;return false;}
}
class P {
 static boolean nativeSame(IntUnaryOperator value){return value.equals(value);}
 static boolean nativeNull(IntUnaryOperator value){return value.equals(null);}
 static boolean nativeNegated(IntUnaryOperator value){return !value.equals(value);}
 static boolean nativeObjects(IntUnaryOperator value,IntUnaryOperator other){return Objects.equals(value,other);}
 static boolean nativeReference(IntUnaryOperator value,IntUnaryOperator other){return value==other;}
 static boolean sourceOverride(Actor value){return value.equals(null);}
}
"#;

fn returned(
    batch: &'static native_path_original_contracts::PreparedOriginalBatch,
    name: &str,
) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    let (ctx, env, method) =
        native_path_original_contracts::prepared_batch_method(batch, "P", name);
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("original return");
    };
    (ctx, env, expr)
}

#[test]
fn native_functional_equals_refuses_identity_without_original_virtual_dispatch() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    for name in [
        "native_same",
        "native_null",
        "native_negated",
        "native_objects",
    ] {
        let (ctx, env, expr) = returned(batch, name);
        let text = crate::emit::emit_expr(&lower_expr(expr, &env, ctx));
        assert!(text.contains("compile_error!"), "{name}: {text}");
        assert!(
            text.contains("original virtual dispatch metadata"),
            "{name}: {text}"
        );
        assert!(!text.contains("Default::default"), "{name}: {text}");
    }
}

#[test]
fn native_functional_equals_refusal_preserves_reference_operator_and_source_override() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, env, expr) = returned(batch, "native_reference");
    let text = crate::emit::emit_expr(&lower_expr(expr, &env, ctx));
    assert!(
        !text.contains("original virtual dispatch metadata"),
        "{text}"
    );
    assert!(!text.contains("compile_error!"), "{text}");

    let (ctx, env, expr) = returned(batch, "source_override");
    let Expr::Call {
        resolved: Some(call),
        ..
    } = expr
    else {
        panic!("selected SOURCE method")
    };
    assert_eq!(call.declaring_type, "Actor");
    assert_eq!(call.rust_name, "equals");
    let text = crate::emit::emit_expr(&lower_expr(expr, &env, ctx));
    assert!(
        !text.contains("original virtual dispatch metadata"),
        "{text}"
    );
    assert!(text.contains("equals"), "{text}");
}
