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
use std::collections::BTreeSet;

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
        Expr::Var(name) if !bindings.contains(name) => name,
        Expr::FieldAccess(receiver, name) if matches!(receiver.as_ref(), Expr::This) => name,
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

fn check_syntax(statements: &[Stmt]) -> Result<(), Error> {
    let mut unsupported = false;
    crate::semantic_analysis::walk_stmts(statements, &mut |stmt| {
        unsupported |= matches!(stmt, Stmt::Unsupported(_) | Stmt::LocalType(_));
        for root in expression_roots(stmt) {
            crate::semantic_analysis::walk_expr_outside_lambdas(root, &mut |expr| {
                // An expression-level write can hide a final store inside an
                // ordinary statement or another final RHS. Until represented
                // as explicit ordered actions, reject every such write.
                unsupported |= matches!(expr, Expr::Raw(_) | Expr::Unsupported { .. })
                    || matches!(expr, Expr::Binary { op, .. } if op.is_assignment())
                    || matches!(
                        expr,
                        Expr::Unary {
                            op: crate::java_ir::UnaryOp::PreInc
                                | crate::java_ir::UnaryOp::PreDec
                                | crate::java_ir::UnaryOp::PostInc
                                | crate::java_ir::UnaryOp::PostDec,
                            ..
                        }
                    );
            });
        }
    });
    if unsupported {
        Err(Error::UnsupportedSyntax)
    } else {
        Ok(())
    }
}

fn split<'a>(
    owner: &'a TypeDecl,
    statements: &'a [Stmt],
    phase: Phase,
    mut bindings: BTreeSet<String>,
    actions: &mut Vec<Action<'a>>,
) -> Result<(), Error> {
    check_syntax(statements)?;
    let initial_bindings = bindings.clone();
    let action_start = actions.len();
    let mut parameter_written = false;
    crate::semantic_analysis::walk_stmts(statements, &mut |statement| {
        parameter_written |= matches!(statement, Stmt::Assign { target: Expr::Var(name), .. }
            if initial_bindings.contains(name));
    });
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
    if parameter_written
        && actions[action_start..]
            .iter()
            .any(|action| matches!(action, Action::FinalStore { .. }))
    {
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
                check_syntax(&[Stmt::Expr(value.clone())])?;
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
