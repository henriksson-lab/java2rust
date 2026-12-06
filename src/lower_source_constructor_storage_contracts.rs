use super::super::native_path_original_contracts::{
    prepared_batch_method, prepared_original_batch,
};
use super::*;

#[test]
fn actual_local_and_lowercase_source_emission_allocates_one_canonical_handle() {
    let source = include_str!("../tests/fixtures/native_buffer_scalar/BufferScalarProbe.java");
    let batch = prepared_original_batch(vec![("BufferScalarProbe.java", source)]);
    let (ctx, _, method) = prepared_batch_method(batch, "BufferScalarProbe", "source_lookalikes");
    let Stmt::LocalType(local) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual local declaration")
    };
    assert!(
        ctx.representations
            .current_parsed_source_owner_with_facts(&local.name, ctx.facts)
            .is_none(),
        "local declarations must not acquire invented canonical SOURCE aliases"
    );
    let payload =
        function_call_projection(owner_associated_path_projection(&local.name, "new"), vec![]);
    assert!(
        is_payload_call(&payload, &local.name, ctx),
        "sealed actual local constructor"
    );
    let mut missing = ctx.support_local_type_program.clone();
    missing.initializer_type_context = None;
    assert!(
        !is_payload_call(
            &payload,
            &local.name,
            LowerCtx {
                support_local_type_program: &missing,
                ..ctx
            }
        ),
        "nominal emission and a genuine local ID do not replace the capture publication"
    );
    let mut changed = ctx.support_local_type_program.clone();
    let root = changed
        .types
        .iter_mut()
        .find(|ty| ty.name == local.name)
        .expect("actual capture root");
    let field = root
        .members
        .iter_mut()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "seen" => Some(field),
            _ => None,
        })
        .expect("actual original field");
    field.name.push_str("Changed");
    assert!(
        !is_payload_call(
            &payload,
            &local.name,
            LowerCtx {
                support_local_type_program: &changed,
                ..ctx
            }
        ),
        "same local identity cannot borrow a stale complete capture image"
    );
    let emitted = publication_test_lower_owner(
        vec![("BufferScalarProbe.java", source)],
        "BufferScalarProbe",
        "source_lookalikes",
        "BufferScalarProbe",
    );
    let body = emitted
        .split("fn source_lookalikes(")
        .nth(1)
        .expect("actual SOURCE owner method");
    let birth = body
        .lines()
        .find(|line| line.contains("let mut local:"))
        .expect("actual local birth");
    assert!(
        birth.contains("= std::rc::Rc::new(std::cell::RefCell::new(__java_local_type_"),
        "{birth}"
    );
    assert_eq!(birth.matches("std::rc::Rc::new(").count(), 1, "{birth}");
    assert_eq!(
        birth.matches("std::cell::RefCell::new(").count(),
        1,
        "{birth}"
    );
    let source = r#"class lowercase {int seen; lowercase set(int x){seen=x;return this;}}
class P {static int run(){lowercase value=new lowercase();value.set(1);return value.seen;}}"#;
    let emitted = publication_test_lower_owner(vec![("P.java", source)], "P", "run", "P");
    let body = emitted.split("fn run(").nth(1).unwrap();
    let birth = body
        .lines()
        .find(|line| line.contains("let mut value:"))
        .expect("ordinary lowercase SOURCE birth");
    assert!(
        birth.contains("= std::rc::Rc::new(std::cell::RefCell::new(lowercase::new("),
        "{birth}"
    );
    assert_eq!(birth.matches("std::rc::Rc::new(").count(), 1, "{birth}");
}

#[test]
fn source_payload_storage_is_owner_checked_idempotent_and_preserves_completion() {
    let source = r#"class lowercase {int seen;lowercase set(int x){seen=x;return this;}}
class escaped {static escaped saved;escaped(){saved=this;}}
class P {static int run(){lowercase value=new lowercase();value.set(1);return value.seen;}}"#;
    let batch = prepared_original_batch(vec![("P.java", source)]);
    let (ctx, _, _) = prepared_batch_method(batch, "P", "run");
    let payload =
        function_call_projection(owner_associated_path_projection("lowercase", "new"), vec![]);
    assert!(is_payload_call(&payload, "lowercase", ctx));
    assert!(source_constructor_result_needs_storage(
        &payload,
        "lowercase",
        ctx
    ));
    for (owner, method, args) in [
        ("foreign.lowercase", "new", vec![]),
        ("lowercase", "ordinary", vec![]),
        ("lowercase", "new", vec![RustExpr::Literal("1".into())]),
    ] {
        let wrong = function_call_projection(owner_associated_path_projection(owner, method), args);
        assert!(!is_payload_call(&wrong, "lowercase", ctx));
    }
    assert!(!is_payload_call(&payload, "escaped", ctx));
    assert!(!is_payload_call(
        &payload,
        "lowercase",
        LowerCtx {
            source_emission: crate::source_emission::SourceEmissionPlan::empty_shared(),
            ..ctx
        }
    ));
    for sync in [false, true] {
        // Exercise the common storage operation in both domains; this does
        // not claim an independently solved sync ABI for this SOURCE fixture.
        let placement = crate::storage_strategy::StoragePlacement::new(true, true, sync);
        let handle = placement.handle_path().unwrap();
        let completed = RustExpr::shaped(
            RustExprShape::ResultPropagated,
            RustExpr::Try(Box::new(payload.clone())),
        );
        let wrapped = wrap(completed, placement, "lowercase", ctx);
        let rendered = emit::emit_expr(&wrapped);
        assert_eq!(
            rendered.matches("lowercase::new()").count(),
            1,
            "{rendered}"
        );
        assert_eq!(rendered.matches('?').count(), 1, "{rendered}");
        assert_eq!(
            rendered.matches(&format!("{handle}::new(")).count(),
            1,
            "{rendered}"
        );
        assert!(
            rendered.contains("lowercase::new()?"),
            "complete before allocating: {rendered}"
        );
        let twice = wrap(wrapped.clone(), placement, "lowercase", ctx);
        assert_eq!(emit::emit_expr(&twice), rendered);
        let optional =
            function_call_projection(RustExpr::Path(vec!["Some".into()]), vec![payload.clone()]);
        let optional = emit::emit_expr(&wrap(optional, placement, "lowercase", ctx));
        assert!(
            optional.starts_with("Some("),
            "null shell remains outside handle: {optional}"
        );
        assert_eq!(
            optional.matches(&format!("{handle}::new(")).count(),
            1,
            "{optional}"
        );
    }
    assert!(
        ctx.facts.constructor_self_escapes_for("escaped"),
        "actual constructor-owned header demand"
    );
    let escaped =
        function_call_projection(owner_associated_path_projection("escaped", "new"), vec![]);
    assert!(!is_payload_call(&escaped, "escaped", ctx));
    assert!(!source_constructor_result_needs_storage(
        &escaped, "escaped", ctx
    ));
    assert_eq!(
        wrap(
            escaped.clone(),
            crate::storage_strategy::StoragePlacement::new(true, true, false),
            "escaped",
            ctx
        ),
        escaped
    );
}
