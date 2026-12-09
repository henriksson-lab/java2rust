use super::*;
use super::native_path_original_contracts::{prepared_batch_method, prepared_original_batch};

#[test]
fn original_checksum_membership_selects_inherited_and_overridden_bulk_methods() {
    let source = "
        import java.util.zip.Checksum;
        public class TestCrc {
            static class Parent {
                public void update(int value) {}
                public void update(byte[] bytes, int offset, int len) {
                    if (bytes != null && len > 0) bytes[offset] = 1;
                }
                public long getValue() { return 1; }
                public void reset() {}
            }
            interface Extended extends Checksum {}
            static class Implements extends Parent implements Extended {}
            static class Child extends Implements {
                public void update(byte[] bytes) {
                    if (bytes != null) super.update(bytes, 0, bytes.length);
                }
            }
            static class Unrelated {
                public void update(byte[] bytes, int offset, int len) {}
            }
            static int run() { return 0; }
        }
    ";
    let prepared = prepared_original_batch(vec![("TestCrc.java", source)]);
    let (ctx, _, _) = prepared_batch_method(prepared, "TestCrc", "run");
    let selected = crate::native_checksum_plan::retained_source_array_methods(
        ctx.support_local_type_program,
        ctx.facts,
        ctx.prepared_original_types,
        Some(ctx.source_emission),
    );
    let mut ids = selected.into_iter().map(|(owner, method)| {
        (owner.source_names.as_ref().unwrap().canonical.as_str(), method.params.len())
    }).collect::<Vec<_>>();
    ids.sort_unstable();
    assert_eq!(ids, [("TestCrc.Child", 1), ("TestCrc.Parent", 3)]);
}

#[test]
fn original_checksum_call_lowering_stages_all_six_native_overloads() {
    let source = "
        import java.nio.ByteBuffer;
        import java.util.zip.Checksum;
        public class TestCrc {
            static long run(Checksum c, byte[] bytes, ByteBuffer buffer) {
                c.update(257);
                c.update(bytes, 0, bytes.length);
                c.update(bytes);
                c.update(buffer);
                c.reset();
                return c.getValue();
            }
        }
    ";
    let prepared = prepared_original_batch(vec![("TestCrc.java", source)]);
    let (ctx, env, method) = prepared_batch_method(prepared, "TestCrc", "run");
    let names = [
        "update_int_result", "update_range_result", "update_array_result",
        "update_buffer_result", "reset_result", "get_value_result",
    ];
    let body = &method.body.as_ref().unwrap().statements;
    assert_eq!(body.len(), names.len());
    for (statement, expected) in body.iter().zip(names) {
        let expression = match statement {
            Stmt::Expr(expr) | Stmt::Return(Some(expr)) => expr,
            statement => panic!("unexpected source statement {statement:?}"),
        };
        let (value, _) = native_checksum_calls::lower(expression, &env, ctx, &ExprRefinements::default())
            .expect("exact original Checksum call");
        let text = emit::emit_expr(&value);
        assert!(text.contains(expected) && !text.contains("compile_error!"), "{expected}: {text}");
        assert!(text.contains("__java_checksum_receiver"), "{text}");
    }
}
