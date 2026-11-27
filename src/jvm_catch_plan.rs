//! Catch selection and scoped completion for exact prepared JVM bodies.
use super::*;
use crate::binding_id::{BindingId, BindingKind};
use crate::original_java_authority::ReferenceTypeTarget;

#[derive(Debug)]
pub(crate) struct CatchPlan<'a> {
    statement: &'a Stmt,
    snapshot: Stmt,
    handlers: Vec<CatchHandlerPlan<'a>>,
}
#[derive(Debug)]
pub(crate) struct CatchHandlerPlan<'a> {
    clause: &'a CatchClause,
    binding: BindingId,
    logical_type: JavaType,
    alternatives: Vec<ClassKey>,
}
impl<'a> CatchPlan<'a> {
    pub(crate) fn matches_current(&self) -> bool {
        self.statement == &self.snapshot
    }
    pub(crate) fn is_statement(&self, statement: &Stmt) -> bool {
        std::ptr::eq(statement, self.statement) && self.matches_current()
    }
    pub(crate) fn handlers(&self) -> &[CatchHandlerPlan<'a>] {
        &self.handlers
    }
}
impl<'a> CatchHandlerPlan<'a> {
    pub(crate) fn clause(&self) -> &'a CatchClause {
        self.clause
    }
    pub(crate) fn binding(&self) -> &BindingId {
        &self.binding
    }
    pub(crate) fn logical_type(&self) -> &JavaType {
        &self.logical_type
    }
    pub(crate) fn alternatives(&self) -> &[ClassKey] {
        &self.alternatives
    }
    pub(crate) fn owns_name_at(&self, expression: &Expr, name: &str) -> bool {
        if name != self.clause.name && name != self.clause.source_name {
            return false;
        }
        let mut roots = Vec::new();
        statement_roots(&self.clause.body.statements, &mut roots);
        roots.iter().any(|root| {
            let mut expressions = Vec::new();
            collect_expression(root, &mut expressions);
            expressions
                .iter()
                .any(|current| std::ptr::eq(*current, expression))
        })
    }
}
fn fail(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_catch_completion", detail)
}
fn class(census: &MetadataCensus, target: &ReferenceTypeTarget) -> Result<ClassKey, Frontier> {
    if target.array_depth() != 0
        || target.descriptor() != format!("L{};", target.component_binary().replace('.', "/"))
    {
        return Err(fail("catch selector must be an exact nonarray class"));
    }
    if let Some(original) = target.source_declaration() {
        if target.origin() != "SOURCE" || !target.component_module().is_empty() {
            return Err(fail("catch Source target has inconsistent origin/module"));
        }
        let source = census
            .source(original)
            .ok_or_else(|| fail("catch Source class absent from expected definitions"))?;
        if source.key.descriptor() != target.descriptor() {
            return Err(fail("catch Source identity/descriptor mismatch"));
        }
        Ok(source.key.clone())
    } else if target.origin() == "CLASS" && !target.component_module().is_empty() {
        Ok(ClassKey::platform(
            target.component_binary(),
            target.component_module(),
        ))
    } else {
        Err(fail(
            "catch selector has no authenticated Source or module class identity",
        ))
    }
}
/// A Rust closure cannot break/continue into a lexical loop outside it. Local
/// loop/switch completions stay in that closure; cross-boundary ones are refused.
fn local_completions(
    statements: &[Stmt],
    targets: &mut Vec<(Option<String>, bool)>,
) -> Result<(), Frontier> {
    for statement in statements {
        match statement {
            Stmt::Break(label) | Stmt::Continue(label) => {
                let is_continue = matches!(statement, Stmt::Continue(_));
                let found = targets.iter().rev().any(|(candidate, is_loop)| {
                    (!is_continue || *is_loop)
                        && match label {
                            Some(label) => candidate.as_ref() == Some(label),
                            None => *is_loop || !is_continue && candidate.is_none(),
                        }
                });
                if !found {
                    return Err(fail(
                        "break/continue crosses a protected completion boundary",
                    ));
                }
            }
            Stmt::While { body, label, .. }
            | Stmt::DoWhile { body, label, .. }
            | Stmt::For { body, label, .. }
            | Stmt::EnhancedFor { body, label, .. } => {
                targets.push((label.clone(), true));
                local_completions(&body.statements, targets)?;
                targets.pop();
            }
            Stmt::Switch { cases, .. } => {
                targets.push((None, false));
                for case in cases {
                    local_completions(&case.statements, targets)?;
                }
                targets.pop();
            }
            Stmt::LabeledBlock { label, body } => {
                targets.push((Some(label.clone()), false));
                local_completions(&body.statements, targets)?;
                targets.pop();
            }
            Stmt::Block(body) => local_completions(&body.statements, targets)?,
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                local_completions(&then_block.statements, targets)?;
                if let Some(body) = else_block {
                    local_completions(&body.statements, targets)?;
                }
            }
            Stmt::Try { body, catches, .. } => {
                local_completions(&body.statements, &mut Vec::new())?;
                for catch in catches {
                    local_completions(&catch.body.statements, &mut Vec::new())?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
pub(super) fn collect<'a>(fragment: BodyFragment<'a>) -> Vec<&'a Stmt> {
    fn walk<'a>(statements: &'a [Stmt], out: &mut Vec<&'a Stmt>) {
        for statement in statements {
            match statement {
                Stmt::Try {
                    body,
                    catches,
                    resources,
                    finally_block,
                } => {
                    out.push(statement);
                    walk(resources, out);
                    walk(&body.statements, out);
                    for catch in catches {
                        walk(&catch.body.statements, out);
                    }
                    if let Some(body) = finally_block {
                        walk(&body.statements, out);
                    }
                }
                Stmt::Block(body)
                | Stmt::LabeledBlock { body, .. }
                | Stmt::While { body, .. }
                | Stmt::DoWhile { body, .. }
                | Stmt::EnhancedFor { body, .. } => walk(&body.statements, out),
                Stmt::For { init, body, .. } => {
                    walk(init, out);
                    walk(&body.statements, out);
                }
                Stmt::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    walk(&then_block.statements, out);
                    if let Some(body) = else_block {
                        walk(&body.statements, out);
                    }
                }
                Stmt::Switch { cases, .. } => {
                    for case in cases {
                        walk(&case.statements, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    match fragment {
        BodyFragment::Method(method) => {
            if let Some(body) = &method.body {
                walk(&body.statements, &mut out);
            }
        }
        BodyFragment::ConstructorStatements { statements, .. }
        | BodyFragment::InitializerStatements { statements, .. } => walk(statements, &mut out),
        BodyFragment::StaticBlock { block, .. } => walk(&block.block.statements, &mut out),
        _ => {}
    }
    out
}
pub(super) fn plan<'a>(
    input: &BodyInput<'a>,
    statement: &'a Stmt,
) -> Result<CatchPlan<'a>, Frontier> {
    if input.provenance.is_none() {
        return Err(fail(
            "catch completion requires canonical current-body provenance",
        ));
    }
    let Stmt::Try {
        resources,
        body,
        catches,
        finally_block,
    } = statement
    else {
        return Err(fail("expected exact Try statement"));
    };
    if !resources.is_empty() || finally_block.is_some() || catches.is_empty() {
        return Err(fail(
            "resources/finally require their complete pending-completion protocol",
        ));
    }
    local_completions(&body.statements, &mut Vec::new())?;
    let mut handlers = Vec::new();
    for clause in catches {
        local_completions(&clause.body.statements, &mut Vec::new())?;
        let site = clause
            .origin
            .original_site()
            .ok_or_else(|| fail("synthetic catch has no original selector site"))?;
        let selected = if let Some(queries) = input.queries {
            queries.catch_selection(input.unit, input.context, site)?
        } else {
            input
                .environment
                .catch_selection(input.unit, input.context, site)?
        }
        .ok_or_else(|| fail("missing genuine catch selection"))?;
        let binding = clause
            .binding
            .as_ref()
            .ok_or_else(|| fail("catch parameter has no canonical storage binding"))?;
        if selected.original_site() != site
            || selected.context() != input.context
            || crate::parser::expression_identifier_name(selected.parameter_name())
                != clause.source_name
            || selected.declaration_kind() != "EXCEPTION_PARAMETER"
            || binding.kind() != BindingKind::CatchParam
            || clause.types.len() != selected.alternatives().len()
            || selected.alternatives().is_empty()
        {
            return Err(fail(
                "catch selection differs from current original context/parameter/alternatives",
            ));
        }
        let logical_type = field_ops::graph_type(selected.parameter_type(), input.census)?;
        if !matches!(logical_type, JavaType::Named { .. }) {
            return Err(fail(
                "catch parameter does not have a genuine reference storage type",
            ));
        }
        let alternatives = selected
            .alternatives()
            .iter()
            .map(|target| class(input.census, target))
            .collect::<Result<Vec<_>, _>>()?;
        handlers.push(CatchHandlerPlan {
            clause,
            binding: binding.clone(),
            logical_type,
            alternatives,
        });
    }
    Ok(CatchPlan {
        statement,
        snapshot: statement.clone(),
        handlers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn method_statements(source: &str) -> Vec<Stmt> {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method.body.as_ref().unwrap().statements.clone()),
                _ => None,
            })
            .unwrap()
    }
    #[test]
    fn protected_completion_keeps_local_loop_exits_and_refuses_outer_exits() {
        let local = method_statements("class P { void run(){ while(true){ break; } } }");
        assert!(local_completions(&local, &mut Vec::new()).is_ok());
        let outer = method_statements("class P { void run(){ break; } }");
        assert_eq!(
            local_completions(&outer, &mut Vec::new())
                .unwrap_err()
                .code(),
            "jvm_catch_completion"
        );
        let nested = method_statements(
            "class P { void run(){ while(true){ try { continue; } catch(Exception e) {} } } }",
        );
        assert!(local_completions(&nested, &mut Vec::new()).is_err());
    }
    #[test]
    fn double_method_transport_does_not_grant_fields_or_callback_abi() {
        let kind = classfile::field_descriptor("D").unwrap();
        assert!(kind.method_supported());
        assert!(!kind.supported());
        assert_eq!(
            abi_codec(&JavaType::Primitive(PrimitiveType::Double), false)
                .unwrap_err()
                .code(),
            "jvm_callback_codec"
        );
        assert_eq!(
            abi_codec(&JavaType::Primitive(PrimitiveType::Double), true)
                .unwrap_err()
                .code(),
            "jvm_callback_codec"
        );
    }
    #[test]
    fn special_receiver_rewrite_requires_exact_child_and_selected_special_role() {
        let statements = method_statements("class P { Object copy(){ return super.clone(); } }");
        let Stmt::Return(Some(expression)) = &statements[0] else {
            panic!("call");
        };
        let Expr::Call {
            receiver: Some(receiver),
            ..
        } = expression
        else {
            panic!("receiver");
        };
        let foreign = Expr::Super;
        let same_shaped = receiver.as_ref().clone();
        let unsupported = || Route::Unsupported(Frontier::new("fixture", "unproved receiver"));
        let mut entries = [expression, receiver.as_ref(), &foreign, &same_shaped]
            .into_iter()
            .map(|expression| ExpressionPlan {
                expression,
                snapshot: expression.clone(),
                route: unsupported(),
            })
            .collect::<Vec<_>>();
        classify_special_receivers(&mut entries);
        assert!(
            entries
                .iter()
                .all(|entry| matches!(entry.route, Route::Unsupported(_)))
        );
        let selected = |mode, receiver_role| {
            Route::Planned(Operation::Call(CallPlan {
                member: MemberKey {
                    owner: ClassKey::platform("java.lang.Object", "java.base"),
                    name: "clone".into(),
                    descriptor: "()Ljava/lang/Object;".into(),
                    mode,
                    source_declaration: None,
                    public_interface: None,
                source_reference: None,
                },
                receiver_role,
                parameters: vec![],
                result: ValueType::Reference("Ljava/lang/Object;".into()),
                raw_result: ValueType::Reference("Ljava/lang/Object;".into()),
                reference_helpers: vec![],
                completed_string: false,
                conversions: vec![],
                expanded: None,
            }))
        };
        for (mode, role) in [
            (InvocationMode::Virtual, ReceiverRole::Super),
            (InvocationMode::Special, ReceiverRole::Expression),
        ] {
            entries[0].route = selected(mode, role);
            classify_special_receivers(&mut entries);
            assert!(matches!(entries[1].route, Route::Unsupported(_)));
        }
        entries[0].route = selected(InvocationMode::Special, ReceiverRole::Super);
        classify_special_receivers(&mut entries);
        assert!(matches!(
            entries[1].route,
            Route::Planned(Operation::SpecialReceiver)
        ));
        assert!(
            matches!(entries[2].route, Route::Unsupported(_))
                && matches!(entries[3].route, Route::Unsupported(_))
        );
        assert!(
            entries
                .iter()
                .all(|entry| entry.expression == &entry.snapshot)
        );
    }
}
