//! Owning SOURCE exports at actual return and argument boundaries.
use super::*;

const SOURCE: &str = r#"class P {
    static int evaluations;
    static class Derived extends IllegalStateException { Derived(){super("message");} }
    static Derived make(){evaluations++;return new Derived();}
    static IllegalStateException fresh(){return new Derived();}
    static IllegalStateException effectful(){return make();}
    static IllegalStateException nullable(Derived value){if(value==null)return null;return value;}
    static void consume(IllegalStateException value){}
    static void borrow(Derived value){consume(value);}
    static void borrowNullable(Derived value){if(value==null)consume(value);else consume(value);}
    static void borrowCast(Derived value){consume((IllegalStateException)value);}
    static void borrowCastNullable(Derived value){if(value==null)consume((IllegalStateException)value);else consume((IllegalStateException)value);}
    static IllegalStateException cast(Derived value){if(value==null)return (IllegalStateException)value;return (IllegalStateException)value;}
    static Throwable castRoot(Derived value){return (Throwable)value;}
}"#;

fn emitted(batch: &'static PreparedOriginalBatch, name: &str) -> String {
    let (ctx, _, method) = prepared_batch_method(batch, "P", name);
    // Match production's immutable ancestry frame for this lowering operation,
    // rather than replaying and rereading the JDK image at each nested lookup.
    let ancestry = source_throwable::AncestryFrame::capture(ctx);
    let ctx = LowerCtx { source_throwable_ancestry: Some(&ancestry), ..ctx };
    let owner = ctx.program.types.iter().find(|ty| Some(ty.name.as_str()) == ctx.current_type).unwrap();
    let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(lower_method(ctx.program, owner, method, ctx))] });
    ctx.prepared_original_types.unwrap().validate_owned_hierarchy_environment().unwrap();
    text
}

#[test]
fn owned_source_throwable_upcast_retains_owner_at_return_and_borrow_boundaries() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, _, consume) = prepared_batch_method(batch, "P", "consume");
    let owner = ctx.program.types.iter().find(|ty| Some(ty.name.as_str()) == ctx.current_type).unwrap();
    let formal = ctx.signatures.required_method_signature(owner, consume).params()[0].shape();
    assert_eq!(crate::stdlib::jdk_exception_binary_name(
        concrete_java_type_name(crate::types::without_nullable(formal.nominal_java_type())).unwrap()),
        Some("java.lang.IllegalStateException"));
    let formal_rust = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(formal, ctx.facts, ctx.representations));
    assert!(formal_rust.contains("JavaException") && !formal_rust.contains("P_Derived"),
        "the actual nongeneric callee takes a native envelope, never a SOURCE specialization: {formal_rust}");
    for name in ["fresh", "effectful", "nullable", "borrow", "borrow_nullable", "borrow_cast", "borrow_cast_nullable", "cast", "cast_root"] {
        let text = emitted(batch, name);
        assert!(text.contains("Into::<JavaException>::into("), "actual native envelope export {name}: {text}");
        assert!(!text.contains("&JavaException }"), "a Rust type is never the borrowed Java value: {text}");
        assert!(!text.contains("compile_error!"), "{text}");
        assert!(!text.contains(".__java_super"), "export the original owner through the certified adapter: {text}");
        assert!(!text.contains("??"), "checked producer completes once: {text}");
    }
    let fresh = emitted(batch, "fresh");
    assert_eq!(fresh.matches("P_Derived::new(").count(), 1, "{fresh}");
    let effectful = emitted(batch, "effectful");
    assert_eq!(effectful.matches("P::make(").count(), 1, "{effectful}");
    let nullable = emitted(batch, "borrow_nullable");
    assert!(nullable.contains(".map("), "null sources map to null envelopes: {nullable}");
    assert!(!nullable.contains("unwrap().as_ref()"), "refined local reads have no second Option layer: {nullable}");
}

#[test]
fn owned_source_throwable_upcast_requires_native_target_and_positive_ancestry() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, env, method) = prepared_batch_method(batch, "P", "borrow");
    let Stmt::Expr(Expr::Call { args, .. }) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual caller"); };
    let source = &args[0];
    let target = |name: &str| Slot::Return(RustSlotShape::for_storage(JavaType::Named { name: name.into(), args: vec![] }));
    assert!(source_throwable_upcast::lower(source, &env, &target("java.lang.IllegalStateException"), ctx, &ExprRefinements::default()).is_some());
    assert!(source_throwable_upcast::lower(source, &env, &target("java.lang.IllegalArgumentException"), ctx, &ExprRefinements::default()).is_none(),
        "sharing the JavaException Rust envelope does not prove a sibling Java subtype");
    let mut facts = ctx.facts.clone();
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.IllegalStateException".into(), rust_type_name: "JavaException".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let index = facts.external_lookup_index();
    let replaced = LowerCtx { facts: &facts, external_index: &index, ..ctx };
    assert!(source_throwable_upcast::lower(source, &env, &target("java.lang.IllegalStateException"), replaced, &ExprRefinements::default()).is_none(),
        "a same-spelling replacement backend cannot borrow the native envelope contract");
}
