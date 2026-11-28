//! Focused compiler contracts; independent original/native execution is separate.
use super::native_string_value_of::{lower, transport};
use super::*;

fn context() -> LowerCtx<'static> {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    tests::lower_test_ctx_with_facts(facts)
}

fn prepared_argument(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    let base = source_throwable::contracts::prepared(source);
    let owner = base.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = base.current_method_decl.expect("selected run method");
    let signature = base.signatures.required_method_signature(owner, method);
    let statement = &method.body.as_ref().unwrap().statements[0];
    let Stmt::Return(Some(expr)) = statement else {
        panic!("actual return operand")
    };
    let mut env = shape_env_for_method(owner, method, signature, base.signatures);
    seed_primary_type_fields(&mut env, base.program, base.signatures);
    let ctx = LowerCtx {
        current_method: Some(&method.name),
        current_stmt: Some(statement),
        current_local_shapes: signature.locals(),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    (ctx, env, expr)
}

#[test]
fn selected_value_of_call_routes_nullable_message_through_header_transport() {
    let (ctx, env, call) = prepared_argument(
        "class P { static java.lang.String run(java.lang.Throwable fault) { return java.lang.String.valueOf(fault.getMessage()); } }",
    );
    let value = lower_expr_with_refinements(call, &env, ctx, &ExprRefinements::default());
    let text = emit::emit_expr(&value);
    assert_eq!(text.matches("get_message(").count(), 1, "{text}");
    assert!(
        text.contains("<JavaString as std::clone::Clone>::clone"),
        "{text}"
    );
    assert!(text.contains("intern_literal(\"null\")"), "{text}");
    assert!(
        !text.contains("AsRef::<str>") && !text.contains(".to_string()"),
        "{text}"
    );
}

#[test]
fn native_value_of_throwable_message_keeps_nullable_header_without_scalar_display() {
    let (ctx, env, arg) = prepared_argument(
        "class P { static java.lang.String run(java.lang.Throwable fault) { return fault.getMessage(); } }",
    );
    let value =
        lower(arg, &env, ctx, &ExprRefinements::default()).expect("actual native message header");
    assert!(value.is_plain_value());
    let shape = value
        .recorded_slot_shape()
        .expect("full required result slot");
    assert!(shape.optional_element_type().is_none());
    assert_eq!(
        rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations),
        RustType::Named("JavaString".into())
    );
    let text = emit::emit_expr(&value);
    assert_eq!(
        text.matches("get_message(").count(),
        1,
        "message getter once: {text}"
    );
    assert!(
        text.contains("Some(")
            && text.contains("None =>")
            && text.contains("intern_literal(\"null\")"),
        "{text}"
    );
    assert!(
        text.contains("<JavaString as std::clone::Clone>::clone"),
        "copy original identity header: {text}"
    );
    for forbidden in [
        "AsRef",
        "scalar_string",
        "to_string(",
        "from_payload",
        "from_utf8",
    ] {
        assert!(
            !text.contains(forbidden),
            "no scalar roundtrip {forbidden}: {text}"
        );
    }
}

#[test]
fn native_value_of_effectful_source_string_argument_is_completed_once() {
    let (ctx, env, arg) = prepared_argument(
        r#"
class P {
    static int calls;
    static java.lang.String read() throws java.lang.Exception {
        calls++; if(calls==1)throw new java.lang.Exception("selected");
        if(calls==2)return null; return "value";
    }
    static java.lang.String run() throws java.lang.Exception { return read(); }
}"#,
    );
    let value = lower(arg, &env, ctx, &ExprRefinements::default())
        .expect("SOURCE getter's native String result");
    let text = emit::emit_expr(&value);
    assert_eq!(
        text.matches("::read(").count(),
        1,
        "one selected source producer: {text}"
    );
    assert!(value.is_plain_value());
    assert!(
        !text.contains("AsRef") && !text.contains("to_string("),
        "{text}"
    );
    assert!(value
        .recorded_slot_shape()
        .unwrap()
        .optional_element_type()
        .is_none());
}

#[test]
fn native_value_of_transport_distinguishes_header_and_nullable_loans() {
    let ctx = context();
    let env = ShapeEnv::new();
    for nullable in [false, true] {
        for ownership in [
            OwnershipShape::Owned,
            OwnershipShape::SharedBorrow,
            OwnershipShape::MutableBorrow,
        ] {
            for role in [
                crate::slot_shape::BorrowTarget::Carrier,
                crate::slot_shape::BorrowTarget::Payload,
            ] {
                let mut shape = RustSlotShape::for_storage(if nullable {
                    crate::types::nullable_java_type(JavaType::String)
                } else {
                    JavaType::String
                });
                shape.ownership = ownership;
                shape.borrow_target = role;
                let (produced, borrowed) =
                    transport(&shape, &env, ctx).expect("exact native header transport");
                assert_eq!(borrowed, ownership != OwnershipShape::Owned);
                assert_eq!(produced.ownership, OwnershipShape::Owned);
                assert!(produced.optional_element_type().is_none());
                assert_eq!(
                    rust_type_for_slot_with_facts_and_representations(
                        &produced,
                        ctx.facts,
                        ctx.representations
                    ),
                    RustType::Named("JavaString".into())
                );
            }
        }
    }
}

#[test]
fn native_value_of_declines_foreign_nominal_backend_payload_and_binder() {
    let ctx = context();
    let env = ShapeEnv::new();
    let actual = RustSlotShape::for_storage(JavaType::String);
    let mut foreign = actual.clone();
    foreign.nominal_java_ty = Some(crate::parser::parse_type("foreign.String"));
    assert!(transport(&foreign, &env, ctx).is_none());
    let mut payload = actual.clone();
    payload.view = ViewShape::Slice;
    assert!(transport(&payload, &env, ctx).is_none());
    let mut copy = actual.clone();
    copy.ownership = OwnershipShape::CopyValue;
    assert!(transport(&copy, &env, ctx).is_none());
    let mut double = actual.clone();
    double.java_ty = JavaType::Nullable(Box::new(JavaType::Nullable(Box::new(JavaType::String))));
    assert!(transport(&double, &env, ctx).is_none());
    let mut facts = ctx.facts.clone();
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(),
            rust_type_name: "JavaString".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(transport(
        &actual,
        &env,
        LowerCtx {
            facts: Box::leak(Box::new(facts)),
            ..ctx
        }
    )
    .is_none());
    let mut env = env;
    env.insert_type_param_declaration("String", None);
    let named = RustSlotShape::for_storage(JavaType::Named {
        name: "String".into(),
        args: vec![],
    });
    assert!(transport(&named, &env, ctx).is_none());
}
