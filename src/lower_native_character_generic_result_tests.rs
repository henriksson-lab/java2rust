//! A SOURCE SAM's erased success is checked at its concrete Character consumer.
use super::*;
fn prepare(source: &str) -> LowerCtx<'static> {
    generic_return_carrier_contracts::prepared_with_original_facts(source)
}
fn input(ctx: LowerCtx<'static>) -> (&'static Expr, ShapeEnv) {
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(owner, method, ctx.signatures.required_method_signature(owner, method), ctx.signatures);
    let Stmt::Return(Some(value)) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual selected return"); };
    (value, env)
}
const MEMBER: &str = r#"
interface Converter<T,E extends Throwable> { T apply(String text) throws E; }
class P { static char run(Converter<Character,?> value) throws Throwable { return value.apply("A").charValue(); } }
"#;
#[test]
fn selected_source_sam_character_member_checks_the_existing_provider_header_once() {
    let base = prepare(MEMBER); let (expr, env) = input(base);
    let Expr::Call { receiver: Some(producer), .. } = expr else { panic!("selected member receiver"); };
    let actual = physical_source_erased_result_shape(producer, base).expect("selected SOURCE canonical result receipt");
    assert!(crate::erased_reference_storage::canonical_header_slot(&actual, base.facts));
    assert!(crate::java_character_reference_plan::selected(actual.nominal_java_type(), env.type_env(), base.facts));
    assert!(receiver_shape(producer, &env, base).is_some());
    for mode in [ResultPropagationMode::Propagate, ResultPropagationMode::UncaughtPanic] {
        let ctx = LowerCtx { result_propagation_mode: mode, ..base };
        let (value, actual) = lower_getter(expr, &env, ctx).expect("concrete Character receiver completion");
        assert_eq!(actual.java_ty, JavaType::Primitive(PrimitiveType::Char));
        let text = emit::emit_expr(&value);
        assert_eq!(text.matches(".apply(").count(), 1, "SOURCE body invoked once: {text}");
        assert_eq!(text.matches("__java_provider_6a6176612e6c616e672e436861726163746572_cast").count(), 1, "same current provider checks original header: {text}");
        assert_eq!(text.matches(".char_value()").count(), 1, "{text}");
        assert!(!text.contains("try_downcast_clone::<JavaCodeUnit>"), "char unboxing follows reference checkcast: {text}");
    }
}
#[test]
fn implicit_character_generic_result_unboxes_then_widens_after_the_same_checkcast() {
    let base = prepare(r#"
interface Converter<T,E extends Throwable> { T apply(String text) throws E; }
class P { static int run(Converter<Character,?> value) throws Throwable { return value.apply("A"); } }
"#);
    let (expr, env) = input(base);
    let ctx = LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate, ..base };
    let target = Slot::Return(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)));
    let value = lower_selected_erased_source_result_for_slot(expr, &env, &target, ctx, &ExprRefinements::default()).unwrap();
    let text = emit::emit_expr(&value);
    assert_eq!(text.matches(".apply(").count(), 1, "{text}");
    assert_eq!(text.matches("__java_provider_6a6176612e6c616e672e436861726163746572_cast").count(), 1, "{text}");
    assert_eq!(text.matches(".char_value()").count(), 1, "{text}");
    assert!(text.contains("as_u16() as i32") || text.contains("widen_i32"), "primitive destination still widens the UTF16 unit: {text}");
}
#[test]
fn nominal_character_labels_without_selected_source_or_current_provider_do_not_reinterpret_jev() {
    let base = prepare(MEMBER); let (expr, env) = input(base);
    let Expr::Call { receiver: Some(producer), .. } = expr else { panic!("member source"); };
    let mut fake = physical_source_erased_result_shape(producer, base).unwrap();
    fake.nominal_java_ty = Some(crate::java_character_reference_plan::java_type());
    let mut arbitrary = ShapeEnv::new(); arbitrary.insert_local_shape("erased", fake);
    assert!(receiver_shape(&Expr::Var("erased".into(), Default::default()), &arbitrary, base).is_none(), "a nominal label cannot replace current source invocation authority");
    let source_actual = physical_source_erased_result_shape(producer, base).unwrap();
    let JavaType::Named { name, .. } = crate::types::without_nullable(source_actual.nominal_java_type())
        else { panic!("selected source Character nominal owner: {source_actual:?}"); };
    let mut binder = env.clone();
    binder.insert_type_param_declaration(name.split('.').next().unwrap(), None);
    assert!(receiver_shape(producer, &binder, base).is_none(),
        "a binder for the actual selected owner prefix must revoke the receiver proof: {source_actual:?}");
    let mut facts = base.facts.clone();
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "JavaBoxedCharacter".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let facts = Box::leak(Box::new(facts));
    let selected = LowerCtx { facts, external_index: Box::leak(Box::new(facts.external_lookup_index())), ..base };
    assert!(receiver_shape(producer, &env, selected).is_none());
    let source = prepare(r#"
class Character { char charValue() { return 'Z'; } }
interface Converter<T,E extends Throwable> { T apply(String text) throws E; }
class P { static char run(Converter<Character,?> value) throws Throwable { return value.apply("A").charValue(); } }
"#);
    let (source_expr, source_env) = input(source);
    let Expr::Call { receiver: Some(source_producer), .. } = source_expr else { panic!("SOURCE Character member"); };
    assert!(receiver_shape(source_producer, &source_env, source).is_none(), "SOURCE Character cannot borrow the native provider's result cast");
}

#[test]
fn stored_inline_source_sam_null_uses_the_declared_optional_canonical_return() {
    for body in ["s -> null", "s -> { hits++; return null; }"] {
        let source = format!(r#"
import java.util.Map;
import java.util.HashMap;
class P {{
 interface Converter<T,E extends Throwable> {{ T apply(String value) throws E; }}
 static int hits;
 static final Map<Class<?>,Converter<?,? extends Throwable>> MAP = create();
 static Map<Class<?>,Converter<?,? extends Throwable>> create() {{ return put(new HashMap<>()); }}
 static Map<Class<?>,Converter<?,? extends Throwable>> put(Map<Class<?>,Converter<?,? extends Throwable>> map) {{
   map.put(Character.class,{body}); return map;
 }}
 @SuppressWarnings("unchecked")
 static <T> Converter<T,?> get(Class<T> key) {{ return (Converter<T,?>)MAP.get(key); }}
 static char run() throws Throwable {{ return get(Character.class).apply("A"); }}
}}
"#);
        let ctx = prepare(&source);
        fn check(owner: &TypeDecl, ctx: LowerCtx<'_>) -> usize {
            owner.members.iter().map(|member| match member {
                Member::Type(child) => check(child, ctx),
                Member::Method(method) if method.name == "apply" => {
                    let shape = ctx.signatures.required_method_signature(owner, method)
                        .return_shape().unwrap();
                    let payload_type = shape.optional_element_type()
                        .expect("null callback result must qualify the canonical declared return");
                    let mut payload = shape.clone();
                    payload.java_ty = payload_type;
                    assert!(crate::erased_reference_storage::canonical_header_slot(&payload, ctx.facts),
                        "nullable SAM result keeps the original canonical header: {shape:?}");
                    1
                }
                _ => 0,
            }).sum()
        }
        assert_eq!(ctx.program.types.iter().map(|owner| check(owner, ctx)).sum::<usize>(), 1);
        let (expr, env) = input(ctx);
        let target = Slot::Return(RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Char)));
        for mode in [ResultPropagationMode::Propagate, ResultPropagationMode::UncaughtPanic] {
            let selected = LowerCtx { result_propagation_mode: mode, ..ctx };
            let value = lower_selected_erased_source_result_for_slot(expr, &env, &target, selected,
                &ExprRefinements::default()).expect("selected nullable SOURCE result conversion");
            let text = emit::emit_expr(&value);
            assert_eq!(text.matches(".apply(").count(), 1, "producer once: {text}");
            assert_eq!(text.matches("__java_provider_6a6176612e6c616e672e436861726163746572_cast").count(), 1,
                "checked original header once: {text}");
            assert_eq!(text.matches(".char_value()").count(), 1, "{text}");
            if mode == ResultPropagationMode::Propagate {
                assert!(!text.contains(".expect(\"Java null receiver\")"),
                    "Java try/catch must receive the unboxing NPE: {text}");
                assert!(text.contains("ok_or_else") && text.contains("NullPointerException"), "{text}");
            } else {
                assert!(text.contains(".expect(\"Java null receiver\")"), "uncaught completion: {text}");
            }
        }
    }
}
