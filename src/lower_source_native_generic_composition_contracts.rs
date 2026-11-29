use super::*;

const SOURCE: &str = r#"
import java.util.function.Function;
import java.util.function.UnaryOperator;
interface Rank extends UnaryOperator<double[]> { double[] apply(double[] input); }
class Actor implements Rank {
 static boolean failConstruction;
 Actor(){if(failConstruction)throw new IllegalStateException("source-constructor");}
 int calls;
 public double[] apply(double[] input){calls++;return new double[input.length];}
}
class P {
 static final IllegalStateException failure=new IllegalStateException("source-getter");
 static Rank get(Actor rank,boolean fail) throws Exception {if(fail)throw failure;return rank;}
 static Function<double[],double[]> getter(Actor rank,Function<double[],double[]> other) throws Exception {return get(rank,false).compose(other);}
 static Function<double[],double[]> throwing(Actor rank,Function<double[],double[]> other) throws Exception {return get(rank,true).andThen(other);}
 static Function<double[],double[]> created(Function<double[],double[]> other) throws Exception {return new Actor().compose(other);}
 static void nullGetter(Actor rank) throws Exception {get(rank,false).compose(null);}
 static Function<double[],double[]> direct(Rank rank,Function<double[],double[]> other) {return rank.compose(other);}
 static Function<double[],double[]> concrete(Actor rank,Function<double[],double[]> other) {return rank.andThen(other);}
 static void absent(Rank rank) {rank.compose(null);}
 static void use(Actor rank,Function<double[],double[]> other,double[] values) {
  Function<double[],double[]> first=direct(rank,other);first.apply(values);
  try {first.apply(null);}catch(NullPointerException ex){}
 }
}
"#;
fn context(name: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    native_path_original_contracts::prepared_batch_method(batch, "P", name)
}
#[test]
fn source_default_generic_composition_uses_solved_managed_input_and_result_domains() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    for name in ["direct", "concrete"] {
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", name);
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("call")
        };
        let Expr::Call {
            receiver: Some(receiver),
            ..
        } = expr
        else {
            panic!("receiver")
        };
        let actual = infer_expr_shape_with_context(receiver, &env, ctx.expr_shape_context());
        let operation = if name == "direct" {
            "compose"
        } else {
            "andThen"
        };
        assert!(
            ctx.source_symbols.prepared_original_type_replay().is_some(),
            "actual owned resolver table must survive callable planning"
        );
        let view = crate::expr_shape::source_native_sam_view_shape(
            &actual,
            operation,
            &env,
            ctx.expr_shape_context(),
        )
        .unwrap_or_else(|| {
            panic!(
                "selected source default view missing: {}",
                crate::source_native_sam_view::explain_selection(
                    actual.nominal_java_type(),
                    ctx.support_local_type_program,
                    ctx.source_symbols,
                    ctx.facts,
                    &[],
                )
            )
        });
        let rendered = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &view,
            ctx.facts,
            ctx.representations,
        ));
        assert!(
            rendered.contains("Function<") && rendered.contains("Rc<"),
            "{rendered}"
        );
        let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let rust = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(lower_method(
                ctx.program,
                owner,
                method,
                ctx,
            ))],
        });
        assert!(rust.contains("from_shared_fallible_fn"), "{rust}");
        assert!(
            !rust.contains("compile_error!")
                && !rust.contains(".compose(")
                && !rust.contains(".and_then("),
            "{rust}"
        );
    }
}
#[test]
fn source_default_literal_null_creation_stages_original_owner_without_native_placeholder() {
    let (ctx, env, method) = context("absent");
    let Stmt::Expr(expr) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("call")
    };
    let rust = emit::emit_expr(
        &native_generic_null_composition::lower(expr, &env, ctx).expect("source null default"),
    );
    assert!(rust.contains("NullPointerException"), "{rust}");
    assert!(
        !rust.contains("from_shared_fallible_fn") && !rust.contains("Box<dyn std::any::Any>"),
        "{rust}"
    );
}

#[test]
fn source_composition_completes_getter_and_constructor_before_owner_capture_once() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
    for name in ["getter", "throwing", "created", "null_getter"] {
        let (ctx, _env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", name);
        let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let rust = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(lower_method(
                ctx.program,
                owner,
                method,
                ctx,
            ))],
        });
        assert!(
            !rust.contains("compile_error!") && !rust.contains("??"),
            "{name}: {rust}"
        );
        assert!(
            !rust.contains(".compose(") && !rust.contains(".and_then("),
            "SOURCE facade fallback must not pass: {rust}"
        );
        if name == "null_getter" {
            assert!(rust.contains("NullPointerException"), "{rust}");
        } else {
            assert!(
                rust.contains("from_shared_fallible_fn"),
                "selected native composition adapter required: {rust}"
            );
        }
        if name == "created" {
            assert_eq!(rust.matches("Actor::new(").count(), 1, "{rust}");
        } else {
            assert_eq!(rust.matches("P::get(").count(), 1, "{rust}");
            let at = rust.find("P::get(").unwrap();
            let remaining = &rust[at..];
            let completed = remaining.find('?').expect("SOURCE getter Result completed");
            if let Some(mapped) = remaining.find(".map(") {
                assert!(
                    completed < mapped,
                    "Result must complete before optional-owner map: {rust}"
                );
            }
            if let Some(capture) = remaining.find("from_shared_fallible_fn") {
                assert!(
                    completed < capture,
                    "Result must complete before callback capture: {rust}"
                );
            }
        }
    }
}

#[test]
fn source_generic_composition_declines_declaring_parent_backend_replacements() {
    let (ctx, env, method) = context("direct");
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("call")
    };
    let Expr::Call {
        receiver: Some(receiver),
        ..
    } = expr
    else {
        panic!("receiver")
    };
    let actual = infer_expr_shape_with_context(receiver, &env, ctx.expr_shape_context());
    assert!(
        crate::expr_shape::source_native_sam_view_shape(
            &actual,
            "compose",
            &env,
            ctx.expr_shape_context()
        )
        .is_some()
    );
    for provenance in [
        crate::facts::FactProvenance::UserOverride,
        crate::facts::FactProvenance::ExternalLibraryPack,
    ] {
        let mut facts = ctx.facts.clone();
        facts
            .external_rust_result_facts
            .push(crate::facts::ExternalRustResultFact {
                receiver_type: Some("java.util.function.Function".into()),
                method_name: "compose".into(),
                arg_count: Some(1),
                returns_result: true,
                provenance,
            });
        let changed = LowerCtx {
            facts: &facts,
            ..ctx
        };
        assert!(
            crate::expr_shape::source_native_sam_view_shape(
                &actual,
                "compose",
                &env,
                changed.expr_shape_context()
            )
            .is_none()
        );
        let mut facts = ctx.facts.clone();
        facts
            .external_api_effect_facts
            .push(crate::facts::ExternalApiEffectFact {
                method_name: "compose".into(),
                receiver_type: Some("java.util.function.Function".into()),
                arg_count: Some(1),
                parameter_patterns: None,
                role: crate::facts::ExternalApiRole::Getter,
                receiver_mutability: crate::facts::ReceiverMutabilityFact::ReadOnly,
                return_type: None,
                return_nullability: NullabilityState::Unknown,
                thrown: vec![],
                provenance,
            });
        let changed = LowerCtx {
            facts: &facts,
            ..ctx
        };
        assert!(
            crate::expr_shape::source_native_sam_view_shape(
                &actual,
                "compose",
                &env,
                changed.expr_shape_context()
            )
            .is_none()
        );
    }
}

#[test]
fn callable_planning_retains_owned_symbols_without_promoting_legacy_replay() {
    let (ctx, env, method) = context("direct");
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(receiver),
        ..
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("call")
    };
    assert!(ctx.source_symbols.prepared_original_type_replay().is_some());
    let actual = infer_expr_shape_with_context(receiver, &env, ctx.expr_shape_context());
    let legacy = plan_lowering_callable_context_with_original_types(
        ctx.support_local_type_program,
        ctx.source_summary_type_program,
        ctx.context_sources_are_emitted,
        ctx.facts,
        ctx.signatures,
        ctx.representations,
        ctx.prepared_original_types.cloned(),
    );
    assert!(
        legacy
            .source_symbols
            .prepared_original_type_replay()
            .is_none()
    );
    assert!(
        crate::source_native_sam_view::Selected::select(
            actual.nominal_java_type(),
            ctx.support_local_type_program,
            &legacy.source_symbols,
            ctx.facts,
            &[]
        )
        .is_none()
    );
    assert!(
        crate::source_native_sam_view::Selected::select(
            actual.nominal_java_type(),
            ctx.support_local_type_program,
            ctx.source_symbols,
            ctx.facts,
            &[]
        )
        .is_some()
    );
    let mut stale = ctx.support_local_type_program.clone();
    stale.imports.clear();
    assert!(
        crate::source_native_sam_view::Selected::select(
            actual.nominal_java_type(),
            &stale,
            ctx.source_symbols,
            ctx.facts,
            &[]
        )
        .is_none()
    );
}

const MIXED_LITERAL_SOURCE: &str = r#"
import java.util.function.Function;
import java.util.function.UnaryOperator;
interface MixedRank extends UnaryOperator<double[]> { double[] apply(double[] input); }
class MixedActor implements MixedRank {
 double[] last;
 public double[] apply(double[] input) { last=input; input[0]+=15; return input; }
}
class MixedProbe {
 static MixedActor saved;
 static Function<int[],double[]> mixed(MixedRank ranking) {
  return ranking.compose((int[] integers)->new double[]{integers[0]})
    .andThen((double[] values)->{ values[0]+=100; return values; });
 }
 static Function<double[],double[]> nativeImplicit(Function<double[],double[]> function) {
  return function.andThen(value -> value);
 }
 static double[] use() {
  saved=new MixedActor();
  return mixed(saved).apply(new int[]{7});
 }
}
"#;

#[test]
fn source_literal_composition_shares_distinct_input_and_managed_alias_result_schema() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "MixedProbe.java",
        MIXED_LITERAL_SOURCE,
    )]);
    let (ctx, env, method) =
        native_path_original_contracts::prepared_batch_method(batch, "MixedProbe", "mixed");
    let Stmt::Return(Some(outer)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("return")
    };
    let Expr::Call {
        receiver: Some(inner),
        args,
        ..
    } = outer
    else {
        panic!("outer")
    };
    let shape = crate::expr_shape::native_functional_call_result_shape(
        outer,
        &env,
        ctx.expr_shape_context(),
    )
    .expect("literal recursive product");
    let inputs = functional_interface_input_shapes_for_slot(&shape, ctx).unwrap();
    assert_eq!(
        crate::types::without_nullable(&inputs[0].java_ty),
        &JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int)))
    );
    let result = native_functional_result_slot(&shape, ctx).unwrap();
    assert!(
        result.native_allocation.shared(),
        "actual SOURCE returned array must keep its header: {result:?}"
    );
    let inner_shape = crate::expr_shape::native_functional_call_result_shape(
        inner,
        &env,
        ctx.expr_shape_context(),
    )
    .expect("compose product");
    let after_input = native_functional_result_slot(&inner_shape, ctx).unwrap();
    let receiver_ty = inner_shape
        .optional_element_type()
        .unwrap_or_else(|| inner_shape.java_ty.clone());
    let contract =
        crate::stdlib::NativeGenericCompositionContract::for_call(&receiver_ty, "andThen", 1)
            .unwrap();
    let schema = crate::expr_shape::literal_generic_composition_shapes(
        &args[0],
        &inner_shape,
        crate::stdlib::NativeFunctionalComposition::After,
        &contract,
        &env,
        ctx.expr_shape_context(),
    )
    .unwrap();
    let argument_input = functional_interface_input_shapes_for_slot(&schema.argument, ctx)
        .unwrap()
        .remove(0);
    let argument_output = native_functional_result_slot(&schema.argument, ctx).unwrap();
    assert_eq!(
        argument_input.native_allocation,
        after_input.native_allocation
    );
    assert_eq!(
        argument_output.native_allocation, after_input.native_allocation,
        "return values aliases the same managed argument"
    );
    let owner = ctx
        .program
        .types
        .iter()
        .find(|ty| ty.name == "MixedProbe")
        .unwrap();
    let rust = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(
            ctx.program,
            owner,
            method,
            ctx,
        ))],
    });
    assert!(
        !rust.contains("compile_error!")
            && !rust.contains(".compose(")
            && !rust.contains(".and_then("),
        "{rust}"
    );
    assert!(rust.contains("from_shared_fallible_fn"), "{rust}");
    let (native_ctx, _, native_method) = native_path_original_contracts::prepared_batch_method(
        batch,
        "MixedProbe",
        "native_implicit",
    );
    let owner = native_ctx
        .program
        .types
        .iter()
        .find(|ty| ty.name == "MixedProbe")
        .unwrap();
    let native_rust = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(
            native_ctx.program,
            owner,
            native_method,
            native_ctx,
        ))],
    });
    assert!(
        !native_rust.contains("compile_error!") && !native_rust.contains(".and_then("),
        "existing implicit native callback path remains available: {native_rust}"
    );
}

#[test]
fn source_literal_composition_refuses_missing_solved_binding_and_stale_source_authority() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "MixedProbe.java",
        MIXED_LITERAL_SOURCE,
    )]);
    let (ctx, env, method) =
        native_path_original_contracts::prepared_batch_method(batch, "MixedProbe", "mixed");
    let Stmt::Return(Some(outer)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("return")
    };
    assert!(
        crate::expr_shape::native_functional_call_result_shape(
            outer,
            &env,
            ctx.expr_shape_context()
        )
        .is_some()
    );
    let missing = ctx.expr_shape_context().with_solved_locals(&[]);
    assert!(
        crate::expr_shape::native_functional_call_result_shape(outer, &env, missing).is_none(),
        "no invented physical callback parameter"
    );
    let mut changed = outer.clone();
    let Expr::Call { args, .. } = &mut changed else {
        panic!("outer")
    };
    let Expr::Lambda { params, .. } = &mut args[0] else {
        panic!("lambda")
    };
    params[0].binding = None;
    assert!(
        crate::expr_shape::native_functional_call_result_shape(
            &changed,
            &env,
            ctx.expr_shape_context()
        )
        .is_none()
    );
    for provenance in [
        crate::facts::FactProvenance::UserOverride,
        crate::facts::FactProvenance::ExternalLibraryPack,
    ] {
        let mut facts = ctx.facts.clone();
        facts
            .external_rust_result_facts
            .push(crate::facts::ExternalRustResultFact {
                receiver_type: Some("java.util.function.Function".into()),
                method_name: "compose".into(),
                arg_count: Some(1),
                returns_result: true,
                provenance,
            });
        let changed_ctx = LowerCtx {
            facts: &facts,
            ..ctx
        };
        assert!(
            crate::expr_shape::native_functional_call_result_shape(
                outer,
                &env,
                changed_ctx.expr_shape_context()
            )
            .is_none(),
            "a replacement compose body owns its result ABI"
        );
    }
    let mut stale = ctx.support_local_type_program.clone();
    stale.imports.clear();
    assert!(
        crate::expr_shape::native_functional_call_result_shape(
            outer,
            &env,
            ctx.expr_shape_context().with_source_program(&stale)
        )
        .is_none(),
        "stale owned SOURCE selection cannot supply physical callback slots"
    );
}
