//! Native lowering for the exact JDK Objects.hash(Object...) declaration.
use super::*;
use crate::original_java_authority::{
    InvocationMode, OriginalExecutableContext, PreparedOriginalMethodSelection, ReceiverRole,
};

const OWNER: &str = "java.util.Objects";
const DESCRIPTOR: &str = "([Ljava/lang/Object;)I";

fn selected(method: &PreparedOriginalMethodSelection) -> bool {
    method.target_origin() == "CLASS"
        && method.target_module() == "java.base"
        && method.target_binary_owner() == OWNER
        && method.java_name() == "hash"
        && method.declared_erasure_descriptor() == DESCRIPTOR
        && method.instantiated_descriptor() == DESCRIPTOR
        && method.invocation_result_descriptor() == "I"
        && method.invocation_mode() == InvocationMode::Static
        && method
            .modifiers()
            .iter()
            .any(|modifier| modifier == "PUBLIC")
        && method.declared_varargs()
}

fn default_backend(facts: &FactSet, count: usize) -> bool {
    use crate::facts::FactProvenance::{ExternalLibraryPack, UserOverride};
    let replaced = |provenance| matches!(provenance, ExternalLibraryPack | UserOverride);
    facts.external_crate_rust_type_name_for(OWNER).is_none()
        && facts
            .external_rust_crate_mapping_pack_for_type(OWNER)
            .is_none()
        && [1, count].into_iter().all(|arity| {
            facts
                .external_crate_api_mapping_for_receiver(OWNER, "hash", Some(arity))
                .is_none()
                && !facts
                    .external_rust_result_for_receiver(Some(OWNER), "hash", Some(arity))
                    .is_some_and(|fact| replaced(fact.provenance))
                && !facts
                    .external_rust_return_type_for_receiver(Some(OWNER), "hash", Some(arity))
                    .is_some_and(|fact| replaced(fact.provenance))
                && !facts.facade_abi_facts.iter().any(|fact| {
                    replaced(fact.provenance)
                        && fact.key.member_name() == "hash"
                        && fact.key.arity() == arity
                        && crate::facts::external_type_name_matches(fact.key.owner_type(), OWNER)
                })
                && !facts.external_api_effect_facts.iter().any(|fact| {
                    replaced(fact.provenance)
                        && fact.method_name == "hash"
                        && fact.arg_count.is_none_or(|count| count == arity)
                        && fact.receiver_type.as_deref().is_none_or(|owner| {
                            crate::facts::external_type_name_matches(owner, OWNER)
                        })
                })
                && !(0..arity).any(|index| {
                    facts
                        .external_api_argument_effect_for_receiver_with_arity(
                            Some(OWNER),
                            "hash",
                            Some(arity),
                            index,
                        )
                        .is_some_and(|fact| replaced(fact.provenance))
                })
        })
}

fn observed<'a>(
    expr: &Expr,
    facts: &FactSet,
    prepared: Option<&'a crate::original_string_type_binding::PreparedOriginalTypeReplay>,
) -> Option<&'a PreparedOriginalMethodSelection> {
    let Expr::Call {
        name, args, origin, ..
    } = expr
    else {
        return None;
    };
    if name != "hash" {
        return None;
    }
    let method = prepared?
        .method_selections()?
        .selection_for_call_snapshot(origin.original_site()?)
        .ok()??;
    (selected(method)
        && method.argument_descriptors().len() == args.len()
        && default_backend(facts, args.len()))
    .then_some(method)
}

pub(crate) fn has_checked_effect(
    expr: &Expr,
    facts: &FactSet,
    prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
) -> bool {
    observed(expr, facts, prepared).is_some()
}

fn emitting_context(expr: &Expr, ctx: LowerCtx<'_>) -> Option<OriginalExecutableContext> {
    if let Some((owner, field)) = ctx.current_field_initializer {
        if !current_field_initializer_origin_is_valid(owner, field, ctx) {
            return None;
        }
        let Expr::Call { origin, .. } = expr else {
            return None;
        };
        let context = origin.original_site()?.executable_context();
        let OriginalExecutableContext::FieldInitializer {
            field: selected, ..
        } = context
        else {
            return None;
        };
        return (field.original_type_use.as_ref()?.declaration() == selected)
            .then(|| context.clone());
    }
    if let Some(initializer) = ctx.current_initializer_type_scope {
        return initializer.proof?.method_call_context(expr);
    }
    let method = ctx.current_method_decl.and_then(|method| {
        method
            .original_type_context
            .as_ref()
            .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
    });
    let constructor = ctx.current_constructor_decl.and_then(|constructor| {
        constructor
            .original_type_context
            .as_ref()
            .and_then(|index| {
                index.named_declaration_at(constructor.span, "constructor_declaration")
            })
    });
    method
        .or(constructor)
        .cloned()
        .map(OriginalExecutableContext::NamedCallable)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arguments {
    NullArray,
    FixedArray,
    Expanded,
}

fn arguments(descriptors: &[String]) -> Arguments {
    // Object[] is the only formal. Null and reference arrays are assignable
    // to it, including multidimensional primitive arrays. A one-dimensional
    // primitive array is an Object element, as is an explicit Object cast.
    match descriptors {
        [arg] if arg == "NULL" => Arguments::NullArray,
        [arg] if arg.starts_with("[L") || arg.starts_with("[[") => Arguments::FixedArray,
        _ => Arguments::Expanded,
    }
}

/// Original argument descriptors identify an otherwise unqualified wrapper
/// only at this admitted JDK invocation. The physical header and its owning
/// copy must independently match the default runtime before erasure.
fn lower_boxed_hash_argument(
    arg: &Expr,
    descriptor: &str,
    target: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    let owner = descriptor
        .strip_prefix('L')?
        .strip_suffix(';')?
        .replace('/', ".");
    let wrapper = JavaType::Named {
        name: owner,
        args: vec![],
    };
    let primitive =
        crate::conversion_plan::native_boxed_numeric_default_owner(&wrapper, ctx.facts)?;
    let mut produced = current_instance_field_shape_with_env(arg, env, ctx)
        .unwrap_or_else(|| physical_call_value_shape(arg, env, ctx));
    produced.ownership = OwnershipShape::Owned;

    let owning_wrapper = RustSlotShape::for_storage(wrapper);
    let header =
        RustType::Named(crate::java_number_plan::numeric_wrapper_rust_name(primitive)?.into());
    let nullable = produced.optional_element_type().is_some();
    let expected = if nullable {
        RustType::Option(Box::new(header))
    } else {
        header
    };
    let physical = rust_type_for_slot_with_facts_and_representations(
        &produced,
        ctx.facts,
        ctx.representations,
    );
    if physical != expected {
        return None;
    }

    let payload = crate::conversion_plan::optional_element_slot_shape_with_facts(
        target,
        target.optional_element_type()?,
        ctx.facts,
    );
    let receipt = crate::conversion_plan::native_boxed_canonical_erasure_plan(
        &owning_wrapper,
        &payload,
        ctx.facts,
    )?;
    // The Object[] payload cloner operates on the original owning header.
    // Peel nullable transport only around the call, never on the Java value.
    let value = lower_argument_for_explicit_slot(arg, env, Slot::Argument(produced), ctx);
    let value = apply_result_propagation_policy_from_ctx(value, arg, env, ctx);
    let factory = RustExpr::path([receipt.factory_owner(), receipt.factory_method()]);
    Some(if nullable {
        receiver_method_call_projection_exact(value, "map", vec![factory])
    } else {
        option_some_projection(function_call_projection(factory, vec![value]))
    })
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let original = observed(expr, ctx.facts, ctx.prepared_original_types)?;
    Some(
        match lower_selected(expr, original, env, ctx, refinements) {
            Ok(value) => value,
            Err(message) => crate::unsupported::compile_error_expr(message),
        },
    )
}

fn lower_selected(
    expr: &Expr,
    original: &PreparedOriginalMethodSelection,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Result<RustExpr, &'static str> {
    let Expr::Call { receiver, args, .. } = expr else {
        unreachable!();
    };
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type);
    let owner = lexical.and_then(|name| find_context_type_decl_by_erased_name(ctx, name));
    let current = emitting_context(expr, ctx)
        .filter(|context| context == original.context())
        .and(owner)
        .is_some_and(|owner| {
            let prepared = ctx.prepared_original_types.expect("observed METHOD");
            [ctx.support_local_type_program, ctx.program]
                .into_iter()
                .any(|program| {
                    prepared
                        .constructor_body_scope(program)
                        .ok()
                        .flatten()
                        .and_then(|scope| scope.method_selection(owner, expr).ok().flatten())
                        .or_else(|| {
                            prepared
                                .capture_preserved_named_method_selection(program, owner, expr)
                                .ok()
                                .flatten()
                        })
                        .is_some_and(|method| selected(method.original_selection()))
                })
        });
    if !current {
        return Err("native Objects.hash requires its authenticated current JDK call site");
    }

    let mut stmts = Vec::new();
    if original.receiver_role() == ReceiverRole::Expression {
        let qualifier = receiver
            .as_deref()
            .ok_or("native Objects.hash lacks its evaluated qualifier")?;
        let value = lower_expr_with_refinements(qualifier, env, ctx, refinements);
        stmts.push(ordered_assignment_let_stmt(
            &env.fresh_local_name("__java_objects_hash_qualifier"),
            apply_result_propagation_policy_from_ctx(value, qualifier, env, ctx),
        ));
    }
    let value = match arguments(original.argument_descriptors()) {
        Arguments::NullArray => RustExpr::Literal("0i32".into()),
        Arguments::FixedArray if reference_cast_null_literal(&args[0]).is_some() => {
            RustExpr::Literal("0i32".into())
        }
        Arguments::FixedArray => {
            let array = &args[0];
            let name = if let Some((prelude, name)) =
                lower_immediate_erased_array_capture(array, env, ctx, refinements)
            {
                stmts.extend(prelude);
                name
            } else {
                let mut shape = RustSlotShape::for_storage(crate::types::nullable_java_type(
                    crate::parser::parse_type("java.lang.Object[]"),
                ));
                shape.view = ViewShape::ReferenceArray;
                let value = lower_stored_reference_array_for_slot(
                    array,
                    env,
                    &Slot::Argument(shape),
                    ctx,
                    refinements,
                )
                .ok_or(
                    "native Objects.hash fixed arity requires a retained reference-array view",
                )?;
                let name = env.fresh_local_name("__java_objects_hash_array");
                stmts.push(ordered_assignment_let_stmt(&name, value));
                name
            };
            let loan = receiver_method_call_projection_exact(RustExpr::Var(name), "as_ref", vec![]);
            apply_result_value_policy_from_ctx(
                function_call_projection(
                    RustExpr::path(["java_objects_hash_array_result"]),
                    vec![loan],
                ),
                ctx,
            )
        }
        Arguments::Expanded => {
            let mut element = RustSlotShape::for_storage(crate::types::nullable_java_type(
                crate::parser::parse_type("java.lang.Object"),
            ));
            element.dispatch = DispatchShape::ErasedObject;
            element.ownership = OwnershipShape::Owned;
            element.erased_reference_storage.require_canonical_at(&[]);
            let values = args
                .iter()
                .zip(original.argument_descriptors())
                .map(|(arg, descriptor)| {
                    if let Some(value) =
                        lower_boxed_hash_argument(arg, descriptor, &element, env, ctx)
                    {
                        return value;
                    }
                    let value = if let Some(null) = reference_cast_null_literal(arg) {
                        lower_expr_for_slot(null, env, Slot::Argument(element.clone()), ctx)
                    } else {
                        lower_expr_for_slot_with_refinements(
                            arg,
                            env,
                            Slot::Argument(element.clone()),
                            ctx,
                            refinements,
                        )
                    };
                    apply_result_propagation_policy_from_ctx(value, arg, env, ctx)
                })
                .collect();
            apply_result_value_policy_from_ctx(
                function_call_projection(
                    RustExpr::path(["java_objects_hash_expanded_result"]),
                    vec![force_shared_borrow_projection(
                        varargs_packed_vec_projection(values),
                    )],
                ),
                ctx,
            )
        }
    };
    let value = if stmts.is_empty() {
        value
    } else {
        RustExpr::Block {
            stmts,
            tail: Some(Box::new(value)),
        }
    };
    Ok(RustExpr::shaped_as(
        RustExprShape::ResultPropagated,
        Some(RustSlotShape::for_storage(JavaType::Primitive(
            PrimitiveType::Int,
        ))),
        crate::runtime_support::RuntimeNeeds::one(
            crate::runtime_support::RuntimeNeed::ErasedObjectCore,
        )
        .preserve(value),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::native_path_original_contracts::{
        prepared_batch_method, prepared_original_batch,
    };
    use super::*;

    #[test]
    fn authenticated_hash_preserves_fixed_and_expanded_invocations() {
        let batch = prepared_original_batch(vec![(
            "HashProbe.java",
            r#"
class HashProbe {
    static int expanded(Integer a, Integer b) {
        return java.util.Objects.hash(a, b, (Object) null);
    }
    final Integer field = null;
    Integer getter() { return field; }
    int fromField() { return java.util.Objects.hash(field, getter()); }
    static int fixed() { return java.util.Objects.hash(new Object[] { null }); }
    static int nullArray() { return java.util.Objects.hash((Object[]) null); }
    static int empty() { return java.util.Objects.hash(); }
    static int shadow() { return Objects.hash(); }
    static class Objects { static int hash() { return 12; } }
}
"#,
        )]);
        for (method, helper) in [
            ("expanded", "java_objects_hash_expanded_result"),
            ("from_field", "java_objects_hash_expanded_result"),
            ("fixed", "java_objects_hash_array_result"),
            ("null_array", "0i32"),
            ("empty", "java_objects_hash_expanded_result"),
        ] {
            let (ctx, env, method) = prepared_batch_method(batch, "HashProbe", method);
            let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
                panic!("original hash call");
            };
            assert!(has_checked_effect(
                expr,
                ctx.facts,
                ctx.prepared_original_types
            ));
            let rust =
                emit::emit_expr(&lower(expr, &env, ctx, &ExprRefinements::default()).unwrap());
            if matches!(method.name.as_str(), "expanded" | "fromField") {
                assert_eq!(
                    rust.matches("from_java_boxed_integer_with_object_equals")
                        .count(),
                    2,
                    "{rust}"
                );
            }
            assert!(
                rust.contains(helper) && !rust.contains("compile_error!"),
                "{rust}"
            );
        }
        let (ctx, env, method) = prepared_batch_method(batch, "HashProbe", "shadow");
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original source call");
        };
        assert!(!has_checked_effect(
            expr,
            ctx.facts,
            ctx.prepared_original_types
        ));
        assert!(lower(expr, &env, ctx, &ExprRefinements::default()).is_none());
    }
}
