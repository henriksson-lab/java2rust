//! Completion effects of the actual owned Charset superclass constructor.
//! This does not grant base construction, access, initialization or dispatch.
use super::*;
use crate::original_java_authority::ConstructorEdgeKind;
use crate::original_string_type_binding::PreparedOriginalTypeReplay;

pub(super) fn callables(
    program: &Program,
    facts: &FactSet,
    representations: Option<&crate::representation::RepresentationPlan>,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> Vec<CallableKey> {
    let (Some(representations), Some(prepared)) = (representations, prepared) else {
        return Vec::new();
    };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
        return Vec::new();
    };
    let mut owners = Vec::new();
    for owner in &program.types {
        collect_type_decls(owner, &mut owners);
    }
    let mut result = Vec::new();
    for owner in owners {
        for member in &owner.members {
            let Member::Constructor(constructor) = member else { continue; };
            let Some(caller) = constructor.original_type_context.as_ref().and_then(|index| {
                index.named_declaration_at(constructor.span, "constructor_declaration")
            }) else { continue; };
            let Ok(Some(current)) = scope.chain_selection(
                caller, constructor, ConstructorEdgeKind::Super,
            ) else { continue; };
            let Some(effect) = crate::native_charset_constructor_effect::select(
                &current, facts, representations.world_plan(),
            ) else { continue; };
            if !effect.thrown().is_empty() {
                // super(...) executes before the subclass body. A try/catch
                // inside that body cannot handle its validation failures.
                // Existing callgraph propagation carries this Result ABI
                // through SOURCE super/this chains and new/callers. It may
                // conservatively retain Result on callers that catch all
                // validation exceptions; no exact typed discharge is claimed.
                result.push(CallableKey::source_constructor_for_type(owner, constructor));
            }
        }
    }
    result
}

#[cfg(test)]
#[path = "exception_native_charset_constructor_tests.rs"]
mod tests;
