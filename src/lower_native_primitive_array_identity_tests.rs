use super::*;

const SOURCE: &str = "class P {static byte[] saved;static int events;static Object left(){events=events*10+1;return saved;}static byte[] right(){events=events*10+2;return saved;}static int query(Object[] input){return input.length;}static boolean run(){return (byte[])left()==right();}}";

fn context() -> (LowerCtx<'static>, &'static Expr, &'static Expr, ShapeEnv) {
    let ctx = super::super::generic_return_carrier_contracts::prepared_with_original_facts(SOURCE);
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let Stmt::Return(Some(Expr::Binary { left, right, .. })) = &method.body.as_ref().unwrap().statements[0]
    else { panic!("actual original array identity return"); };
    (ctx, left, right, env)
}

#[test]
fn canonical_primitive_array_identity_captures_actual_cast_headers_in_java_order() {
    let (ctx, left, right, env) = context();
    let actual = physical_call_value_shape(left, &env, ctx);
    let header = canonical_primitive_array_identity_header(&actual, ctx).expect("actual checked cast header");
    assert_eq!(emit::emit_type(&header), "std::sync::Arc<std::sync::Mutex<Vec<i8>>>");
    assert!(matches!(plan(&actual, &env, ctx), Some(Retain::Header { .. })));
    for op in [BinaryOp::Eq, BinaryOp::Ne] {
        let value = lower(op, left, right, &env, ctx, &ExprRefinements::default()).expect("typed array identity");
        let text = emit::emit_expr(&value);
        assert_eq!(text.matches("java_reference_equals(").count(), 1, "{text}");
        assert_eq!(text.matches("java_erased_array_cast_clone_result").count(), 1, "{text}");
        assert_eq!(text.matches("::left(").count(), 1, "{text}");
        assert_eq!(text.matches("::right(").count(), 1, "{text}");
        assert!(text.find("::left(").unwrap() < text.find("::right(").unwrap(), "{text}");
        assert!(!text.contains("PartialEq") && !text.contains(".as_ref() ==")
            && !text.contains(".as_ref() !=") && !text.contains(".lock("), "{text}");
    }
    let null = Expr::Literal(Literal::Null);
    for (left, right) in [(left, &null), (&null, left)] {
        let text = emit::emit_expr(&lower(BinaryOp::Eq, left, right, &env, ctx, &ExprRefinements::default()).unwrap());
        assert_eq!(text.matches("::left(").count(), 1, "{text}");
        assert!(text.contains("java_reference_equals("), "{text}");
    }
    let ty = crate::types::without_nullable(&actual.java_ty).clone();
    for nullable in [false, true] {
        for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
            let mut shape = actual.clone();
            shape.java_ty = if nullable { crate::types::nullable_java_type(ty.clone()) } else { ty.clone() };
            shape.ownership = ownership;
            assert_eq!(canonical_primitive_array_identity_header(&shape, ctx), Some(header.clone()));
            assert!(matches!(plan(&shape, &env, ctx), Some(Retain::Header { .. })), "{shape:?}");
        }
    }
}

#[test]
fn canonical_primitive_array_identity_declines_unproved_layout_views_and_worlds() {
    let (ctx, left, _, env) = context();
    let actual = physical_call_value_shape(left, &env, ctx);
    for placement in [crate::storage_strategy::StoragePlacement::new(true, false, true),
                      crate::storage_strategy::StoragePlacement::new(true, true, false),
                      crate::storage_strategy::StoragePlacement::new(false, true, true)] {
        let mut bad = actual.clone(); bad.native_allocation = placement;
        assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none());
    }
    for view in [ViewShape::Slice, ViewShape::ReferenceArray, ViewShape::Str, ViewShape::ErasedObjectView] {
        let mut bad = actual.clone(); bad.view = view;
        assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none());
    }
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let query = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "query" => Some(method), _ => None,
    }).unwrap();
    let catalog = crate::source_array_query::Catalog::collect(ctx.program);
    let receipt = catalog.parameter(&crate::signature::MethodKey::source_method(owner, query), 0)
        .expect("actual original query-only parameter");
    assert!(receipt.matches_current(owner, query));
    // The genuine reference-array query receipt grants no primitive-array
    // header capability, even if a candidate carries canonical placement.
    let mut bad = actual.clone(); bad.view = ViewShape::ArrayRootQuery(Box::new(receipt.clone()));
    assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none());
    let mut bad = actual.clone(); bad.dispatch = DispatchShape::ErasedObject;
    assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none());
    let mut bad = actual.clone(); bad.nominal_java_ty = Some(crate::parser::parse_type("java.lang.Object"));
    assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none());
    let mut bad = actual.clone(); bad.require_native_allocation_at(&[0], actual.native_allocation);
    assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none());
    let mut bad = actual.clone(); bad.erased_reference_storage.require_canonical_at(&[]);
    assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none());
    for ty in ["byte[][]", "Object[]", "String[]", "T", "int[]"] {
        let mut bad = actual.clone(); bad.java_ty = crate::parser::parse_type(ty);
        bad.nominal_java_ty = None;
        assert!(canonical_primitive_array_identity_header(&bad, ctx).is_none(), "{ty}");
    }
    let empty = crate::representation::RepresentationPlan::default();
    assert!(canonical_primitive_array_identity_header(&actual, LowerCtx { representations: &empty, ..ctx }).is_none());
    let raw = crate::parser::parse_java_source(SOURCE);
    let world = crate::execution_world::WorldPlan::for_raw_units(
        crate::execution_world::ExecutionWorld::Jvm, &[(&raw.program, SOURCE)]).unwrap();
    let jvm = ctx.representations.clone().with_world_plan(world);
    assert!(canonical_primitive_array_identity_header(&actual, LowerCtx { representations: &jvm, ..ctx }).is_none());
}
