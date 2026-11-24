//! InputStream operation views retain only a positively recognized original owner.
use super::*;

fn context() -> LowerCtx<'static> {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    tests::lower_test_ctx_with_facts(facts)
}
fn stream(nullable: bool) -> RustSlotShape {
    let ty = crate::parser::parse_type("InputStream");
    RustSlotShape::for_storage(if nullable { crate::types::nullable_java_type(ty) } else { ty })
}

#[test]
fn operation_view_identity_snapshots_original_owner_for_owned_payload_and_whole_loans() {
    let ctx = context();
    for nullable in [false, true] {
        for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
            for target in [crate::slot_shape::BorrowTarget::Payload, crate::slot_shape::BorrowTarget::Carrier] {
                let mut actual = stream(nullable);
                actual.ownership = ownership;
                actual.borrow_target = target;
                let mut env = ShapeEnv::new();
                env.insert_local_shape("value", actual.clone());
                let retained = plan(&actual, &env, ctx).expect("selected physical stream operation view");
                assert!(matches!(retained, Retain::NativeStreamOperation { .. }), "an operation view is not a universal owning Java header");
                let text = emit::emit_expr(&snapshot(&Expr::Var("value".into(), Default::default()), &retained, &env, ctx, &ExprRefinements::default()));
                assert_eq!(text.matches("java_try_retain_reference_identity").count(), 1, "{text}");
                assert!(text.contains("as &dyn std::any::Any"), "borrow actual operation value for finite registry lookup: {text}");
                assert!(text.contains("InputStream has no retained original reference"), "unrecognized or revoked origins stay unsupported: {text}");
                assert!(!text.contains("compile_error!") && !text.contains("JavaReferenceIdentity::java_reference_identity"), "{text}");
                assert!(!text.contains("let __java_stream_operation_view = value;"), "snapshot must copy the operation view instead of moving a reusable Java reference: {text}");
                assert!(text.contains("as std::clone::Clone>::clone"), "the physical owner or loan is copied explicitly: {text}");
                assert_eq!(text.matches("value").count(), 1, "each physical owner/payload/whole-loan read is evaluated once: {text}");
                if nullable { assert!(text.contains(".map("), "Java null does not run the lookup: {text}"); }
            }
        }
    }
}

#[test]
fn repeated_same_base_reads_copy_the_actual_source_parameter_before_each_snapshot() {
    let ctx = super::super::generic_return_carrier_contracts::prepared_with_original_facts(r#"
import java.io.InputStream;
import java.io.FileInputStream;
class P {
 static boolean run(InputStream base, FileInputStream first) {
  return base == first && base == first;
 }
 static boolean nullable(FileInputStream first) { return run(null, first); }
}
"#);
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(owner, method, ctx.signatures.required_method_signature(owner, method), ctx.signatures);
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual source return"); };
    let text = emit::emit_expr(&lower_expr_for_slot(expr, &env,
        Slot::Return(value_shape(JavaType::Primitive(PrimitiveType::Boolean))), ctx));
    assert_eq!(text.matches("java_try_retain_reference_identity").count(), 2, "both actual reads retain their original owner: {text}");
    assert!(!text.contains("let __java_stream_operation_view = base;"), "the first comparison cannot consume the second comparison's Java binding: {text}");
    assert!(!text.contains("compile_error!"), "{text}");
    assert!(text.matches("as std::clone::Clone>::clone").count() >= 2, "each operation view must be retained explicitly: {text}");
}

#[test]
fn stream_reference_comparison_finishes_each_producer_once_before_the_next_read() {
    let ctx = super::super::generic_return_carrier_contracts::prepared_with_original_facts(r#"
import java.io.InputStream;
import java.io.FileInputStream;
class P {
 static InputStream left;
 static FileInputStream right;
 static InputStream readLeft() { return left; }
 static FileInputStream readRight() { return right; }
 static boolean run() { return readLeft() == readRight(); }
}
"#);
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(owner, method, ctx.signatures.required_method_signature(owner, method), ctx.signatures);
    let Stmt::Return(Some(Expr::Binary { left, right, .. })) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual reference comparison"); };
    let text = emit::emit_expr(&lower(BinaryOp::Eq, left, right, &env, ctx, &ExprRefinements::default()).expect("actual selected stream/FIS comparison"));
    let left_at = text.find("P::read_left(").expect("actual left producer");
    let snapshot_at = text.find("java_try_retain_reference_identity").expect("retained original owner");
    let right_at = text.find("P::read_right(").expect("actual right producer");
    assert!(left_at < snapshot_at && snapshot_at < right_at, "{text}");
    assert_eq!(text.matches("P::read_left(").count(), 1, "{text}");
    assert_eq!(text.matches("P::read_right(").count(), 1, "{text}");
    assert!(text.contains("java_reference_equals"), "{text}");
    let null = Expr::Literal(Literal::Null);
    assert_eq!(emit::emit_expr(&lower(BinaryOp::Eq, &null, &null, &env, ctx, &ExprRefinements::default()).unwrap()), "true");
    assert_eq!(emit::emit_expr(&lower(BinaryOp::Ne, &null, &null, &env, ctx, &ExprRefinements::default()).unwrap()), "false");
}

#[test]
fn stream_identity_does_not_admit_other_streams_binders_or_replacement_backends() {
    let ctx = context();
    let actual = stream(false);
    let mut env = ShapeEnv::new();
    env.insert_type_param_declaration("InputStream", None);
    assert!(plan(&actual, &env, ctx).is_none());
    let env = ShapeEnv::new();
    for ty in ["BufferedInputStream", "ByteArrayInputStream", "ForeignInputStream"] {
        assert!(plan(&RustSlotShape::for_storage(crate::parser::parse_type(ty)), &env, ctx).is_none(), "{ty} cannot claim FIS identity merely by delegating stream operations");
    }
    for owner in ["java.io.InputStream", "java.io.FileInputStream"] {
        let mut facts = ctx.facts.clone();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: owner.into(), rust_type_name: "InputStream".into(), reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
        let facts = Box::leak(Box::new(facts));
        let replaced = LowerCtx { facts, external_index: Box::leak(Box::new(facts.external_lookup_index())), ..ctx };
        assert!(plan(&actual, &env, replaced).is_none(), "replacement {owner} revokes finite native identity authority");
    }
}
