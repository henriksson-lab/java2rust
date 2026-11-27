//! Original boolean-consumer membership for a narrow checked field-unboxing tier.
//! Syntax collection alone is not authority: publication requires the opaque
//! current-body certificate and the exact field's genuine declared/use graphs.
use super::*;
use crate::original_java_authority::OriginalFieldSiteId;

#[derive(Debug, Clone)]
pub(crate) struct BooleanDemandPlan<'body> {
    expression: &'body Expr,
    original_site: OriginalFieldSiteId,
}
impl BooleanDemandPlan<'_> {
    pub(crate) fn is_expression(&self, expression: &Expr) -> bool {
        std::ptr::eq(self.expression, expression)
            && expression
                .value_origin()
                .and_then(|origin| origin.original_site())
                == Some(&self.original_site)
    }
    pub(crate) fn member(&self) -> MemberKey {
        codec_member(Codec::UnboxBoolean)
    }
}

/// No caller-selected `requires_boolean` flag can mint this inventory. All roots
/// come from the actual original certified fragment and fixed Java syntax roles.
pub(super) fn build<'body>(
    body: &BodyPlan<'body>,
) -> Result<Vec<BooleanDemandPlan<'body>>, Frontier> {
    // An incomplete body already retains its primary frontier evidence. The
    // ancillary conversion inventory must neither replace it nor mint a plan.
    if !body.frontiers().is_empty() || !matches!(&body.provenance, AlgorithmProvenance::Prepared(_))
    {
        return Ok(Vec::new());
    }
    let certificate = body.certified_current_body()?;
    if !certificate.matches_current() {
        return Err(Frontier::new(
            "jvm_boolean_demand",
            "boolean consumer body is stale",
        ));
    }
    let mut inventory = SyntaxDemands::default();
    inventory.fragment(certificate.fragment());
    let mut plans = Vec::new();
    for expression in inventory.expressions {
        if let Route::Planned(Operation::SelectedField(field)) = body.operation(expression) {
            if field.is_bootstrap_boolean() {
                plans.push(BooleanDemandPlan {
                    expression,
                    original_site: field.original_site().clone(),
                });
            }
        }
    }
    Ok(plans)
}

/// Borrowed syntax candidates, deliberately incapable of authorizing a codec.
#[derive(Default)]
struct SyntaxDemands<'body> {
    expressions: Vec<&'body Expr>,
}
impl<'body> SyntaxDemands<'body> {
    fn demand(&mut self, expression: &'body Expr) {
        match expression {
            Expr::Binary {
                op: BinaryOp::And | BinaryOp::Or,
                left,
                right,
            } => {
                self.demand(left);
                self.demand(right);
            }
            Expr::Unary {
                op: UnaryOp::Not,
                expr,
            } => self.demand(expr),
            // Comparisons demand their own primitive result, never unboxing
            // their reference operands. Conditional arms likewise stay distinct.
            _ => {
                if !self
                    .expressions
                    .iter()
                    .any(|old| std::ptr::eq(*old, expression))
                {
                    self.expressions.push(expression);
                }
            }
        }
    }
    fn expression(&mut self, expression: &'body Expr) {
        match expression {
            Expr::Binary { op, left, right } => {
                if matches!(op, BinaryOp::And | BinaryOp::Or) {
                    self.demand(left);
                    self.demand(right);
                }
                self.expression(left);
                self.expression(right);
            }
            Expr::Unary { op, expr } => {
                if *op == UnaryOp::Not {
                    self.demand(expr);
                }
                self.expression(expr);
            }
            Expr::Ternary {
                condition,
                then_expr,
                else_expr,
                ..
            } => {
                self.demand(condition);
                self.expression(condition);
                self.expression(then_expr);
                self.expression(else_expr);
            }
            Expr::Call { receiver, args, .. } => {
                if let Some(receiver) = receiver {
                    self.expression(receiver);
                }
                for argument in args {
                    self.expression(argument);
                }
            }
            Expr::New {
                qualifier, args, ..
            } => {
                if let Some(qualifier) = qualifier {
                    self.expression(qualifier);
                }
                for argument in args {
                    self.expression(argument);
                }
            }
            Expr::FieldAccess(receiver, ..)
            | Expr::Cast { expr: receiver, .. }
            | Expr::InstanceOf { expr: receiver, .. } => self.expression(receiver),
            Expr::ArrayAccess(array, index) => {
                self.expression(array);
                self.expression(index);
            }
            Expr::ArrayCreation {
                dimensions,
                initializer,
                ..
            } => {
                for dimension in dimensions {
                    self.expression(dimension);
                }
                if let Some(values) = initializer {
                    for value in values {
                        self.expression(value);
                    }
                }
            }
            Expr::ArrayInitializer(values) => {
                for value in values {
                    self.expression(value);
                }
            }
            // Deferred lambda/anonymous bodies are separate certified fragments.
            _ => {}
        }
    }
    fn statements(&mut self, statements: &'body [Stmt]) {
        for statement in statements {
            match statement {
                Stmt::If {
                    condition,
                    then_block,
                    else_block,
                } => {
                    self.demand(condition);
                    self.expression(condition);
                    self.statements(&then_block.statements);
                    if let Some(other) = else_block {
                        self.statements(&other.statements);
                    }
                }
                Stmt::While {
                    condition, body, ..
                }
                | Stmt::DoWhile {
                    condition, body, ..
                } => {
                    self.demand(condition);
                    self.expression(condition);
                    self.statements(&body.statements);
                }
                Stmt::For {
                    init,
                    condition,
                    update,
                    body,
                    ..
                } => {
                    self.statements(init);
                    if let Some(condition) = condition {
                        self.demand(condition);
                        self.expression(condition);
                    }
                    for expression in update {
                        self.expression(expression);
                    }
                    self.statements(&body.statements);
                }
                Stmt::EnhancedFor { iterable, body, .. } => {
                    self.expression(iterable);
                    self.statements(&body.statements);
                }
                Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => {
                    self.statements(&body.statements)
                }
                Stmt::Switch { selector, cases } => {
                    self.expression(selector);
                    for case in cases {
                        self.statements(&case.statements);
                    }
                }
                Stmt::Try {
                    resources,
                    body,
                    catches,
                    finally_block,
                } => {
                    // Unsupported resources/finally cannot issue a current-body
                    // certificate, but inventory still traverses their real scopes.
                    self.statements(resources);
                    self.statements(&body.statements);
                    for clause in catches {
                        self.statements(&clause.body.statements);
                    }
                    if let Some(finally) = finally_block {
                        self.statements(&finally.statements);
                    }
                }
                Stmt::VarDecl {
                    initializer: Some(value),
                    ..
                }
                | Stmt::Return(Some(value))
                | Stmt::Expr(value)
                | Stmt::Throw(value) => self.expression(value),
                Stmt::Assign { target, value } => {
                    self.expression(target);
                    self.expression(value);
                }
                _ => {}
            }
        }
    }
    fn fragment(&mut self, fragment: BodyFragment<'body>) {
        match fragment {
            BodyFragment::Method(method) => {
                if let Some(body) = &method.body {
                    self.statements(&body.statements);
                }
            }
            BodyFragment::ConstructorStatements { statements, .. }
            | BodyFragment::InitializerStatements { statements, .. } => self.statements(statements),
            BodyFragment::StaticBlock { block, .. } => self.statements(&block.block.statements),
            BodyFragment::FieldRhs { value, .. }
            | BodyFragment::ConstructorFinalRhs { value, .. }
            | BodyFragment::InitializerFinalRhs { value, .. }
            | BodyFragment::ConstructorArgument { value, .. } => self.expression(value),
            BodyFragment::LambdaBody { lambda } => {
                if let Expr::Lambda {
                    body: crate::java_ir::LambdaBody::Expr(expression),
                    ..
                } = lambda
                {
                    self.expression(expression);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn variable(name: &str) -> Expr {
        Expr::Var(name.into(), Default::default())
    }
    #[test]
    fn null_comparison_and_second_read_remain_distinct_consumers() {
        let condition = Expr::Binary {
            op: BinaryOp::And,
            left: Box::new(Expr::Binary {
                op: BinaryOp::Ne,
                left: Box::new(variable("flag")),
                right: Box::new(Expr::Literal(Literal::Null)),
            }),
            right: Box::new(variable("flag")),
        };
        let mut inventory = SyntaxDemands::default();
        inventory.demand(&condition);
        inventory.expression(&condition);
        let Expr::Binary { left, right, .. } = &condition else {
            unreachable!()
        };
        let Expr::Binary {
            left: comparison_read,
            ..
        } = left.as_ref()
        else {
            unreachable!()
        };
        assert!(
            inventory
                .expressions
                .iter()
                .any(|value| std::ptr::eq(*value, right.as_ref()))
        );
        assert!(
            !inventory
                .expressions
                .iter()
                .any(|value| std::ptr::eq(*value, comparison_read.as_ref()))
        );
        let copied = right.as_ref().clone();
        assert!(
            !inventory
                .expressions
                .iter()
                .any(|value| std::ptr::eq(*value, &copied))
        );
    }
    #[test]
    fn conditional_condition_and_negation_do_not_demand_reference_arms() {
        let expression = Expr::Ternary {
            origin: Default::default(),
            condition: Box::new(Expr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(variable("flag")),
            }),
            then_expr: Box::new(variable("left")),
            else_expr: Box::new(variable("right")),
        };
        let mut inventory = SyntaxDemands::default();
        inventory.expression(&expression);
        let Expr::Ternary {
            condition,
            then_expr,
            else_expr,
            ..
        } = &expression
        else {
            unreachable!()
        };
        let Expr::Unary { expr, .. } = condition.as_ref() else {
            unreachable!()
        };
        assert_eq!(inventory.expressions.len(), 1);
        assert!(std::ptr::eq(inventory.expressions[0], expr.as_ref()));
        assert!(!inventory.expressions.iter().any(|value| std::ptr::eq(
            *value,
            then_expr.as_ref()
        ) || std::ptr::eq(
            *value,
            else_expr.as_ref()
        )));
    }
}
