//! Original implicit reference-assignment boundaries in a certified current body.
//!
//! These witnesses authorize physical JVM header transport only. A completed
//! invocation/cast/boxing producer must establish its own semantics first.
//! The planner certificate is reachable only after guarded original javac
//! success and exact raw/canonical-prepared current-body correspondence.
use crate::{
    java_ir::{BinaryOp, Expr, FieldDecl, JavaType, Literal, Modifier, Param, Stmt},
    jvm_operation_plan::{BodyFragment, CertifiedCurrentBody, Frontier},
    slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};

/// This inventory is syntax, not a capability. Only the certified-body wrapper
/// below can publish an assignment witness from an inventory entry.
#[derive(Debug, Clone)]
struct BoundarySite<'body> {
    expression: &'body Expr,
    target: JavaType,
    destination: Destination,
}
#[derive(Debug, Clone, PartialEq, Eq)]
enum Destination {
    Field(crate::original_java_authority::OriginalDeclarationId),
    Binding(crate::binding_id::BindingId),
    Return,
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
/// Every lexical declaration shadows outer bindings/fields even when its
/// identity is absent or ambiguous. Such a declaration cannot mint a witness.
#[derive(Default)]
struct Scope(
    Vec<std::collections::HashMap<String, Option<(crate::binding_id::BindingId, JavaType)>>>,
);
impl Scope {
    fn enter(&mut self) {
        self.0.push(Default::default());
    }
    fn declare(
        &mut self,
        name: &str,
        source: &str,
        ty: &JavaType,
        binding: Option<&crate::binding_id::BindingId>,
    ) {
        for alias in [name, source]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
        {
            let scope = self.0.last_mut().expect("lexical scope");
            let value = binding.map(|id| (id.clone(), ty.clone()));
            match scope.entry(alias.to_owned()) {
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(value);
                }
                std::collections::hash_map::Entry::Occupied(mut entry) => {
                    entry.insert(None);
                }
            }
        }
    }
    fn lookup(&self, name: &str) -> Option<&Option<(crate::binding_id::BindingId, JavaType)>> {
        self.0.iter().rev().find_map(|scope| scope.get(name))
    }
}
struct Inventory<'body, F, C> {
    sites: Vec<BoundarySite<'body>>,
    reads: Vec<(&'body Expr, crate::binding_id::BindingId)>,
    declarations: Vec<&'body Stmt>,
    scope: Scope,
    return_type: Option<JavaType>,
    field: F,
    catch: C,
}
impl<
    'body,
    F: Fn(&Expr) -> Option<&'body FieldDecl>,
    C: Fn(&crate::java_ir::CatchClause) -> Option<(crate::binding_id::BindingId, JavaType)>,
> Inventory<'body, F, C>
{
    fn push(&mut self, value: &'body Expr, target: &JavaType, destination: Destination) {
        if java_reference(target) {
            self.sites.push(BoundarySite {
                expression: value,
                target: target.clone(),
                destination,
            });
        }
    }
    fn field_rhs(&mut self, field: &'body FieldDecl, value: &'body Expr) {
        if let Some(origin) = &field.original_type_use {
            self.push(
                value,
                &field.ty,
                Destination::Field(origin.declaration().clone()),
            );
        }
        self.expression(value);
    }
    fn assignment(&mut self, target: &'body Expr, value: &'body Expr) {
        let local = match target {
            Expr::Var(name, _) => self.scope.lookup(name).cloned(),
            _ => None,
        };
        match local {
            Some(Some((id, ty))) => self.push(value, &ty, Destination::Binding(id)),
            Some(None) => {}
            None => {
                if let Some(field) = (self.field)(target) {
                    // Final fields have dedicated immediate JVM scaffold actions.
                    if !field.modifiers.contains(&Modifier::Final) {
                        if let Some(origin) = &field.original_type_use {
                            self.push(
                                value,
                                &field.ty,
                                Destination::Field(origin.declaration().clone()),
                            );
                        }
                    }
                }
            }
        }
    }
    fn expression(&mut self, expr: &'body Expr) {
        if let Expr::Var(name, _) = expr {
            if let Some(Some((binding, _))) = self.scope.lookup(name) {
                self.reads.push((expr, binding.clone()));
            }
        }
        match expr {
            Expr::Binary { op, left, right } => {
                if *op == BinaryOp::Assign {
                    self.assignment(left, right);
                }
                self.expression(left);
                self.expression(right);
            }
            Expr::Call { receiver, args, .. } => {
                if let Some(receiver) = receiver {
                    self.expression(receiver);
                }
                for arg in args {
                    self.expression(arg);
                }
            }
            Expr::New {
                qualifier, args, ..
            } => {
                if let Some(qualifier) = qualifier {
                    self.expression(qualifier);
                }
                for arg in args {
                    self.expression(arg);
                }
            }
            Expr::Unary { expr, .. }
            | Expr::Cast { expr, .. }
            | Expr::InstanceOf { expr, .. }
            | Expr::FieldAccess(expr, _, _) => self.expression(expr),
            Expr::ArrayAccess(array, index) => {
                self.expression(array);
                self.expression(index);
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.expression(condition);
                self.expression(then_expr);
                self.expression(else_expr);
            }
            Expr::ArrayCreation {
                dimensions,
                initializer,
                ..
            } => {
                for expr in dimensions {
                    self.expression(expr);
                }
                if let Some(initializer) = initializer {
                    for expr in initializer {
                        self.expression(expr);
                    }
                }
            }
            Expr::ArrayInitializer(values) => {
                for value in values {
                    self.expression(value);
                }
            }
            // Never borrow a deferred lambda/anonymous/local-class execution scope.
            _ => {}
        }
    }
    fn prefix_bindings(&mut self, parent: &'body [Stmt], statements: &'body [Stmt]) {
        let Some(first) = statements.first() else {
            return;
        };
        let Some(at) = parent.iter().position(|stmt| std::ptr::eq(stmt, first)) else {
            return;
        };
        // A split constructor/initializer action inherits only declarations in
        // its exact enclosing statement list, never earlier nested-block names.
        for statement in &parent[..at] {
            if let Stmt::VarDecl {
                name,
                source_name,
                ty,
                binding,
                ..
            } = statement
            {
                self.declarations.push(statement);
                self.scope.declare(name, source_name, ty, binding.as_ref());
            }
        }
    }
    fn block(&mut self, statements: &'body [Stmt]) {
        self.scope.enter();
        self.statements(statements);
        self.scope.0.pop();
    }
    fn statements(&mut self, statements: &'body [Stmt]) {
        for statement in statements {
            match statement {
                Stmt::VarDecl {
                    name,
                    source_name,
                    ty,
                    binding,
                    initializer,
                    ..
                } => {
                    self.declarations.push(statement);
                    self.scope.declare(name, source_name, ty, binding.as_ref());
                    if let Some(value) = initializer {
                        if let Some(binding) = binding {
                            self.push(value, ty, Destination::Binding(binding.clone()));
                        }
                        self.expression(value);
                    }
                }
                Stmt::Assign { target, value } => {
                    self.assignment(target, value);
                    self.expression(target);
                    self.expression(value);
                }
                Stmt::Expr(value) | Stmt::Throw(value) => self.expression(value),
                Stmt::Return(Some(value)) => {
                    if let Some(target) = self.return_type.clone() {
                        self.push(value, &target, Destination::Return);
                    }
                    self.expression(value);
                }
                Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => self.block(&body.statements),
                Stmt::If {
                    condition,
                    then_block,
                    else_block,
                } => {
                    self.expression(condition);
                    self.block(&then_block.statements);
                    if let Some(body) = else_block {
                        self.block(&body.statements);
                    }
                }
                Stmt::While {
                    condition, body, ..
                }
                | Stmt::DoWhile {
                    condition, body, ..
                } => {
                    self.expression(condition);
                    self.block(&body.statements);
                }
                Stmt::For {
                    init,
                    condition,
                    update,
                    body,
                    ..
                } => {
                    self.scope.enter();
                    self.statements(init);
                    if let Some(condition) = condition {
                        self.expression(condition);
                    }
                    for expr in update {
                        self.expression(expr);
                    }
                    self.block(&body.statements);
                    self.scope.0.pop();
                }
                Stmt::EnhancedFor {
                    var_type,
                    var_name,
                    source_var_name,
                    binding,
                    iterable,
                    body,
                    ..
                } => {
                    self.expression(iterable);
                    self.scope.enter();
                    self.scope
                        .declare(var_name, source_var_name, var_type, binding.as_ref());
                    self.block(&body.statements);
                    self.scope.0.pop();
                }
                Stmt::Switch { selector, cases } => {
                    self.expression(selector);
                    self.scope.enter();
                    for case in cases {
                        self.statements(&case.statements);
                    }
                    self.scope.0.pop();
                }
                Stmt::Try {
                    resources,
                    body,
                    catches,
                    finally_block,
                } if resources.is_empty() && finally_block.is_none() => {
                    self.block(&body.statements);
                    for clause in catches {
                        self.scope.enter();
                        if let Some((binding, ty)) = (self.catch)(clause) {
                            self.scope.declare(
                                &clause.name,
                                &clause.source_name,
                                &ty,
                                Some(&binding),
                            );
                        } else {
                            // Syntax-only inventories may shadow but cannot grant
                            // a catch variable's unproved effective union type.
                            self.scope.declare(
                                &clause.name,
                                &clause.source_name,
                                &JavaType::Void,
                                None,
                            );
                        }
                        self.block(&clause.body.statements);
                        self.scope.0.pop();
                    }
                }
                _ => {}
            }
        }
    }
}
fn inventory_complete<'body>(
    fragment: BodyFragment<'body>,
    field: impl Fn(&Expr) -> Option<&'body FieldDecl>,
    catch: impl Fn(&crate::java_ir::CatchClause) -> Option<(crate::binding_id::BindingId, JavaType)>,
    lambda_frame: Option<(&[crate::jvm_operation_plan::BodyParameterView], &JavaType)>,
) -> (Vec<BoundarySite<'body>>, Vec<(&'body Expr, &'body Stmt)>) {
    let mut inventory = Inventory {
        sites: vec![],
        reads: vec![],
        declarations: vec![],
        scope: Scope::default(),
        return_type: None,
        field,
        catch,
    };
    inventory.scope.enter();
    let params: &[Param] = match fragment {
        BodyFragment::Method(method) => &method.params,
        BodyFragment::ConstructorArgument { constructor, .. }
        | BodyFragment::ConstructorStatements { constructor, .. }
        | BodyFragment::ConstructorFinalRhs { constructor, .. } => &constructor.params,
        _ => &[],
    };
    for param in params {
        inventory.scope.declare(
            &param.name,
            &param.source_name,
            &param.ty,
            param.binding.as_ref(),
        );
    }
    if let Some((parameters,result))=lambda_frame {
        inventory.return_type=Some(result.clone());
        for param in parameters {inventory.scope.declare(&param.name,&param.source_name,&param.ty,param.binding.as_ref());}
    }
    match fragment {
        BodyFragment::ConstructorArgument { value, .. } => {
            // Inventory only real nested stores. The outer constructor operand
            // uses its distinct sealed invocation conversion, never a return or
            // assignment destination manufactured from its formal slot.
            inventory.expression(value);
        }
        BodyFragment::LambdaBody { lambda } => {
            if lambda_frame.is_some() {
                if let Expr::Lambda {body,..}=lambda {match body {
                    crate::java_ir::LambdaBody::Expr(value)=>{
                        if let Some(target)=inventory.return_type.clone() {inventory.push(value,&target,Destination::Return);}
                        inventory.expression(value);
                    }
                    crate::java_ir::LambdaBody::Block(block)=>inventory.block(&block.statements),
                }}
            }
        }
        BodyFragment::FieldRhs { field, value }
        | BodyFragment::ConstructorFinalRhs { field, value, .. }
        | BodyFragment::InitializerFinalRhs { field, value, .. } => {
            inventory.field_rhs(field, value)
        }
        BodyFragment::Method(method) => {
            inventory.return_type = Some(method.return_type.clone());
            if let Some(body) = &method.body {
                inventory.block(&body.statements);
            }
        }
        BodyFragment::ConstructorStatements {
            constructor,
            statements,
            ..
        } => {
            if let Some(body) = &constructor.body {
                inventory.prefix_bindings(&body.statements, statements);
            }
            inventory.block(statements);
        }
        BodyFragment::InitializerStatements {
            initializer,
            statements,
            ..
        } => {
            inventory.prefix_bindings(&initializer.body().statements, statements);
            inventory.block(statements);
        }
        BodyFragment::StaticBlock { block, .. } => inventory.block(&block.block.statements),
    }
    let reads = inventory.reads.into_iter().filter_map(|(expression, binding)| {
        let mut declarations = inventory.declarations.iter().copied().filter(|statement|
            matches!(statement, Stmt::VarDecl {binding:Some(actual),..} if *actual==binding));
        let declaration = declarations.next()?;
        declarations.next().is_none().then_some((expression, declaration))
    }).collect();
    (inventory.sites, reads)
}
fn inventory_with_fields<'body>(
    fragment: BodyFragment<'body>,
    field: impl Fn(&Expr) -> Option<&'body FieldDecl>,
    catch: impl Fn(&crate::java_ir::CatchClause) -> Option<(crate::binding_id::BindingId, JavaType)>,
    lambda_frame: Option<(&[crate::jvm_operation_plan::BodyParameterView], &JavaType)>,
) -> Vec<BoundarySite<'body>> {
    inventory_complete(fragment,field,catch,lambda_frame).0
}
/// Syntax-only exact lexical use/declaration joins. The consumer must separately
/// prove original type and canonical body provenance; names alone grant nothing.
pub(crate) fn local_reads(fragment: BodyFragment<'_>) -> Vec<(&Expr, &Stmt)> {
    inventory_complete(fragment, |_|None, |_|None, None).1
}
#[cfg(test)]
fn inventory(fragment: BodyFragment<'_>) -> Vec<BoundarySite<'_>> {
    inventory_with_fields(fragment, |_| None, |_| None, None)
}

/// Unforgeable outside this module: construction needs the planner's opaque
/// successful-original/current-prepared-body certificate, not a caller bool.
pub(crate) struct AssignmentBoundaries<'plan, 'body> {
    certificate: CertifiedCurrentBody<'plan, 'body>,
    sites: Vec<BoundarySite<'body>>,
}
impl<'plan, 'body> AssignmentBoundaries<'plan, 'body> {
    pub(crate) fn conditional_arm<'witness>(
        &'witness self,
        conditional: &'witness Expr,
        arm: &'witness Expr,
    ) -> Option<ReferenceConditionalArm<'witness, 'plan, 'body>> {
        let target = self
            .certificate
            .reference_conditional_arm_target(conditional, arm)?;
        Some(ReferenceConditionalArm {
            boundaries: self,
            conditional,
            arm,
            target,
        })
    }
    pub(crate) fn for_body(
        certificate: CertifiedCurrentBody<'plan, 'body>,
    ) -> Result<Self, Frontier> {
        if !certificate.matches_current() {
            return Err(Frontier::new(
                "jvm_assignment_origin",
                "certified current body changed",
            ));
        }
        let sites = inventory_with_fields(
            certificate.fragment(),
            |target| certificate.source_field_target(target),
            |clause| certificate.catch_parameter(clause),
            certificate.lambda_frame(),
        );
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
        // Recompute lexical binding/field membership from the immutable current
        // fragment, rather than minting a destination from this consumer query.
        let current = inventory_with_fields(
            self.certificate.fragment(),
            |target| self.certificate.source_field_target(target),
            |clause| self.certificate.catch_parameter(clause),
            self.certificate.lambda_frame(),
        );
        let mut rows = self
            .sites
            .iter()
            .filter(|site| site.matches(expression, target));
        let site = rows.next()?;
        if rows.next().is_some() {
            return None;
        }
        if !current
            .iter()
            .any(|row| row.matches(expression, target) && row.destination == site.destination)
        {
            return None;
        }
        Some(ReferenceAssignment {
            boundaries: self,
            site,
        })
    }
}

/// Separate from an assignment destination: this witness belongs to one exact
/// lazy arm and the attributed result of its own conditional expression.
pub(crate) struct ReferenceConditionalArm<'witness, 'plan, 'body> {
    boundaries: &'witness AssignmentBoundaries<'plan, 'body>,
    conditional: &'witness Expr,
    arm: &'witness Expr,
    target: JavaType,
}
impl ReferenceConditionalArm<'_, '_, '_> {
    pub(crate) fn transport(
        &self,
        arm: &Expr,
        actual: &RustSlotShape,
        target: &RustSlotShape,
        value: crate::rust_ir::RustExpr,
    ) -> Result<crate::rust_ir::RustExpr, Frontier> {
        let current = self
            .boundaries
            .certificate
            .reference_conditional_arm_target(self.conditional, arm);
        let null = matches!(arm, Expr::Literal(Literal::Null));
        if !std::ptr::eq(self.arm, arm)
            || current.as_ref() != Some(&self.target)
            || !same_target(&self.target, &target.java_ty)
            || !same_target(&self.target, target.nominal_java_type())
            || !canonical_header(actual)
            || !canonical_header(target)
            || !java_reference(&target.java_ty)
            || if null {
                !matches!(&actual.java_ty, JavaType::Unknown(name) if name == "null")
                    || !matches!(actual.nominal_java_type(), JavaType::Unknown(name) if name == "null")
            } else {
                !java_reference(&actual.java_ty) || !java_reference(actual.nominal_java_type())
            }
        {
            return Err(Frontier::new(
                "jvm_conditional_boundary",
                "conditional arm/attributed result witness does not match exact current headers",
            ));
        }
        if value.recorded_slot_shape() != Some(actual)
            || !crate::coercion::expr_is_result_propagated(&value)
        {
            return Err(Frontier::new(
                "jvm_conditional_completion",
                "conditional arm producer must complete its own JVM operation before transport",
            ));
        }
        Ok(crate::rust_ir::RustExpr::shaped_as(
            crate::rust_ir::RustExprShape::ResultPropagated,
            Some(target.clone()),
            value,
        ))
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
