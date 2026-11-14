//! Callable-local control identity for completion transport across Java regions.
//!
//! The plan borrows one immutable body. Statement/block addresses are keys only
//! within that exact tree; clones and separately parsed bodies are not admitted.
//! Expressions contain no same-callable statement blocks in this IR: lambda and
//! anonymous/local-type bodies belong to other callables and are never entered.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;

use crate::java_ir::{Block, Stmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ControlTargetId {
    index: u32,
    body_address: usize,
}

impl ControlTargetId {
    /// The numeric discriminator is local to this callable's completion enum.
    pub(crate) fn get(self) -> u32 {
        self.index
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlTargetKind {
    Loop,
    Switch,
    LabeledBlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlTransfer {
    Return,
    Break(ControlTargetId),
    Continue(ControlTargetId),
}

#[derive(Debug)]
pub(crate) struct ControlTarget<'body> {
    id: ControlTargetId,
    kind: ControlTargetKind,
    statement: &'body Stmt,
    position: usize,
    rust_label: String,
    java_label: Option<&'body str>,
}

impl<'body> ControlTarget<'body> {
    pub(crate) fn id(&self) -> ControlTargetId {
        self.id
    }
    pub(crate) fn kind(&self) -> ControlTargetKind {
        self.kind
    }
    /// Bare Rust identifier, without the emitter's leading apostrophe.
    pub(crate) fn rust_label(&self) -> &str {
        &self.rust_label
    }
    pub(crate) fn java_label(&self) -> Option<&str> {
        self.java_label
    }
    pub(crate) fn statement(&self) -> &'body Stmt {
        self.statement
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlanError {
    UnresolvedBreak { label: Option<String> },
    UnresolvedContinue { label: Option<String> },
    ContinueTargetIsNotLoop { label: String },
    DuplicateActiveLabel { label: String },
    TooManyTargets,
    UnsupportedStatement,
}

impl fmt::Display for PlanError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnresolvedBreak { label } => {
                write!(out, "unresolved Java break target {label:?}")
            }
            Self::UnresolvedContinue { label } => {
                write!(out, "unresolved Java continue target {label:?}")
            }
            Self::ContinueTargetIsNotLoop { label } => {
                write!(out, "Java continue label {label:?} does not target a loop")
            }
            Self::DuplicateActiveLabel { label } => {
                write!(out, "duplicate active Java statement label {label:?}")
            }
            Self::TooManyTargets => out.write_str("too many callable-local control targets"),
            Self::UnsupportedStatement => {
                out.write_str("unsupported statement prevents a complete control plan")
            }
        }
    }
}

impl std::error::Error for PlanError {}

#[derive(Debug)]
pub(crate) struct ControlCompletionPlan<'body> {
    body: &'body Block,
    targets: Vec<ControlTarget<'body>>,
    target_by_statement: HashMap<usize, ControlTargetId>,
    transfer_by_statement: HashMap<usize, ControlTransfer>,
    transfers: Vec<(&'body Stmt, ControlTransfer)>,
    enclosing: HashMap<usize, Box<[ControlTargetId]>>,
    positions: HashMap<usize, usize>,
    blocks: HashMap<usize, Range<usize>>,
    requires_crossing_try: bool,
    bare_return_in_try: bool,
}

fn stmt_address(statement: &Stmt) -> usize {
    std::ptr::from_ref(statement) as usize
}
fn block_address(block: &Block) -> usize {
    std::ptr::from_ref(block) as usize
}

impl<'body> ControlCompletionPlan<'body> {
    pub(crate) fn for_body(body: &'body Block) -> Result<Self, PlanError> {
        let mut reserved_labels = HashSet::new();
        collect_labels(body, &mut reserved_labels);
        let mut builder = Builder {
            plan: Self {
                body,
                targets: Vec::new(),
                target_by_statement: HashMap::new(),
                transfer_by_statement: HashMap::new(),
                transfers: Vec::new(),
                enclosing: HashMap::new(),
                positions: HashMap::new(),
                blocks: HashMap::new(),
                requires_crossing_try: false,
                bare_return_in_try: false,
            },
            active: Vec::new(),
            reserved_labels,
            next_label: 0,
            next_position: 0,
            try_regions: Vec::new(),
        };
        builder.block(body)?;
        builder.plan.requires_crossing_try = builder.try_regions.iter().any(|region| {
            builder.plan.transfers.iter().any(|(statement, transfer)| {
                let target = match transfer {
                    ControlTransfer::Break(target) | ControlTransfer::Continue(target) => *target,
                    ControlTransfer::Return => return false,
                };
                builder.plan.statement_is_within(statement, region)
                    && !builder.plan.target_is_within(target, region)
            })
        });
        builder.plan.bare_return_in_try = builder.try_regions.iter().any(|region| {
            builder.plan.transfers.iter().any(|(statement, transfer)| {
                *transfer == ControlTransfer::Return && matches!(statement, Stmt::Return(None))
                    && builder.plan.statement_is_within(statement, region)
            })
        });
        Ok(builder.plan)
    }

    pub(crate) fn requires_constructor_completion_transport(&self) -> bool {
        self.requires_crossing_try || self.bare_return_in_try
    }

    pub(crate) fn body(&self) -> &'body Block {
        self.body
    }
    pub(crate) fn transfer(&self, statement: &Stmt) -> Option<ControlTransfer> {
        self.transfer_by_statement
            .get(&stmt_address(statement))
            .copied()
    }
    pub(crate) fn target_for_stmt(&self, statement: &Stmt) -> Option<&ControlTarget<'body>> {
        self.target(*self.target_by_statement.get(&stmt_address(statement))?)
    }
    pub(crate) fn target(&self, id: ControlTargetId) -> Option<&ControlTarget<'body>> {
        if id.body_address != block_address(self.body) {
            return None;
        }
        self.targets
            .get(id.index as usize)
            .filter(|target| target.id == id)
    }
    /// Whether the target *statement* occurs inside this exact block. A loop
    /// target is outside its own body, and outside a try nested in that body.
    pub(crate) fn target_is_within(&self, id: ControlTargetId, block: &Block) -> bool {
        self.target(id).is_some_and(|target| {
            self.blocks
                .get(&block_address(block))
                .is_some_and(|range| range.contains(&target.position))
        })
    }
    pub(crate) fn targets(&self) -> impl Iterator<Item = &ControlTarget<'body>> {
        self.targets.iter()
    }
    pub(crate) fn transfers(&self) -> impl Iterator<Item = (&'body Stmt, ControlTransfer)> + '_ {
        self.transfers.iter().copied()
    }
    /// Lexically enclosing targets in outer-to-inner order, excluding this
    /// statement's own target. Unknown/cloned statement identity returns None.
    pub(crate) fn enclosing_targets(&self, statement: &Stmt) -> Option<&[ControlTargetId]> {
        self.enclosing
            .get(&stmt_address(statement))
            .map(AsRef::as_ref)
    }
    /// Return-only try regions and loops without a try do not activate this.
    pub(crate) fn requires_crossing_try(&self) -> bool {
        self.requires_crossing_try
    }
    fn statement_is_within(&self, statement: &Stmt, block: &Block) -> bool {
        self.positions
            .get(&stmt_address(statement))
            .is_some_and(|position| {
                self.blocks
                    .get(&block_address(block))
                    .is_some_and(|range| range.contains(position))
            })
    }
}

struct Builder<'body> {
    plan: ControlCompletionPlan<'body>,
    active: Vec<ControlTargetId>,
    reserved_labels: HashSet<String>,
    next_label: u64,
    next_position: usize,
    try_regions: Vec<&'body Block>,
}

impl<'body> Builder<'body> {
    fn block(&mut self, block: &'body Block) -> Result<(), PlanError> {
        let start = self.next_position;
        for statement in &block.statements {
            self.statement(statement)?;
        }
        self.plan
            .blocks
            .insert(block_address(block), start..self.next_position);
        Ok(())
    }

    fn new_target(
        &mut self,
        statement: &'body Stmt,
        kind: ControlTargetKind,
        java_label: Option<&'body str>,
    ) -> Result<ControlTargetId, PlanError> {
        if let Some(label) = java_label {
            if self
                .active
                .iter()
                .any(|id| self.plan.target(*id).unwrap().java_label == Some(label))
            {
                return Err(PlanError::DuplicateActiveLabel {
                    label: label.into(),
                });
            }
        }
        let index =
            u32::try_from(self.plan.targets.len()).map_err(|_| PlanError::TooManyTargets)?;
        let id = ControlTargetId {
            index,
            body_address: block_address(self.plan.body),
        };
        let rust_label = loop {
            let label = format!("__java_control_target_{}", self.next_label);
            self.next_label = self
                .next_label
                .checked_add(1)
                .ok_or(PlanError::TooManyTargets)?;
            if self.reserved_labels.insert(label.clone()) {
                break label;
            }
        };
        self.plan.targets.push(ControlTarget {
            id,
            kind,
            statement,
            position: self.plan.positions[&stmt_address(statement)],
            rust_label,
            java_label,
        });
        self.plan
            .target_by_statement
            .insert(stmt_address(statement), id);
        Ok(id)
    }

    fn record_transfer(&mut self, statement: &'body Stmt, transfer: ControlTransfer) {
        self.plan
            .transfer_by_statement
            .insert(stmt_address(statement), transfer);
        self.plan.transfers.push((statement, transfer));
    }

    fn resolve_break(&self, label: Option<&str>) -> Result<ControlTargetId, PlanError> {
        self.active
            .iter()
            .rev()
            .copied()
            .find(|id| {
                let target = self.plan.target(*id).unwrap();
                match label {
                    Some(label) => target.java_label == Some(label),
                    None => matches!(
                        target.kind,
                        ControlTargetKind::Loop | ControlTargetKind::Switch
                    ),
                }
            })
            .ok_or_else(|| PlanError::UnresolvedBreak {
                label: label.map(str::to_owned),
            })
    }

    fn resolve_continue(&self, label: Option<&str>) -> Result<ControlTargetId, PlanError> {
        if let Some(label) = label {
            let target = self
                .active
                .iter()
                .rev()
                .find_map(|id| {
                    let target = self.plan.target(*id).unwrap();
                    (target.java_label == Some(label)).then_some(target)
                })
                .ok_or_else(|| PlanError::UnresolvedContinue {
                    label: Some(label.into()),
                })?;
            if target.kind != ControlTargetKind::Loop {
                return Err(PlanError::ContinueTargetIsNotLoop {
                    label: label.into(),
                });
            }
            return Ok(target.id);
        }
        self.active
            .iter()
            .rev()
            .copied()
            .find(|id| self.plan.target(*id).unwrap().kind == ControlTargetKind::Loop)
            .ok_or(PlanError::UnresolvedContinue { label: None })
    }

    fn statement(&mut self, statement: &'body Stmt) -> Result<(), PlanError> {
        let address = stmt_address(statement);
        self.plan.positions.insert(address, self.next_position);
        self.next_position = self
            .next_position
            .checked_add(1)
            .ok_or(PlanError::TooManyTargets)?;
        self.plan
            .enclosing
            .insert(address, self.active.clone().into_boxed_slice());
        match statement {
            Stmt::Return(_) => self.record_transfer(statement, ControlTransfer::Return),
            Stmt::Break(label) => {
                let target = self.resolve_break(label.as_deref())?;
                self.record_transfer(statement, ControlTransfer::Break(target));
            }
            Stmt::Continue(label) => {
                let target = self.resolve_continue(label.as_deref())?;
                self.record_transfer(statement, ControlTransfer::Continue(target));
            }
            Stmt::While { body, label, .. }
            | Stmt::DoWhile { body, label, .. }
            | Stmt::EnhancedFor { body, label, .. } => {
                let id = self.new_target(statement, ControlTargetKind::Loop, label.as_deref())?;
                self.active.push(id);
                self.block(body)?;
                self.active.pop();
            }
            Stmt::For {
                init, body, label, ..
            } => {
                let id = self.new_target(statement, ControlTargetKind::Loop, label.as_deref())?;
                self.active.push(id);
                for statement in init {
                    self.statement(statement)?;
                }
                self.block(body)?;
                self.active.pop();
            }
            Stmt::Switch { cases, .. } => {
                let id = self.new_target(statement, ControlTargetKind::Switch, None)?;
                self.active.push(id);
                for case in cases {
                    for statement in &case.statements {
                        self.statement(statement)?;
                    }
                }
                self.active.pop();
            }
            // Existing IR reserves this parser sentinel for synchronized(this),
            // not a Java statement label. Match lowering's transparent handling.
            Stmt::LabeledBlock { label, body } if label == "__java_synchronized_this" => {
                self.block(body)?;
            }
            Stmt::LabeledBlock { label, body } => {
                let id =
                    self.new_target(statement, ControlTargetKind::LabeledBlock, Some(label))?;
                self.active.push(id);
                self.block(body)?;
                self.active.pop();
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                self.block(then_block)?;
                if let Some(block) = else_block {
                    self.block(block)?;
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                for resource in resources {
                    self.statement(resource)?;
                }
                self.try_regions.push(body);
                self.block(body)?;
                for catch in catches {
                    self.try_regions.push(&catch.body);
                    self.block(&catch.body)?;
                }
                if let Some(block) = finally_block {
                    self.try_regions.push(block);
                    self.block(block)?;
                }
            }
            Stmt::Block(block) => self.block(block)?,
            Stmt::Unsupported(_) => return Err(PlanError::UnsupportedStatement),
            Stmt::VarDecl { .. }
            | Stmt::Assign { .. }
            | Stmt::Expr(_)
            | Stmt::Throw(_)
            | Stmt::ConstructorInvocation { .. }
            | Stmt::LocalType(_) => {}
        }
        Ok(())
    }
}

fn collect_labels(block: &Block, labels: &mut HashSet<String>) {
    fn visit_stmt(statement: &Stmt, labels: &mut HashSet<String>) {
        match statement {
            Stmt::While { body, label, .. }
            | Stmt::DoWhile { body, label, .. }
            | Stmt::EnhancedFor { body, label, .. } => {
                if let Some(label) = label {
                    labels.insert(label.clone());
                }
                collect_labels(body, labels);
            }
            Stmt::For {
                init, body, label, ..
            } => {
                if let Some(label) = label {
                    labels.insert(label.clone());
                }
                for stmt in init {
                    visit_stmt(stmt, labels);
                }
                collect_labels(body, labels);
            }
            Stmt::LabeledBlock { label, body } => {
                labels.insert(label.clone());
                collect_labels(body, labels);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    for stmt in &case.statements {
                        visit_stmt(stmt, labels);
                    }
                }
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                collect_labels(then_block, labels);
                if let Some(block) = else_block {
                    collect_labels(block, labels);
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                for stmt in resources {
                    visit_stmt(stmt, labels);
                }
                collect_labels(body, labels);
                for catch in catches {
                    collect_labels(&catch.body, labels);
                }
                if let Some(block) = finally_block {
                    collect_labels(block, labels);
                }
            }
            Stmt::Block(block) => collect_labels(block, labels),
            _ => {}
        }
    }
    for stmt in &block.statements {
        visit_stmt(stmt, labels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java_ir::{Expr, LambdaBody, Member};

    fn body(statements: &str) -> Block {
        let source = format!("class Probe {{ void run() {{ {statements} }} }}");
        let parsed = crate::parser::parse_java_source(&source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        parsed
            .program
            .types
            .into_iter()
            .flat_map(|ty| ty.members)
            .find_map(|member| match member {
                Member::Method(method) if method.name == "run" => method.body,
                _ => None,
            })
            .expect("actual parsed callable body")
    }

    #[test]
    fn bare_return_in_try_activates_constructor_transport_without_changing_method_policy() {
        let tree = body("try { return; } finally { int completed = 1; }");
        let plan = ControlCompletionPlan::for_body(&tree).unwrap();
        assert!(!plan.requires_crossing_try());
        assert!(plan.requires_constructor_completion_transport());
        let outside = body("try { int completed = 1; } finally { } return;");
        assert!(!ControlCompletionPlan::for_body(&outside).unwrap().requires_constructor_completion_transport());
        let callback = body("Runnable callback = () -> { try { return; } finally { } };");
        assert!(!ControlCompletionPlan::for_body(&callback).unwrap().requires_constructor_completion_transport());
    }

    fn loop_body(statement: &Stmt) -> &Block {
        match statement {
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::EnhancedFor { body, .. } => body,
            _ => panic!("expected an actual loop"),
        }
    }

    #[test]
    fn nearest_switch_break_and_loop_continue_use_distinct_actual_targets() {
        let body = body("while (true) { switch (1) { default: break; } continue; } return;");
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        let outer = &body.statements[0];
        let inside = loop_body(outer);
        let switch = &inside.statements[0];
        let Stmt::Switch { cases, .. } = switch else {
            panic!()
        };
        let outer_id = plan.target_for_stmt(outer).unwrap().id();
        let switch_id = plan.target_for_stmt(switch).unwrap().id();
        assert_ne!(outer_id, switch_id);
        assert_eq!(
            plan.target(outer_id).unwrap().kind(),
            ControlTargetKind::Loop
        );
        assert_eq!(
            plan.target(switch_id).unwrap().kind(),
            ControlTargetKind::Switch
        );
        assert_eq!(
            plan.transfer(&cases[0].statements[0]),
            Some(ControlTransfer::Break(switch_id))
        );
        assert_eq!(
            plan.transfer(&inside.statements[1]),
            Some(ControlTransfer::Continue(outer_id))
        );
        assert_eq!(
            plan.transfer(&body.statements[1]),
            Some(ControlTransfer::Return)
        );
        assert_eq!(plan.enclosing_targets(outer), Some([].as_slice()));
        assert_eq!(plan.enclosing_targets(switch), Some([outer_id].as_slice()));
        assert_eq!(
            plan.enclosing_targets(&cases[0].statements[0]),
            Some([outer_id, switch_id].as_slice())
        );
        assert!(!plan.requires_crossing_try());
    }

    #[test]
    fn java_labels_resolve_lexically_and_do_not_share_the_variable_namespace() {
        let body =
            body("int outer=0; outer: while (true) { scope: { break scope; } continue outer; }");
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        let outer = &body.statements[1];
        let inside = loop_body(outer);
        let labeled = &inside.statements[0];
        let Stmt::LabeledBlock { body: block, .. } = labeled else {
            panic!()
        };
        let outer_id = plan.target_for_stmt(outer).unwrap().id();
        let block_id = plan.target_for_stmt(labeled).unwrap().id();
        assert_eq!(plan.target(outer_id).unwrap().java_label(), Some("outer"));
        assert_eq!(
            plan.target(block_id).unwrap().kind(),
            ControlTargetKind::LabeledBlock
        );
        assert_eq!(
            plan.transfer(&block.statements[0]),
            Some(ControlTransfer::Break(block_id))
        );
        assert_eq!(
            plan.transfer(&inside.statements[1]),
            Some(ControlTransfer::Continue(outer_id))
        );
    }

    #[test]
    fn disjoint_labels_are_distinct_and_active_duplicate_labels_are_rejected() {
        let body =
            body("again: while (true) { break again; } again: while (true) { break again; }");
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        let first = plan.target_for_stmt(&body.statements[0]).unwrap();
        let second = plan.target_for_stmt(&body.statements[1]).unwrap();
        assert_ne!(first.id(), second.id());
        assert_ne!(first.rust_label(), second.rust_label());
        for statement in &body.statements {
            let id = plan.target_for_stmt(statement).unwrap().id();
            assert_eq!(
                plan.transfer(&loop_body(statement).statements[0]),
                Some(ControlTransfer::Break(id))
            );
        }
        let duplicate = self::body("again: while (true) { again: while (true) { break; } }");
        assert!(matches!(ControlCompletionPlan::for_body(&duplicate),
            Err(PlanError::DuplicateActiveLabel { label }) if label == "again"));
    }

    #[test]
    fn unresolved_transfers_and_continue_to_a_non_loop_are_errors() {
        for source in ["break;", "break missing;"] {
            assert!(matches!(
                ControlCompletionPlan::for_body(&body(source)),
                Err(PlanError::UnresolvedBreak { .. })
            ));
        }
        for source in [
            "continue;",
            "while(true) { continue missing; }",
            "switch(1){default:continue;}",
        ] {
            assert!(matches!(
                ControlCompletionPlan::for_body(&body(source)),
                Err(PlanError::UnresolvedContinue { .. })
            ));
        }
        assert!(
            matches!(ControlCompletionPlan::for_body(&body("block: { continue block; }")),
            Err(PlanError::ContinueTargetIsNotLoop { label }) if label == "block")
        );
    }

    #[test]
    fn generated_rust_labels_are_unique_and_avoid_all_original_labels() {
        let body = body(
            "__java_control_target_0: while(true){break;} __java_control_target_2: while(true){break;}",
        );
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        let labels = plan
            .targets()
            .map(|target| target.rust_label())
            .collect::<HashSet<_>>();
        assert_eq!(labels.len(), 2);
        assert!(!labels.contains("__java_control_target_0"));
        assert!(!labels.contains("__java_control_target_2"));
        assert!(labels.iter().all(|label| !label.starts_with('\'')));
        assert_eq!(
            plan.targets()
                .map(|target| target.id().get())
                .collect::<Vec<_>>(),
            vec![0, 1]
        );
    }

    #[test]
    fn try_body_catch_and_finally_keep_exact_inside_and_outside_targets() {
        let body = body(
            "outer: while(true) { try { while(true){break;} continue outer; } catch(RuntimeException e) { break outer; } finally { if(false){break outer;} } }",
        );
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        let outer = &body.statements[0];
        let outer_id = plan.target_for_stmt(outer).unwrap().id();
        let try_statement = &loop_body(outer).statements[0];
        let Stmt::Try {
            body: protected,
            catches,
            finally_block: Some(finally),
            ..
        } = try_statement
        else {
            panic!()
        };
        let inner_id = plan.target_for_stmt(&protected.statements[0]).unwrap().id();
        assert!(plan.target_is_within(inner_id, protected));
        assert!(!plan.target_is_within(outer_id, protected));
        assert!(!plan.target_is_within(outer_id, &catches[0].body));
        assert!(!plan.target_is_within(outer_id, finally));
        assert!(plan.target_is_within(outer_id, &body));
        assert_eq!(
            plan.enclosing_targets(try_statement),
            Some([outer_id].as_slice())
        );
        assert!(plan.requires_crossing_try());
    }

    #[test]
    fn catch_only_crossing_activates_but_return_only_and_internal_targets_do_not() {
        let catch_only = body("outer: while(true){try{}catch(RuntimeException e){break outer;}}");
        assert!(
            ControlCompletionPlan::for_body(&catch_only)
                .unwrap()
                .requires_crossing_try()
        );
        let finally_only = body("outer: while(true){try{}finally{continue outer;}}");
        assert!(
            ControlCompletionPlan::for_body(&finally_only)
                .unwrap()
                .requires_crossing_try()
        );
        for source in [
            "try { while(true){break;} } finally {}",
            "try { switch(1){default:break;} } finally {}",
            "try { return; } finally {}",
            "while(true){break;}",
            "return;",
        ] {
            let body = body(source);
            assert!(
                !ControlCompletionPlan::for_body(&body)
                    .unwrap()
                    .requires_crossing_try(),
                "{source}"
            );
        }
    }

    #[test]
    fn expression_and_local_type_callable_bodies_do_not_join_the_outer_plan() {
        let body = body(
            "Runnable r=()->{while(true){break;}return;}; Object o=new Object(){void nested(){while(true){break;}return;}}; class Local {void nested(){while(true){break;}return;}} while(true){break;} return;",
        );
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        assert_eq!(plan.targets().count(), 1);
        assert_eq!(plan.transfers().count(), 2);
        let Stmt::VarDecl {
            initializer:
                Some(Expr::Lambda {
                    body: LambdaBody::Block(lambda),
                    ..
                }),
            ..
        } = &body.statements[0]
        else {
            panic!()
        };
        assert!(plan.transfer(&lambda.statements[1]).is_none());
        assert!(plan.enclosing_targets(&lambda.statements[0]).is_none());
        assert!(!plan.target_is_within(plan.targets().next().unwrap().id(), lambda));
    }

    #[test]
    fn identities_are_scoped_to_actual_body_addresses_and_clones_are_not_admitted() {
        let body = body("while(true){break;} return;");
        let unchanged = body.clone();
        let clone = body.clone();
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        let other = ControlCompletionPlan::for_body(&clone).unwrap();
        let id = plan.target_for_stmt(&body.statements[0]).unwrap().id();
        assert!(std::ptr::eq(plan.body(), &body));
        assert!(std::ptr::eq(
            plan.target(id).unwrap().statement(),
            &body.statements[0]
        ));
        assert!(plan.target_for_stmt(&clone.statements[0]).is_none());
        assert!(plan.transfer(&clone.statements[1]).is_none());
        assert!(plan.enclosing_targets(&clone.statements[0]).is_none());
        assert!(other.target(id).is_none());
        assert!(!plan.target_is_within(id, &clone));
        assert_eq!(body, unchanged);
    }

    #[test]
    fn every_loop_form_and_nested_synchronized_this_retains_its_lexical_target() {
        let body = body(
            "for(int i=0;i<2;i++){continue;} do{break;}while(false); for(String s:values){break;} synchronized(this){synchronized(this){while(true){break;}}}",
        );
        let plan = ControlCompletionPlan::for_body(&body).unwrap();
        assert_eq!(plan.targets().count(), 4);
        for statement in &body.statements[..3] {
            let target = plan.target_for_stmt(statement).unwrap();
            assert_eq!(target.kind(), ControlTargetKind::Loop);
            let transfer = plan.transfer(&loop_body(statement).statements[0]).unwrap();
            assert!(
                matches!(transfer, ControlTransfer::Break(id) | ControlTransfer::Continue(id) if id == target.id())
            );
        }
        assert!(!plan.requires_crossing_try());
    }
}
