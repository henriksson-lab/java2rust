//! Owning Charset name/class/identity access for a compiled SOURCE object.
//! The adapter retains the original concrete header; it owns no coder factory.
use super::*;
use crate::conversion_plan::charset_access_physical;
use crate::slot_shape::BorrowTarget;
use crate::storage_strategy::StoragePlacement;

struct Header<'a> {
    placement: StoragePlacement,
    rust_type: RustType,
    binary_name: &'a str,
}

fn header<'a>(ty: &'a TypeDecl, ctx: LowerCtx<'_>) -> Result<Header<'a>, String> {
    let names = ty
        .source_names
        .as_ref()
        .ok_or("compiled Charset access needs an authenticated named SOURCE class")?;
    if !ty.type_params.is_empty()
        || ty.compiler_anonymous_origin.is_some()
        || ty.modifiers.contains(&Modifier::Abstract)
    {
        return Err("compiled Charset access needs a concrete, non-generic SOURCE header".into());
    }
    native_charset_text::checked_projection(ty, ctx)?;
    let placement = source_shared_storage_placement(&ty.name, ctx);
    if !placement.shared() || !placement.is_implemented() {
        return Err("compiled Charset access needs the original owning SOURCE allocation".into());
    }
    let rust_owner = ctx
        .source_emission
        .rust_owner(&names.binary)
        .ok_or("compiled Charset access needs a unique emitted SOURCE payload")?;
    let rust_type = native_bulk_header_type(placement, RustType::Named(rust_owner.into()))
        .ok_or("compiled Charset access needs a concrete Rc or Arc SOURCE header")?;
    Ok(Header {
        placement,
        rust_type,
        binary_name: &names.binary,
    })
}

pub(super) fn adapter_item(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<RustItem> {
    let header = header(ty, ctx).ok()?;
    let payload = shared_storage_receiver_projection(this_expr(), header.placement, false);
    let name = receiver_method_call_projection_exact(
        field_projection(payload, "__java_super"),
        "name",
        vec![],
    );
    Some(RustItem::Raw(format!(
        r#"
impl JavaCharsetAccess for {carrier} {{
    fn charset_name(&self) -> JavaString {{
        {name}
    }}

    fn charset_class(&self) -> JavaClass<()> {{
        JavaClass::<()>::literal({binary:?})
    }}

    fn charset_original_reference(&self) -> ::std::boxed::Box<dyn ::std::any::Any> {{
        ::std::boxed::Box::new(::std::clone::Clone::clone(self))
    }}

    fn charset_original_reference_borrow(&self) -> &dyn ::std::any::Any {{
        self
    }}
}}
"#,
        carrier = emit::emit_type(&header.rust_type),
        name = emit::emit_expr(&name),
        binary = header.binary_name,
    )))
}

pub(super) fn source_owner<'a>(java_ty: &JavaType, ctx: LowerCtx<'a>) -> Option<&'a TypeDecl> {
    let java_ty = crate::types::without_nullable(java_ty);
    if java_type_is_in_scope_type_parameter(java_ty, ctx) {
        return None;
    }
    let JavaType::Named { name, args } = java_ty else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    find_context_type_decl_by_erased_name(ctx, name)
}

pub(super) fn owning_source_shape(
    actual: &RustSlotShape,
    owner: &TypeDecl,
    expected_header: &RustType,
    ctx: LowerCtx<'_>,
) -> Result<RustSlotShape, String> {
    let owner_matches = owner.original_declaration.as_ref().is_some_and(|identity| {
        [&actual.java_ty, actual.nominal_java_type()]
            .into_iter()
            .all(|java_ty| {
                source_owner(java_ty, ctx)
                    .is_some_and(|source| source.original_declaration.as_ref() == Some(identity))
            })
    });
    if !owner_matches
        || actual.view != ViewShape::Native
        || actual.dispatch != DispatchShape::Concrete
        || actual.ownership == OwnershipShape::CopyValue
        || (actual.ownership != OwnershipShape::Owned
            && actual.borrow_target != BorrowTarget::Carrier)
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.paths().next().is_some()
    {
        return Err(
            "compiled native reference access needs a concrete original SOURCE reference slot"
                .into(),
        );
    }
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = BorrowTarget::Carrier;
    let expected = if owned.optional_element_type().is_some() {
        RustType::Option(Box::new(expected_header.clone()))
    } else {
        expected_header.clone()
    };
    let render = |shape| {
        rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations)
    };
    let actual_header = render(actual);
    if render(&owned) != expected
        || (actual_header != expected
            && !matches!(&actual_header, RustType::Ref { inner, .. } if inner.as_ref() == &expected))
    {
        return Err(
            "compiled native reference access cannot recover the original SOURCE allocation from this slot"
                .into(),
        );
    }
    Ok(owned)
}

fn adapt(
    value: RustExpr,
    nullable: bool,
    source_sync: bool,
    target_sync: bool,
    factories: bool,
) -> RustExpr {
    let physical = |sync| match (factories, sync) {
        (false, false) => "JavaLocalCharset",
        (false, true) => "JavaSyncCharset",
        (true, false) => "JavaLocalCharsetWithFactories",
        (true, true) => "JavaSyncCharsetWithFactories",
    };
    let factory = RustExpr::path([physical(source_sync), "from_source"]);
    let widening = |value| {
        let view = function_call_projection(factory.clone(), vec![value]);
        if source_sync && !target_sync {
            function_call_projection(RustExpr::path([physical(false), "from"]), vec![view])
        } else {
            view
        }
    };
    if nullable {
        let adapter = if source_sync == target_sync {
            factory.clone()
        } else {
            single_untyped_closure_expr(
                "__java_charset_owner",
                widening(RustExpr::Var("__java_charset_owner".into())),
            )
        };
        receiver_method_call_projection_exact(value, "map", vec![adapter])
    } else {
        widening(value)
    }
}

pub(super) fn lower_for_slot(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
    target: &RustSlotShape,
) -> Option<(RustExpr, RustSlotShape)> {
    charset_access_physical(target, ctx.facts)?;
    let ViewShape::NativeCharsetReference(witness) = &target.view else {
        return None;
    };
    if java_type_is_in_scope_type_parameter(&target.java_ty, ctx)
        || java_type_is_in_scope_type_parameter(target.nominal_java_type(), ctx)
    {
        return None;
    }
    let mut actual = current_instance_field_shape_with_env(expr, env, ctx)
        .or_else(|| static_storage_value_shape(expr, env, ctx))
        .unwrap_or_else(|| physical_call_value_shape(expr, env, ctx));
    if matches!(expr, Expr::This) {
        actual = crate::shape_projection::storage_shape_for_java_type(
            ctx.representations,
            current_self_java_type(ctx)?,
        );
    }
    let owner = source_owner(&actual.java_ty, ctx)?;
    if !native_charset_text::selected(owner, ctx) {
        return None;
    }
    let mut produced = target.clone();
    produced.ownership = OwnershipShape::Owned;
    produced.borrow_target = BorrowTarget::Carrier;
    produced.java_ty = crate::types::without_nullable(&target.java_ty).clone();
    let nullable = actual.optional_element_type().is_some();
    if nullable {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
    }
    let result = (|| {
        let header = header(owner, ctx)?;
        let owned = owning_source_shape(&actual, owner, &header.rust_type, ctx)?;
        let target_sync = target.native_allocation.sync();
        if target_sync && !header.placement.sync() {
            return Err("compiled Charset access cannot promote a local SOURCE reference to synchronized storage".into());
        }
        let value = if matches!(expr, Expr::This) {
            let handle = ctx.current_self_handle.ok_or(
                "compiled Charset access cannot retain this without its original SOURCE header",
            )?;
            apply_clone_projection(RustExpr::Var(handle.into()))
        } else {
            let value = lower_expr_for_slot_with_refinements(
                expr,
                env,
                Slot::Assignment(owned),
                ctx,
                refinements,
            );
            // Widening creates another alias. Copy only the already verified
            // canonical header when the source place is still live.
            if matches!(expr, Expr::Var(_, _) | Expr::FieldAccess(_, _, _))
                && !crate::coercion::rust_expr_has_clone_recovery(&value)
            {
                apply_clone_projection(value)
            } else {
                value
            }
        };
        Ok(adapt(
            value,
            nullable,
            header.placement.sync(),
            target_sync,
            witness.has_factory_view(),
        ))
    })();
    let value =
        result.unwrap_or_else(|reason: String| crate::unsupported::compile_error_expr(&reason));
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
    fn compiled_charset_access_keeps_nullable_original_header() {
        let batch = prepared_original_batch(vec![(
            "Probe.java",
            r#"
            import java.nio.charset.*;
            class Origin extends Charset {
                Origin() { super("custom", null); }
                public boolean contains(Charset other) { throw new UnsupportedOperationException(); }
                public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
                public CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
            }
            class Probe {
                static Origin saved;
                static Origin read(Origin value) {
                    saved = value;
                    if (value == null) return null;
                    return value;
                }
                static Charset widen(Origin value) { return read(value); }
            }
        "#,
        )]);
        let (ctx, env, method) = prepared_batch_method(batch, "Probe", "widen");
        let owner = find_context_type_decl_by_erased_name(ctx, "Origin").unwrap();
        let adapter = emit::emit_file(&RustFile {
            items: vec![adapter_item(owner, ctx).expect("current owning adapter")],
        });
        assert!(adapter.contains(".__java_super.name()"), "{adapter}");
        assert!(
            adapter.contains("JavaClass::<()>::literal(\"Origin\")"),
            "{adapter}"
        );
        assert!(adapter.contains("Clone::clone(self)"), "{adapter}");
        assert!(
            !adapter.contains("new_encoder") && !adapter.contains("new_decoder"),
            "{adapter}"
        );
        let Stmt::Return(Some(read)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("expected the original SOURCE producer");
        };
        let mut target =
            RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Named {
                name: "java.nio.charset.Charset".into(),
                args: vec![],
            }));
        target.view = ViewShape::NativeCharsetReference(Box::new(
            crate::native_charset_coder_provider::CharsetReferenceWitness::selected(ctx.facts)
                .unwrap(),
        ));
        let (value, produced) =
            lower_for_slot(read, &env, ctx, &ExprRefinements::default(), &target)
                .expect("actual SOURCE producer ingress");
        assert!(produced.optional_element_type().is_some(), "{produced:?}");
        let value = emit::emit_expr(&value);
        assert_eq!(value.matches("Probe::read(").count(), 1, "{value}");
        let projection = if source_shared_storage_placement(&owner.name, ctx).sync() {
            ".map(|__java_charset_owner| JavaLocalCharset::from(JavaSyncCharset::from_source(__java_charset_owner)))"
        } else {
            ".map(JavaLocalCharset::from_source)"
        };
        assert!(value.contains(projection), "{value}");
        assert!(!value.contains("compile_error!"), "{value}");
        let mut edited = owner.clone();
        let constructor = edited
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        constructor
            .body
            .as_mut()
            .unwrap()
            .statements
            .push(Stmt::Return(None));
        assert!(adapter_item(&edited, ctx).is_none());
    }
}
