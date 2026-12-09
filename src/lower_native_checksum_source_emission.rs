//! Checked adapters for source objects implementing the original JDK protocol.
use super::*;
use crate::native_checksum_plan::{Operation, SourceChecksumInterfaceEdge, SourceOperationSelection, SourcePlan};
use crate::source_emission::SourceCallableEmissionInventory;

fn byte_array_parameter_type(ctx: LowerCtx<'_>) -> RustType {
    let java = crate::types::nullable_java_type(JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte))));
    let mut shape = RustSlotShape::for_storage(java);
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
    rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations)
}

pub(super) fn diagnostic_edge(owner: &TypeDecl, ctx: LowerCtx<'_>) -> Option<SourceChecksumInterfaceEdge> {
    if ctx.representations.world_plan().is_jvm() || !owner.implements.iter().any(|edge| {
        matches!(crate::parser::parse_hierarchy_type(edge),
            JavaType::Named { name, args } if args.is_empty()
                && matches!(name.as_str(), "Checksum" | crate::class_initialization::CHECKSUM_OWNER))
    }) {
        return None;
    }
    SourcePlan::new(ctx.support_local_type_program, ctx.facts, ctx.prepared_original_types)?
        .direct_checksum_interface_edge(owner)
}

pub(super) fn append(
    owner: &TypeDecl,
    ctx: LowerCtx<'_>,
    inventory: &SourceCallableEmissionInventory,
    file: &mut RustFile,
    fragments: &crate::runtime_support::FragmentBuilder<'_>,
) -> Result<bool, String> {
    if !ctx.call_graph.uses_checksum_bootstrap() || owner.kind != TypeKind::Class
        || owner.modifiers.contains(&Modifier::Abstract)
    {
        return Ok(false);
    }
    let Some(plan) = SourcePlan::new(ctx.support_local_type_program, ctx.facts, ctx.prepared_original_types)
    else { return Ok(false); };
    if !plan.is_member(owner) {
        return Ok(false);
    }
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !placement.shared() || !placement.is_implemented() || !owner.type_params.is_empty() {
        return Err(format!("source Checksum implementation needs an owning native header: {}", owner.name));
    }

    let mut selected = Vec::new();
    for operation in Operation::ALL {
        match plan.select_source_operation(owner, operation) {
            SourceOperationSelection::Source { declaring, method } => selected.push((operation, declaring, method)),
            SourceOperationSelection::PlatformDefault => {}
            SourceOperationSelection::Unsupported(reason) => return Err(format!(
                "unsupported source Checksum operation {}.{}{}: {reason}",
                owner.name, operation.java_name(), operation.descriptor(),
            )),
        }
    }
    let item = fragments.transaction(|fragments| {
        let header = emit::emit_type(&shared_storage_handle_rust_type(owner, ctx));
        let mut methods = String::new();
        for (operation, declaring, method) in selected {
            let (params, arg_types, arguments) = match operation {
                Operation::UpdateInt => ("value: i32", vec![RustType::I32], vec![RustExpr::Var("value".into())]),
                Operation::UpdateArray => ("bytes: Option<JavaChecksumByteArray>",
                    vec![byte_array_parameter_type(ctx)], vec![RustExpr::Var("bytes".into())]),
                Operation::UpdateRange => ("bytes: Option<JavaChecksumByteArray>, offset: i32, length: i32",
                    vec![byte_array_parameter_type(ctx), RustType::I32, RustType::I32],
                    vec![RustExpr::Var("bytes".into()), RustExpr::Var("offset".into()), RustExpr::Var("length".into())]),
                Operation::UpdateBuffer => {
                    let ty = RustType::Option(Box::new(RustType::Named("JavaNioByteBuffer".into())));
                    let argument = RustExpr::raw_leaf("buffer.cloned()");
                    ("buffer: Option<&JavaNioByteBuffer>", vec![ty], vec![argument])
                }
                Operation::GetValue | Operation::Reset => ("", vec![], vec![]),
            };
            let call = source_protocol_method_call_from_emission(
                owner, declaring, method, arguments, &arg_types, inventory, ctx,
            )?;
            let result = if operation == Operation::GetValue { RustType::I64 } else { RustType::Unit };
            if call.source_ok_type != result || !call.where_bounds.is_empty() {
                return None;
            }
            use std::fmt::Write as _;
            writeln!(
                methods, "fn {}(&self{}{}) -> Result<{}, JavaException> {{ {} }}",
                operation.rust_name(), if params.is_empty() { "" } else { ", " },
                params, emit::emit_type(&result), fragments.render_expr(&call.checked_call),
            ).expect("writing generated Checksum implementation to a string");
        }
        Some(format!("impl JavaChecksumAccess for {header} {{\n{methods}}}"))
    }).ok_or_else(|| format!("incomplete checked Checksum operations for {}", owner.name))?;
    file.items.push(RustItem::Raw(item));
    Ok(true)
}

pub(super) fn family_view(
    owner: &TypeDecl,
    ctx: LowerCtx<'_>,
) -> Result<Option<RustItem>, String> {
    if !ctx.call_graph.uses_checksum_bootstrap() {
        return Ok(None);
    }
    let Some(representation) = ctx.representations.type_representation(&owner.name) else {
        return Ok(None);
    };
    let crate::object_model::ObjectRepresentation::SourceHierarchyCarrier { carrier_name, variants }
        = representation.representation()
    else { return Ok(None); };
    let Some(plan) = SourcePlan::new(ctx.support_local_type_program, ctx.facts, ctx.prepared_original_types)
    else { return Ok(None); };
    if !plan.is_member(owner) {
        return Ok(None);
    }
    if ctx.representations.anonymous_class_base_requires_virtual_carrier(&owner.name) {
        return Err(format!("Checksum hierarchy {} requires an anonymous native adapter", owner.name));
    }
    let arms = variants.iter().map(|variant| {
        format!("Self::{variant}(owner, ..) => JavaChecksum::from_provider(std::clone::Clone::clone(owner)),")
    }).collect::<Vec<_>>().join("\n");
    Ok(Some(RustItem::Raw(format!(
        "impl {carrier_name} {{ pub(crate) fn __java_checksum_view(&self) -> JavaChecksum {{ match self {{\n{arms}\n}} }} }}"
    ))))
}
