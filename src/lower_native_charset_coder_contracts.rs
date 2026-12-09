//! Real original selection and physical root contracts; no SOURCE factory grant.
use super::super::native_path_original_contracts::{
    prepared_batch_method, prepared_original_batch,
};
use super::*;
const NULL_ARGUMENTS: &str = r#"import java.nio.charset.*;
class CoderNullArguments {
 static void require(boolean value) {}
 static boolean legal(CharsetEncoder encoder){return encoder.isLegalReplacement(null);}
 static boolean legalTyped(CharsetEncoder encoder, byte[] value){return encoder.isLegalReplacement(value);}
 static boolean sequence(CharsetEncoder encoder){return encoder.canEncode(null);}
 static boolean castSequence(CharsetEncoder encoder){return encoder.canEncode((CharSequence)null);}
 static void nested(CharsetEncoder encoder){require(encoder.isLegalReplacement(null));}
}
"#;

#[test]
fn actual_coder_packet_null_predicate_resolves_before_physical_runtime_selection() {
    let source = include_str!("../tests/fixtures/native_charset_coders/CharsetCodersProbe.java");
    let batch = prepared_original_batch(vec![("CharsetCodersProbe.java", source)]);
    let (ctx, env, _) = prepared_batch_method(batch, "CharsetCodersProbe", "verify");
    // Use the immutable, TYPE-bound pre-resolution namespace rather than the
    // helper's already resolved program or its post-semantic physical facts.
    let raw = ctx.prepared_original_types.unwrap().namespace();
    let mut before = 0;
    crate::semantic_analysis::walk_program_exprs(raw, &mut |expr| {
        if let Expr::Call {
            name,
            args,
            resolved,
            ..
        } = expr
            && name == "require"
            && matches!(args.as_slice(), [Expr::Call { name, args, resolved: None, .. }]
                if name == "isLegalReplacement" && matches!(args.as_slice(), [Expr::Literal(Literal::Null)]))
        {
            assert!(
                resolved.is_none(),
                "raw SOURCE invocation cannot carry a previous successful selection"
            );
            before += 1;
        }
    });
    assert_eq!(before, 1, "actual measured null predicate branch");
    let early =
        crate::effective_external_facts_with_stdlib(&crate::facts::FactSet::default(), None);
    assert!(!early.java_string_identity_representation);
    assert!(provider::selected(Kind::Encoder.owner(), &early).is_none());
    assert!(
        provider::selected_in_env(&Kind::Encoder.java_type(), env.type_env(), &early).is_none()
    );
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        raw,
        crate::diagnostics::DiagnosticBag::new(),
        ctx.source_symbols,
        &early,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "whole actual packet: {:?}",
        resolved.diagnostics
    );
    let mut proven = 0;
    crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
        if let Expr::Call {
            name,
            args,
            resolved: Some(call),
            ..
        } = expr
            && name == "require"
            && matches!(args.as_slice(), [Expr::Call { name, args, resolved: None, .. }]
                if name == "isLegalReplacement" && matches!(args.as_slice(), [Expr::Literal(Literal::Null)]))
        {
            assert!(call.invocation_is_consistent());
            assert_eq!(
                call.arg_target_types,
                vec![JavaType::Primitive(PrimitiveType::Boolean)]
            );
            assert_eq!(call.return_type, JavaType::Void);
            assert!(
                call.invocation.is_some(),
                "actual SOURCE applicability evidence"
            );
            proven += 1;
        }
    });
    assert_eq!(proven, 1);
    // Logical result publication cannot turn on runtime carrier readiness.
    assert!(!early.java_string_identity_representation);
    assert!(provider::selected(Kind::Encoder.owner(), &early).is_none());
}

#[test]
fn null_coder_arguments_resolve_only_unique_current_reference_descriptors() {
    let batch = prepared_original_batch(vec![("CoderNullArguments.java", NULL_ARGUMENTS)]);
    // The production-equivalent prepared resolver must prove the enclosing
    // SOURCE require(boolean) invocation, not merely lower an unresolved call.
    let (ctx, env, _) = prepared_batch_method(batch, "CoderNullArguments", "nested");
    let null = JavaType::Unknown("null".into());
    let boolean = JavaType::Primitive(PrimitiveType::Boolean);
    let query = |receiver: &JavaType,
                 name: &str,
                 args: &[JavaType],
                 scope: &crate::types::TypeEnv,
                 facts: &crate::facts::FactSet| {
        provider::null_argument_return_type(receiver, name, args, scope, facts)
    };
    for name in ["isLegalReplacement", "is_legal_replacement", "canEncode"] {
        assert_eq!(
            query(
                &Kind::Encoder.java_type(),
                name,
                &[null.clone()],
                env.type_env(),
                ctx.facts
            ),
            Some(boolean.clone()),
            "{name}"
        );
    }
    assert!(
        query(
            &Kind::Encoder.java_type(),
            "encode",
            &[null.clone(), null.clone(), null.clone()],
            env.type_env(),
            ctx.facts
        )
        .is_none(),
        "null is never boolean endOfInput"
    );
    assert!(
        query(
            &Kind::Encoder.java_type(),
            "isLegalReplacement",
            &[JavaType::Unknown("unproved".into())],
            env.type_env(),
            ctx.facts
        )
        .is_none()
    );
    assert!(
        query(
            &Kind::Encoder.java_type(),
            "encode",
            &[
                null.clone(),
                JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))),
                boolean.clone()
            ],
            env.type_env(),
            ctx.facts
        )
        .is_none()
    );
    let mut binder = env.type_env().clone();
    binder.insert_type_param_declaration("java", None);
    assert!(
        query(
            &Kind::Encoder.java_type(),
            "isLegalReplacement",
            &[null.clone()],
            &binder,
            ctx.facts
        )
        .is_none()
    );
    let mut foreign = env.type_env().clone();
    foreign.insert_static_type_alias("CharsetEncoder", "foreign.CharsetEncoder");
    assert!(
        query(
            &crate::parser::parse_hierarchy_type("CharsetEncoder"),
            "isLegalReplacement",
            &[null.clone()],
            &foreign,
            ctx.facts
        )
        .is_none()
    );
    let mut facts = ctx.facts.clone();
    let mut effect = facts
        .external_lookup_index()
        .external_api_effect_for_call(
            Some(Kind::Encoder.owner()),
            "isLegalReplacement",
            &[JavaType::Array(Box::new(JavaType::Primitive(
                PrimitiveType::Byte,
            )))],
        )
        .unwrap()
        .clone();
    effect.provenance = crate::facts::FactProvenance::UserOverride;
    effect.return_type = None;
    facts.external_api_effect_facts.push(effect);
    assert!(
        query(
            &Kind::Encoder.java_type(),
            "isLegalReplacement",
            &[null],
            env.type_env(),
            &facts
        )
        .is_none(),
        "incomplete selected effect cannot donate the builtin result"
    );
}

#[test]
fn null_sequence_arguments_keep_concrete_selected_slots_for_generic_runtime_inputs() {
    let batch = prepared_original_batch(vec![("CoderNullArguments.java", NULL_ARGUMENTS)]);
    for name in ["sequence", "cast_sequence"] {
        let (ctx, env, method) = prepared_batch_method(batch, "CoderNullArguments", name);
        let expr = returned(method);
        let (value, _) = lower(expr, &env, ctx, &ExprRefinements::default())
            .expect("actual original null CharSequence METHOD");
        let text = emit::emit_expr(&value);
        let stage = text
            .lines()
            .find(|line| line.contains("let __java_coder_argument_0"))
            .unwrap_or_else(|| panic!("missing argument stage: {text}"));
        assert!(
            stage.contains(": Option<") && stage.contains("CharSequence"),
            "generic None must retain concrete selected slot: {text}"
        );
        assert!(
            text.contains("can_encode_sequence(")
                && text.contains(".as_ref()")
                && text.contains('?')
                && !text.contains("compile_error!"),
            "{text}"
        );
    }
}
const SOURCE: &str = r#"import java.nio.charset.*;
class CoderBuiltin {
 CharsetEncoder encoder; CharsetDecoder decoder;
 static CharsetEncoder fresh(){return StandardCharsets.UTF_16LE.newEncoder();}
 static CharsetDecoder freshDecoder(){return StandardCharsets.UTF_8.newDecoder();}
 static CharsetEncoder dynamic(Charset charset){return charset.newEncoder();}
 static CharsetEncoder byName(){return Charset.forName("UTF-8").newEncoder();}
 static CharsetEncoder defaults(){return Charset.defaultCharset().newEncoder();}
 static CharsetDecoder defaultDecoder(){return Charset.defaultCharset().newDecoder();}
 static Charset defaultPrefix() throws Exception {return null;}
 static CharsetEncoder defaultQualifiedValue() throws Exception {return defaultPrefix().defaultCharset().newEncoder();}
 static Charset origin(CharsetEncoder coder){return coder.charset();}
 static float ratio(CharsetEncoder coder){return coder.maxBytesPerChar();}
 static Charset held;
 static void store(Charset value){held=value;}
 static Charset read(){return held;}
 static Charset flow(CharsetEncoder coder){Charset value=coder.charset(); store(value); return read();}
 static Charset direct(CharsetEncoder coder){store(coder.charset()); return held;}
 static Charset untouched(){return StandardCharsets.UTF_8;}
 static Charset isolatedEncoderOrigin; static Charset isolatedDecoderOrigin;
 static void encoderSink(Charset value){isolatedEncoderOrigin=value;}
 static void decoderSink(Charset value){isolatedDecoderOrigin=value;}
 static Charset encoderOrigin(){return isolatedEncoderOrigin;}
 static Charset decoderOrigin(){return isolatedDecoderOrigin;}
 static void isolatedEncoder(CharsetEncoder coder){encoderSink(coder.charset());}
 static void isolatedDecoder(CharsetDecoder coder){decoderSink(coder.detectedCharset());}
 static StandardCharsets prefix() throws Exception {return null;}
 static CharsetEncoder qualifiedValue() throws Exception {return prefix().UTF_8.newEncoder();}
 static CharsetEncoder ascii(){return StandardCharsets.US_ASCII.newEncoder();}
 static CharsetEncoder latin(){return StandardCharsets.ISO_8859_1.newEncoder();}
 static CharsetEncoder utf16(){return StandardCharsets.UTF_16.newEncoder();}
 static CharsetEncoder bigEndian(){return StandardCharsets.UTF_16BE.newEncoder();}
}
"#;
fn returned(method: &MethodDecl) -> &Expr {
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual caller")
    };
    expr
}
#[test]
fn builtin_coder_factories_require_current_standard_field_and_method_receipts() {
    let batch = prepared_original_batch(vec![("CoderBuiltin.java", SOURCE)]);
    for (name, function, profile, kind) in [
        (
            "fresh",
            "java_builtin_charset_new_encoder",
            "Utf16Le",
            Kind::Encoder,
        ),
        (
            "fresh_decoder",
            "java_builtin_charset_new_decoder",
            "Utf8",
            Kind::Decoder,
        ),
    ] {
        let (ctx, env, method) = prepared_batch_method(batch, "CoderBuiltin", name);
        let expr = returned(method);
        let actual = shape(expr, &env, ctx).expect("actual field6 factory");
        assert_eq!(actual.java_ty, kind.java_type());
        let (value, actual) = lower(expr, &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(
            text.contains(function) && text.contains(profile) && !text.contains("compile_error!"),
            "{text}"
        );
        assert_eq!(
            emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations
            )),
            kind.physical(false)
        );
        assert_eq!(
            rust_type_for_slot_with_facts(&actual, ctx.facts),
            rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations
            ),
            "factory producer has one schema in both renderer entrypoints"
        );
        let Expr::Call {
            receiver: Some(constant),
            ..
        } = expr
        else {
            unreachable!()
        };
        let mut field =
            native_charset_builtin::shape(constant, ctx).expect("actual sealed FIELD producer");
        field.dispatch = DispatchShape::JvmReference;
        assert!(
            emit::emit_type(&rust_type_for_slot_with_facts(&field, ctx.facts))
                .contains("compile_error!"),
            "builtin native witness cannot enter a JVM carrier"
        );
        let mut sync = actual.clone();
        sync.native_allocation = crate::storage_strategy::StoragePlacement::new(false, false, true);
        let (value, actual) =
            lower_for_slot(expr, &env, ctx, &ExprRefinements::default(), &sync).unwrap();
        let text = emit::emit_expr(&value);
        assert!(
            text.contains(if kind == Kind::Encoder {
                "java_builtin_charset_new_sync_encoder"
            } else {
                "java_builtin_charset_new_sync_decoder"
            }),
            "new owner born in required domain: {text}"
        );
        assert_eq!(
            emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations
            )),
            kind.physical(true)
        );
        let mut edited = method.clone();
        edited
            .body
            .as_mut()
            .unwrap()
            .statements
            .push(Stmt::Return(None));
        let stale = LowerCtx {
            current_method_decl: Some(&edited),
            ..ctx
        };
        let (value, _) = lower(expr, &env, stale, &ExprRefinements::default()).unwrap();
        assert!(
            emit::emit_expr(&value).contains("compile_error!"),
            "same original ID cannot donate changed frame"
        );
    }
    for (name, variant) in [
        ("ascii", "UsAscii"),
        ("latin", "Iso8859_1"),
        ("utf16", "Utf16"),
        ("big_endian", "Utf16Be"),
    ] {
        let (ctx, env, method) = prepared_batch_method(batch, "CoderBuiltin", name);
        let (value, _) = lower(returned(method), &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(
            text.contains(&format!("JavaBuiltinCoderProfile::{variant}"))
                && !text.contains("compile_error!"),
            "{name}: {text}"
        );
    }
    let (ctx, env, method) = prepared_batch_method(batch, "CoderBuiltin", "qualified_value");
    let (value, _) = lower(returned(method), &env, ctx, &ExprRefinements::default()).unwrap();
    let text = emit::emit_expr(&value);
    assert_eq!(
        text.matches("CoderBuiltin::prefix(").count(),
        1,
        "static FIELD VALUE qualifier completes once: {text}"
    );
    assert!(
        text.contains("JavaBuiltinCoderProfile::Utf8")
            && text.contains('?')
            && !text.contains("ok_or_else"),
        "null static qualifier is not dereferenced: {text}"
    );
    for name in ["dynamic", "by_name"] {
        let (ctx, env, method) = prepared_batch_method(batch, "CoderBuiltin", name);
        assert!(shape(returned(method), &env, ctx).is_none());
        let (value, _) = lower(returned(method), &env, ctx, &ExprRefinements::default())
            .expect("explicit native factory boundary");
        let text = emit::emit_expr(&value);
        assert!(
            text.contains("compile_error!") && !text.contains("UnsupportedOperationException"),
            "unimplemented is not an invented original exception: {text}"
        );
    }
}
#[test]
fn native_default_coder_factory_uses_its_current_method_and_utf8_profile() {
    let batch = prepared_original_batch(vec![("CoderBuiltin.java", SOURCE)]);
    for (name, kind, local, sync) in [
        ("defaults", Kind::Encoder, "java_builtin_charset_new_encoder", "java_builtin_charset_new_sync_encoder"),
        ("default_decoder", Kind::Decoder, "java_builtin_charset_new_decoder", "java_builtin_charset_new_sync_decoder"),
    ] {
        let (ctx, env, method) = prepared_batch_method(batch, "CoderBuiltin", name);
        let expr = returned(method);
        let actual = shape(expr, &env, ctx).expect("current default Charset METHOD and factory");
        assert_eq!(actual.java_ty, kind.java_type());
        let (value, _) = lower(expr, &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(text.contains(local) && text.contains("JavaBuiltinCoderProfile::Utf8")
            && !text.contains("compile_error!"), "{text}");
        let mut sync_shape = actual;
        sync_shape.native_allocation = crate::storage_strategy::StoragePlacement::new(false, false, true);
        let (value, produced) = lower_for_slot(expr, &env, ctx, &ExprRefinements::default(), &sync_shape).unwrap();
        let text = emit::emit_expr(&value);
        assert!(text.contains(sync) && text.contains("JavaBuiltinCoderProfile::Utf8")
            && !text.contains("compile_error!"), "{text}");
        assert_eq!(
            emit::emit_type(&rust_type_for_slot_with_facts(&produced, ctx.facts)), kind.physical(true)
        );
    }

    let (ctx, env, method) = prepared_batch_method(batch, "CoderBuiltin", "default_qualified_value");
    let (value, _) = lower(returned(method), &env, ctx, &ExprRefinements::default()).unwrap();
    let text = emit::emit_expr(&value);
    let qualifier = text.find("CoderBuiltin::default_prefix(").expect("VALUE qualifier");
    let factory = text.find("java_builtin_charset_new_encoder(").expect("native factory");
    assert_eq!(text.matches("CoderBuiltin::default_prefix(").count(), 1, "{text}");
    assert!(qualifier < factory && text.contains('?') && !text.contains("ok_or_else")
        && !text.contains("compile_error!"), "{text}");
}

#[test]
fn native_coder_supplier_public_result_is_nullable_without_callers() {
    let source = r#"
        import java.nio.charset.CharsetEncoder;
        import java.util.function.Supplier;

        public final class CoderFallback {
            public static CharsetEncoder retainOrGet(
                CharsetEncoder encoder, Supplier<CharsetEncoder> supplier) {
                return encoder != null ? encoder : supplier.get();
            }
        }
    "#;
    let batch = prepared_original_batch(vec![("CoderFallback.java", source)]);
    let (ctx, _, method) = prepared_batch_method(batch, "CoderFallback", "retain_or_get");
    let owner = &ctx.program.types[0];
    let params = ctx.signatures.method_param_plans(owner, method).unwrap();
    let callback = params[1].shape();
    let result = RustSlotShape::native_child_type_at_path(&callback.java_ty, &[0]).unwrap();
    assert!(
        matches!(result, JavaType::Nullable(_)),
        "original unannotated Supplier result: {callback:?}",
    );
    let callable = crate::item_assembly::source_method_callback_param_type(
        owner, method, 1, callback, ctx.signatures, ctx.facts, Some(ctx.representations),
        false, Some(*ctx.callable_analysis),
    ).expect("inline Supplier parameter");
    let text = emit::emit_type(&callable);
    assert!(
        text.contains("Result<Option<JavaLocalCharsetEncoder>, JavaException>"),
        "{text}",
    );
}

#[test]
fn builtin_coder_root_slots_and_origin_views_preserve_domain_and_namespace() {
    let batch = prepared_original_batch(vec![("CoderBuiltin.java", SOURCE)]);
    let (ctx, env, method) = prepared_batch_method(batch, "CoderBuiltin", "origin");
    let actual =
        shape(returned(method), &env, ctx).expect("actual original coder charset accessor");
    assert!(matches!(actual.view, ViewShape::NativeCharsetReference(_)));
    assert!(actual.optional_element_type().is_some());
    assert_eq!(
        emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &actual,
            ctx.facts,
            ctx.representations
        )),
        "Option<JavaLocalCharset>"
    );
    let expression = crate::expr_shape::infer_expr_shape_with_context(
        returned(method),
        &env,
        ctx.expr_shape_context(),
    );
    assert!(
        matches!(expression.view, ViewShape::NativeCharsetReference(_)),
        "expression seed precedes lower: {expression:?}"
    );
    let owner = ctx
        .program
        .types
        .iter()
        .find(|ty| ty.name == "CoderBuiltin")
        .unwrap();
    for name in ["origin", "flow", "direct", "read"] {
        let (flow_ctx, _, flow) = prepared_batch_method(batch, "CoderBuiltin", name);
        let signature = flow_ctx.signatures.required_method_signature(owner, flow);
        assert!(
            matches!(
                signature.return_shape().unwrap().view,
                ViewShape::NativeCharsetReference(_)
            ),
            "{name}: {:?}",
            signature.return_shape()
        );
    }
    let (flow_ctx, _, flow) = prepared_batch_method(batch, "CoderBuiltin", "flow");
    let signature = flow_ctx.signatures.required_method_signature(owner, flow);
    assert!(
        signature
            .locals()
            .iter()
            .any(|local| matches!(local.shape().view, ViewShape::NativeCharsetReference(_))),
        "actual accessor local: {signature:?}"
    );
    let (_, _, store) = prepared_batch_method(batch, "CoderBuiltin", "store");
    let signature = ctx.signatures.required_method_signature(owner, store);
    assert!(
        matches!(
            signature.params()[0].shape().view,
            ViewShape::NativeCharsetReference(_)
        ),
        "actual callee formal: {signature:?}"
    );
    let field = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "held" => Some(field),
            _ => None,
        })
        .unwrap();
    assert!(
        matches!(
            ctx.signatures
                .field_shape_for_declared_field(owner, field)
                .unwrap()
                .view,
            ViewShape::NativeCharsetReference(_)
        ),
        "actual retained field"
    );
    let (_, _, untouched) = prepared_batch_method(batch, "CoderBuiltin", "untouched");
    assert!(
        !matches!(
            ctx.signatures
                .required_method_signature(owner, untouched)
                .return_shape()
                .unwrap()
                .view,
            ViewShape::NativeCharsetReference(_)
        ),
        "unconnected descriptor remains leaf"
    );
    for (sink, getter, field) in [
        ("encoder_sink", "encoder_origin", "isolated_encoder_origin"),
        ("decoder_sink", "decoder_origin", "isolated_decoder_origin"),
    ] {
        let (_, _, sink_method) = prepared_batch_method(batch, "CoderBuiltin", sink);
        let sink_signature = ctx.signatures.required_method_signature(owner, sink_method);
        assert!(
            matches!(
                sink_signature.params()[0].shape().view,
                ViewShape::NativeCharsetReference(_)
            ),
            "isolated nested accessor must seed its formal without a donor local: {sink_signature:?}"
        );
        let (_, _, getter_method) = prepared_batch_method(batch, "CoderBuiltin", getter);
        assert!(
            matches!(
                ctx.signatures
                    .required_method_signature(owner, getter_method)
                    .return_shape()
                    .unwrap()
                    .view,
                ViewShape::NativeCharsetReference(_)
            ),
            "isolated accessor field/getter retains its view: {getter}"
        );
        let declaration = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Field(f) if f.name == field => Some(f),
                _ => None,
            })
            .unwrap();
        assert!(
            matches!(
                ctx.signatures
                    .field_shape_for_declared_field(owner, declaration)
                    .unwrap()
                    .view,
                ViewShape::NativeCharsetReference(_)
            ),
            "isolated field {field}"
        );
    }
    for sync in [false, true] {
        for ownership in [
            OwnershipShape::Owned,
            OwnershipShape::SharedBorrow,
            OwnershipShape::MutableBorrow,
        ] {
            for borrow_target in [
                crate::slot_shape::BorrowTarget::Payload,
                crate::slot_shape::BorrowTarget::Carrier,
            ] {
                let mut access = actual.clone();
                access.native_allocation =
                    crate::storage_strategy::StoragePlacement::new(false, false, sync);
                access.ownership = ownership;
                access.borrow_target = borrow_target;
                let plain = rust_type_for_slot_with_facts(&access, ctx.facts);
                let contextual = rust_type_for_slot_with_facts_and_representations(
                    &access,
                    ctx.facts,
                    ctx.representations,
                );
                assert_eq!(
                    plain, contextual,
                    "access domain/nullable/borrow has one physical schema: {access:?}"
                );
                let text = emit::emit_type(&plain);
                assert!(
                    text.contains(if sync {
                        "JavaSyncCharset"
                    } else {
                        "JavaLocalCharset"
                    }) && !text.contains("compile_error!"),
                    "{text}"
                );
            }
        }
    }
    let mut invalid_jvm = actual.clone();
    invalid_jvm.dispatch = DispatchShape::JvmReference;
    assert!(
        emit::emit_type(&rust_type_for_slot_with_facts(&invalid_jvm, ctx.facts))
            .contains("compile_error!"),
        "access-only native receipt cannot enter JVM carrier"
    );
    let mut ordinary_jvm = RustSlotShape::for_storage(Kind::Encoder.java_type());
    ordinary_jvm.dispatch = DispatchShape::JvmReference;
    assert_eq!(
        rust_type_for_slot_with_facts(&ordinary_jvm, ctx.facts),
        crate::execution_world::jvm_reference_rust_type(),
        "ordinary JVM carrier stays JVM"
    );
    for kind in Kind::ALL {
        for sync in [false, true] {
            let mut slot =
                RustSlotShape::for_storage(crate::types::nullable_java_type(kind.java_type()));
            slot.native_allocation =
                crate::storage_strategy::StoragePlacement::new(false, false, sync);
            for ownership in [
                OwnershipShape::Owned,
                OwnershipShape::SharedBorrow,
                OwnershipShape::MutableBorrow,
            ] {
                for borrow_target in [
                    crate::slot_shape::BorrowTarget::Payload,
                    crate::slot_shape::BorrowTarget::Carrier,
                ] {
                    let mut loan = slot.clone();
                    loan.ownership = ownership;
                    loan.borrow_target = borrow_target;
                    assert_eq!(
                        rust_type_for_slot_with_facts(&loan, ctx.facts),
                        rust_type_for_slot_with_facts_and_representations(
                            &loan,
                            ctx.facts,
                            ctx.representations
                        ),
                        "coder domain/nullable/borrow has one physical schema: {loan:?}"
                    );
                }
            }
            assert_eq!(
                emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                    &slot,
                    ctx.facts,
                    ctx.representations
                )),
                format!("Option<{}>", kind.physical(sync))
            );
            let mut binder = env.type_env().clone();
            binder.insert_type_param_declaration("java", None);
            assert!(provider::selected_in_env(&kind.java_type(), &binder, ctx.facts).is_none());
            let mut foreign = env.type_env().clone();
            foreign.insert_static_type_alias(kind.short(), "foreign.Coder");
            assert!(
                provider::selected_in_env(
                    &crate::parser::parse_hierarchy_type(kind.short()),
                    &foreign,
                    ctx.facts
                )
                .is_none()
            );
            let mut facts = ctx.facts.clone();
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: kind.owner().into(),
                    rust_type_name: "ReplacementCoder".into(),
                    reference_identity_method: None,
                    provenance: crate::facts::FactProvenance::UserOverride,
                },
            );
            assert!(provider::selected(kind.owner(), &facts).is_none());
        }
    }
    let batch = prepared_original_batch(vec![("SourceCoder.java", SOURCE_SHADOW)]);
    let (ctx, env, method) = prepared_batch_method(batch, "SourceCoder", "probe");
    assert!(
        lower(returned(method), &env, ctx, &ExprRefinements::default()).is_none(),
        "SOURCE same leaf retains source dispatch"
    );
    assert!(
        provider::null_argument_return_type(
            &crate::parser::parse_hierarchy_type("CharsetEncoder"),
            "isLegalReplacement",
            &[JavaType::Unknown("null".into())],
            env.type_env(),
            ctx.facts,
        )
        .is_none(),
        "SOURCE owner cannot borrow a null native descriptor result"
    );
}

const SOURCE_SHADOW: &str = "class CharsetEncoder {float maxBytesPerChar(){return 2;}} class SourceCoder {float probe(CharsetEncoder coder){return coder.maxBytesPerChar();}}";

const STAGES: &str = r#"import java.nio.ByteBuffer; import java.nio.CharBuffer; import java.nio.charset.*;
class CoderStages {
 static RuntimeException signal = new IllegalStateException("signal");
 static CharsetEncoder checkedEncoder(CharsetEncoder value) throws Exception {if(signal==null) throw new Exception(); return value;}
 static CharBuffer checkedInput(CharBuffer value) throws Exception {if(value==null) throw signal; return value;}
 static ByteBuffer checkedOutput(ByteBuffer value) throws Exception {if(value==null) throw signal; return value;}
 static boolean checkedEnd() throws Exception {if(signal==null) throw new Exception(); return true;}
 static CoderResult staged(CharsetEncoder coder,CharBuffer input,ByteBuffer output) throws Exception {return checkedEncoder(coder).encode(checkedInput(input),checkedOutput(output),checkedEnd());}
 static CoderResult direct(CharsetEncoder coder,CharBuffer input,ByteBuffer output,boolean __java_coder_argument_0){return coder.encode(input,output,__java_coder_argument_0);}
 static CoderResult rebind(CharsetEncoder coder,CharBuffer input,ByteBuffer output){return coder.encode(input,output,(output=ByteBuffer.allocate(8))!=null);}
 static CoderResult nullOrder() throws Exception {return checkedEncoder(null).encode(checkedInput(null),checkedOutput(null),checkedEnd());}
 static boolean predicate(CharsetEncoder coder,CharBuffer input,ByteBuffer output){return coder.encode(input,output,true).isUnderflow();}
 static boolean detect(CharsetDecoder coder){return !coder.isAutoDetecting();}
 static CoderResult result(CharsetEncoder coder,CharBuffer input,ByteBuffer output){return coder.encode(input,output,true);}
 static float ratio(CharsetEncoder coder){return coder.maxBytesPerChar();}
 static CodingErrorAction action(CharsetEncoder coder){return coder.malformedInputAction();}
 static String text(CharsetDecoder coder){return coder.replacement();}
 static CharsetEncoder reset(CharsetEncoder coder){return coder.reset();}
 static Charset origin(CharsetEncoder coder){return coder.charset();}
 static byte[] stored;
 static byte[] replacement(CharsetEncoder coder){byte[] value=coder.replacement();value[0]=7;stored=value;return value;}
 static byte[] getter(){return stored;}
 static boolean arrays(CharsetEncoder coder,byte[] value){coder.replaceWith(value);return coder.isLegalReplacement(value);}
 static boolean fresh(CharsetEncoder coder){byte[] value=coder.replacement();return coder.replacement()!=value;}
}
"#;
fn actual_function(
    batch: &'static super::super::native_path_original_contracts::PreparedOriginalBatch,
    name: &str,
) -> String {
    let (ctx, _, method) = prepared_batch_method(batch, "CoderStages", name);
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
    emit::emit_file(&RustFile {
        items: vec![RustItem::Function(super::super::lower_method(
            ctx.program,
            owner,
            method,
            ctx,
        ))],
    })
}

#[test]
fn original_source_coder_calls_keep_current_receiver_and_ordered_arguments() {
    let batch = prepared_original_batch(vec![(
        "Reentry.java",
        r#"
        import java.nio.*;
        import java.nio.charset.*;
        class Reentry extends CharsetEncoder {
            Reentry() { super(StandardCharsets.UTF_8, 1, 1); }
            public boolean isLegalReplacement(byte[] value) { return true; }
            protected CoderResult encodeLoop(CharBuffer input, ByteBuffer output) {
                return CoderResult.UNDERFLOW;
            }
            CodingErrorAction implicitAction() { return malformedInputAction(); }
            Charset implicitCharset() { return charset(); }
            CharsetEncoder explicitReset() { return this.reset(); }
            static Reentry receiver() throws Exception { return null; }
            static CharBuffer input() throws Exception { return null; }
            static ByteBuffer output() throws Exception { return null; }
            static CoderResult ordered() throws Exception {
                return receiver().encode(input(), output(), false);
            }
        }
    "#,
    )]);
    for (name, operation, nullable) in [
        ("implicit_action", "malformed_input_action", true),
        ("implicit_charset", "charset", true),
        ("explicit_reset", "reset", false),
    ] {
        let (ctx, env, method) = prepared_batch_method(batch, "Reentry", name);
        let ctx = LowerCtx {
            current_self_handle: Some("__java_self"),
            ..ctx
        };
        let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
        let call = returned(method);
        assert!(current_receiver_needs_owner(call, owner, ctx));
        let (value, result) = lower(call, &env, ctx, &ExprRefinements::default()).unwrap();
        assert_eq!(shape(call, &env, ctx), Some(result.clone()));
        assert_eq!(
            result.optional_element_type().is_some(),
            nullable,
            "{result:?}"
        );
        let text = emit::emit_expr(&value);
        assert!(!text.contains("compile_error!"), "{text}");
        assert_eq!(text.matches("__java_self").count(), 1, "{text}");
        assert_eq!(
            text.matches("__java_native_source_coder_").count(),
            1,
            "{text}"
        );
        assert!(text.contains(&format!(".{operation}()")), "{text}");
        if name == "implicit_action" {
            let mut impostor = call.clone();
            let Expr::Call { receiver, .. } = &mut impostor else {
                unreachable!();
            };
            *receiver = Some(Box::new(Expr::This));
            let (rejected, _) = lower(&impostor, &env, ctx, &ExprRefinements::default()).unwrap();
            assert!(emit::emit_expr(&rejected).contains("current emitting frame"));
        }
    }

    let (ctx, env, method) = prepared_batch_method(batch, "Reentry", "ordered");
    let call = returned(method);
    let Expr::Call { receiver: Some(receiver), .. } = call else {
        panic!("expected an explicitly evaluated receiver: {call:?}");
    };
    selection(call, &env, ctx)
        .expect("owned original Encoder operation")
        .unwrap_or_else(|error| {
            let actual = physical_call_value_shape(receiver, &env, ctx);
            panic!("{error}: {call:?}; receiver slot: {actual:?}");
        });
    let (value, result) = lower(call, &env, ctx, &ExprRefinements::default()).unwrap();
    assert_eq!(shape(call, &env, ctx), Some(result));
    let text = emit::emit_expr(&value);
    assert!(!text.contains("compile_error!"), "{text}");
    let positions = [
        "Reentry::receiver()",
        "Reentry::input()",
        "Reentry::output()",
        ".ok_or_else",
        ".encode(",
    ]
    .map(|needle| {
        text.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}: {text}"))
    });
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
    assert_eq!(text.matches("Reentry::receiver()").count(), 1, "{text}");
    assert_eq!(
        text.matches("__java_native_source_coder_").count(),
        1,
        "{text}"
    );
}

#[test]
fn original_coder_arguments_retain_distinct_headers_and_complete_in_order() {
    let batch = prepared_original_batch(vec![("CoderStages.java", STAGES)]);
    for name in ["staged", "direct", "rebind", "null_order"] {
        let (ctx, env, method) = prepared_batch_method(batch, "CoderStages", name);
        let (value, _) = lower(returned(method), &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(!text.contains("compile_error!"), "{name}: {text}");
        let RustExpr::Block { stmts, .. } = value.unshaped() else {
            panic!("owning ordered stages: {text}")
        };
        let names = stmts
            .iter()
            .filter_map(|stmt| match stmt {
                RustStmt::Let { name, .. } if name.starts_with("__java_coder_argument") => {
                    Some(name)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(names.len(), 3, "{name}: {text}");
        assert_eq!(
            names
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            3,
            "each argument has an independent reserved binding: {text}"
        );
        assert!(
            text.contains(&format!(
                ".encode({}.as_ref(), {}.as_ref(), {})",
                names[0], names[1], names[2]
            )),
            "typed argument positions: {text}"
        );
        if name == "direct" {
            let parameter = method.params.last().unwrap();
            let access = env
                .binding_access_name(&parameter.name)
                .unwrap_or(&parameter.name);
            assert!(
                names.iter().all(|name| name.as_str() != access),
                "do not shadow user boolean binding: {text}"
            );
        }
        if matches!(name, "staged" | "null_order") {
            let calls = [
                "CoderStages::checked_encoder(",
                "CoderStages::checked_input(",
                "CoderStages::checked_output(",
                "CoderStages::checked_end(",
            ];
            let mut last = 0;
            for call in calls {
                assert_eq!(text.matches(call).count(), 1, "{text}");
                let position = text.find(call).unwrap();
                assert!(position >= last, "Java evaluation order: {text}");
                last = position;
            }
            assert!(
                text.rfind("ok_or_else").unwrap() > last,
                "receiver NPE follows completed arguments: {text}"
            );
            assert!(
                text.contains("as std::clone::Clone>::clone"),
                "retain complete buffer headers: {text}"
            );
        }
        if name == "rebind" {
            let output_stage = text.find(&format!("let {}", names[1])).unwrap();
            let assignment = text
                .find("ByteBuffer::allocate(")
                .or_else(|| text.find("JavaNioByteBuffer::allocate("))
                .expect(&text);
            assert!(
                output_stage < assignment,
                "old output header is captured before argument rebinding: {text}"
            );
        }
    }
}
#[test]
fn original_coder_result_shapes_and_checked_predicates_follow_result_abi() {
    let batch = prepared_original_batch(vec![("CoderStages.java", STAGES)]);
    let mut failures = Vec::new();
    for name in ["result", "ratio", "action", "text", "reset", "origin"] {
        let (ctx, mut env, method) = prepared_batch_method(batch, "CoderStages", name);
        let current = env.local_shape("coder").unwrap().clone();
        let untouched = shape(returned(method), &env, ctx);
        if let Some(result) = &untouched {
            let expected = if matches!(name, "reset" | "origin") {
                current.native_allocation
            } else {
                Default::default()
            };
            if result.native_allocation != expected {
                failures.push(format!(
                    "{name} untouched result placement: expected {expected:?}; actual {result:?}"
                ));
            }
        } else {
            failures.push(format!(
                "{name} untouched receiver {current:?}: selection error {:?}",
                selection(returned(method), &env, ctx).map(|selection| selection.err())
            ));
        }
        for sync in [false, true] {
            let mut receiver = current.clone();
            receiver.native_allocation =
                crate::storage_strategy::StoragePlacement::new(true, false, sync);
            env.replace_local_shape_if_present("coder", receiver.clone());
            let Some(result) = shape(returned(method), &env, ctx) else {
                let error = selection(returned(method), &env, ctx).map(|selection| selection.err());
                let actual = match returned(method) {
                    Expr::Call {
                        receiver: Some(receiver),
                        ..
                    } => Some(physical_call_value_shape(receiver, &env, ctx)),
                    _ => None,
                };
                failures.push(format!("{name} sync={sync}: injected receiver={receiver:?}; physical receiver={actual:?}; selection error={error:?}"));
                continue;
            };
            let expected = if matches!(name, "reset" | "origin") {
                receiver.native_allocation
            } else {
                Default::default()
            };
            if result.native_allocation != expected {
                failures.push(format!(
                    "{name} sync={sync} result placement: expected {expected:?}; actual {result:?}"
                ));
            }
        }
    }
    // Always exercise the actual emitting caller, even if a synthetic domain
    // setup was refused, so one diagnostic run reports both contracts.
    for name in ["predicate", "detect"] {
        let text = actual_function(batch, name);
        if text.contains("compile_error!") {
            failures.push(format!("actual {name}: {text}"));
        }
        let operation = if name == "detect" {
            "is_auto_detecting()?"
        } else {
            "is_underflow()"
        };
        if !text.contains(operation) {
            failures.push(format!("actual {name} did not complete its native result before the predicate consumer: {text}"));
        }
    }
    assert!(
        failures.is_empty(),
        "all actual/synthetic coder result contracts: {failures:#?}"
    );
}

#[test]
fn original_coder_replacement_arrays_publish_required_birth_storage() {
    let batch = prepared_original_batch(vec![("CoderStages.java", STAGES)]);
    for name in ["replacement", "getter", "arrays", "fresh"] {
        let (ctx, _, method) = prepared_batch_method(batch, "CoderStages", name);
        let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
        let signature = ctx.signatures.required_method_signature(owner, method);
        let sync = crate::storage_strategy::StoragePlacement::new(true, true, true);
        if matches!(name, "replacement" | "getter") {
            assert_eq!(
                signature.return_shape().unwrap().native_allocation,
                sync,
                "actual return: {signature:?}"
            );
        }
        if name == "replacement" {
            assert!(
                signature.locals().iter().any(|local| matches!(
                    crate::types::without_nullable(&local.shape().java_ty),
                    JavaType::Array(_)
                ) && local.shape().native_allocation == sync),
                "actual getter destination local: {signature:?}"
            );
        }
        if name == "arrays" {
            assert_eq!(
                signature.params()[1].shape().native_allocation,
                sync,
                "fixed native argument ABI: {signature:?}"
            );
        }
        let text = actual_function(batch, name);
        assert!(
            !text.contains("compile_error!") && !text.contains("std::rc::Rc"),
            "fixed native array ABI remains synchronized from birth: {text}"
        );
        if name == "fresh" {
            assert!(
                text.contains("ptr_eq") || text.contains("java_reference_equals"),
                "fresh replacement arrays compare header identity: {text}"
            );
        }
    }
}
