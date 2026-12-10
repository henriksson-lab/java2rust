//! Draft preparation for a retained, translated Comparable<C> owner.
use super::*;
use crate::instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType};
use crate::original_java_authority::{OriginalHierarchyRelation, OriginalHierarchySelectedOwner};

fn direct_original_comparison<'a>(ty: &'a TypeDecl, ctx: LowerCtx<'a>) -> Option<&'a MethodDecl> {
    const COMPARABLE: &str = "java.lang.Comparable";
    let object = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    if ty.kind != TypeKind::Class
        || !ty.modifiers.contains(&Modifier::Final)
        || !ty.type_params.is_empty()
        || !ctx.source_emission.contains_declaration(ty)
        || !ctx
            .representations
            .matches_current_source_identity(ty, ctx.facts)
        || !crate::native_operation_backend::default_owner(COMPARABLE, ctx.facts)
        || !crate::native_operation_backend::default_member(
            COMPARABLE,
            "compareTo",
            1,
            &[object],
            ctx.facts,
        )
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    if !prepared.matches_current_declaration_census(ctx.support_local_type_program) {
        return None;
    }
    let names = ty.source_names.as_ref()?;
    let owner_id = names.original_declaration.as_ref()?;
    let scope = prepared.hierarchy_owner_scope()?;
    let mut origins = prepared
        .units()
        .iter()
        .flat_map(|unit| {
            unit.types
                .iter()
                .flat_map(type_decl_and_nested_types)
                .map(move |declaration| (unit, declaration))
        })
        .filter(|(_, declaration)| declaration.source_names.as_ref() == Some(names));
    let (unit, origin) = origins.next()?;
    if origins.next().is_some()
        || !origin.type_params.is_empty()
        || origin.implements.len() != ty.implements.len()
    {
        return None;
    }
    let mut candidates = origin.implements.iter().enumerate().filter_map(|(index, interface)| {
        let written = crate::parser::parse_hierarchy_type(interface);
        let selected = scope.selected_owner(unit, origin, OriginalHierarchyRelation::Implements, index, &written)?;
        if !matches!(selected, OriginalHierarchySelectedOwner::Class { canonical, binary, module }
            if canonical == COMPARABLE && binary == COMPARABLE && module == "java.base")
        {
            return None;
        }
        let JavaType::Named { args, .. } = written else { return None; };
        let [argument] = args.as_slice() else { return None; };
        Some((index, argument.clone()))
    });
    let (index, parameter) = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    // Actual resolved nominal identity is checked independently of the
    // immutable hierarchy receipt. Borrowed and erased views are not
    // presumed to have the class's owning reference ABI.
    let JavaType::Named { name, args } =
        crate::parser::parse_hierarchy_type(ty.implements.get(index)?)
    else {
        return None;
    };
    if !matches!(name.as_str(), "Comparable" | COMPARABLE) || args.len() != 1 {
        return None;
    }

    let units: Vec<_> = prepared.units().iter().collect();
    let (mut types, _) =
        BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, Some(&scope));
    let expected = BoundType::Named {
        owner: BoundOwner::Source(names.canonical.clone()),
        args: vec![],
    };
    if types
        .bind_original_type(unit, &names.canonical, &parameter)
        .ok()?
        != expected
    {
        return None;
    }
    let mut operations = ty.members.iter().filter_map(|member| {
        let Member::Method(method) = member else {
            return None;
        };
        if method.name != "compareTo"
            || method.body.is_none()
            || !method.type_params.is_empty()
            || method.params.len() != 1
            || method.params[0].is_varargs()
            || method.return_type != JavaType::Primitive(PrimitiveType::Int)
            || !method.modifiers.contains(&Modifier::Public)
            || method.modifiers.contains(&Modifier::Static)
        {
            return None;
        }
        let id = method
            .original_type_context
            .as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        if !id.is_direct_method_of(owner_id) {
            return None;
        }
        let original = prepared.selected_original_method(id)?;
        if original.owner.source_names.as_ref() != Some(names)
            || original.method.name != "compareTo"
            || original.method.return_type != JavaType::Primitive(PrimitiveType::Int)
        {
            return None;
        }
        let [formal] = original.method.params.as_slice() else {
            return None;
        };
        (types
            .bind_original_method_type(original.unit, &names.canonical, original.method, &formal.ty)
            .ok()?
            == expected)
            .then_some(method)
    });
    let selected = operations.next()?;
    operations.next().is_none().then_some(selected)
}

/// Attach to the same header minted for Object callbacks. The original, exact
/// final-class bridge rejects a foreign argument before invoking compareTo.
pub(super) fn augment_factory(
    owner: &TypeDecl,
    ctx: LowerCtx<'_>,
    inventory: &crate::source_emission::SourceCallableEmissionInventory,
    header: &crate::representation_lowering::CanonicalSourceHeaderImpl,
    create: &str,
) -> Option<(String, String)> {
    if header.placement.sync() {
        return None;
    }
    let method = direct_original_comparison(owner, ctx)?;
    let formal = ctx
        .signatures
        .method_signature(owner, method)?
        .params()
        .first()?
        .shape();
    let argument_type =
        rust_type_for_slot_with_facts_and_representations(formal, ctx.facts, ctx.representations);
    let projected = &header.physical_header;
    if emit::emit_type(&argument_type) != format!("Option<{projected}>") {
        return None;
    }
    let declaration = crate::java_signature::JavaCallableKey::source_method_for_type(owner, method);
    let operation = inventory.exact_companion(&declaration, &[argument_type])?;
    if !operation.where_bounds.is_empty() {
        return None;
    }
    let native_call = format!(
        "{}::{}(std::clone::Clone::clone(&left), right)",
        operation.rust_owner, operation.rust_name,
    );
    let call = match operation.return_type.as_ref()? {
        RustType::I32 => format!("Ok({native_call})"),
        RustType::Generic { base, args }
            if base == "Result"
                && args.as_slice() == [RustType::I32, RustType::Named("JavaException".into())] =>
        {
            native_call
        }
        _ => return None,
    };
    let class_name = &owner.source_names.as_ref()?.binary;
    let expression = format!(
        r#"{create}.with_java_canonical_comparable_projection(move || {{
            let left = std::clone::Clone::clone(&comparable_original);
            Box::new(JavaCanonicalComparableOperation::from_fn(move |right: Option<&JavaErasedValue>| {{
                let right = java_source_comparable_argument::<{projected}>(right, {class_name:?})?;
                {call}
            }})) as Box<dyn JavaCanonicalComparable>
        }}).with_hash_map_comparable_class()"#,
    );
    Some((
        expression,
        "let comparable_original = std::clone::Clone::clone(&original);".into(),
    ))
}
