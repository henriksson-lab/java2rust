//! Keep original native factory selection through SOURCE namespace recovery.
use super::*;
use crate::facts::{FactProvenance, ReceiverAbi};
use crate::original_java_authority::OriginalExecutableContext;

const OWNER: &str = "java.nio.ByteBuffer";

#[cfg(test)]
std::thread_local! {
    static SCOPE_ATTEMPTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
fn take_scope_attempts() -> usize { SCOPE_ATTEMPTS.with(|count| count.replace(0)) }

pub(super) fn plan<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    args: &'a [Expr],
    resolved: Option<&ResolvedCall>,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<CallTargetPlan<'a>> {
    if !matches!((name,args.len()), ("allocate"|"allocateDirect"|"allocate_direct",1)|("wrap",1|3))
        || ctx.representations.world_plan().is_jvm() {return None;}
    let receiver=receiver?;
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|ty| ty.name.as_str())
        .or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let prepared = ctx.prepared_original_types?;
    let body_matches = |actual: &Option<Block>, emitting: &Option<Block>| match (actual, emitting) {
        (Some(actual), Some(emitting)) => {
            crate::original_java_authority::exact_block_image(actual, emitting)
        }
        (None, None) => true,
        _ => false,
    };
    // An immutable original callable ID identifies syntax, not an edited
    // emitting body. Require the complete current member and metadata image
    // before allowing its ID to select the original executable frame.
    let current_frame_matches = || if let Some(initializer) = ctx.current_initializer_type_scope {
        initializer.proof.is_some()
            && std::ptr::eq(initializer.owner, owner)
            && ctx.current_constructor_decl.is_none()
            && ctx.current_method_decl.is_some_and(|emitting| {
                emitting == initializer.frame
                    && body_matches(&emitting.body, &initializer.frame.body)
            })
            && owner.members.iter().any(|member| {
                matches!(member,
                Member::InstanceInitializer(actual)
                    if std::ptr::eq(actual.analysis_frame(), initializer.frame)
                        && body_matches(&actual.analysis_frame().body, &initializer.frame.body))
            })
    } else {
        !ctx.current_method_decl.is_some_and(|emitting| {
            !owner.members.iter().any(|member| {
                matches!(member, Member::Method(actual) if actual.name == emitting.name
            && actual.span == emitting.span && actual == emitting
            && body_matches(&actual.body, &emitting.body))
            })
        }) && !ctx.current_constructor_decl.is_some_and(|emitting| {
            !owner.members.iter().any(|member| {
                matches!(member, Member::Constructor(actual) if actual.name == emitting.name
                && actual.span == emitting.span && actual == emitting
                && body_matches(&actual.body, &emitting.body))
            })
        })
    };
    let named_context = ctx
        .current_method_decl
        .and_then(|method| {
            method
                .original_type_context
                .as_ref()?
                .named_declaration_at(method.span, "method_declaration")
                .cloned()
        })
        .or_else(|| {
            ctx.current_constructor_decl.and_then(|ctor| {
                ctor.original_type_context
                    .as_ref()?
                    .named_declaration_at(ctor.span, "constructor_declaration")
                    .cloned()
            })
        })
        .map(OriginalExecutableContext::NamedCallable);
    // Components must belong to the actual emitted expression. Equal copied
    // trees, including genuine origins copied from another frame, cannot join.
    let mut operation = None;
    crate::semantic_analysis::walk_type_exprs(owner, &mut |expr| {
        let Expr::Call {
            receiver: Some(actual_receiver),
            name: actual_name,
            args: actual_args,
            origin,
            ..
        } = expr
        else {
            return;
        };
        if actual_name != name
            || !std::ptr::eq(&**actual_receiver, receiver)
            || actual_args.len() != args.len()
            || !std::ptr::eq(actual_args.as_ptr(), args.as_ptr())
        {
            return;
        }
        let Some(site) = origin.original_site() else {
            return;
        };
        // Most allocate/wrap calls do not select ByteBuffer at all. The raw
        // original callee is only a negative hint: genuine candidates still
        // perform every environment/current-frame/program/site/ABI check below.
        let Some(original) = prepared.method_selections().and_then(|catalogue|
            catalogue.selection_for_call_snapshot(site).ok().flatten()) else { return; };
        if !crate::native_byte_buffer_factory::original_method_candidate(original, name, args.len())
            || !current_frame_matches()
        { return; }
        let context = named_context.clone().or_else(|| {
            ctx.current_initializer_type_scope?
                .proof?
                .method_call_context(expr)
        });
        let field_context = ctx
            .current_field_initializer
            .and_then(|(field_owner, field)| {
                if !current_field_initializer_origin_is_valid(field_owner, field, ctx) {
                    return None;
                }
                let OriginalExecutableContext::FieldInitializer {
                    field: selected, ..
                } = site.executable_context()
                else {
                    return None;
                };
                (field.original_type_use.as_ref()?.declaration() == selected)
                    .then(|| site.executable_context().clone())
            });
        if context.or(field_context).as_ref() != Some(site.executable_context()) {
            return;
        }
        for program in [ctx.support_local_type_program, ctx.program] {
            #[cfg(test)] SCOPE_ATTEMPTS.with(|count| count.set(count.get() + 1));
            let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else {
                continue;
            };
            let Ok(Some(current)) = scope.method_selection(owner, expr) else {
                continue;
            };
            if let Some(selected)=crate::native_byte_buffer_factory::from_current_method(&current,expr,resolved,ctx.facts) {
                operation=Some(selected);
            }
        }
    });
    let operation=operation?;
    let abi=operation.abi();
    let _ = env; // The retained selection, rather than a leaf-name inference, owns this recipe.
    Some(CallTargetPlan::ExternalFacadeReceiver {
        receiver,
        rust_path: abi.rust_path.clone(),
        receiver_abi: abi.receiver,
        result_abi: abi.result,
        mutates_receiver: false,
        noop_facade_method_call: false,
        receiver_type: OWNER.into(),
        method_name: operation.java_name().into(),
        arg_count: args.len(),
    })
}

#[cfg(test)]
#[path = "lower_native_byte_buffer_static_contracts.rs"]
mod tests;
