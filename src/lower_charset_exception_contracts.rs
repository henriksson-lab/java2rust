use super::native_path_original_contracts::{prepared_batch_method, prepared_original_batch};
use super::*;

#[test]
fn actual_charset_source_shadow_birth_allocates_before_native_throwable_upcast() {
    let batch = prepared_original_batch(vec![(
        "NativeCharsetExceptionProbe.java",
        include_str!("../tests/fixtures/NativeCharsetExceptionProbe.java"),
    )]);
    let (ctx, mut env, method) = prepared_batch_method(batch, "NativeCharsetExceptionProbe", "run");
    let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap()).unwrap();
    assert_eq!(owner.name, "NativeCharsetExceptionProbe");
    let signature = ctx.signatures.required_method_signature(owner, method);
    let ctx = LowerCtx {
        current_return_shape: signature.return_shape(),
        ..ctx
    };
    let body = lower_block(method.body.as_ref().unwrap(), &mut env, true, ctx);
    let text = emit::emit_expr(&RustExpr::Block {
        stmts: body,
        tail: None,
    });
    for name in ["UnsupportedCharsetException", "IllegalCharsetNameException"] {
        let plain = format!("Into::<JavaException>::into({name}::new()");
        assert!(
            !text.contains(&plain),
            "fresh payload must first acquire SOURCE header: {text}"
        );
        let allocated = format!("std::sync::Arc::new({name}::new(");
        assert!(
            text.contains(&allocated),
            "canonical SOURCE allocation for {name}: {text}"
        );
    }
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn illegal_state_empty_initializer_and_text_contract_keep_backend_authority() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    assert!(!crate::class_initialization::native_prerequisite_is_ready(
        "java.lang.IllegalStateException"
    ));
    assert!(
        crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(
            "java.lang.IllegalStateException",
            &facts
        )
    );
    for owner in ["IllegalStateException", "foreign.IllegalStateException"] {
        assert!(
            !crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(
                owner, &facts
            )
        );
    }
    let parsed =
        crate::parser::parse_java_source("package java.lang; class IllegalStateException {}");
    let mut changed = facts.clone();
    changed.extend_from(crate::resolve::declaration_facts_from_program(
        &parsed.program,
    ));
    assert!(
        !crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(
            "java.lang.IllegalStateException",
            &changed
        )
    );
    let mut changed = facts;
    changed
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.IllegalStateException".into(),
            rust_type_name: "CustomState".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(
        !crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(
            "java.lang.IllegalStateException",
            &changed
        )
    );
}
