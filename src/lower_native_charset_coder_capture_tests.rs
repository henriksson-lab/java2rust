use super::*;

#[test]
fn stored_coder_supplier_retains_the_original_header_at_both_boundaries() {
    let source = r#"
        import java.nio.charset.CharsetEncoder;
        import java.nio.charset.StandardCharsets;
        import java.util.function.Supplier;
        class CaptureProbe {
            static boolean run() {
                CharsetEncoder encoder = StandardCharsets.UTF_16LE.newEncoder();
                Supplier<CharsetEncoder> supplier = () -> encoder;
                return supplier.get() == encoder && supplier.get() == encoder;
            }
        }
    "#;
    let batch = native_path_original_contracts::prepared_original_batch(vec![("CaptureProbe.java", source)]);
    let (ctx, _, method) = native_path_original_contracts::prepared_batch_method(batch, "CaptureProbe", "run");
    let owner = find_context_type_decl_by_erased_name(ctx, "CaptureProbe").unwrap();
    let text = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(ctx.program, owner, method, ctx))],
    });
    let callback = text.find("Supplier::from_shared_fallible_fn").expect("stored Supplier");
    let closure = callback + text[callback..].find("move ||").expect("owning callback");
    assert!(text[callback..closure].contains("let encoder = std::clone::Clone::clone(&encoder)"), "{text}");
    assert!(text[closure..].contains("let mut encoder = std::clone::Clone::clone(&encoder)"), "{text}");
    assert_eq!(text.matches("java_builtin_charset_new_encoder(").count(), 1, "{text}");
}

#[test]
fn coder_capture_requires_the_current_owning_native_root() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let ctx = tests::lower_test_ctx_with_facts(facts);
    let env = ShapeEnv::new();
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        for synchronized in [false, true] {
            for nullable in [false, true] {
                let mut shape = RustSlotShape::for_storage(kind.java_type());
                if nullable {
                    shape.java_ty = crate::types::nullable_java_type(shape.java_ty);
                }
                shape.native_allocation = crate::storage_strategy::StoragePlacement::new(
                    synchronized, synchronized, synchronized,
                );
                assert!(native_charset_coder_callback_capture_reference(&shape, &env, ctx), "{shape:?}");
                let mut mismatched = shape.clone();
                mismatched.nominal_java_ty = Some(crate::parser::parse_hierarchy_type("fixture.Coder"));
                assert!(!native_charset_coder_callback_capture_reference(&mismatched, &env, ctx));
                shape.ownership = OwnershipShape::SharedBorrow;
                assert!(!native_charset_coder_callback_capture_reference(&shape, &env, ctx));
            }
        }
    }
    let mut shadowed = ShapeEnv::new();
    shadowed.insert_static_type_alias("CharsetEncoder", "fixture.CharsetEncoder");
    let short = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("CharsetEncoder"));
    assert!(!native_charset_coder_callback_capture_reference(&short, &shadowed, ctx));
}
