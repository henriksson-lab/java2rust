#[cfg(test)]
#[path = "stream_mapper_primitive_shape_tests.rs"]
mod mapper_primitive_result_contracts;

use crate::effective_facts::EffectiveFacts;
use crate::facts::FactSet;
use crate::java_ir::{Expr, JavaType, PrimitiveType};
use crate::shape_projection::iteration_element_shape_with_effective_facts;
use crate::slot_shape::RustSlotShape;
use crate::types::{TypeEnv, infer_expr_type, optional_element_type, stream_element_type};

/// Immediate stream creation and terminal traversal are different effects.
/// The same typed source classification also supplies cursor capabilities.
pub(crate) fn visit_retained_stream_sources(
    expr: &Expr,
    env: &crate::expr_shape::ShapeEnv,
    ctx: crate::expr_shape::ExprShapeContext<'_>,
    mut visit: impl FnMut(&Expr, RustSlotShape, bool),
) {
    let Some(facts) = ctx.facts() else {
        return;
    };
    crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut |node| {
        if crate::call_plan::native_reference_stream_array_generator(node,env.type_env(),facts)
            && let Expr::Call{receiver:Some(source),args,..}=node
        {
            visit(source,crate::expr_shape::infer_expr_shape_with_context(source,env,ctx),true);
            let callback=crate::expr_shape::infer_expr_shape_with_context(&args[0],env,ctx);
            if callback.optional_element_type().is_some() || matches!(&args[0],Expr::Literal(crate::java_ir::Literal::Null)){
                visit(&args[0],callback,false);
            }
        }
        if let Some(plan) =
            crate::stream::build_stream_plan_with_shape_context(node, env, ctx, facts)
        {
            let source = plan.source().expr();
            let parent = crate::expr_shape::infer_expr_shape_with_context(source, env, ctx);
            if crate::call_plan::retained_native_iteration_element_type(&parent, facts).is_some()
                || crate::stream::native_stored_stream_source(source, env.type_env(), facts)
            {
                visit(source, parent, true);
            }
        }
        if let Expr::Call {
            receiver: Some(source),
            name,
            args,
            ..
        } = node
            && ((matches!(name.as_str(), "map" | "filter" | "mapToInt" | "map_to_int" | "mapToLong" | "map_to_long" | "mapToDouble" | "map_to_double") && args.len() == 1)
                || (name == "distinct" && args.is_empty()
                    && crate::stream::native_integral_stream_type(&crate::types::infer_expr_type(source, env.type_env()))))
            && crate::stream::native_stored_stream_source(source, env.type_env(), facts)
        {
            visit(
                source,
                crate::expr_shape::infer_expr_shape_with_context(source, env, ctx),
                true,
            );
            if let Some(argument) = args.first() {
                let callback = crate::expr_shape::infer_expr_shape_with_context(argument, env, ctx);
                if callback.optional_element_type().is_some()
                    || matches!(argument, Expr::Literal(crate::java_ir::Literal::Null))
                { visit(argument, callback, false); }
            }
        }
        if let Expr::Call {
            receiver: Some(owner),
            name,
            args,
            ..
        } = node
            && let Expr::Var(owner, _) = owner.as_ref()
            && ((name == "of"
                && crate::stdlib::canonical_external_receiver_type_key(owner) == "Stream")
                || (name == "stream"
                    && crate::stdlib::canonical_external_receiver_type_key(owner) == "Arrays"))
            && !crate::call_plan::java_type_owner_is_parsed_source(owner, env.type_env(), facts)
            && let [source] = args.as_slice()
        {
            let parent = crate::expr_shape::infer_expr_shape_with_context(source, env, ctx);
            let ty = parent
                .optional_element_type()
                .unwrap_or_else(|| parent.java_ty.clone());
            if matches!(ty, JavaType::Array(_)) {
                visit(source, parent, false);
            }
        }
        if let Expr::Call {
            receiver: Some(source),
            name,
            args,
            ..
        } = node
            && args.is_empty()
            && matches!(
                name.as_str(),
                "stream" | "parallelStream" | "parallel_stream"
            )
        {
            let parent = crate::expr_shape::infer_expr_shape_with_context(source, env, ctx);
            if crate::call_plan::retained_native_iteration_element_type(&parent, facts).is_some() {
                visit(source, parent, false);
            }
        }
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamSourceCapabilityPolicy {
    capability_element: Option<JavaType>,
}

impl StreamSourceCapabilityPolicy {
    pub fn capability_element(&self) -> Option<&JavaType> {
        self.capability_element.as_ref()
    }

    fn into_capability_element(self) -> Option<JavaType> {
        self.capability_element
    }
}

pub fn stream_source_capability_policy(
    source_ty: &JavaType,
    facts: &FactSet,
) -> StreamSourceCapabilityPolicy {
    let effective_facts = EffectiveFacts::new(facts);
    stream_source_capability_policy_with_effective_facts(source_ty, &effective_facts)
}

pub fn stream_source_capability_policy_with_effective_facts(
    source_ty: &JavaType,
    facts: &EffectiveFacts,
) -> StreamSourceCapabilityPolicy {
    StreamSourceCapabilityPolicy {
        capability_element: facts.sequence_element_type_for(source_ty),
    }
}

pub fn infer_stream_lambda_body_shape_with_facts(
    expr: &Expr,
    default: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> RustSlotShape {
    if let Some(shape) = infer_stream_lambda_call_shape_from_shared_plan(expr, default, env, facts)
    {
        return shape;
    }
    // A mapper's primitive result is a produced value, not an identity
    // projection of the input reference. In particular the HelpFormatter
    // ternary (minimum : String.length()) yields i32 even for SOURCE items.
    // Keep reference/header results on the selected shared-call/default path;
    // nominal reference typing alone cannot mint an owning header recipe.
    if let JavaType::Primitive(primitive) = infer_expr_type(expr, env) {
        return RustSlotShape::for_storage(JavaType::Primitive(primitive));
    }
    default.clone()
}

pub fn infer_stream_map_to_int_shape(_expr: &Expr) -> RustSlotShape {
    RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Int))
}

pub fn infer_stream_source_element_shape_with_facts(
    source: &Expr,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    // The resolver has already substituted a source declaration's generic
    // return type. A fallback external facade must not erase that information
    // (or make a non-sequence source method look like a sequence).
    if let Expr::Call {
        resolved: Some(call),
        ..
    } = source
        && crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts)
    {
        let effective_facts = EffectiveFacts::new(facts);
        return infer_stream_source_element_shape_with_effective_facts(
            source,
            env,
            &effective_facts,
        );
    }
    if let Some(element_ty) = external_call_stream_source_element_type(source, env, facts) {
        let effective_facts = EffectiveFacts::new(facts);
        return Some(iteration_element_shape_with_effective_facts(
            element_ty,
            &effective_facts,
        ));
    }
    let effective_facts = EffectiveFacts::new(facts);
    infer_stream_source_element_shape_with_effective_facts(source, env, &effective_facts)
}

/// A solved source slot can refine element nullability without changing the
/// Java collection's declared type. Preserve that physical element contract
/// before planning callbacks, rather than repairing it in individual renderers.
pub(crate) fn infer_stream_source_element_shape_with_context(
    source: &Expr,
    env: &crate::expr_shape::ShapeEnv,
    ctx: crate::expr_shape::ExprShapeContext<'_>,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    let source_shape = crate::expr_shape::infer_expr_shape_with_context(source, env, ctx);
    // A retained Stream is a cursor, not a collection allocation. Its actual
    // stored child is already solved, including map-produced header domains.
    if let JavaType::Named{name,..}=crate::types::without_nullable(&source_shape.java_ty)
        && crate::stdlib::canonical_external_receiver_type_key(name)=="Stream"
        && !crate::call_plan::java_type_owner_is_parsed_source(name,env.type_env(),facts)
        && let Some(representations)=ctx.representations()
        && let Some(element)=crate::shape_projection::native_collection_stored_child_shape(&source_shape,0,facts,representations)
    {return Some(element);}
    // Plain/fresh collections have the same stored generic child as their
    // retained counterparts. Enhanced-for's later unboxing is not the item
    // ABI of reference Stream<T>; use the actual storage projection here too.
    if EffectiveFacts::new(facts).retained_native_collection_kind(&source_shape.java_ty).is_some()
        && let Some(representations) = ctx.representations()
        && let Some(element) = crate::shape_projection::native_collection_stored_child_shape(
            &source_shape, 0, facts, representations)
    { return Some(element); }
    if let Some(element) = crate::shape_projection::retained_iteration_element_shape(
        &source_shape,
        facts,
        ctx.representations(),
    ) {
        return Some(element);
    }
    let declared = infer_stream_source_element_shape_with_facts(source, env.type_env(), facts)?;
    let effective_facts = EffectiveFacts::new(facts);
    if let Some(element) = stream_array_element_shape(&source_shape, &effective_facts) {
        return Some(element);
    }
    let source_ty = source_shape
        .optional_element_type()
        .unwrap_or_else(|| source_shape.java_ty.clone());
    let physical_element = stream_element_type(&source_ty)
        .or_else(|| stream_source_capability_policy(&source_ty, facts).into_capability_element());
    let mut element = match physical_element {
        Some(element) if element != declared.java_ty => {
            crate::shape_projection::iteration_element_shape(element, facts)
        }
        _ => declared,
    };
    element.inherit_native_collection_child(&source_shape, 0);
    Some(element)
}

pub fn infer_stream_source_element_shape_with_effective_facts(
    source: &Expr,
    env: &TypeEnv,
    facts: &EffectiveFacts,
) -> Option<RustSlotShape> {
    let source_shape = RustSlotShape::for_storage(infer_expr_type(source, env));
    if let Some(element) = stream_array_element_shape(&source_shape, facts) {
        return Some(element);
    }
    stream_source_element_type_with_effective_facts(source, env, facts)
        .map(|ty| iteration_element_shape_with_effective_facts(ty, facts))
}

fn stream_array_element_shape(
    source: &RustSlotShape,
    facts: &EffectiveFacts<'_>,
) -> Option<RustSlotShape> {
    let element = source.optional_element_type();
    let ty = element.as_ref().unwrap_or(&source.java_ty);
    if matches!(ty, JavaType::Array(_)) {
        crate::shape_projection::indexed_read_shape_for_access_with_effective_facts(source, facts)
    } else {
        None
    }
}

fn infer_stream_lambda_call_shape_from_shared_plan(
    expr: &Expr,
    default: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let mut lambda_env;
    let env = if let Expr::Var(receiver_name, _) = receiver.as_ref() {
        if env.local_type(receiver_name).is_none()
            && !stream_receiver_is_static_utility_owner(receiver_name, name, args.len(), facts)
        {
            lambda_env = env.clone();
            lambda_env.insert_local(receiver_name.clone(), default.java_ty.clone());
            &lambda_env
        } else {
            env
        }
    } else {
        env
    };
    let target = crate::call_plan::plan_call_target_with_facts_and_arity(
        Some(receiver),
        name,
        args.len(),
        resolved.as_ref(),
        facts,
        env,
    );
    if let Some(lowered) = crate::call_plan::native_java_call_lowered_type(&target) {
        return Some(lowered.into_slot_shape());
    }
    crate::call_plan::external_call_lowered_type(Some(receiver), name, args.len(), facts, env, None)
        .map(|lowered| lowered.into_slot_shape())
}

fn stream_receiver_is_static_utility_owner(
    receiver_name: &str,
    method_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> bool {
    let owner = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    crate::stdlib::external_api_method_role(Some(&owner), method_name, arg_count)
        != crate::facts::ExternalApiRole::Unknown
        || facts
            .external_api_effect_for_receiver_with_arity(Some(&owner), method_name, Some(arg_count))
            .is_some()
        || facts
            .facade_abi_for_external_method(&owner, method_name, arg_count)
            .is_some()
}

fn stream_source_element_type_with_effective_facts(
    source: &Expr,
    env: &TypeEnv,
    facts: &EffectiveFacts,
) -> Option<JavaType> {
    if is_int_stream_range_source(source) {
        return Some(JavaType::Primitive(PrimitiveType::Int));
    }
    let source_ty = infer_expr_type(source, env);
    let capability = stream_source_capability_policy_with_effective_facts(&source_ty, facts);
    stream_element_type(&source_ty)
        .or_else(|| capability.into_capability_element())
        .or_else(|| {
            let element_ty = optional_element_type(&source_ty)?;
            let capability =
                stream_source_capability_policy_with_effective_facts(&element_ty, facts);
            stream_element_type(&element_ty).or_else(|| capability.into_capability_element())
        })
}

fn external_call_stream_source_element_type(
    source: &Expr,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    let Expr::Call {
        receiver,
        name,
        args,
        ..
    } = source
    else {
        return None;
    };
    let lowered = crate::call_plan::external_call_lowered_type(
        receiver.as_deref(),
        name,
        args.len(),
        facts,
        env,
        None,
    )?;
    let java_ty = lowered.java_ty()?;
    stream_element_type(java_ty)
}

fn is_int_stream_range_source(source: &Expr) -> bool {
    matches!(
        source,
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if args.len() == 2
            && matches!(receiver.as_ref(), Expr::Var(owner, _)
                if crate::stdlib::canonical_external_receiver_type_key(owner) == "IntStream")
            && matches!(name.as_str(), "range" | "range_closed")
    )
}

#[cfg(test)]
mod owned_primitive_stage_effect_contracts {
    use super::*;
    #[test]
    fn native_primitive_mapping_and_integral_distinct_keep_immediate_link_effects() {
        let facts = FactSet::default(); let mut env = crate::expr_shape::ShapeEnv::new();
        env.insert_local("doubles", crate::parser::parse_hierarchy_type("java.util.stream.DoubleStream"));
        env.insert_local("longs", crate::parser::parse_hierarchy_type("java.util.stream.LongStream"));
        env.insert_local("objects", crate::parser::parse_hierarchy_type("java.util.stream.Stream<String>"));
        env.insert_local("callback", JavaType::Nullable(Box::new(crate::parser::parse_hierarchy_type("java.util.function.DoubleToLongFunction"))));
        let ctx = crate::expr_shape::ExprShapeContext::new(None, None, Some(&facts));
        for (text, linked, null_callback) in [("doubles.mapToLong(callback)", true, true), ("longs.distinct()", true, false), ("doubles.distinct()", false, false), ("objects.distinct()", false, false)] {
            let expression = crate::parser::parse_expr(text); let mut visits = vec![];
            visit_retained_stream_sources(&expression, &env, ctx, |_, _, consumed| visits.push(consumed));
            assert_eq!(visits.contains(&true), linked, "{text}");
            assert_eq!(visits.contains(&false), null_callback, "{text}");
        }
    }
}

#[cfg(test)]
mod actual_stored_reference_stream_item_contracts {
    use super::*;
    #[test]
    fn parsed_source_integer_item_does_not_acquire_native_unboxing() {
        let parsed=crate::parser::parse_java_source("class Integer { int state; }");
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let facts=&resolved.facts;let reps=crate::representation::plan_representations(&resolved.program,facts);
        let item=JavaType::Named {name:"Integer".into(),args:vec![]};
        assert!(EffectiveFacts::new(facts).native_boxed_number_primitive(&item).is_none());
        let parent=RustSlotShape::for_storage(JavaType::Named {name:"List".into(),args:vec![item.clone()]});
        let mut env=crate::expr_shape::ShapeEnv::default();env.insert_local_shape("values",parent);
        let ctx=crate::expr_shape::ExprShapeContext::new(None,Some(&reps),Some(facts));
        let element=infer_stream_source_element_shape_with_context(&Expr::Var("values".into(), Default::default()),&env,ctx,facts).expect("actual SOURCE item slot");
        assert_eq!(crate::types::without_nullable(&element.java_ty),&item);
        assert!(EffectiveFacts::new(facts).native_boxed_number_primitive(&element.java_ty).is_none());
    }

    #[test]
    fn plain_collection_stream_reuses_boxed_stored_child_and_current_header_domain() {
        let facts=FactSet::default(); let reps=crate::representation::RepresentationPlan::default();
        for name in ["Integer","java.lang.Integer"] {
            let item=JavaType::Named {name:name.into(),args:vec![]};
            for item in [item.clone(),crate::types::nullable_java_type(item)] {
                let parent=RustSlotShape::for_storage(JavaType::Named {name:"List".into(),args:vec![item]});
                let mut env=crate::expr_shape::ShapeEnv::default();env.insert_local_shape("values",parent.clone());
                let ctx=crate::expr_shape::ExprShapeContext::new(None,Some(&reps),Some(&facts));
                let element=infer_stream_source_element_shape_with_context(&Expr::Var("values".into(), Default::default()),&env,ctx,&facts).expect("actual generic stored child");
                let expected=crate::shape_projection::native_collection_stored_child_shape(&parent,0,&facts,&reps).unwrap();
                assert_eq!(element,expected,"{name}");
                assert!(!matches!(crate::types::without_nullable(&element.java_ty),JavaType::Primitive(_)),"a reference stream must not silently unbox: {element:?}");
            }
        }
    }
}
