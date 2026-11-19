//! Checked recovery of an authenticated SOURCE Throwable's original owner.
//! A native base value never becomes a replacement SOURCE payload or variant.
use super::*;

#[path = "lower_source_throwable_cache.rs"]
mod ancestry_cache;
pub(super) use ancestry_cache::AncestryFrame;

struct Endpoint {
    header: String,
    constructor: Option<(String, String)>,
}
struct Recovery {
    shape: RustSlotShape,
    binary: String,
    endpoints: Vec<Endpoint>,
}
fn declared<'a>(target: &JavaType, ctx: LowerCtx<'a>) -> Option<&'a TypeDecl> {
    if java_type_is_in_scope_type_parameter(target, ctx) {
        return None;
    }
    let JavaType::Named { name, args } = crate::types::without_nullable(target) else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let owner = ctx.representations.current_source_owner_in_program(
        name,
        ctx.facts,
        ctx.support_local_type_program,
    )?;
    let mut types = Vec::new();
    fn visit<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
        for ty in types {
            out.push(ty);
            for member in &ty.members {
                if let Member::Type(child) = member {
                    visit(std::slice::from_ref(child), out);
                }
            }
        }
    }
    visit(&ctx.support_local_type_program.types, &mut types);
    let mut matches = types.into_iter().filter(|ty| ty.name == owner);
    let ty = matches.next()?;
    matches.next().is_none().then_some(ty)
}
fn authenticated_decl(ty: &TypeDecl, ctx: LowerCtx) -> bool {
    if ty.kind != TypeKind::Class
        || !ty.type_params.is_empty()
        || !ctx.source_emission.contains_declaration(ty)
    {
        return false;
    }
    let Some(names) = &ty.source_names else {
        return false;
    };
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if [&ty.name, &names.canonical, &names.binary]
        .into_iter()
        .any(|name| {
            effective
                .external_rust_crate_mapping_pack_for_type(name)
                .is_some()
                || effective.external_crate_rust_type_name_for(name).is_some()
        })
    {
        return false;
    }
    ctx.signatures
        .native_contract_inventory()
        .source_throwable_owners
        .iter()
        .any(|proof| {
            proof.owner() == ty.name
                && current_ancestry(proof, ctx)
        })
}
fn current_ancestry(
    proof: &crate::source_throwable_authority::SourceThrowableAncestryProof,
    ctx: LowerCtx,
) -> bool {
    ctx.source_throwable_ancestry
        .and_then(|frame| frame.validated(proof, ctx))
        .unwrap_or_else(|| {
            proof.current(
                ctx.support_local_type_program,
                ctx.prepared_original_types,
                Some(ctx.source_emission),
                ctx.facts,
            )
        })
}
/// TYPE/current-provider/emission authority only. Final header readiness is a
/// separate gate; positive ancestry must not silently fall back to native JEX.
pub(super) fn authenticated(target: &JavaType, ctx: LowerCtx) -> bool {
    declared(target, ctx).is_some_and(|ty| authenticated_decl(ty, ctx))
}
fn endpoint(ty: &TypeDecl, ctx: LowerCtx) -> Option<Endpoint> {
    if !authenticated_decl(ty, ctx) || ty.modifiers.contains(&Modifier::Abstract) {
        return None;
    }
    // Recovery retains an EXISTING ordinary SOURCE allocation. Early-birth
    // source-interface construction receipts are a different protocol and do
    // not admit native-superclass constructors. Replay the same raw payload
    // item used by lower_type, independently of a nominal hierarchy enum.
    let RustItem::Struct(payload) =
        struct_item_for_type_with_facts_representations_and_support_context(
            ty,
            ctx.signatures,
            ctx.facts,
            ctx.representations,
            ctx.support_local_type_program,
        )
    else {
        return None;
    };
    let raw_name = crate::item_assembly::rust_use_name_for_source_type(ty);
    if payload.name != raw_name
        || !payload.fields.iter().any(|field| {
            field.name == "__java_super" && field.ty == RustType::Named("JavaException".into())
        })
    {
        return None;
    }
    let physical_header = ctx
        .representations
        .storage_placement_for(&ty.name)
        .wrap(payload.name);
    let placement = ctx.representations.storage_placement_for(&ty.name);
    if !placement.shared()
        || !placement.sync()
        || !placement.is_implemented()
        || ctx.facts.storage_placement_for(&ty.name) != placement
        || physical_header
            != placement.wrap(crate::item_assembly::rust_use_name_for_source_type(ty))
        || !physical_header.starts_with("std::sync::Arc<")
    {
        return None;
    }
    let report = ctx.signatures.native_contract_report()?;
    for member in &ty.members {
        if let Member::Field(field) = member
            && !field.modifiers.contains(&Modifier::Static)
        {
            ctx.signatures.field_shape_for_declared_field(ty, field)?;
            let node = crate::signature::SignatureDependencyNode::Field {
                field: crate::signature::FieldKey::source_field(ty, field),
            };
            if report.invalid_nodes.contains(&node) {
                return None;
            }
        }
    }
    Some(Endpoint {
        header: physical_header,
        constructor: None,
    })
}
fn recovery(target: &JavaType, ctx: LowerCtx) -> Option<Recovery> {
    let ty = declared(target, ctx)?;
    if !authenticated_decl(ty, ctx) {
        return None;
    }
    let logical = JavaType::Named {
        name: ty.name.clone(),
        args: vec![],
    };
    let mut shape =
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, logical.clone());
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    shape.java_ty = crate::types::without_nullable(&shape.java_ty).clone();
    shape.retain_nominal_java_type(crate::types::without_nullable(target));
    let binary = ty.source_names.as_ref()?.binary.clone();
    let representation = ctx.representations.representation_for(&logical);
    let mut endpoints = Vec::new();
    match representation {
        crate::representation::ObjectRepresentation::SourceHierarchyCarrier {
            carrier_name,
            variants,
        }
        | crate::representation::ObjectRepresentation::ClosedEnum {
            enum_name: carrier_name,
            variants,
        } => {
            if variants.is_empty()
                || ctx
                    .representations
                    .anonymous_class_base_requires_virtual_carrier(&ty.name)
                || emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                    &shape,
                    ctx.facts,
                    ctx.representations,
                )) != carrier_name
            {
                return None;
            }
            for variant in variants {
                let mut matches = ctx.representations.type_representations().filter(|entry| {
                    crate::java_naming::rust_name_for_java_named_type(entry.java_name()) == variant
                });
                let source = matches.next()?;
                if matches.next().is_some() {
                    return None;
                }
                let concrete = declared(
                    &JavaType::Named {
                        name: source.java_name().into(),
                        args: vec![],
                    },
                    ctx,
                )?;
                if !source_or_jdk_subtype_reaches_in_lower_ctx(&concrete.name, &ty.name, ctx) {
                    return None;
                }
                let mut end = endpoint(concrete, ctx)?;
                end.constructor = Some((
                    carrier_name.clone(),
                    crate::representation_lowering::closed_enum_payload_constructor_name(&variant),
                ));
                endpoints.push(end);
            }
        }
        crate::representation::ObjectRepresentation::ConcreteStruct => {
            let end = endpoint(ty, ctx)?;
            if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                &shape,
                ctx.facts,
                ctx.representations,
            )) != end.header
            {
                return None;
            }
            endpoints.push(end);
        }
        _ => return None,
    }
    Some(Recovery {
        shape,
        binary,
        endpoints,
    })
}
pub(super) fn ready(ty: &TypeDecl, ctx: LowerCtx) -> bool {
    declared(
        &JavaType::Named {
            name: ty.name.clone(),
            args: vec![],
        },
        ctx,
    )
    .is_some_and(|current| current == ty)
        && recovery(
            &JavaType::Named {
                name: ty.name.clone(),
                args: vec![],
            },
            ctx,
        )
        .is_some()
}
pub(super) fn recovery_shape(target: &JavaType, ctx: LowerCtx) -> Option<RustSlotShape> {
    recovery(target, ctx).map(|plan| plan.shape)
}
/// Compiler Option indicates admission. The generated Option<T> is None ONLY
/// after the Throwable metadata proves a negative Java subtype check. A
/// positive check with missing owner capability is a compiler contract error.
pub(super) fn recover(target: &JavaType, runtime: &RustExpr, ctx: LowerCtx) -> Option<RustExpr> {
    let plan = recovery(target, ctx)?;
    let receiver = RustExpr::Var("__java_original_throwable".into());
    let mut alternatives = None;
    for endpoint in plan.endpoints {
        let mut query = receiver_method_call_projection_exact(
            receiver.clone(),
            &format!("cloned_original_source_owner::<{}>", endpoint.header),
            vec![],
        );
        if let Some((carrier, constructor)) = endpoint.constructor {
            query = receiver_method_call_projection_exact(
                query,
                "map",
                vec![RustExpr::path([carrier, constructor])],
            );
        }
        alternatives = Some(match alternatives {
            None => query,
            Some(previous) => receiver_method_call_projection_exact(
                previous,
                "or_else",
                vec![RustExpr::Closure {
                    is_move: false,
                    params: vec![],
                    return_type: None,
                    body: RustClosureBody::Expr(Box::new(query)),
                }],
            ),
        });
    }
    let original = receiver_method_call_projection_exact(alternatives?, "expect", vec![RustExpr::Literal(
        "\"compiler SOURCE Throwable recovery requires its authenticated original owning header\"".into())]);
    let check = receiver_method_call_projection_exact(
        receiver,
        "is_instance",
        vec![force_shared_borrow_projection(RustExpr::ArrayLiteral(
            vec![RustExpr::Literal(format!("{:?}", plan.binary))],
        ))],
    );
    Some(RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(
            "__java_original_throwable",
            force_shared_borrow_projection(runtime.clone()),
        )],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(check),
            then_expr: Box::new(option_some_projection(original)),
            else_expr: Box::new(RustExpr::Var("None".into())),
        })),
    })
}
pub(super) fn emission_items(_ty: &TypeDecl, _ctx: LowerCtx) -> Vec<String> {
    vec![]
}

#[cfg(test)]
#[path = "lower_source_throwable_tests.rs"]
pub(super) mod contracts;
