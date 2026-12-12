//! Lower a selected protected JDK coder constructor into an already reserved
//! native base and canonical SOURCE receiver.
use super::*;
use crate::native_charset_constructor_effect::{self, CoderSuper};
use crate::original_java_authority::ConstructorEdgeKind;

fn factory_origin(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> bool {
    if expr_is_null_literal(expr) || reference_cast_null_literal(expr).is_some() {
        return true;
    }
    if let Some(shape) = native_charset_builtin::shape(expr, ctx)
        && let ViewShape::NativeCharsetBuiltin(witness) = &shape.view
        && witness.standard_constant_name(ctx.facts).is_some()
    {
        return true;
    }
    let actual = physical_call_value_shape(expr, env, ctx);
    native_charset_source_access::source_owner(&actual.java_ty, ctx)
        .is_some_and(|source| native_charset_text::checked_projection(source, ctx).is_ok())
}

pub(super) fn lower_super(
    ty: &TypeDecl,
    ctor: &ConstructorDecl,
    body: &Block,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustFunction> {
    let layout = ctx
        .facts
        .native_charset_base_layouts
        .lookup_coder(ty, ctx.facts)?;
    let Some(Stmt::ConstructorInvocation {
        kind: ConstructorInvocationKind::Super,
        args,
        ..
    }) = body.statements.first()
    else {
        return None;
    };
    let build = || -> Result<Vec<RustStmt>, String> {
        let prepared = ctx
            .prepared_original_types
            .ok_or("missing owned coder constructor preparation")?;
        let caller = ctor
            .original_type_context
            .as_ref()
            .and_then(|index| index.named_declaration_at(ctor.span, "constructor_declaration"))
            .ok_or("missing original coder constructor declaration")?;
        let scope = prepared
            .constructor_body_scope(ctx.support_local_type_program)?
            .ok_or("missing current coder constructor body")?;
        let current = scope
            .chain_selection(caller, ctor, ConstructorEdgeKind::Super)?
            .ok_or("missing exact selected coder superclass constructor")?;
        let selected = current.original_selection();
        let operation = native_charset_constructor_effect::select_coder(
            &current,
            ctx.facts,
            ctx.representations.world_plan(),
        )
        .ok_or("selected superclass constructor has no native coder operation")?;
        if selected.target_binary_owner() != layout.base_owner()
            || selected.caller_owner() != Some(layout.original_owner())
            || !ctx.source_emission.contains_exact_named_declaration(ty)
            || !source_constructor_returns_result(ty, ctor, ctx)
        {
            return Err("coder construction lacks its checked current SOURCE contract".into());
        }
        let shape = ctx
            .signatures
            .field_shape(&ty.name, "__java_super")
            .ok_or("missing coder base storage")?;
        let ViewShape::NativeCharsetBase(witness) = &shape.view else {
            return Err("coder base storage uses a reference view".into());
        };
        let placement = source_shared_storage_placement(&ty.name, ctx);
        if !witness.current(ty, ctx.facts)
            || !placement.shared()
            || !placement.interior_mutable()
            || !placement.is_implemented()
            || witness.sync() != placement.sync()
            || ctx.current_self_handle != Some("__java_self")
        {
            return Err(
                "coder construction lacks a matching canonical header and base domain".into(),
            );
        }

        let mut trailing = crate::constructor_plan::instance_field_initializer_statements(ty);
        trailing.extend(
            crate::constructor_plan::delegated_constructor_trailing_stmts_for_lowering(
                &body.statements[1..],
            )
            .ok_or("coder constructor cannot replay its trailing statements")?,
        );
        let fields = plan_constructor_field_values_with_inherited_context(
            ty,
            None,
            ctx.signatures,
            ctx.support_local_type_program,
            ctx.facts,
        );
        let mut naming = env.clone();
        let base = naming.fresh_local_name("__java_reserved_coder_base");
        naming.insert_binding_access_name(base.clone(), base.clone());
        let mut defaults = Vec::new();
        for field in &fields {
            let (name, shape) = constructor_field_name_and_shape(field);
            if name == "__java_super" {
                defaults.push((
                    name.clone(),
                    apply_clone_projection(RustExpr::Var(base.clone())),
                ));
            } else if constructor_compound_slot_has_java_default(shape, ctx) {
                defaults.push(constructor_default_field_value_with_facts(
                    name.clone(),
                    shape.clone(),
                    ctx.facts,
                ));
            } else {
                return Err(format!(
                    "coder SOURCE field {name} has no Java-default storage"
                ));
            }
        }
        let defaults =
            with_java_monitor_field(ty, with_runtime_constructor_fields(ty, defaults, ctx));
        let mut result = vec![
            ordered_assignment_let_stmt(
                &base,
                function_call_projection(
                    RustExpr::path([witness.physical_name(witness.sync()), "reserve"]),
                    Vec::new(),
                ),
            ),
            RustStmt::Let {
                mutable: true,
                name: "__java_self".into(),
                ty: None,
                value: Some(RustExpr::StructLit {
                    name: crate::java_naming::rust_name_for_java_named_type(&ty.name),
                    fields: with_type_param_marker_field_values(ty, defaults),
                }),
            },
        ];

        let explicit = operation == CoderSuper::EncoderWithReplacement;
        let arity = if explicit { 4 } else { 3 };
        if args.len() != arity {
            return Err("coder superclass arguments differ from the selected descriptor".into());
        }
        let byte = JavaType::Primitive(PrimitiveType::Byte);
        let float = JavaType::Primitive(PrimitiveType::Float);
        let mut origin =
            RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Named {
                name: "java.nio.charset.Charset".into(),
                args: vec![],
            }));
        use crate::native_charset_coder_provider::CharsetReferenceWitness;
        let encoder = operation != CoderSuper::Decoder;
        let with_factories = encoder && factory_origin(&args[0], env, ctx);
        if encoder
            && !with_factories
            && native_charset_source_callbacks::uses_inherited_legality(ty, ctx) != Some(false)
        {
            return Err("compiled encoder superclass requires a proven originating decoder factory for inherited replacement legality".into());
        }
        let reference = if with_factories {
            CharsetReferenceWitness::with_factories(ctx.facts)
        } else {
            CharsetReferenceWitness::selected(ctx.facts)
        }
        .ok_or("current Charset reference shape is unavailable")?;
        origin.view = ViewShape::NativeCharsetReference(Box::new(reference));
        origin.native_allocation =
            crate::storage_strategy::StoragePlacement::new(false, false, witness.sync());
        let mut shapes = vec![
            origin,
            RustSlotShape::for_storage(float.clone()),
            RustSlotShape::for_storage(float),
        ];
        if explicit {
            let mut array = RustSlotShape::for_storage(crate::types::nullable_java_type(
                JavaType::Array(Box::new(byte)),
            ));
            array.native_allocation =
                crate::storage_strategy::StoragePlacement::new(true, true, true);
            shapes.push(array);
        }
        let mut operands = Vec::new();
        for (index, (arg, shape)) in args.iter().zip(shapes).enumerate() {
            let name = naming.fresh_local_name("__java_coder_super_argument");
            naming.insert_binding_access_name(name.clone(), name.clone());
            let value = lower_expr_for_slot_with_refinements(
                arg,
                env,
                Slot::Argument(shape),
                ctx,
                &ExprRefinements::default(),
            );
            result.push(ordered_assignment_let_stmt(&name, value));
            let operand = RustExpr::Var(name);
            operands.push(if index == 3 {
                receiver_method_call_projection_exact(operand, "as_ref", vec![])
            } else {
                operand
            });
        }
        operands.push(RustExpr::Unary {
            op: "&".into(),
            expr: Box::new(RustExpr::Var("__java_self".into())),
        });
        let method = match (explicit, with_factories) {
            (false, false) => "initialize_super",
            (true, false) => "initialize_super_with_replacement",
            (false, true) => "initialize_super_factory_ready",
            (true, true) => "initialize_super_with_replacement_factory_ready",
        };
        let initialize =
            receiver_method_call_projection_exact(RustExpr::Var(base), method, operands);
        result.push(RustStmt::Expr(RustExpr::Try(Box::new(initialize))));
        result.extend(lower_delegated_constructor_trailing_stmts(
            ty, &trailing, env, ctx, true,
        ));
        result.push(return_stmt(Some(RustExpr::Var("__java_self".into())), true));
        Ok(result)
    };
    let body = build()
        .unwrap_or_else(|reason| vec![expr_stmt(crate::unsupported::compile_error_expr(&reason))]);
    let mut function = constructor_function_shell_with_facts_and_support_contexts(
        ty,
        ctor,
        ctx.signatures,
        body,
        ctx.facts,
        &source_bound_support_programs(ctx),
        Some(ctx.clone_requirement_cache),
    );
    function.return_type = Some(exception_result_type(shared_storage_handle_rust_type(
        ty, ctx,
    )));
    Some(function)
}
