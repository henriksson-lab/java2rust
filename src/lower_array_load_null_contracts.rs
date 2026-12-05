use super::native_path_original_contracts::{prepared_batch_method, prepared_original_batch};
use super::*;

const SOURCE: &str = r#"
class ArrayLoadSource {
    static char nested(byte[] data, int offset, int ignored, char[] alphabet) {
        return alphabet[data[offset]];
    }
    static int indexThrows() { throw new IllegalStateException("index"); }
    static char throwing(char[] value) { return value[indexThrows()]; }
    static char snapshot(char[] original) { return original[(original = new char[] {'z'})[0] - 'z']; }
    static char local(char[] original) { char[] kept = original; return kept[0]; }
    static int ints(int[] value, int position) { return value[position]; }
    static String refs(String[] value, int position) { return value[position]; }
    static byte bytes(byte[] value, int position) { return value[position]; }
    static boolean booleans(boolean[] value, int position) { return value[position]; }
    static short shorts(short[] value, int position) { return value[position]; }
    static long longs(long[] value, int position) { return value[position]; }
    static float floats(float[] value, int position) { return value[position]; }
    static double doubles(double[] value, int position) { return value[position]; }
    static void nullableInputs() {
        nested(null, 0, 0, null); throwing(null); snapshot(null); local(null);
        ints(null, -1); refs(null, -1); bytes(null, -1); booleans(null, -1);
        shorts(null, -1); longs(null, -1); floats(null, -1); doubles(null, -1);
    }
}
"#;

fn lower_original_method(
    batch: &'static native_path_original_contracts::PreparedOriginalBatch,
    name: &str,
) -> String {
    let (ctx, mut env, method) = prepared_batch_method(batch, "ArrayLoadSource", name);
    let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap()).unwrap();
    assert_eq!(owner.name, "ArrayLoadSource");
    assert!(
        owner
            .members
            .iter()
            .any(|member| matches!(member, Member::Method(found) if std::ptr::eq(found, method)))
    );
    let signature = ctx.signatures.required_method_signature(owner, method);
    let ctx = LowerCtx {
        parameter_null_diagnostics_enabled: true,
        current_return_shape: signature.return_shape(),
        ..ctx
    };
    let body = lower_block(method.body.as_ref().unwrap(), &mut env, true, ctx);
    emit::emit_expr(&RustExpr::Block {
        stmts: body,
        tail: None,
    })
}

#[test]
fn original_array_load_checks_keep_parameter_opcode_and_nested_index_provenance() {
    let batch = prepared_original_batch(vec![("ArrayLoadSource.java", SOURCE)]);
    let nested = lower_original_method(batch, "nested");
    let inner = nested
        .find("Cannot load from byte/boolean array because")
        .expect(&nested);
    let outer = nested
        .find("Cannot load from char array because")
        .expect(&nested);
    assert!(
        inner < outer,
        "nested index checks precede the outer null check: {nested}"
    );
    assert!(nested[inner..outer].contains("<parameter1>"), "{nested}");
    assert!(nested[outer..].contains("<parameter4>"), "{nested}");
    assert!(
        nested[inner..outer].contains("ArrayIndexOutOfBoundsException"),
        "inner bounds failure precedes outer null: {nested}"
    );
    assert!(
        !nested.contains("Java null receiver"),
        "both source-bound loads retain their own origin: {nested}"
    );

    let throwing = lower_original_method(batch, "throwing");
    assert_eq!(
        throwing.matches("::index_throws()").count(),
        1,
        "{throwing}"
    );
    assert!(
        throwing.find("::index_throws()").unwrap()
            < throwing.find("Cannot load from char array").unwrap(),
        "throwing index must finish first: {throwing}"
    );
    let snapshot = lower_original_method(batch, "snapshot");
    let capture = snapshot
        .find("let __java_array_read_allocation")
        .expect(&snapshot);
    let rebind = snapshot.find("original =").expect(&snapshot);
    let check = snapshot
        .find("Cannot load from char array")
        .expect(&snapshot);
    assert!(
        capture < rebind && rebind < check,
        "capture original reference, then rebind in index, then check captured reference: {snapshot}"
    );
    let local = lower_original_method(batch, "local");
    assert!(
        local.contains("Cannot load from char array") && local.contains("<local1>"),
        "bound local slot provenance: {local}"
    );
    for text in [&nested, &throwing, &snapshot, &local] {
        assert!(!text.contains("compile_error!"), "{text}");
    }
}

#[test]
fn original_array_load_opcode_families_use_source_descriptors() {
    let batch = prepared_original_batch(vec![("ArrayLoadSource.java", SOURCE)]);
    for (name, family) in [
        ("ints", "int"),
        ("refs", "object"),
        ("bytes", "byte/boolean"),
        ("booleans", "byte/boolean"),
        ("shorts", "short"),
        ("longs", "long"),
        ("floats", "float"),
        ("doubles", "double"),
    ] {
        let text = lower_original_method(batch, name);
        assert!(
            text.contains(&format!("Cannot load from {family} array because"))
                && text.contains("<parameter1>"),
            "{name}: {text}"
        );
        assert!(
            text.contains("ArrayIndexOutOfBoundsException"),
            "nonnull arrays retain bounds checking: {name}: {text}"
        );
        assert!(!text.contains("compile_error!"), "{name}: {text}");
    }
    let (ctx, env, method) = prepared_batch_method(batch, "ArrayLoadSource", "ints");
    let Stmt::Return(Some(Expr::ArrayAccess(array, _))) =
        &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("original load");
    };
    assert!(
        source_array_load_null_failure(
            array,
            &env,
            LowerCtx {
                parameter_null_diagnostics_enabled: false,
                ..ctx
            }
        )
        .is_none()
    );
    assert!(
        source_array_load_null_failure(
            &Expr::Var("unbound_staging_alias".into(), Default::default()),
            &env,
            LowerCtx {
                parameter_null_diagnostics_enabled: true,
                ..ctx
            }
        )
        .is_none(),
        "a generated spelling is not bound source provenance"
    );
}
