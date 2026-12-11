//! Publish the actual Object operations of a supported generic allocation.
use super::*;

pub(super) fn factory_name(owner: &TypeDecl, program: &Program) -> String {
    source_java_canonical_reference_factory_name(owner, program, "__java_generic_object_codec")
}

pub(super) fn append(
    owner: &TypeDecl,
    header: &str,
    fields_publisher: &str,
    ctx: LowerCtx<'_>,
    inventory: &crate::source_emission::SourceCallableEmissionInventory,
) -> Option<String> {
    let (equals_owner, equals) = source_java_canonical_equals_selected(owner, ctx)??;
    let (hash_owner, hash) = source_java_canonical_hash_selected(owner, ctx)??;
    let (string_owner, string, _) =
        source_object_to_string_contract(owner, ctx.support_local_type_program)?;
    if equals_owner != owner || hash_owner != owner || string_owner != owner {
        return None;
    }
    let string_declaration = string
        .original_type_context
        .as_ref()?
        .named_declaration_at(string.span, "method_declaration")?;
    if string_declaration.original_name() != "toString"
        || !string.modifiers.contains(&Modifier::Public)
    {
        return None;
    }
    let string_signature = ctx.signatures.method_signature(owner, string)?;
    let string_return = string_signature.return_shape()?;
    let native_string = match crate::types::without_nullable(string_return.nominal_java_type()) {
        JavaType::String => true,
        JavaType::Named { name, args } => name == "java.lang.String" && args.is_empty(),
        _ => false,
    };
    if string_return.ownership != OwnershipShape::Owned || !native_string {
        return None;
    }

    let equals_signature = ctx.signatures.method_signature(owner, equals)?;
    let equals_arg = equals_signature.params().first()?.shape();
    let equals_argument_type = rust_type_for_slot_with_facts_and_representations(
        equals_arg,
        ctx.facts,
        ctx.representations,
    );
    let equals_argument = match source_object_equals_formal(owner, equals, ctx)? {
        SourceObjectEqualsFormal::CanonicalLocal => "other.cloned()",
        SourceObjectEqualsFormal::LegacyErased => {
            "other.map(|header| Box::new(JavaErasedValue::clone(header)) as Box<dyn std::any::Any>)"
        }
        SourceObjectEqualsFormal::LegacyRequired => return None,
    };
    let select = |method, arguments, types: &[RustType]| {
        source_protocol_method_call_on_receiver(
            owner,
            owner,
            method,
            RustExpr::Var("operation_original".into()),
            arguments,
            types,
            inventory,
            ctx,
        )
    };
    let equals = select(
        equals,
        vec![RustExpr::raw_leaf(equals_argument.to_owned())],
        &[equals_argument_type],
    )?;
    let hash = select(hash, vec![], &[])?;
    let string = select(string, vec![], &[])?;
    if emit::emit_type(&equals.source_ok_type) != "bool"
        || emit::emit_type(&hash.source_ok_type) != "i32"
        || string.source_ok_type
            != rust_type_for_slot_with_facts_and_representations(
                string_return,
                ctx.facts,
                ctx.representations,
            )
    {
        return None;
    }
    let mut additional_bounds = BTreeSet::new();
    for bound in equals
        .where_bounds
        .iter()
        .chain(&hash.where_bounds)
        .chain(&string.where_bounds)
    {
        // Clone is a physical reference-copy requirement for this initial
        // codec. A Rust Hash/PartialEq substitution is never sufficient.
        if !owner.type_params.iter().any(|binder| {
            bound == &format!("{binder}: Clone")
                || bound == &format!("{binder}: std::clone::Clone")
                || bound == &format!("{binder}: 'static")
        }) {
            return None;
        }
        additional_bounds.insert(bound.as_str());
    }
    let bounds = crate::item_assembly::rust_impl_params_for_source_type(
        owner,
        ctx.support_local_type_program,
        Some(ctx.representations),
    )
    .join(", ");
    let additional_bounds = if additional_bounds.is_empty() {
        String::new()
    } else {
        format!(
            " where {}",
            additional_bounds.into_iter().collect::<Vec<_>>().join(", ")
        )
    };
    let factory = factory_name(owner, ctx.support_local_type_program);
    let source_type = rust_use_name_for_source_type(owner);
    let equals = emit::emit_expr(&equals.checked_call);
    let hash = emit::emit_expr(&hash.checked_call);
    let string = emit::emit_expr(&string.checked_call);
    Some(format!(
        r#"
impl<{bounds}> {source_type} {{
    pub(crate) fn {factory}(original: {header}) -> JavaErasedValue{additional_bounds} {{
        let equals_original = std::clone::Clone::clone(&original);
        let hash_original = std::clone::Clone::clone(&original);
        let string_original = std::clone::Clone::clone(&original);
        let erased = JavaErasedValue::from_unprojected_source_reference(std::clone::Clone::clone(&original));
        Self::{fields_publisher}(original, erased)
            .with_java_canonical_object_equals_projection(move || {{
                let operation_original = std::clone::Clone::clone(&equals_original);
                Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move |other: Option<&JavaErasedValue>| {equals}))
            }})
            .with_java_canonical_object_hash_projection(move || {{
                let operation_original = std::clone::Clone::clone(&hash_original);
                Box::new(JavaCanonicalObjectHashOperation::from_fn(move || {hash}))
            }})
            .with_java_canonical_object_string_projection(move || {{
                let operation_original = std::clone::Clone::clone(&string_original);
                Box::new(JavaCanonicalObjectStringOperation::from_fn(move || {{
                    ({string}).into_java_erased_object_string_result()
                }}))
            }})
    }}
}}
"#
    ))
}
