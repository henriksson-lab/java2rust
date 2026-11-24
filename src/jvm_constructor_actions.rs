//! Ordered constructor segments for a declaring JVM `<init>` scaffold.
//!
//! This is a borrowed syntax inventory, not executable/access authority. A
//! consumer must additionally join the original selected constructor edge,
//! certify its class definition and lower every callback body. In particular,
//! final stores below must run immediately in the declaring JVM constructor;
//! they cannot be replayed through the ordinary runtime field setter.

use crate::{
    constructor_plan::{self, ConstructorChainEntry, InstanceInitializationSite},
    java_ir::{ConstructorDecl, Expr, FieldDecl, Member, Modifier, Stmt, TypeDecl},
    original_java_authority::OriginalDeclarationId,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Initializers,
    Body,
}

#[derive(Debug)]
pub(crate) enum Action<'a> {
    /// RHS evaluation and the corresponding store occupy one original site.
    /// The consumer performs a final store with declaring-constructor bytecode.
    FieldInitializer {
        field: &'a FieldDecl,
        value: &'a Expr,
    },
    /// Consecutive original statements. No final store is hidden inside them.
    Statements {
        phase: Phase,
        statements: &'a [Stmt],
    },
    /// Evaluate once, then immediately putfield before the next action.
    FinalStore {
        phase: Phase,
        field: &'a FieldDecl,
        value: &'a Expr,
    },
}

#[derive(Debug)]
pub(crate) struct Plan<'a> {
    owner: &'a TypeDecl,
    declaration: &'a ConstructorDecl,
    original: OriginalDeclarationId,
    chain: ConstructorChainEntry<'a>,
    actions: Vec<Action<'a>>,
}

impl<'a> Plan<'a> {
    pub(crate) fn owner(&self) -> &'a TypeDecl {
        self.owner
    }
    pub(crate) fn declaration(&self) -> &'a ConstructorDecl {
        self.declaration
    }
    pub(crate) fn original(&self) -> &OriginalDeclarationId {
        &self.original
    }
    pub(crate) fn chain(&self) -> ConstructorChainEntry<'a> {
        self.chain
    }
    pub(crate) fn actions(&self) -> &[Action<'a>] {
        &self.actions
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    Phases(constructor_plan::ConstructorPhasesError),
    MissingOriginalOwner,
    MissingOriginalConstructor,
    MissingOriginalField(String),
    AmbiguousField(String),
    NestedFinalStore(String),
    LocalAcrossFinalStore,
    ParameterAcrossFinalStore,
    MissingOriginalInitializer,
    UnsupportedSyntax,
}

fn own_field<'a>(owner: &'a TypeDecl, name: &str) -> Result<Option<&'a FieldDecl>, Error> {
    let mut fields = owner.members.iter().filter_map(|member| match member {
        Member::Field(field)
            if !field.modifiers.contains(&Modifier::Static)
                && (field.name == name
                    || field
                        .original_type_use
                        .as_ref()
                        .is_some_and(|origin| origin.declaration().original_name() == name)) =>
        {
            Some(field)
        }
        _ => None,
    });
    let Some(field) = fields.next() else {
        return Ok(None);
    };
    if fields.next().is_some() {
        return Err(Error::AmbiguousField(name.into()));
    }
    let owner_origin = owner
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .ok_or(Error::MissingOriginalOwner)?;
    let original = field
        .original_type_use
        .as_ref()
        .map(|use_id| use_id.declaration())
        .ok_or_else(|| Error::MissingOriginalField(name.into()))?;
    if !original.is_direct_field_of(owner_origin)
        || !original.matches_declaration_span(field.span)
        || crate::parser::expression_identifier_name(original.original_name()) != field.name
    {
        return Err(Error::MissingOriginalField(name.into()));
    }
    Ok(Some(field))
}

fn final_target<'a>(
    owner: &'a TypeDecl,
    target: &Expr,
    bindings: &BTreeSet<String>,
) -> Result<Option<&'a FieldDecl>, Error> {
    let name = match target {
        Expr::Var(name, _) if !bindings.contains(name) => name,
        Expr::FieldAccess(receiver, name, _) if matches!(receiver.as_ref(), Expr::This) => name,
        _ => return Ok(None),
    };
    Ok(own_field(owner, name)?.filter(|field| field.modifiers.contains(&Modifier::Final)))
}

/// Executed expression roots only; nested callable bodies belong to their own
/// lowering plan. Statement recursion is supplied by walk_stmts below.
fn expression_roots(stmt: &Stmt) -> Vec<&Expr> {
    match stmt {
        Stmt::VarDecl { initializer, .. } => initializer.iter().collect(),
        Stmt::Assign { target, value } => vec![target, value],
        Stmt::Expr(expr) | Stmt::Throw(expr) => vec![expr],
        Stmt::Return(value) => value.iter().collect(),
        Stmt::If { condition, .. }
        | Stmt::While { condition, .. }
        | Stmt::DoWhile { condition, .. } => vec![condition],
        Stmt::For {
            condition, update, ..
        } => condition.iter().chain(update.iter()).collect(),
        Stmt::EnhancedFor { iterable, .. } => vec![iterable],
        Stmt::Switch { selector, .. } => vec![selector],
        Stmt::ConstructorInvocation { args, .. } => args.iter().collect(),
        _ => vec![],
    }
}

fn update_target_is_mutable(
    owner: &TypeDecl,
    target: &Expr,
    bindings: &BTreeMap<String, bool>,
) -> Result<bool, Error> {
    match target {
        Expr::Var(name, _) => {
            if let Some(mutable) = bindings.get(name) {
                Ok(*mutable)
            } else {
                Ok(own_field(owner, name)?
                    .is_some_and(|field| !field.modifiers.contains(&Modifier::Final)))
            }
        }
        Expr::FieldAccess(receiver, name, _) if matches!(receiver.as_ref(), Expr::This) => {
            Ok(own_field(owner, name)?
                .is_some_and(|field| !field.modifiers.contains(&Modifier::Final)))
        }
        // Updating array contents does not assign the (possibly final) array
        // reference. The executed child walk separately rejects hidden writes.
        Expr::ArrayAccess(..) => Ok(true),
        _ => Ok(false),
    }
}
fn check_expression_syntax(
    owner: &TypeDecl,
    root: &Expr,
    bindings: &BTreeMap<String, bool>,
    parameters: &BTreeSet<String>,
) -> Result<bool, Error> {
    let mut error = None;
    let mut parameter_written = false;
    crate::semantic_analysis::walk_expr_outside_lambdas(root, &mut |expr| {
        if error.is_some() {
            return;
        }
        if matches!(expr, Expr::Raw(_) | Expr::Unsupported { .. })
            || matches!(expr,Expr::Binary{op,..}if op.is_assignment())
        {
            error = Some(Error::UnsupportedSyntax);
            return;
        }
        if let Expr::Unary {
            op:
                crate::java_ir::UnaryOp::PreInc
                | crate::java_ir::UnaryOp::PreDec
                | crate::java_ir::UnaryOp::PostInc
                | crate::java_ir::UnaryOp::PostDec,
            expr: target,
        } = expr
        {
            match update_target_is_mutable(owner, target, bindings) {
                Ok(true) => {}
                Ok(false) => {
                    error = Some(Error::UnsupportedSyntax);
                    return;
                }
                Err(reason) => {
                    error = Some(reason);
                    return;
                }
            }
            parameter_written |=
                matches!(target.as_ref(),Expr::Var(name, _)if parameters.contains(name));
        }
    });
    if let Some(error) = error {
        Err(error)
    } else {
        Ok(parameter_written)
    }
}
fn check_scoped_syntax(
    owner: &TypeDecl,
    statements: &[Stmt],
    bindings: &mut BTreeMap<String, bool>,
    parameters: &BTreeSet<String>,
) -> Result<bool, Error> {
    let mut parameter_written = false;
    for statement in statements {
        if matches!(statement, Stmt::Unsupported(_) | Stmt::LocalType(_)) {
            return Err(Error::UnsupportedSyntax);
        }
        // A for-loop's condition/update are scoped after its initializer.
        if !matches!(statement, Stmt::For { .. }) {
            for root in expression_roots(statement) {
                parameter_written |= check_expression_syntax(owner, root, bindings, parameters)?;
            }
        }
        parameter_written |=
            matches!(statement,Stmt::Assign{target:Expr::Var(name, _),..}if parameters.contains(name));
        match statement {
            Stmt::VarDecl {
                name,
                source_name,
                is_final,
                ..
            } => {
                bindings.insert(name.clone(), !*is_final);
                bindings.insert(source_name.clone(), !*is_final);
            }
            Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
                parameter_written |= check_scoped_syntax(
                    owner,
                    &block.statements,
                    &mut bindings.clone(),
                    parameters,
                )?
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                parameter_written |= check_scoped_syntax(
                    owner,
                    &then_block.statements,
                    &mut bindings.clone(),
                    parameters,
                )?;
                if let Some(block) = else_block {
                    parameter_written |= check_scoped_syntax(
                        owner,
                        &block.statements,
                        &mut bindings.clone(),
                        parameters,
                    )?;
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } => {
                parameter_written |=
                    check_scoped_syntax(owner, &body.statements, &mut bindings.clone(), parameters)?
            }
            Stmt::For {
                init,
                condition,
                update,
                body,
                ..
            } => {
                let mut scope = bindings.clone();
                parameter_written |= check_scoped_syntax(owner, init, &mut scope, parameters)?;
                // for-condition/update use the initializer's lexical bindings.
                for expr in condition.iter().chain(update.iter()) {
                    parameter_written |= check_expression_syntax(owner, expr, &scope, parameters)?;
                }
                parameter_written |=
                    check_scoped_syntax(owner, &body.statements, &mut scope, parameters)?;
            }
            Stmt::EnhancedFor {
                var_name,
                source_var_name,
                body,
                ..
            } => {
                let mut scope = bindings.clone();
                scope.insert(var_name.clone(), true);
                scope.insert(source_var_name.clone(), true);
                parameter_written |=
                    check_scoped_syntax(owner, &body.statements, &mut scope, parameters)?;
            }
            Stmt::Switch { cases, .. } => {
                let mut scope = bindings.clone();
                for case in cases {
                    for label in &case.labels {
                        if let crate::java_ir::SwitchLabel::Expr(expr) = label {
                            parameter_written |=
                                check_expression_syntax(owner, expr, &scope, parameters)?;
                        }
                    }
                    parameter_written |=
                        check_scoped_syntax(owner, &case.statements, &mut scope, parameters)?;
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                let mut scope = bindings.clone();
                parameter_written |= check_scoped_syntax(owner, resources, &mut scope, parameters)?;
                parameter_written |=
                    check_scoped_syntax(owner, &body.statements, &mut scope, parameters)?;
                for catch in catches {
                    let mut caught = bindings.clone();
                    caught.insert(catch.name.clone(), true);
                    caught.insert(catch.source_name.clone(), true);
                    parameter_written |= check_scoped_syntax(
                        owner,
                        &catch.body.statements,
                        &mut caught,
                        parameters,
                    )?;
                }
                if let Some(block) = finally_block {
                    parameter_written |= check_scoped_syntax(
                        owner,
                        &block.statements,
                        &mut bindings.clone(),
                        parameters,
                    )?;
                }
            }
            _ => {}
        }
    }
    Ok(parameter_written)
}
fn check_syntax(
    owner: &TypeDecl,
    statements: &[Stmt],
    initial_bindings: &BTreeSet<String>,
) -> Result<bool, Error> {
    let mut bindings = initial_bindings
        .iter()
        .cloned()
        .map(|name| (name, true))
        .collect();
    check_scoped_syntax(owner, statements, &mut bindings, initial_bindings)
}

fn split<'a>(
    owner: &'a TypeDecl,
    statements: &'a [Stmt],
    phase: Phase,
    mut bindings: BTreeSet<String>,
    actions: &mut Vec<Action<'a>>,
) -> Result<(), Error> {
    // Each callback receives the constructor's original Java parameters.
    // Parameter writes can stay local to the final statements callback, but
    // cannot cross a later final-store callback without a shared frame.
    check_syntax(owner, statements, &bindings)?;
    let initial_bindings = bindings.clone();
    let mut final_store_prefix_end = None;
    let mut start = 0;
    let mut local_declared = false;
    for (index, statement) in statements.iter().enumerate() {
        let direct = if let Stmt::Assign { target, value } = statement {
            final_target(owner, target, &bindings)?.map(|field| (field, value))
        } else {
            None
        };
        if let Some((field, value)) = direct {
            // A split cannot silently discard locals needed by later callbacks.
            // The first supported production constructors have no such locals.
            if local_declared {
                return Err(Error::LocalAcrossFinalStore);
            }
            if start < index {
                actions.push(Action::Statements {
                    phase,
                    statements: &statements[start..index],
                });
            }
            actions.push(Action::FinalStore {
                phase,
                field,
                value,
            });
            start = index + 1;
            final_store_prefix_end = Some(index + 1);
        } else {
            // Conditional/loop/try final stores need a structured continuation
            // plan. Reject them rather than moving a store across its control flow.
            let mut error = None;
            crate::semantic_analysis::walk_stmts(std::slice::from_ref(statement), &mut |nested| {
                if let Stmt::Assign { target, .. } = nested {
                    match final_target(owner, target, &bindings) {
                        Ok(Some(field)) => {
                            error = Some(Error::NestedFinalStore(field.name.clone()))
                        }
                        Err(reason) => error = Some(reason),
                        _ => {}
                    }
                }
            });
            if let Some(error) = error {
                return Err(error);
            }
        }
        if let Stmt::VarDecl { name, .. } = statement {
            bindings.insert(name.clone());
            local_declared = true;
        }
    }
    if start < statements.len() {
        actions.push(Action::Statements {
            phase,
            statements: &statements[start..],
        });
    }
    if let Some(end) = final_store_prefix_end
        && check_syntax(owner, &statements[..end], &initial_bindings)?
    {
        // Keep writes in final RHS callbacks and all earlier segments outside
        // this tier. Only the suffix after the last final store owns one
        // uninterrupted parameter frame through constructor completion.
        return Err(Error::ParameterAcrossFinalStore);
    }
    Ok(())
}

/// Declaration-position initializer scaffolds share the same origin and split
/// checks as declared constructors, including owners with an implicit default.
pub(crate) fn initializer_actions<'a>(
    owner: &'a TypeDecl,
    initializer: &'a crate::java_ir::InstanceInitializerDecl,
) -> Result<Vec<Action<'a>>, Error> {
    if !owner.members.iter().any(|member| {
        matches!(member, Member::InstanceInitializer(candidate)
        if std::ptr::eq(candidate, initializer))
    }) {
        return Err(Error::MissingOriginalInitializer);
    }
    let owner_origin = owner
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .filter(|id| id.matches_type_declaration(owner))
        .ok_or(Error::MissingOriginalOwner)?;
    let original = initializer
        .original_initializer
        .as_ref()
        .ok_or(Error::MissingOriginalInitializer)?;
    if original.named_owner() != Some(owner_origin)
        || original.original_byte_range() != (initializer.span().start()..initializer.span().end())
        || original.original_source_arc() != owner_origin.original_source_arc()
    {
        return Err(Error::MissingOriginalInitializer);
    }
    let body = initializer
        .frame
        .body
        .as_ref()
        .ok_or(Error::UnsupportedSyntax)?;
    let mut actions = Vec::new();
    split(
        owner,
        &body.statements,
        Phase::Initializers,
        BTreeSet::new(),
        &mut actions,
    )?;
    Ok(actions)
}

pub(crate) fn plan<'a>(
    owner: &'a TypeDecl,
    declaration: &'a ConstructorDecl,
) -> Result<Plan<'a>, Error> {
    let phases = constructor_plan::constructor_phases(owner, declaration).map_err(Error::Phases)?;
    let owner_origin = owner
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .filter(|id| id.matches_type_declaration(owner))
        .ok_or(Error::MissingOriginalOwner)?;
    let original = declaration
        .original_type_context
        .as_ref()
        .and_then(|index| index.named_declaration_at(declaration.span, "constructor_declaration"))
        .filter(|id| id.is_direct_constructor_of(owner_origin))
        .ok_or(Error::MissingOriginalConstructor)?
        .clone();
    let mut actions = Vec::new();
    for initializer in phases.initializers {
        match initializer {
            InstanceInitializationSite::Field { field, value, .. } => {
                let selected = own_field(owner, &field.name)?
                    .ok_or_else(|| Error::MissingOriginalField(field.name.clone()))?;
                if !std::ptr::eq(selected, field) {
                    return Err(Error::AmbiguousField(field.name.clone()));
                }
                check_expression_syntax(owner, value, &BTreeMap::new(), &BTreeSet::new())?;
                actions.push(Action::FieldInitializer { field, value });
            }
            InstanceInitializationSite::Block { initializer, .. } => {
                actions.extend(initializer_actions(owner, initializer)?);
            }
        }
    }
    let bindings = declaration
        .params
        .iter()
        .flat_map(|parameter| [parameter.name.clone(), parameter.source_name.clone()])
        .collect();
    split(owner, phases.body, Phase::Body, bindings, &mut actions)?;
    Ok(Plan {
        owner,
        declaration,
        original,
        chain: phases.chain,
        actions,
    })
}

#[cfg(test)]
#[path = "jvm_constructor_action_tests.rs"]
mod tests;
