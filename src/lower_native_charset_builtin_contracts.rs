//! Physical producer contracts, independent of future owning root admission.
use super::*;
use super::super::native_path_original_contracts::{prepared_original_batch, prepared_batch_method};

const SOURCE: &str = r#"import java.nio.charset.*;
import static java.nio.charset.StandardCharsets.UTF_8;
class Shadow { static final Charset UTF_8 = null; static Charset forName(String name) { return null; } }
class P {
    static Charset field = StandardCharsets.UTF_8;
    static Charset ascii() { return StandardCharsets.US_ASCII; }
    static Charset latin() { return StandardCharsets.ISO_8859_1; }
    static Charset utf8() { return StandardCharsets.UTF_8; }
    static Charset utf16() { return StandardCharsets.UTF_16; }
    static Charset be() { return StandardCharsets.UTF_16BE; }
    static Charset le() { return StandardCharsets.UTF_16LE; }
    static Charset imported() { return UTF_8; }
    static Charset qualified() { return java.nio.charset.StandardCharsets.UTF_8; }
    static Charset named() { return Charset.forName("UTF-8"); }
    static Charset defaulted() { return Charset.defaultCharset(); }
    static Charset otherField() { return Shadow.UTF_8; }
    static Charset otherMethod() { return Shadow.forName("UTF-8"); }
    static Charset forwarded(Charset value) { return value; }
    static Charset second() { return StandardCharsets.UTF_8; }
    static Charset repeated(boolean choose) { return choose ? StandardCharsets.UTF_8 : StandardCharsets.UTF_8; }
    static byte[] bytes() { return "0080ff".getBytes(StandardCharsets.UTF_8); }
}"#;
fn returned(method: &MethodDecl) -> &Expr {
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else { panic!("return") };
    expr
}

#[test]
fn exact_native_charset_producers_publish_leaf_shapes_independent_of_root_slots() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    for name in ["ascii", "latin", "utf8", "utf16", "be", "le", "imported", "qualified", "named", "defaulted"] {
        let (ctx, env, method) = prepared_batch_method(batch, "P", name);
        let expr = returned(method);
        let actual = shape(expr, ctx).unwrap_or_else(|| panic!("exact producer {name}: {expr:?}"));
        assert!(matches!(actual.view, ViewShape::NativeCharsetBuiltin(_)), "{name}: {actual:?}");
        assert_eq!(physical_call_value_shape(expr, &env, ctx), actual);
        assert_eq!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, ctx.representations)), "JavaNioCharsetCharset");
        let ordinary = RustSlotShape::for_storage(actual.java_ty.clone());
        assert_ne!(ordinary.view, actual.view, "root storage cannot invent producer authority");
        let mut borrowed = actual.clone(); borrowed.ownership = OwnershipShape::SharedBorrow;
        assert_eq!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&borrowed, ctx.facts, ctx.representations)), "&JavaNioCharsetCharset");
    }
    let (ctx, _, method) = prepared_batch_method(batch, "P", "repeated");
    let Expr::Ternary { then_expr, else_expr, .. } = returned(method) else { panic!("conditional") };
    assert_eq!(then_expr, else_expr, "native expression value equality is preserved");
    let left = shape(then_expr, ctx).expect("first physical producer site");
    let right = shape(else_expr, ctx).expect("second physical producer site");
    assert_ne!(left.view, right.view, "distinct original sites keep independent producer receipts");
    for name in ["other_field", "other_method", "forwarded"] {
        let (ctx, _, method) = prepared_batch_method(batch, "P", name);
        assert!(shape(returned(method), ctx).is_none(), "a SOURCE field/method/root is not a builtin producer: {name}");
    }
}

#[test]
fn native_charset_leaf_proof_rejects_foreign_emitting_frames_body_edits_and_replacements() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    for name in ["utf8", "named"] {
        let (ctx, _, method) = prepared_batch_method(batch, "P", name);
        let expr = returned(method);
        let actual = shape(expr, ctx).unwrap();
        let (_, _, other) = prepared_batch_method(batch, "P", "second");
        let wrong = LowerCtx { current_method_decl: Some(other), current_method: Some(&other.name), ..ctx };
        assert!(shape(expr, wrong).is_none(), "genuine old origin cannot donate another frame");
        let mut edited = expr.clone();
        match &mut edited {
            Expr::FieldAccess(_, name, _) => *name = "UTF_16".into(),
            Expr::Call { args, .. } => args.push(Expr::Literal(Literal::Null)),
            _ => panic!("actual field/call"),
        }
        assert!(shape(&edited, ctx).is_none(), "copied original site cannot authorize edited operands");
        let raw = LowerCtx { prepared_original_types: None, ..ctx };
        assert!(shape(expr, raw).is_none());
        let mut facts = ctx.facts.clone();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.nio.charset.Charset".into(), rust_type_name: "JavaNioCharsetCharset".into(),
            reference_identity_method: Some("java_identity_eq".into()), provenance: crate::facts::FactProvenance::UserOverride,
        });
        assert!(shape(expr, LowerCtx { facts: &facts, ..ctx }).is_none(), "same Rust spelling is still a replaced backend");
        let rendered = crate::native_charset_builtin_producer::slot_rust_type(&actual, &facts).unwrap();
        assert!(emit::emit_type(&rendered).contains("compile_error!"), "cached physical witness must reject changed facts");
    }
    let (ctx, _, method) = prepared_batch_method(batch, "P", "utf8");
    let mut facts = ctx.facts.clone();
    facts.external_field_value_facts.push(crate::facts::ExternalFieldValueFact {
        field: crate::facts::FieldKey::named("java.nio.charset.StandardCharsets", "UTF_8"),
        rust_value: "StandardCharsets::UTF_8".into(), provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(shape(returned(method), LowerCtx { facts: &facts, ..ctx }).is_none(), "same-value replacement cannot borrow the builtin producer recipe");
}

#[test]
fn native_charset_field_initializer_proof_joins_the_actual_emitting_field() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, _, _) = prepared_batch_method(batch, "P", "utf8");
    let owner = find_context_type_decl_by_erased_name(ctx, "P").unwrap();
    let field = owner.members.iter().find_map(|member| match member {
        Member::Field(field) if field.name == "field" => Some(field), _ => None,
    }).unwrap();
    let expr = field.initializer.as_ref().unwrap();
    let field_ctx = LowerCtx { current_method_decl: None, current_method: None,
        current_field_initializer: Some((owner, field)), ..ctx };
    assert!(shape(expr, field_ctx).is_some(), "actual field initializer has its own exact context");
    assert!(shape(expr, ctx).is_none(), "field origin cannot donate a method frame");
    let mut changed = field.clone(); changed.initializer = Some(Expr::Literal(Literal::Null));
    assert!(shape(expr, LowerCtx { current_field_initializer: Some((owner, &changed)), ..field_ctx }).is_none());
}

#[test]
fn native_charset_leaf_schema_rejects_retagged_dispatch_storage_and_execution_world() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, _, method) = prepared_batch_method(batch, "P", "utf8");
    let actual = shape(returned(method), ctx).unwrap();
    let mut invalid = Vec::new();
    for dispatch in [DispatchShape::ErasedObject, DispatchShape::JvmReference,
        DispatchShape::BoxedDynTrait { trait_name: "Foreign".into() }] {
        let mut shape = actual.clone(); shape.dispatch = dispatch; invalid.push(shape);
    }
    let mut shape = actual.clone(); shape.nominal_java_ty = Some(JavaType::Named { name: "foreign.Charset".into(), args: vec![] }); invalid.push(shape);
    let mut shape = actual.clone(); shape.nested_native_allocations.push((vec![0], Default::default())); invalid.push(shape);
    let mut shape = actual.clone(); shape.nested_collection_views.push((JavaType::String, ViewShape::Str)); invalid.push(shape);
    let mut shape = actual.clone(); shape.erased_reference_storage.require_canonical_at(&[]); invalid.push(shape);
    let mut shape = actual.clone(); shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, false); invalid.push(shape);
    for shape in invalid {
        let rendered = crate::native_charset_builtin_producer::slot_rust_type(&shape, ctx.facts).unwrap();
        assert!(emit::emit_type(&rendered).contains("compile_error!"), "retagged schema cannot keep native leaf: {shape:?}");
    }
    let mut sync = actual.clone(); sync.native_allocation = crate::storage_strategy::StoragePlacement::new(false, false, true);
    assert_eq!(emit::emit_type(&crate::native_charset_builtin_producer::slot_rust_type(&sync, ctx.facts).unwrap()), "JavaNioCharsetCharset", "builtin leaf is domain neutral");
    let raw = crate::parser::parse_java_source(SOURCE);
    let world = crate::execution_world::WorldPlan::for_raw_units(crate::execution_world::ExecutionWorld::Jvm, &[(&raw.program, SOURCE)]).unwrap();
    let representations = ctx.representations.clone().with_world_plan(world);
    let rendered = rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, &representations);
    assert!(emit::emit_type(&rendered).contains("compile_error!"), "native leaf cannot precede JVM-world projection");
}

#[test]
fn native_charset_builtin_direct_encoding_argument_borrows_the_actual_leaf_once() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, env, method) = prepared_batch_method(batch, "P", "bytes");
    let lowered = lower_expr(returned(method), &env, ctx);
    let text = emit::emit_expr(&lowered);
    assert!(text.contains("java_string_get_bytes_result"), "real native consumer: {text}");
    assert_eq!(text.matches("StandardCharsets::UTF_8").count(), 1, "evaluate the actual producer once: {text}");
    assert!(!text.contains("_java_value") && !text.contains("&Charset") && !text.contains("compile_error!"),
        "physical builtin leaf must be borrowed, never discarded for a unit facade: {text}");
}
