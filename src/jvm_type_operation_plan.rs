//! Exact original reference operators. Carrier types and invocation completion
//! receipts cannot authorize a source cast or a source predicate.
use super::*;
use crate::{
    jvm_cast_helpers::HelperOperation,
    original_java_authority::{TypeOperationCompletion, TypeOperationKind},
};

fn frontier(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_cast_type", detail)
}

pub(super) fn plan(input: &BodyInput<'_>, expression: &Expr) -> Result<Operation, Frontier> {
    let (origin, kind) = match expression {
        Expr::Cast { origin, .. } => (origin, TypeOperationKind::Cast),
        Expr::InstanceOf {
            origin,
            binding: None,
            ..
        } => (origin, TypeOperationKind::InstanceOf),
        _ => {
            return Err(frontier(
                "reference operator pattern/shape remains unsupported",
            ));
        }
    };
    if input.provenance.is_none() {
        return Err(frontier(
            "reference operator requires canonical prepared-body provenance",
        ));
    }
    let queries = input
        .queries
        .ok_or_else(|| frontier("reference operator requires guarded original queries"))?;
    let site = origin
        .original_site()
        .ok_or_else(|| frontier("reference operator lost its exact original syntax site"))?;
    if site.kind() != kind {
        return Err(frontier(
            "reference operator kind differs from original site",
        ));
    }
    let selected = queries
        .type_operation_selection(input.unit, input.context, site)?
        .ok_or_else(|| frontier("reference operator lacks owned javac attribution"))?;
    if selected.kind() != kind || selected.original_site() != site {
        return Err(frontier(
            "reference operator attribution belongs to another operation",
        ));
    }
    let operation = match (kind, selected.completion()) {
        (TypeOperationKind::Cast, TypeOperationCompletion::ObjectIdentity) => {
            if selected.reference_target().is_some()
                || selected.target_erasure_descriptor() != "Ljava/lang/Object;"
            {
                return Err(frontier("identity cast has inconsistent owned erasure"));
            }
            return Ok(Operation::ReferenceCast { helper: None });
        }
        (TypeOperationKind::Cast, TypeOperationCompletion::ReferenceCast) => {
            HelperOperation::CheckCast
        }
        (TypeOperationKind::InstanceOf, TypeOperationCompletion::InstanceOf) => {
            HelperOperation::InstanceOf
        }
        _ => {
            return Err(frontier(
                "reference operator completion differs from its syntax kind",
            ));
        }
    };
    let target = selected
        .reference_target()
        .ok_or_else(|| frontier("checked operator lacks exact reference target"))?;
    if target.erased_descriptor() != selected.target_erasure_descriptor() {
        return Err(frontier("checked operator target descriptor disagreement"));
    }
    input.census.helpers.validate_environment(input.environment)?;
    let helper = input
        .census
        .helpers
        .method_for_reference_target(target, operation)
        .ok_or_else(|| {
            frontier("checked operator lacks authenticated helper in this definition closure")
        })?;
    input
        .census
        .helpers
        .validate_member(helper.owner(), helper.name(), helper.descriptor())?;
    if helper.operation() != operation {
        return Err(frontier("checked operator helper operation disagreement"));
    }
    let helper = MemberKey {
        owner: ClassKey::compiler_only(helper.owner()),
        name: helper.name().into(),
        descriptor: helper.descriptor().into(),
        mode: InvocationMode::Static,
        source_declaration: None,
        public_interface: None,
                source_reference: None,
    };
    Ok(match operation {
        HelperOperation::CheckCast => Operation::ReferenceCast {
            helper: Some(helper),
        },
        HelperOperation::InstanceOf => Operation::InstanceOf { helper },
    })
}

#[cfg(test)]
#[path = "jvm_type_operation_plan_tests.rs"]
mod tests;
