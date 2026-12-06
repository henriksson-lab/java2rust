//! Checked execution of one owned protected Charset super-constructor site.
//! The embedded state is separate from ordinary Charset references/upcasts.
use super::*;
use crate::original_java_authority::ConstructorEdgeKind;

pub(super) fn lower_super(
    ty: &TypeDecl, body: &Block, env: &ShapeEnv, ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    let layout = ctx.facts.native_charset_base_layouts.lookup(ty, ctx.facts)?;
    let ctor = ctx.current_constructor_decl?;
    let Some(Stmt::ConstructorInvocation { kind: ConstructorInvocationKind::Super, args, .. }) = body.statements.first() else {
        return None;
    };
    let prepared = ctx.prepared_original_types?;
    let caller = ctor.original_type_context.as_ref()?.named_declaration_at(ctor.span, "constructor_declaration")?;
    let query = || -> Result<Option<RustExpr>, String> {
        let scope = prepared.constructor_body_scope(ctx.support_local_type_program)?
            .ok_or("native Charset construction requires its current owned constructor body")?;
        let Some(current) = scope.chain_selection(caller, ctor, ConstructorEdgeKind::Super)? else {
            return Err("native Charset constructor edge is not currently selected".into());
        };
        let selected = current.original_selection();
        if selected.target_binary_owner() != "java.nio.charset.Charset" { return Ok(None); }
        if selected.caller_owner() != Some(layout.original_owner())
            || !selected.modifiers().iter().any(|flag| flag == "PROTECTED")
            || selected.modifiers().iter().any(|flag| matches!(flag.as_str(), "PRIVATE" | "PUBLIC"))
            || !selected.owner_modifiers().iter().any(|flag| flag == "ABSTRACT")
            || crate::native_charset_constructor_effect::select(&current, ctx.facts, ctx.representations.world_plan()).is_none()
            || args.len() != 2 || !ctx.facts.java_string_identity_representation
        {
            return Err("selected Charset super constructor lacks its native protected construction contract".into());
        }
        if !source_constructor_returns_result(ty, ctor, ctx) {
            return Err("native Charset constructor validation has no solved Result ABI".into());
        }
        let shape = ctx.signatures.field_shape(&ty.name, "__java_super")
            .ok_or("native Charset constructor lacks its certified base field")?;
        let ViewShape::NativeCharsetBase(witness) = &shape.view else {
            return Err("native Charset base field uses an ordinary reference schema".into());
        };
        if !witness.current(ty, ctx.facts) { return Err("native Charset base field proof changed".into()); }
        let mut name_slot = RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::String));
        name_slot.ownership = OwnershipShape::Owned;
        let name = lower_expr_for_slot_with_refinements(&args[0], env, Slot::Argument(name_slot), ctx, &ExprRefinements::default());
        let aliases = if expr_is_null_literal(&args[1]) || reference_cast_null_literal(&args[1]).is_some() {
            RustExpr::Raw(format!("None::<{}>", if witness.sync() { "JavaSyncReferenceArrayView" } else { "JavaReferenceArrayView" }))
        } else {
            let actual = physical_call_value_shape(&args[1], env, ctx);
            if witness.sync() && !actual.native_allocation.sync() {
                return Err("native synchronized Charset base requires the original synchronized String[] owner; storage planning must retain that domain".into());
            }
            // An Object[] operation view retains the actual covariant String[]
            // allocation. This is not a relabelled Vec or an element copy.
            let mut slot = RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::Array(Box::new(
                JavaType::Named { name: "java.lang.Object".into(), args: Vec::new() },
            ))));
            slot.view = ViewShape::ReferenceArray;
            slot.ownership = OwnershipShape::Owned;
            slot.native_allocation = crate::storage_strategy::StoragePlacement::new(false, false, witness.sync());
            lower_expr_for_slot_with_refinements(&args[1], env, Slot::Argument(slot), ctx, &ExprRefinements::default())
        };
        // Rust evaluates call operands left-to-right. The owned temporaries
        // make the Java order and lifetime explicit before validation begins.
        Ok(Some(RustExpr::Block {
            stmts: vec![
                ordered_assignment_let_stmt("__java_charset_name", name),
                ordered_assignment_let_stmt("__java_charset_aliases", aliases),
            ],
            tail: Some(Box::new(RustExpr::Try(Box::new(function_call_projection(
                RustExpr::path([witness.physical_name(witness.sync()), "new_result"]),
                vec![RustExpr::Var("__java_charset_name".into()), RustExpr::Var("__java_charset_aliases".into())],
            ))))),
        }))
    };
    match query() {
        Ok(result) => result,
        Err(reason) => Some(crate::unsupported::compile_error_expr(&reason)),
    }
}
