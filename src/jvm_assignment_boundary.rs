//! Original implicit reference-assignment boundaries in a certified current body.
//!
//! These witnesses authorize physical JVM header transport only. A completed
//! invocation/cast/boxing producer must establish its own semantics first.
//! The planner certificate is reachable only after guarded original javac
//! success and exact raw/canonical-prepared current-body correspondence.
use crate::{
    java_ir::{Expr, JavaType, Literal, Stmt},
    jvm_operation_plan::{BodyFragment, CertifiedCurrentBody, Frontier},
    slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};

/// This inventory is syntax, not a capability. Only the certified-body wrapper
/// below can publish an assignment witness from an inventory entry.
#[derive(Debug, Clone)]
struct BoundarySite<'body> {
    expression: &'body Expr,
    target: JavaType,
}
impl BoundarySite<'_> {
    fn matches(&self, expression: &Expr, target: &JavaType) -> bool {
        std::ptr::eq(self.expression, expression) && same_target(&self.target, target)
    }
}
fn same_target(original: &JavaType, current: &JavaType) -> bool {
    // Nullable is a storage-analysis shell, not an implicit Java conversion.
    crate::types::without_nullable(original) == crate::types::without_nullable(current)
}
fn java_reference(ty: &JavaType) -> bool {
    matches!(
        crate::types::without_nullable(ty),
        JavaType::String
            | JavaType::Array(_)
            | JavaType::Named { .. }
            | JavaType::Intersection(_)
            | JavaType::Wildcard(_)
    )
}
fn canonical_header(shape: &RustSlotShape) -> bool {
    shape.dispatch == DispatchShape::JvmReference
        && shape.ownership == OwnershipShape::Owned
        && shape.borrow_target == BorrowTarget::Carrier
        && shape.view == ViewShape::Native
        && shape.native_allocation == Default::default()
        && shape.nested_native_allocations.is_empty()
        && shape.nested_collection_views.is_empty()
        && shape.erased_reference_storage == Default::default()
}
fn return_sites<'body>(
    statements: &'body [Stmt],
    target: &JavaType,
    out: &mut Vec<BoundarySite<'body>>,
) {
    for statement in statements {
        match statement {
            Stmt::Return(Some(expression)) => out.push(BoundarySite {
                expression,
                target: target.clone(),
            }),
            Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => {
                return_sites(&body.statements, target, out)
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                return_sites(&then_block.statements, target, out);
                if let Some(body) = else_block {
                    return_sites(&body.statements, target, out);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::EnhancedFor { body, .. } => return_sites(&body.statements, target, out),
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    return_sites(&case.statements, target, out);
                }
            }
            // Try is currently a BodyPlan frontier. Retain exact inventory semantics
            // for a future checked JVM completion consumer; no standalone grant.
            Stmt::Try {
                body,
                catches,
                finally_block,
                ..
            } => {
                return_sites(&body.statements, target, out);
                for catch in catches {
                    return_sites(&catch.body.statements, target, out);
                }
                if let Some(body) = finally_block {
                    return_sites(&body.statements, target, out);
                }
            }
            // In particular do not enter lambda, anonymous or local-class bodies.
            _ => {}
        }
    }
}
fn inventory(fragment: BodyFragment<'_>) -> Vec<BoundarySite<'_>> {
    let mut sites = vec![];
    match fragment {
        BodyFragment::FieldRhs { field, value } if java_reference(&field.ty) => {
            sites.push(BoundarySite {
                expression: value,
                target: field.ty.clone(),
            })
        }
        BodyFragment::Method(method) if java_reference(&method.return_type) => {
            if let Some(body) = &method.body {
                return_sites(&body.statements, &method.return_type, &mut sites);
            }
        }
        _ => {}
    }
    sites
}

/// Unforgeable outside this module: construction needs the planner's opaque
/// successful-original/current-prepared-body certificate, not a caller bool.
pub(crate) struct AssignmentBoundaries<'plan, 'body> {
    certificate: CertifiedCurrentBody<'plan, 'body>,
    sites: Vec<BoundarySite<'body>>,
}
impl<'plan, 'body> AssignmentBoundaries<'plan, 'body> {
    pub(crate) fn for_body(
        certificate: CertifiedCurrentBody<'plan, 'body>,
    ) -> Result<Self, Frontier> {
        if !certificate.matches_current() {
            return Err(Frontier::new(
                "jvm_assignment_origin",
                "certified current body changed",
            ));
        }
        let sites = inventory(certificate.fragment());
        Ok(Self { certificate, sites })
    }
    /// `target` is a consumer query, never authority. The inventory supplies the
    /// actual field/method target, and an unrelated target cannot mint a witness.
    pub(crate) fn assignment<'witness>(
        &'witness self,
        expression: &Expr,
        target: &JavaType,
    ) -> Option<ReferenceAssignment<'witness, 'plan, 'body>> {
        if !self.certificate.matches_current() {
            return None;
        }
        let certified_target = self
            .certificate
            .direct_field_rhs(expression)
            .map(|field| &field.ty)
            .or_else(|| self.certificate.return_target(expression))?;
        if !same_target(certified_target, target) {
            return None;
        }
        let mut rows = self
            .sites
            .iter()
            .filter(|site| site.matches(expression, target));
        let site = rows.next()?;
        if rows.next().is_some() {
            return None;
        }
        Some(ReferenceAssignment {
            boundaries: self,
            site,
        })
    }
}

pub(crate) struct ReferenceAssignment<'witness, 'plan, 'body> {
    boundaries: &'witness AssignmentBoundaries<'plan, 'body>,
    site: &'witness BoundarySite<'body>,
}
impl ReferenceAssignment<'_, '_, '_> {
    /// This discharges only the original implicit reference-assignment boundary.
    /// No generic invocation result cast, unboxing or allocation is performed.
    pub(crate) fn permits(
        &self,
        expression: &Expr,
        actual: &RustSlotShape,
        target: &RustSlotShape,
    ) -> bool {
        if !self.boundaries.certificate.matches_current()
            || !self.site.matches(expression, &target.java_ty)
            || !same_target(&self.site.target, target.nominal_java_type())
            || !canonical_header(actual)
            || !canonical_header(target)
            || !java_reference(&target.java_ty)
        {
            return false;
        }
        if matches!(self.site.expression, Expr::Literal(Literal::Null)) {
            return matches!(actual.java_ty,JavaType::Unknown(ref name)if name=="null")
                && matches!(actual.nominal_java_type(),JavaType::Unknown(name)if name=="null");
        }
        java_reference(&actual.java_ty) && java_reference(actual.nominal_java_type())
    }
    pub(crate) fn transport(
        &self,
        expression: &Expr,
        actual: &RustSlotShape,
        target: &RustSlotShape,
        value: crate::rust_ir::RustExpr,
    ) -> Result<crate::rust_ir::RustExpr, Frontier> {
        if !self.permits(expression, actual, target) {
            return Err(Frontier::new(
                "jvm_assignment_boundary",
                "assignment witness does not match exact current reference boundary",
            ));
        }
        if value.recorded_slot_shape() != Some(actual)
            || !crate::coercion::expr_is_result_propagated(&value)
        {
            return Err(Frontier::new(
                "jvm_assignment_completion",
                "reference producer must publish its completed actual JVM slot",
            ));
        }
        Ok(crate::rust_ir::RustExpr::shaped_as(
            crate::rust_ir::RustExprShape::ResultPropagated,
            Some(target.clone()),
            value,
        ))
    }
    pub(crate) fn target_java_type(&self) -> &JavaType {
        &self.site.target
    }
}
#[cfg(test)]
#[path = "jvm_assignment_boundary_tests.rs"]
mod tests;
