//! Retain a compiled coder's actual SOURCE header across a root-typed slot.
use super::*;
use crate::native_charset_coder_provider::{self, Kind};
use crate::slot_shape::BorrowTarget;
use crate::storage_strategy::StoragePlacement;

struct Export {
    function: String,
    rust_owner: String,
    header: RustType,
    placement: StoragePlacement,
    kind: Kind,
}

fn export(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<Export> {
    let layout = ctx
        .facts
        .native_charset_base_layouts
        .lookup_coder(ty, ctx.facts)?;
    let kind = layout.coder_kind()?;
    let placement = source_shared_storage_placement(&ty.name, ctx);
    if !ctx.source_emission.contains_exact_named_declaration(ty)
        || !ty.type_params.is_empty()
        || ty.modifiers.contains(&Modifier::Abstract)
        || !placement.interior_mutable()
    {
        return None;
    }
    let base = ctx.signatures.field_shape(&ty.name, "__java_super")?;
    if !matches!(&base.view, ViewShape::NativeCharsetBase(witness)
        if witness.current(ty, ctx.facts) && witness.sync() == placement.sync())
    {
        return None;
    }
    let binary = &ty.source_names.as_ref()?.binary;
    let rust_owner = ctx.source_emission.rust_owner(binary)?.to_owned();
    let header = native_bulk_header_type(placement, RustType::Named(rust_owner.clone()))?;
    let encoded = binary
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Some(Export {
        function: format!("__java_native_source_coder_{encoded}"),
        rust_owner,
        header,
        placement,
        kind,
    })
}

pub(super) fn export_item(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<RustItem> {
    let export = export(ty, ctx)?;
    if !native_charset_source_callbacks::has_inherited_public_operations(ty, ctx) {
        return None;
    }
    let layout = ctx
        .facts
        .native_charset_base_layouts
        .lookup_coder(ty, ctx.facts)?;
    let class = &ty.source_names.as_ref()?.binary;
    let parents = layout.coder_parent_names();
    let root = export.kind.physical(export.placement.sync());
    let base = field_projection(
        shared_storage_receiver_projection(RustExpr::Var("owner".into()), export.placement, false),
        "__java_super",
    );
    Some(RustItem::Raw(format!(
        r#"
impl {rust_owner} {{
    pub(crate) fn {name}(owner: {header}) -> {root} {{
        let base = ::std::clone::Clone::clone(&{base});
        {root}::from_source(owner, base, JavaSourceCoderClass::with_inherited_public_operations({class:?}, &{parents:?}))
    }}
}}
"#,
        name = export.function,
        rust_owner = export.rust_owner,
        header = emit::emit_type(&export.header),
        base = emit::emit_expr(&base),
    )))
}

pub(super) fn root_receiver_shape(
    actual: &RustSlotShape,
    kind: Kind,
    ctx: LowerCtx<'_>,
) -> Option<RustSlotShape> {
    let owner = native_charset_source_access::source_owner(&actual.java_ty, ctx)?;
    let export = export(owner, ctx)?;
    if export.kind != kind {
        return None;
    }
    native_charset_source_access::owning_source_shape(actual, owner, &export.header, ctx).ok()?;
    let java = if actual.optional_element_type().is_some() {
        crate::types::nullable_java_type(kind.java_type())
    } else {
        kind.java_type()
    };
    let mut slot = RustSlotShape::for_storage(java);
    slot.native_allocation = StoragePlacement::new(false, false, export.placement.sync());
    Some(slot)
}

pub(super) fn lower_for_slot(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
    target: &RustSlotShape,
) -> Option<(RustExpr, RustSlotShape)> {
    let logical = crate::types::without_nullable(&target.java_ty);
    let kind =
        native_charset_coder_provider::selected_in_env(logical, env.type_env(), ctx.facts)?.kind();
    let mut actual = current_instance_field_shape_with_env(expr, env, ctx)
        .or_else(|| static_storage_value_shape(expr, env, ctx))
        .unwrap_or_else(|| physical_call_value_shape(expr, env, ctx));
    if matches!(expr, Expr::This) {
        actual = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            current_self_java_type(ctx)?,
        );
    }
    let owner = native_charset_source_access::source_owner(&actual.java_ty, ctx)?;
    let layout = ctx
        .facts
        .native_charset_base_layouts
        .lookup_coder(owner, ctx.facts)?;
    if layout.coder_kind() != Some(kind) {
        return None;
    }
    let nullable = actual.optional_element_type().is_some();
    let mut produced = target.clone();
    produced.java_ty = if nullable {
        crate::types::nullable_java_type(logical.clone())
    } else {
        logical.clone()
    };
    produced.ownership = OwnershipShape::Owned;
    produced.borrow_target = BorrowTarget::Carrier;
    let value = (|| {
        let export = export(owner, ctx)
            .ok_or("compiled coder requires its canonical concrete SOURCE header")?;
        if !native_charset_source_callbacks::has_inherited_public_operations(owner, ctx) {
            return Err(
                "compiled coder root requires executable dispatch for the selected public override"
                    .into(),
            );
        }
        let owned =
            native_charset_source_access::owning_source_shape(&actual, owner, &export.header, ctx)?;
        let target_sync = target.native_allocation.sync();
        if target_sync && !export.placement.sync() {
            return Err(
                "compiled coder cannot promote a local SOURCE header to the synchronized domain"
                    .into(),
            );
        }
        let owner = if matches!(expr, Expr::This) {
            let handle = ctx
                .current_self_handle
                .ok_or("compiled coder cannot retain this without its SOURCE header")?;
            apply_clone_projection(RustExpr::Var(handle.into()))
        } else {
            let value = lower_expr_for_slot_with_refinements(
                expr,
                env,
                Slot::Assignment(owned),
                ctx,
                refinements,
            );
            // Assignment lowering can join fallible branches into a Result
            // of the owning header. Discharge it before mapping Java null.
            let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
            if matches!(expr, Expr::Var(_, _) | Expr::FieldAccess(_, _, _))
                && !crate::coercion::rust_expr_has_clone_recovery(&value)
            {
                apply_clone_projection(value)
            } else {
                value
            }
        };
        let factory = owner_associated_path_projection(&export.rust_owner, &export.function);
        let wrap = |value| {
            let root = function_call_projection(factory.clone(), vec![value]);
            if export.placement.sync() && !target_sync {
                function_call_projection(RustExpr::path([kind.physical(false), "from"]), vec![root])
            } else {
                root
            }
        };
        Ok(if nullable {
            let parameter = "__java_coder_owner";
            receiver_method_call_projection_exact(
                owner,
                "map",
                vec![single_untyped_closure_expr(
                    parameter,
                    wrap(RustExpr::Var(parameter.into())),
                )],
            )
        } else {
            wrap(owner)
        })
    })()
    .unwrap_or_else(|reason: String| crate::unsupported::compile_error_expr(&reason));
    Some((
        RustExpr::shaped_as(
            RustExprShape::ResultPropagated,
            Some(produced.clone()),
            value,
        ),
        produced,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lower::native_path_original_contracts::{
        prepared_batch_method, prepared_original_batch,
    };

    #[test]
    fn compiled_coder_ternary_retains_the_original_header_and_checked_birth() {
        let batch = prepared_original_batch(vec![(
            "Probe.java",
            r#"
            import java.nio.*;
            import java.nio.charset.*;
            class Probe {
                static class Encoder extends CharsetEncoder {
                    Encoder() { super(StandardCharsets.UTF_8, 1, 1); }
                    public boolean isLegalReplacement(byte[] input) { return true; }
                    protected CoderResult encodeLoop(CharBuffer input, ByteBuffer output) {
                        return CoderResult.UNDERFLOW;
                    }
                }
                static CharsetEncoder run(boolean empty) {
                    return empty ? null : new Encoder();
                }
            }
        "#,
        )]);
        let (ctx, env, method) = prepared_batch_method(batch, "Probe", "run");
        let Stmt::Return(Some(expression)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("expected nullable coder producer");
        };
        let target =
            RustSlotShape::for_storage(crate::types::nullable_java_type(Kind::Encoder.java_type()));
        let value = lower_expr_for_slot_with_refinements(
            expression,
            &env,
            Slot::Return(target),
            ctx,
            &ExprRefinements::default(),
        );
        let text = emit::emit_expr(&value);
        assert!(text.contains("__java_native_source_coder_"), "{text}");
        assert!(text.contains("None"), "{text}");
        let RustExpr::MethodCall {
            receiver, method, ..
        } = value.unshaped()
        else {
            panic!("expected nullable coder header projection: {text}");
        };
        assert_eq!(method, "map", "{text}");
        assert!(
            matches!(receiver.unshaped(), RustExpr::Try(conditional)
            if matches!(conditional.unshaped(), RustExpr::If { .. })),
            "{text}"
        );
        assert!(
            !text.contains("compile_error!") && !text.contains("panic!"),
            "{text}"
        );
    }

    #[test]
    fn compiled_charset_static_storage_is_synchronized_after_view_propagation() {
        let batch = prepared_original_batch(vec![(
            "Probe.java",
            r#"
            import java.nio.charset.*;
            class Probe {
                static final Charset DEFAULT = StandardCharsets.UTF_8;
                final Charset charset;
                Probe() { charset = DEFAULT; }
                Probe(Charset value) { charset = value; }
                Charset getCharset() { return charset; }
                static Probe run(Origin origin) { return new Probe(origin); }
            }
            class Origin extends Charset {
                Origin() { super("custom", null); }
                public boolean contains(Charset value) { return value == this; }
                public CharsetEncoder newEncoder() { return StandardCharsets.UTF_8.newEncoder(); }
                public CharsetDecoder newDecoder() { return StandardCharsets.UTF_8.newDecoder(); }
            }
        "#,
        )]);
        let (ctx, _, _) = prepared_batch_method(batch, "Probe", "run");
        let owner = find_context_type_decl_by_erased_name(ctx, "Probe").unwrap();
        let get_field =
            |original_name| {
                let Member::Field(field) = owner.members.iter().find(|member| {
                matches!(member, Member::Field(field) if field.name == original_name)
            }).unwrap() else { unreachable!() };
                field
            };
        let default_field = get_field("DEFAULT");
        let default = ctx
            .signatures
            .required_declared_field_shape(owner, default_field);
        let charset = ctx
            .signatures
            .required_declared_field_shape(owner, get_field("charset"));
        for shape in [&default, &charset] {
            assert!(
                matches!(&shape.view, ViewShape::NativeCharsetReference(witness)
                if witness.has_factory_view()),
                "{shape:?}"
            );
        }
        assert!(default.native_allocation.sync(), "{default:?}");
        assert!(!charset.native_allocation.sync(), "{charset:?}");
        let initializer = emit::emit_expr(&static_storage_initial_value_expr(
            owner,
            default_field,
            &default,
            ctx,
        ));
        assert!(
            initializer.contains("JavaSyncCharsetWithFactories")
                && initializer.contains("StandardCharsets::UTF_8")
                && !initializer.contains("Box::new")
                && !initializer.contains("compile_error!"),
            "{initializer}"
        );
    }
}
