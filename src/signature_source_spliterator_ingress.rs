//! SOURCE-backed native view *demand*, not an executable adapter certificate.
//!
//! The caller supplies types bound in their immutable ORIGINAL unit, and real
//! value-flow edges. Neither current Java spelling nor a generic-allocation
//! coincidence can introduce an origin. Runtime Item/Action, READ/WRITE,
//! constructor/body and owning-header checks remain with the existing adapter.
use super::*;
use crate::instantiated_native_ancestry::{BoundOwner, BoundType, NativeFacet, NativeParent};
use crate::java_spliterator_plan::{SourceSpliteratorProtocolPlan, SpliteratorOperation};
use crate::plan_contracts::{NativeRequirement, NativeSlotKey};
use crate::source_generic_allocations::GenericAllocationEdge;
use crate::storage_strategy::StoragePlacement;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Destination {
    slot: NativeSlotKey,
    parent: NativeParent,
}

/// A lineage is retained for every destination, including merged producers.
/// It must be replayed against the FINAL protocol plan before checker use.
#[derive(Clone, PartialEq)]
pub(super) struct Demand {
    pub slot: NativeSlotKey,
    pub provider: String,
    pub original_provider: String,
    ancestry: crate::java_spliterator_plan::SourceSpliteratorAncestryFact,
    parent: NativeParent,
    provider_declaration: Arc<TypeDecl>,
}

impl std::fmt::Debug for Demand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Demand")
            .field("slot", &self.slot)
            .field("provider", &self.provider)
            .field("original_provider", &self.original_provider)
            .field("parent", &self.parent)
            .field("original_unit_digest", &self.ancestry.original_unit_digest)
            .field("declaration_digest", &self.ancestry.declaration_digest)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
pub(super) struct Catalog {
    destinations: Vec<Destination>,
    demands: Vec<Demand>,
    bindings: Vec<(SignatureDependencyNode, BoundType)>,
    conflicting: Vec<SignatureDependencyNode>,
    unproved_producers: Vec<NativeSlotKey>,
}

fn source_backend(owner: &str, facts: &FactSet) -> bool {
    let replacement = |p| {
        matches!(
            p,
            FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack
        )
    };
    !crate::native_jdk_string::replacement_backend_selected(owner, &EffectiveFacts::new(facts))
        && !facts
            .external_crate_constructor_mapping_facts
            .iter()
            .any(|row| {
                crate::facts::external_type_name_matches(&row.type_name, owner)
                    && facts
                        .external_crate_constructor_mapping_for(owner, row.arg_count)
                        .is_some_and(|selected| replacement(selected.provenance))
            })
        && !facts.hierarchy_overrides.iter().any(|row| {
            replacement(row.provenance)
                && crate::facts::external_type_name_matches(&row.type_name, owner)
        })
        && !facts.type_capability_overrides.iter().any(|row| {
            replacement(row.provenance)
                && crate::facts::external_type_name_matches(&row.type_name, owner)
        })
}

fn native_backend(parent: &NativeParent, facts: &FactSet) -> bool {
    let facet = match parent.facet {
        NativeFacet::Object => "Spliterator",
        NativeFacet::Int => "Spliterator.OfInt",
        NativeFacet::Long => "Spliterator.OfLong",
        NativeFacet::Double => "Spliterator.OfDouble",
        NativeFacet::OfPrimitive => return false,
    };
    let mut owners = vec![
        "Spliterator".to_owned(),
        "java.util.Spliterator".to_owned(),
        facet.to_owned(),
        format!("java.util.{facet}"),
    ];
    if parent.facet != NativeFacet::Object {
        owners.extend([
            "Spliterator.OfPrimitive".to_owned(),
            "java.util.Spliterator.OfPrimitive".to_owned(),
        ]);
    }
    owners.iter().all(|owner| {
        crate::native_operation_backend::default_owner(owner, facts)
            && [
                "tryAdvance",
                "forEachRemaining",
                "trySplit",
                "estimateSize",
                "characteristics",
            ]
            .iter()
            .all(|name| {
                crate::native_operation_backend::default_member(
                    owner,
                    name,
                    usize::from(matches!(*name, "tryAdvance" | "forEachRemaining")),
                    &[],
                    facts,
                )
            })
    })
}

fn native_parent(bound: &BoundType) -> Option<NativeParent> {
    let BoundType::Named {
        owner: BoundOwner::Native(facet),
        args,
    } = bound
    else {
        return None;
    };
    match facet {
        NativeFacet::Object if args.len() == 1 => Some(NativeParent {
            facet: *facet,
            item: Some(args[0].clone()),
        }),
        NativeFacet::Int | NativeFacet::Long | NativeFacet::Double if args.is_empty() => {
            Some(NativeParent {
                facet: *facet,
                item: None,
            })
        }
        _ => None,
    }
}

fn protocol_matches(
    plan: &SourceSpliteratorProtocolPlan,
    parent: &NativeParent,
    facts: &FactSet,
) -> bool {
    !facts
        .source_spliterator_ancestry
        .blocked_owners
        .contains(&plan.owner)
        && !facts
            .source_spliterator_ancestry
            .blocked_original_owners
            .contains(&plan.ancestry.original_owner)
        && facts
            .source_spliterator_ancestry
            .origins
            .contains(&plan.ancestry)
        && plan.ancestry.native_parents.contains(parent)
        && plan.native_defaults_only
        && plan.native_split.is_some()
        && plan.physical_native_split.is_some()
        && source_backend(&plan.owner, facts)
        && source_backend(&plan.ancestry.original_owner, facts)
        && native_backend(parent, facts)
        && [
            SpliteratorOperation::Advance,
            SpliteratorOperation::Bulk,
            SpliteratorOperation::Split,
        ]
        .iter()
        .all(|op| {
            plan.selected_operation(*op).is_some_and(|selected| {
                crate::native_operation_backend::default_member(
                    selected.declaration.owner(),
                    selected.declaration.java_name(),
                    selected.params.len(),
                    &selected.params,
                    facts,
                )
            })
        })
}

impl Catalog {
    fn unproved_producer(&mut self, slot: NativeSlotKey) {
        self.demands.retain(|demand| demand.slot != slot);
        if !self.unproved_producers.contains(&slot) {
            self.unproved_producers.push(slot);
        }
    }
    /// Register an exact ORIGINAL bound storage type. This does not seed demand.
    /// Bind using the saved per-unit hierarchy and callable binder scope; do not
    /// bind the current merged Program or manufacture a Native BoundOwner.
    /// Only array-element traversal is permitted: a native Item is not another
    /// spliterator allocation position merely because it has a type argument.
    pub(super) fn register_original_bound_type(
        &mut self,
        node: SignatureDependencyNode,
        bound: &BoundType,
    ) {
        if self
            .bindings
            .iter()
            .any(|(registered, ty)| *registered == node && ty != bound)
        {
            if !self.conflicting.contains(&node) {
                self.conflicting.push(node.clone());
            }
            // A changed registration can invalidate earlier propagated paths.
            // Re-seed from real origins after registration, never keep an
            // orphan lineage which happened to pass through this node.
            self.demands.clear();
            self.destinations
                .retain(|destination| destination.slot.node != node);
            return;
        }
        if self.conflicting.contains(&node) {
            return;
        }
        if !self
            .bindings
            .iter()
            .any(|(registered, _)| *registered == node)
        {
            self.bindings.push((node.clone(), bound.clone()));
        }
        fn visit(
            out: &mut Vec<Destination>,
            node: &SignatureDependencyNode,
            path: &mut Vec<usize>,
            bound: &BoundType,
        ) {
            match bound {
                BoundType::Nullable(inner) => visit(out, node, path, inner),
                BoundType::Array(inner) => {
                    path.push(0);
                    visit(out, node, path, inner);
                    path.pop();
                }
                _ => {
                    if let Some(parent) = native_parent(bound) {
                        let row = Destination {
                            slot: NativeSlotKey {
                                node: node.clone(),
                                path: path.clone(),
                            },
                            parent,
                        };
                        if !out.contains(&row) {
                            out.push(row);
                        }
                    }
                }
            }
        }
        visit(&mut self.destinations, &node, &mut Vec::new(), bound);
    }

    fn seed(
        &mut self,
        slot: &NativeSlotKey,
        provider: &TypeDecl,
        plan: &SourceSpliteratorProtocolPlan,
        facts: &FactSet,
    ) -> bool {
        if self.unproved_producers.contains(slot) {
            return false;
        }
        let Some(destination) = self.destinations.iter().find(|row| &row.slot == slot) else {
            return false;
        };
        if provider.name != plan.owner
            || provider
                .source_names
                .as_ref()
                .is_none_or(|names| names.canonical != plan.ancestry.original_owner)
            || !protocol_matches(plan, &destination.parent, facts)
        {
            return false;
        }
        let snapshot = self
            .demands
            .iter()
            .find(|demand| demand.matches_current_provider(provider))
            .map(|demand| demand.provider_declaration.clone())
            .unwrap_or_else(|| Arc::new(provider.clone()));
        let demand = Demand {
            slot: slot.clone(),
            provider: plan.owner.clone(),
            original_provider: plan.ancestry.original_owner.clone(),
            ancestry: plan.ancestry.clone(),
            parent: destination.parent.clone(),
            provider_declaration: snapshot,
        };
        if !self.demands.contains(&demand) {
            self.demands.push(demand);
        }
        true
    }

    /// An owned javac constructor observation selects the original SOURCE
    /// declaration; the current constructor must retain that exact declaration.
    /// This requests a view, and never authorizes executing substituted args.
    pub(super) fn seed_source_birth(
        &mut self,
        slot: &NativeSlotKey,
        expression: &Expr,
        selected: crate::original_java_authority::VerifiedConstructorSelection<'_>,
        provider: &TypeDecl,
        plan: &SourceSpliteratorProtocolPlan,
        facts: &FactSet,
    ) -> bool {
        use crate::original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin};
        let Expr::New {
            origin,
            body: None,
            qualifier: None,
            resolved: Some(call),
            ..
        } = expression
        else {
            return false;
        };
        if selected.kind() != ConstructorEdgeKind::New
            || selected.target_origin() != ConstructorTargetOrigin::SourceDeclared
            || origin.source_span().is_none()
            || origin.source_span() != selected.original_site()
            || !call.invocation_is_consistent()
            || call.invocation.is_none()
            || call.declaring_type != provider.name
            || plan.owner != provider.name
            || provider.original_declaration.as_ref() != selected.target_source_owner()
            || provider.source_names.as_ref().is_none_or(|names| {
                names.binary != selected.target_binary_owner()
                    || names.canonical != plan.ancestry.original_owner
            })
        {
            return false;
        }
        let constructors = provider
            .members
            .iter()
            .filter_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .filter(|ctor| {
                crate::java_signature::source_constructor_rust_name(provider, ctor)
                    == call.rust_name
                    && ctor.params == call.params
                    && ctor.original_type_context.as_ref().and_then(|original| {
                        original.named_declaration_at(ctor.span, "constructor_declaration")
                    }) == selected.target_source_declaration()
            })
            .count();
        constructors == 1 && self.seed(slot, provider, plan, facts)
    }

    /// Caller passes the selected callable identity from the actual resolved
    /// source call, never an inferred zero-arity method-name match.
    pub(super) fn seed_selected_split(
        &mut self,
        slot: &NativeSlotKey,
        declaration: &crate::java_signature::JavaCallableKey,
        provider: &TypeDecl,
        plan: &SourceSpliteratorProtocolPlan,
        facts: &FactSet,
    ) -> bool {
        plan.selected_operation(SpliteratorOperation::Split)
            .is_some_and(|selected| &selected.declaration == declaration)
            && self.seed(slot, provider, plan, facts)
    }

    /// The caller supplies VALUE transfers, not the all-instantiations generic
    /// qualifier relation. Direction is preserved; alias reverse edges must be
    /// independently present in the existing value-flow inventory.
    pub(super) fn propagate(&mut self, value_edges: &[GenericAllocationEdge]) {
        loop {
            let mut blocked = Vec::new();
            for source in &self.unproved_producers {
                for edge in value_edges {
                    if edge.source != source.node || !source.path.starts_with(&edge.source_path) {
                        continue;
                    }
                    let mut path = edge.target_path.clone();
                    path.extend_from_slice(&source.path[edge.source_path.len()..]);
                    let slot = NativeSlotKey {
                        node: edge.target.clone(),
                        path,
                    };
                    if self
                        .destinations
                        .iter()
                        .any(|destination| destination.slot == slot)
                        && !self.unproved_producers.contains(&slot)
                        && !blocked.contains(&slot)
                    {
                        blocked.push(slot);
                    }
                }
            }
            if blocked.is_empty() {
                break;
            }
            for slot in blocked {
                self.unproved_producer(slot);
            }
        }
        loop {
            let mut added = Vec::new();
            for demand in &self.demands {
                for edge in value_edges {
                    if edge.source != demand.slot.node
                        || !demand.slot.path.starts_with(&edge.source_path)
                    {
                        continue;
                    }
                    let mut path = edge.target_path.clone();
                    path.extend_from_slice(&demand.slot.path[edge.source_path.len()..]);
                    let slot = NativeSlotKey {
                        node: edge.target.clone(),
                        path,
                    };
                    if self.unproved_producers.contains(&slot) {
                        continue;
                    }
                    if !self.destinations.iter().any(|destination| {
                        destination.slot == slot && destination.parent == demand.parent
                    }) {
                        continue;
                    }
                    let mut next = demand.clone();
                    next.slot = slot;
                    if !self.demands.contains(&next) && !added.contains(&next) {
                        added.push(next);
                    }
                }
            }
            if added.is_empty() {
                break;
            }
            self.demands.extend(added);
        }
    }

    pub(super) fn demands(&self) -> &[Demand] {
        &self.demands
    }
}

impl Demand {
    pub(super) fn matches_current_provider(&self, provider: &TypeDecl) -> bool {
        self.provider_declaration.as_ref() == provider
    }
    /// Replays provider lineage against the FINAL solved protocol. No READ or
    /// WRITE view is installed here; the existing exact final Item/Action and
    /// owning SOURCE header adapter checks are mandatory after this check.
    pub(super) fn matches_final_protocol(
        &self,
        provider: &TypeDecl,
        plan: &SourceSpliteratorProtocolPlan,
        facts: &FactSet,
    ) -> bool {
        self.provider == plan.owner
            && self.original_provider == plan.ancestry.original_owner
            && self.matches_current_provider(provider)
            && self.ancestry == plan.ancestry
            && protocol_matches(plan, &self.parent, facts)
    }

    /// The current runtime owns an Rc-backed checked view. A Sync demand is a
    /// visible unsatisfied obligation, never silently downgraded to local Rc.
    pub(super) fn requirement(&self, requested: StoragePlacement) -> Option<NativeRequirement> {
        if requested.sync() || requested.interior_mutable() {
            return None;
        }
        Some(NativeRequirement {
            slot: self.slot.clone(),
            placement: StoragePlacement::new(true, false, false),
        })
    }
}

/// Collection failures are retained observations, not permission to choose an
/// opaque/native layout or omit the original declaration from the audit.
pub(super) struct Collected {
    pub catalog: Catalog,
    pub unresolved: Vec<String>,
    /// These are produced Split values, not aliases of their receiver. The
    /// finite native protocol returns an optional child independently of the
    /// parent reference's nullability.
    pub nullable_split_results: Vec<NativeSlotKey>,
}

#[derive(Clone)]
struct SplitTransfer {
    receiver: NativeSlotKey,
    produced: NativeSlotKey,
}

fn source_types(program: &Program) -> Vec<&TypeDecl> {
    fn visit<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
        out.push(ty);
        for member in &ty.members {
            if let Member::Type(child) = member {
                visit(child, out);
            }
        }
    }
    let mut out = Vec::new();
    for ty in &program.types {
        visit(ty, &mut out);
    }
    out
}

/// Resolution annotations are not original syntax. All other expression and
/// statement structure (including callback bodies, arguments and origins) is
/// compared, never just a span/name or a successful independent lookup.
fn clear_resolution_expr(expr: &mut Expr) {
    match expr {
        Expr::Call {
            receiver,
            args,
            resolved,
            ..
        } => {
            *resolved = None;
            if let Some(receiver) = receiver {
                clear_resolution_expr(receiver);
            }
            for arg in args {
                clear_resolution_expr(arg);
            }
        }
        Expr::New {
            qualifier,
            args,
            body: None,
            resolved,
            ..
        } => {
            *resolved = None;
            if let Some(qualifier) = qualifier {
                clear_resolution_expr(qualifier);
            }
            for arg in args {
                clear_resolution_expr(arg);
            }
        }
        Expr::FieldAccess(value, ..)
        | Expr::Unary { expr: value, .. }
        | Expr::Cast { expr: value, .. }
        | Expr::InstanceOf { expr: value, .. } => clear_resolution_expr(value),
        Expr::ArrayAccess(a, b)
        | Expr::Binary {
            left: a, right: b, ..
        } => {
            clear_resolution_expr(a);
            clear_resolution_expr(b);
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for value in dimensions {
                clear_resolution_expr(value);
            }
            if let Some(values) = initializer {
                for value in values {
                    clear_resolution_expr(value);
                }
            }
        }
        Expr::ArrayInitializer(values) => {
            for value in values {
                clear_resolution_expr(value);
            }
        }
        Expr::Ternary {
            condition,
            then_expr,
            else_expr,
            ..
        } => {
            clear_resolution_expr(condition);
            clear_resolution_expr(then_expr);
            clear_resolution_expr(else_expr);
        }
        Expr::Lambda { body, .. } => match body {
            crate::java_ir::LambdaBody::Expr(value) => clear_resolution_expr(value),
            crate::java_ir::LambdaBody::Block(block) => clear_resolution_block(block),
        },
        Expr::MethodReference {
            receiver: Some(value),
            ..
        } => clear_resolution_expr(value),
        _ => {}
    }
}
fn clear_resolution_stmt(stmt: &mut Stmt) {
    match stmt {
        Stmt::VarDecl {
            initializer: Some(value),
            ..
        }
        | Stmt::Expr(value)
        | Stmt::Return(Some(value))
        | Stmt::Throw(value) => clear_resolution_expr(value),
        Stmt::Assign { target, value } => {
            clear_resolution_expr(target);
            clear_resolution_expr(value);
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            clear_resolution_expr(condition);
            clear_resolution_block(then_block);
            if let Some(block) = else_block {
                clear_resolution_block(block);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            clear_resolution_expr(condition);
            clear_resolution_block(body);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                clear_resolution_stmt(stmt);
            }
            if let Some(value) = condition {
                clear_resolution_expr(value);
            }
            for value in update {
                clear_resolution_expr(value);
            }
            clear_resolution_block(body);
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            clear_resolution_expr(iterable);
            clear_resolution_block(body);
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for stmt in resources {
                clear_resolution_stmt(stmt);
            }
            clear_resolution_block(body);
            for catch in catches {
                clear_resolution_block(&mut catch.body);
            }
            if let Some(block) = finally_block {
                clear_resolution_block(block);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            clear_resolution_block(block)
        }
        Stmt::ConstructorInvocation { args, resolved, .. } => {
            *resolved = None;
            for value in args {
                clear_resolution_expr(value);
            }
        }
        // Unsupported syntax remains unequal if its resolver annotations have
        // changed. This normalizer cannot make an unknown construct eligible.
        _ => {}
    }
}
fn clear_resolution_block(block: &mut Block) {
    for stmt in &mut block.statements {
        clear_resolution_stmt(stmt);
    }
}
fn same_original_expression(a: &Expr, b: &Expr) -> bool {
    let (mut a, mut b) = (a.clone(), b.clone());
    clear_resolution_expr(&mut a);
    clear_resolution_expr(&mut b);
    a == b
}

/// Conditional alternatives feed one storage destination. They are not new
/// alias nodes and analyzing them does not evaluate their condition or values.
fn conditional_value_leaves<'a>(
    current: &'a Expr,
    original: &'a Expr,
    leaves: &mut Vec<(&'a Expr, &'a Expr)>,
) -> bool {
    match (current, original) {
        (
            Expr::Ternary {
                origin,
                condition,
                then_expr,
                else_expr,
            },
            Expr::Ternary {
                origin: saved_origin,
                condition: saved_condition,
                then_expr: saved_then,
                else_expr: saved_else,
            },
        ) => {
            origin.original_site().is_some()
                && origin == saved_origin
                && same_original_expression(condition, saved_condition)
                && conditional_value_leaves(then_expr, saved_then, leaves)
                && conditional_value_leaves(else_expr, saved_else, leaves)
        }
        (Expr::Ternary { .. }, _) | (_, Expr::Ternary { .. }) => false,
        _ => {
            leaves.push((current, original));
            true
        }
    }
}

/// Array containers keep their own representation; only exact typed child
/// paths receive SOURCE-backed native-view demand.
fn array_value_leaves<'a>(
    slot: &NativeSlotKey,
    current: &'a Expr,
    original: &'a Expr,
    leaves: &mut Vec<(NativeSlotKey, &'a Expr, &'a Expr)>,
) -> bool {
    let arrays = match (current, original) {
        (Expr::ArrayInitializer(current), Expr::ArrayInitializer(original)) => {
            Some((current, original))
        }
        (
            Expr::ArrayCreation {
                element_type,
                dimensions,
                initializer: Some(current),
            },
            Expr::ArrayCreation {
                element_type: saved_type,
                dimensions: saved_dimensions,
                initializer: Some(original),
            },
        ) if element_type == saved_type
            && dimensions.len() == saved_dimensions.len()
            && dimensions
                .iter()
                .zip(saved_dimensions)
                .all(|(a, b)| same_original_expression(a, b)) =>
        {
            Some((current, original))
        }
        _ => None,
    };
    if let Some((current, original)) = arrays {
        if current.len() != original.len() {
            return false;
        }
        let mut child = slot.clone();
        child.path.push(0);
        for (current, original) in current.iter().zip(original) {
            if !array_value_leaves(&child, current, original, leaves) {
                return false;
            }
        }
        true
    } else if matches!(
        current,
        Expr::ArrayInitializer(_)
            | Expr::ArrayCreation {
                initializer: Some(_),
                ..
            }
    ) || matches!(
        original,
        Expr::ArrayInitializer(_)
            | Expr::ArrayCreation {
                initializer: Some(_),
                ..
            }
    ) {
        false
    } else {
        leaves.push((slot.clone(), current, original));
        true
    }
}

fn binding_replayed_body<'a>(
    units: &'a [Program],
    id: &crate::original_java_authority::OriginalDeclarationId,
) -> Option<&'a Block> {
    let mut found = Vec::new();
    for unit in units {
        for owner in source_types(unit) {
            for member in &owner.members {
                match member {
                    Member::Method(method)
                        if method.original_type_context.as_ref().and_then(|index| {
                            index.named_declaration_at(method.span, "method_declaration")
                        }) == Some(id) =>
                    {
                        if let Some(body) = &method.body {
                            found.push(body);
                        }
                    }
                    Member::Constructor(ctor)
                        if ctor.original_type_context.as_ref().and_then(|index| {
                            index.named_declaration_at(ctor.span, "constructor_declaration")
                        }) == Some(id) =>
                    {
                        if let Some(body) = &ctor.body {
                            found.push(body);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    (found.len() == 1).then(|| found[0])
}

/// The saved parent's binding was selected in ORIGINAL header scope. Never
/// rebind its short name in the subclass's later inherited-member scope.
fn original_provider_parents_match(
    current: &TypeDecl,
    saved: &TypeDecl,
    saved_unit: &Program,
    program: &Program,
    hierarchy: &crate::instantiated_native_ancestry::BoundHierarchy,
) -> bool {
    if current.extends.is_some() != saved.extends.is_some()
        || current.implements.len() != saved.implements.len()
    {
        return false;
    }
    let Some(names) = &saved.source_names else {
        return false;
    };
    for (position, (current, saved)) in current
        .extends
        .iter()
        .chain(&current.implements)
        .zip(saved.extends.iter().chain(&saved.implements))
        .enumerate()
    {
        let Ok(bound) = hierarchy.original_parent_binding(saved_unit, &names.canonical, position)
        else {
            return false;
        };
        let (
            JavaType::Named {
                name: current_name,
                args: current_args,
            },
            JavaType::Named {
                args: saved_args, ..
            },
        ) = (
            crate::parser::parse_hierarchy_type(current),
            crate::parser::parse_hierarchy_type(saved),
        )
        else {
            return false;
        };
        let BoundType::Named {
            owner,
            args: bound_args,
        } = bound
        else {
            return false;
        };
        // No generic argument substitution/qualification policy is introduced
        // here. Unchanged trees keep their original instantiated TYPE witness.
        if current_args != saved_args || current_args.len() != bound_args.len() {
            return false;
        }
        if current == saved {
            continue;
        }
        match owner {
            BoundOwner::Source(expected) => {
                let actual = source_types(program)
                    .into_iter()
                    .filter(|ty| {
                        ty.name == current_name
                            || ty
                                .source_names
                                .as_ref()
                                .is_some_and(|names| names.canonical == current_name)
                    })
                    .collect::<Vec<_>>();
                let [actual] = actual.as_slice() else {
                    return false;
                };
                let Some(actual_names) = &actual.source_names else {
                    return false;
                };
                if actual_names.canonical != expected
                    || actual_names
                        .original_declaration
                        .as_ref()
                        .is_none_or(|id| !id.matches_type_declaration(actual))
                {
                    return false;
                }
                // The current alias must retain the SAME original parent
                // declaration, not just a matching leaf/canonical spelling.
                let original = source_types(saved_unit)
                    .into_iter()
                    .filter(|ty| {
                        ty.source_names
                            .as_ref()
                            .is_some_and(|names| names.canonical == expected)
                    })
                    .collect::<Vec<_>>();
                let [original] = original.as_slice() else {
                    return false;
                };
                if actual.source_names != original.source_names
                    || actual.original_declaration != original.original_declaration
                {
                    return false;
                }
            }
            BoundOwner::Native(facet) => {
                let canonical = match facet {
                    NativeFacet::Object => "java.util.Spliterator",
                    NativeFacet::OfPrimitive => "java.util.Spliterator.OfPrimitive",
                    NativeFacet::Int => "java.util.Spliterator.OfInt",
                    NativeFacet::Long => "java.util.Spliterator.OfLong",
                    NativeFacet::Double => "java.util.Spliterator.OfDouble",
                };
                // Only explicit canonical native qualification is new here;
                // a short spelling must remain the attested original tree.
                if current_name != canonical {
                    return false;
                }
            }
            BoundOwner::External(expected) => {
                if current_name != expected {
                    return false;
                }
            }
        }
    }
    true
}

/// Source-only storage-demand replay. This has deliberately LESS authority
/// than ReplayedKnownFactory: it never certifies constructor execution, access,
/// copying or callback ABI. Original TYPE selects the SOURCE target; both
/// current and saved constructors must uniquely retain the same declaration.
fn replay_original_birth(
    expression: &Expr,
    original: &Expr,
    unit: &Program,
    owner: &str,
    method: Option<&MethodDecl>,
    hierarchy: &mut crate::instantiated_native_ancestry::BoundHierarchy,
    program: &Program,
    prepared: &PreparedOriginalTypeReplay,
    binding_units: &[Program],
) -> Option<TypeDecl> {
    let Expr::New {
        origin,
        ty: current_type,
        args,
        body: None,
        qualifier: None,
        resolved: Some(call),
        ..
    } = expression
    else {
        #[cfg(test)]
        eprintln!("SOURCE_INGRESS_BIRTH_REFUSAL stage=current-new-selected-shape");
        return None;
    };
    macro_rules! refuse {
        ($stage:expr) => {{
            #[cfg(test)]
            eprintln!(
                "SOURCE_INGRESS_BIRTH_REFUSAL stage={} site={:?}",
                $stage,
                origin.source_span()
            );
            return None;
        }};
    }
    let Expr::New {
        origin: saved_origin,
        ty: saved_type,
        body: None,
        qualifier: None,
        ..
    } = original
    else {
        refuse!("original-new-shape");
    };
    if origin.source_span().is_none() || origin != saved_origin || !call.invocation_is_consistent()
    {
        refuse!("origin-or-current-invocation");
    }
    let bound = match method {
        Some(method) => hierarchy.bind_original_method_type(unit, owner, method, saved_type),
        None => hierarchy.bind_original_type(unit, owner, saved_type),
    }
    .map_err(|_error| {
        #[cfg(test)]
        eprintln!("SOURCE_INGRESS_BIRTH_BINDING_REFUSAL {_error:?}");
    })
    .ok()?;
    let BoundType::Named {
        owner: BoundOwner::Source(target),
        args: type_args,
    } = bound
    else {
        refuse!("original-target-not-source");
    };
    if !type_args.is_empty() {
        refuse!("original-target-generic");
    }
    let current = source_types(program)
        .into_iter()
        .filter(|ty| {
            ty.source_names
                .as_ref()
                .is_some_and(|names| names.canonical == target)
        })
        .collect::<Vec<_>>();
    let saved = prepared
        .units()
        .iter()
        .flat_map(|unit| source_types(unit).into_iter().map(move |ty| (unit, ty)))
        .filter(|(_, ty)| {
            ty.source_names
                .as_ref()
                .is_some_and(|names| names.canonical == target)
        })
        .collect::<Vec<_>>();
    let ([current], [(saved_unit, saved)]) = (current.as_slice(), saved.as_slice()) else {
        refuse!("provider-unique-original-current");
    };
    if current.source_names != saved.source_names
        || current.original_declaration != saved.original_declaration
        || current.type_params != saved.type_params
        || current.type_param_bounds != saved.type_param_bounds
        || !original_provider_parents_match(current, saved, saved_unit, program, hierarchy)
        || current.kind != saved.kind
        || current.modifiers != saved.modifiers
        || call.declaring_type != current.name
    {
        #[cfg(test)]
        eprintln!(
            "SOURCE_INGRESS_PROVIDER_HEADER_DETAIL names_equal={} original_id_equal={} type_params_current={:?} saved={:?} bounds_equal={} extends_current={:?} saved={:?} implements_current={:?} saved={:?} kind_current={:?} saved={:?} modifiers_current={:?} saved={:?} call_owner={} current_owner={} saved_owner={}",
            current.source_names == saved.source_names,
            current.original_declaration == saved.original_declaration,
            current.type_params,
            saved.type_params,
            current.type_param_bounds == saved.type_param_bounds,
            current.extends,
            saved.extends,
            current.implements,
            saved.implements,
            current.kind,
            saved.kind,
            current.modifiers,
            saved.modifiers,
            call.declaring_type,
            current.name,
            saved.name
        );
        refuse!("provider-header-or-current-ctor-owner");
    }
    // Resolution may qualify only the constructed TYPE. ORIGINAL binding
    // above has already proved that both spellings select this exact owner.
    let JavaType::Named {
        name: current_name,
        args: current_args,
    } = crate::types::without_nullable(&call.constructed_type)
    else {
        refuse!("current-constructed-type");
    };
    if current_name != &current.name || !current_args.is_empty() {
        refuse!("current-constructed-owner");
    }
    if crate::types::without_nullable(current_type)
        != crate::types::without_nullable(&call.constructed_type)
    {
        refuse!("current-new-type-versus-selected-type");
    }
    let mut current_syntax = expression.clone();
    if let Expr::New { ty, .. } = &mut current_syntax {
        *ty = saved_type.clone();
    }
    if !same_original_expression(&current_syntax, original) {
        refuse!("original-new-structure");
    }
    let constructors = |ty: &TypeDecl| {
        ty.members
            .iter()
            .filter_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let replayed = binding_units
        .iter()
        .flat_map(source_types)
        .filter(|ty| ty.source_names == saved.source_names)
        .collect::<Vec<_>>();
    let [replayed] = replayed.as_slice() else {
        refuse!("provider-unique-binding-replay");
    };
    let (current_ctors, saved_ctors, replayed_ctors) = (
        constructors(current),
        constructors(saved),
        constructors(replayed),
    );
    // This bounded ingress slice declines overloaded/implicit constructors;
    // no arity-based overload selection is invented by the demand collector.
    let ([current_ctor], [saved_ctor]) = (current_ctors.as_slice(), saved_ctors.as_slice()) else {
        refuse!("constructor-unique-original-current");
    };
    let [replayed_ctor] = replayed_ctors.as_slice() else {
        refuse!("constructor-unique-binding-replay");
    };
    let (Some(current_context), Some(saved_context)) = (
        &current_ctor.original_type_context,
        &saved_ctor.original_type_context,
    ) else {
        refuse!("constructor-original-context");
    };
    if current_context.named_declaration_at(current_ctor.span, "constructor_declaration")
        != saved_context.named_declaration_at(saved_ctor.span, "constructor_declaration")
        || current_ctor.params.len() != args.len()
        || !current_ctor.type_params.is_empty()
        || current_ctor.modifiers != saved_ctor.modifiers
        || current_ctor.throws != saved_ctor.throws
        || crate::java_signature::source_constructor_rust_name(current, current_ctor)
            != call.rust_name
    {
        refuse!("constructor-declaration-header");
    }
    if current_ctor.params != replayed_ctor.params {
        refuse!("constructor-binding-replay-params");
    }
    // Invocation formals belong to the sealed SOURCE symbol declaration,
    // not to the callee body's newly assigned local-binding frame.
    if saved_ctor.params != call.params {
        refuse!("constructor-selected-symbol-params");
    }
    let (mut current_body, mut saved_body) =
        (current_ctor.body.clone()?, replayed_ctor.body.clone()?);
    clear_resolution_block(&mut current_body);
    clear_resolution_block(&mut saved_body);
    if current_body != saved_body {
        refuse!("constructor-binding-replay-body");
    }
    Some((*current).clone())
}

/// Collect from retained originals and the existing real storage graph. No
/// generic-instantiation edge is imported as a runtime value alias.
pub(super) fn collect(
    program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
    state: &SignatureConstraintState,
) -> Collected {
    use crate::instantiated_native_ancestry::BoundHierarchy;
    let mut output = Collected {
        catalog: Catalog::default(),
        unresolved: Vec::new(),
        nullable_split_results: Vec::new(),
    };
    let Some(prepared) = prepared else {
        output
            .unresolved
            .push("SOURCE Spliterator ingress requires retained ORIGINAL units".into());
        return output;
    };
    if !prepared.matches_current_declaration_census(program)
        || prepared.namespace().package != program.package
        || prepared.namespace().imports != program.imports
    {
        output
            .unresolved
            .push("SOURCE Spliterator ingress original namespace/census changed".into());
        return output;
    }
    let units = prepared.units().iter().collect::<Vec<_>>();
    let owner_scope = prepared.hierarchy_owner_scope();
    let (mut hierarchy, errors) =
        BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, owner_scope.as_ref());
    for (owner, error) in errors {
        output
            .unresolved
            .push(format!("original hierarchy scope {owner}: {error:?}"));
    }
    let mut original_types = Vec::new();
    for unit in prepared.units() {
        for owner in source_types(unit) {
            let Some(names) = &owner.source_names else {
                continue;
            };
            for member in &owner.members {
                let mut add = |origin: Option<
                    &crate::original_java_authority::OriginalTypeUseId,
                >,
                               ty: &JavaType,
                               method: Option<&MethodDecl>| {
                    let Some(origin) = origin else {
                        return;
                    };
                    let bound = match method {
                        Some(method) => {
                            hierarchy.bind_original_method_type(unit, &names.canonical, method, ty)
                        }
                        None => hierarchy.bind_original_type(unit, &names.canonical, ty),
                    };
                    if let Ok(bound) = bound {
                        original_types.push((origin.clone(), bound));
                    }
                };
                match member {
                    Member::Field(field) => add(field.original_type_use.as_ref(), &field.ty, None),
                    Member::Method(method) => {
                        let index = method.original_type_context.as_deref();
                        add(
                            index.and_then(|index| index.return_at(method.span)),
                            &method.return_type,
                            Some(method),
                        );
                        for (position, param) in method.params.iter().enumerate() {
                            add(
                                index.and_then(|index| index.parameter_at(method.span, position)),
                                &param.ty,
                                Some(method),
                            );
                        }
                        if let Some(body) = &method.body {
                            crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
                                if let Stmt::VarDecl {
                                    original_span, ty, ..
                                } = stmt
                                {
                                    add(
                                        index
                                            .and_then(|index| index.declaration_at(*original_span)),
                                        ty,
                                        Some(method),
                                    );
                                }
                            });
                        }
                    }
                    Member::Constructor(ctor) if ctor.type_params.is_empty() => {
                        let index = ctor.original_type_context.as_deref();
                        for (position, param) in ctor.params.iter().enumerate() {
                            add(
                                index.and_then(|index| index.parameter_at(ctor.span, position)),
                                &param.ty,
                                None,
                            );
                        }
                        if let Some(body) = &ctor.body {
                            crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
                                if let Stmt::VarDecl {
                                    original_span, ty, ..
                                } = stmt
                                {
                                    add(
                                        index
                                            .and_then(|index| index.declaration_at(*original_span)),
                                        ty,
                                        None,
                                    );
                                }
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    for (node, origin) in &state.original_storage_origins {
        for (_, bound) in original_types.iter().filter(|(saved, _)| saved == origin) {
            output
                .catalog
                .register_original_bound_type(node.clone(), bound);
        }
    }
    // Candidate spelling is used ONLY to report missing original bindings,
    // never to register a Native owner or seed storage demand.
    fn missing_binding(
        catalog: &Catalog,
        node: &SignatureDependencyNode,
        ty: &JavaType,
        path: &mut Vec<usize>,
        unresolved: &mut Vec<String>,
    ) {
        match crate::types::without_nullable(ty) {
            JavaType::Array(inner) => {
                path.push(0);
                missing_binding(catalog, node, inner, path, unresolved);
                path.pop();
            }
            candidate
                if crate::java_spliterator_shape::NativeSpliteratorKind::for_java_type(
                    candidate,
                )
                .is_some() =>
            {
                if !catalog.destinations.iter().any(|destination| {
                    destination.slot.node == *node && destination.slot.path == *path
                }) {
                    unresolved.push(format!("candidate native Spliterator slot lacks original facet binding: {node:?}{path:?}"));
                }
            }
            _ => {}
        }
    }
    for slot in source_generic_allocation_slots(program, state) {
        missing_binding(
            &output.catalog,
            &slot.node,
            &slot.ty,
            &mut Vec::new(),
            &mut output.unresolved,
        );
    }
    let plans = crate::java_spliterator_plan::plan(program, facts, usage);
    // Reuse the resolver's exact binding assignment on sealed-input clones.
    // Current IDs remain checked; this does not erase them for comparison.
    let binding_units = prepared
        .units()
        .iter()
        .map(crate::resolve::replay_local_binding_annotations)
        .collect::<Vec<_>>();
    let split_transfers = collect_method_births(
        program,
        prepared,
        state,
        &mut hierarchy,
        facts,
        &plans,
        &binding_units,
        &mut output,
    );
    let edges = collection_storage_edges(state, usage, CollectionStorageEdgeKind::All)
        .into_iter()
        // collection_storage_edges starts with the generic-bound qualifier
        // schedule. Those are not evidence that one runtime header moved.
        .skip(state.method_generic_bound_edges.len())
        .filter(|(_, _, _, projection)| {
            matches!(
                projection,
                CollectionStorageProjection::Value | CollectionStorageProjection::Alias
            )
        })
        .flat_map(|(left, right, _, _)| {
            let forward = GenericAllocationEdge {
                source: left.0.clone(),
                source_path: left.1.clone(),
                source_argument: Some(left.2.clone()),
                target: right.0.clone(),
                target_path: right.1.clone(),
                target_argument: Some(right.2.clone()),
            };
            // Existing top-level alias/domain handling is unchanged. A
            // conditional unknown reference is blocked BEFORE this graph;
            // these symmetric joins cannot certify such a branch's producer.
            let reverse = GenericAllocationEdge {
                source: right.0,
                source_path: right.1,
                source_argument: Some(right.2),
                target: left.0,
                target_path: left.1,
                target_argument: Some(left.2),
            };
            [forward, reverse]
        })
        .collect::<Vec<_>>();
    loop {
        let before = output.catalog.demands.len();
        output.catalog.propagate(&edges);
        let mut additions = Vec::new();
        for transfer in &split_transfers {
            for demand in output
                .catalog
                .demands
                .iter()
                .filter(|demand| demand.slot == transfer.receiver)
            {
                if !output.catalog.destinations.iter().any(|destination| {
                    destination.slot == transfer.produced && destination.parent == demand.parent
                }) || output
                    .catalog
                    .unproved_producers
                    .contains(&transfer.produced)
                    || !closed_current_split_family(
                        demand,
                        &plans,
                        program,
                        facts,
                        prepared,
                        &binding_units,
                        &mut hierarchy,
                    )
                {
                    continue;
                }
                let mut next = demand.clone();
                next.slot = transfer.produced.clone();
                if !output.catalog.demands.contains(&next) && !additions.contains(&next) {
                    additions.push(next);
                }
                if !output.nullable_split_results.contains(&transfer.produced) {
                    output
                        .nullable_split_results
                        .push(transfer.produced.clone());
                }
            }
        }
        output.catalog.demands.extend(additions);
        if before == output.catalog.demands.len() {
            break;
        }
    }
    output.catalog.propagate(&edges);
    output.nullable_split_results.retain(|slot| {
        output
            .catalog
            .demands
            .iter()
            .any(|demand| demand.slot == *slot)
    });
    output
}

fn closed_current_split_family(
    demand: &Demand,
    plans: &[SourceSpliteratorProtocolPlan],
    program: &Program,
    facts: &FactSet,
    prepared: &PreparedOriginalTypeReplay,
    binding_units: &[Program],
    hierarchy: &mut crate::instantiated_native_ancestry::BoundHierarchy,
) -> bool {
    let providers = source_types(program)
        .into_iter()
        .filter(|owner| owner.name == demand.provider)
        .collect::<Vec<_>>();
    let [provider] = providers.as_slice() else {
        return false;
    };
    let plans = plans
        .iter()
        .filter(|plan| plan.owner == demand.provider)
        .collect::<Vec<_>>();
    let [plan] = plans.as_slice() else {
        return false;
    };
    if !demand.matches_final_protocol(provider, plan, facts) {
        return false;
    }
    let Some(split) = plan.selected_operation(SpliteratorOperation::Split) else {
        return false;
    };
    let methods = provider
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method)
                if method.name == split.declaration.java_name()
                    && method.params.is_empty()
                    && method.return_type == split.return_type =>
            {
                Some(method)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let [current] = methods.as_slice() else {
        return false;
    };
    let Some(id) = current
        .original_type_context
        .as_ref()
        .and_then(|index| index.named_declaration_at(current.span, "method_declaration"))
    else {
        return false;
    };
    let Some(saved) = prepared.selected_original_method(id) else {
        return false;
    };
    let (Some(mut a), Some(mut b)) = (
        current.body.clone(),
        binding_replayed_body(binding_units, id).cloned(),
    ) else {
        return false;
    };
    if !crate::java_source_stream_factory::closed_split_births(
        saved.unit,
        &demand.original_provider,
        saved.method,
        hierarchy,
    ) {
        return false;
    }
    let mut originals = Vec::new();
    crate::semantic_analysis::walk_block_stmts(&b, &mut |stmt| {
        if let Stmt::Return(Some(value @ Expr::New { origin, ty, .. })) = stmt {
            originals.push((origin.source_span(), ty.clone(), value.clone()));
        }
    });
    let mut projections = Vec::new();
    let mut valid = true;
    crate::semantic_analysis::walk_block_stmts(&a, &mut |stmt| {
        let Stmt::Return(Some(value @ Expr::New { origin, .. })) = stmt else {
            return;
        };
        let matching = originals
            .iter()
            .filter(|(span, _, _)| span.is_some() && *span == origin.source_span())
            .collect::<Vec<_>>();
        let [(span, ty, original)] = matching.as_slice() else {
            valid = false;
            return;
        };
        if replay_original_birth(
            value,
            original,
            saved.unit,
            &demand.original_provider,
            Some(saved.method),
            hierarchy,
            program,
            prepared,
            binding_units,
        )
        .is_none_or(|provider| provider.name != demand.provider)
        {
            valid = false;
            #[cfg(test)]
            eprintln!("SOURCE_SPLIT_BODY_REPLAY_REFUSAL stage=returned-source-birth site={span:?}");
            return;
        }
        projections.push((span.unwrap(), ty.clone()));
    });
    if !valid {
        return false;
    }
    project_proved_return_new_types(&mut a.statements, &projections);
    clear_resolution_block(&mut a);
    clear_resolution_block(&mut b);
    if a != b {
        #[cfg(test)]
        eprintln!(
            "SOURCE_SPLIT_BODY_REPLAY_REFUSAL stage=body-after-proved-new-type-projection provider={}",
            demand.provider
        );
        return false;
    }
    true
}

/// Project ONLY already replayed return-New TYPE spellings. Other statement,
/// expression, binding, argument and body data remain part of exact equality.
fn project_proved_return_new_types(
    statements: &mut [Stmt],
    projections: &[(crate::diagnostics::Span, JavaType)],
) {
    for stmt in statements {
        match stmt {
            Stmt::Return(Some(Expr::New { origin, ty, .. })) => {
                if let Some((_, original)) = projections
                    .iter()
                    .find(|(span, _)| Some(*span) == origin.source_span())
                {
                    *ty = original.clone();
                }
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                project_proved_return_new_types(&mut then_block.statements, projections);
                if let Some(block) = else_block {
                    project_proved_return_new_types(&mut block.statements, projections);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::EnhancedFor { body, .. }
            | Stmt::Block(body)
            | Stmt::LabeledBlock { body, .. } => {
                project_proved_return_new_types(&mut body.statements, projections)
            }
            Stmt::Try {
                body,
                catches,
                finally_block,
                ..
            } => {
                project_proved_return_new_types(&mut body.statements, projections);
                for catch in catches {
                    project_proved_return_new_types(&mut catch.body.statements, projections);
                }
                if let Some(block) = finally_block {
                    project_proved_return_new_types(&mut block.statements, projections);
                }
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    project_proved_return_new_types(&mut case.statements, projections);
                }
            }
            _ => {}
        }
    }
}

fn collect_method_births(
    program: &Program,
    prepared: &PreparedOriginalTypeReplay,
    state: &SignatureConstraintState,
    hierarchy: &mut crate::instantiated_native_ancestry::BoundHierarchy,
    facts: &FactSet,
    plans: &[SourceSpliteratorProtocolPlan],
    binding_units: &[Program],
    output: &mut Collected,
) -> Vec<SplitTransfer> {
    let mut split_transfers = Vec::new();
    for owner in source_types(program) {
        for member in &owner.members {
            let (body, original_body, unit, original_owner, original_method, frame, binders) =
                match member {
                    Member::Method(method) => {
                        let Some(body) = &method.body else {
                            continue;
                        };
                        let Some(id) = method.original_type_context.as_ref().and_then(|index| {
                            index.named_declaration_at(method.span, "method_declaration")
                        }) else {
                            continue;
                        };
                        let Some(saved) = prepared.selected_original_method(id) else {
                            continue;
                        };
                        if owner.type_params != saved.owner.type_params
                            || owner.type_param_bounds != saved.owner.type_param_bounds
                            || method.type_params != saved.method.type_params
                            || method.type_param_bounds != saved.method.type_param_bounds
                            || method.name != saved.method.name
                            || method.modifiers != saved.method.modifiers
                        {
                            output.unresolved.push(format!(
                                "original caller binder/member scope changed: {}.{}",
                                owner.name, method.name
                            ));
                            continue;
                        }
                        let Some(original_body) = &saved.method.body else {
                            continue;
                        };
                        (
                            body,
                            original_body,
                            saved.unit,
                            saved.owner,
                            Some(saved.method),
                            SignatureCallableKey::Method(MethodKey::source_method(owner, method)),
                            method.type_params.as_slice(),
                        )
                    }
                    Member::Constructor(ctor) if ctor.type_params.is_empty() => {
                        let Some(body) = &ctor.body else {
                            continue;
                        };
                        let Some(id) = ctor.original_type_context.as_ref().and_then(|index| {
                            index.named_declaration_at(ctor.span, "constructor_declaration")
                        }) else {
                            continue;
                        };
                        let mut saved = Vec::new();
                        for unit in prepared.units() {
                            for original_owner in source_types(unit) {
                                for member in &original_owner.members {
                                    if let Member::Constructor(original) = member {
                                        if original.original_type_context.as_ref().and_then(
                                            |index| {
                                                index.named_declaration_at(
                                                    original.span,
                                                    "constructor_declaration",
                                                )
                                            },
                                        ) == Some(id)
                                        {
                                            saved.push((unit, original_owner, original));
                                        }
                                    }
                                }
                            }
                        }
                        let [(unit, original_owner, original)] = saved.as_slice() else {
                            continue;
                        };
                        if owner.type_params != original_owner.type_params
                            || owner.type_param_bounds != original_owner.type_param_bounds
                            || ctor.modifiers != original.modifiers
                            || ctor.type_params != original.type_params
                        {
                            output.unresolved.push(format!(
                                "original constructor scope changed: {}",
                                owner.name
                            ));
                            continue;
                        }
                        let Some(original_body) = &original.body else {
                            continue;
                        };
                        (
                            body,
                            original_body,
                            *unit,
                            *original_owner,
                            None,
                            SignatureCallableKey::Constructor(ConstructorKey::source_constructor(
                                owner, ctor,
                            )),
                            ctor.type_params.as_slice(),
                        )
                    }
                    Member::Field(field) => {
                        collect_field_birth(
                            program,
                            prepared,
                            state,
                            hierarchy,
                            facts,
                            plans,
                            binding_units,
                            owner,
                            field,
                            output,
                        );
                        continue;
                    }
                    _ => continue,
                };
            let original_ids = original_owner
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Method(method)
                        if method
                            .body
                            .as_ref()
                            .is_some_and(|body| std::ptr::eq(body, original_body)) =>
                    {
                        method.original_type_context.as_ref().and_then(|index| {
                            index.named_declaration_at(method.span, "method_declaration")
                        })
                    }
                    Member::Constructor(ctor)
                        if ctor
                            .body
                            .as_ref()
                            .is_some_and(|body| std::ptr::eq(body, original_body)) =>
                    {
                        ctor.original_type_context.as_ref().and_then(|index| {
                            index.named_declaration_at(ctor.span, "constructor_declaration")
                        })
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let [original_id] = original_ids.as_slice() else {
                continue;
            };
            let Some(original_body) = binding_replayed_body(binding_units, original_id) else {
                continue;
            };
            let mut originals = Vec::new();
            let mut original_calls = Vec::new();
            let mut original_conditionals = Vec::new();
            let mut original_initializers = Vec::new();
            crate::semantic_analysis::walk_block_stmts(original_body, &mut |stmt| {
                if let Stmt::VarDecl {
                    original_span,
                    initializer: Some(value),
                    ..
                } = stmt
                {
                    original_initializers.push((*original_span, value.clone()));
                }
            });
            crate::semantic_analysis::walk_block_exprs(original_body, &mut |expr| {
                if let Expr::New { origin, .. } = expr {
                    originals.push((origin.source_span(), expr.clone()));
                }
                if let Expr::Call { origin, .. } = expr {
                    original_calls.push((origin.clone(), expr.clone()));
                }
                if let Expr::Ternary { origin, .. } = expr {
                    original_conditionals.push((origin.clone(), expr.clone()));
                }
            });
            let mut env = crate::types::TypeEnv::new();
            for binder in owner.type_params.iter().chain(binders) {
                env.insert_type_param_declaration(binder, None);
            }
            crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
                let (slot, value) = match stmt {
                    Stmt::VarDecl {
                        binding: Some(binding),
                        name,
                        initializer: Some(value),
                        ..
                    } => (
                        Some(NativeSlotKey {
                            node: match &frame {
                                SignatureCallableKey::Method(method) => {
                                    SignatureDependencyNode::MethodLocal {
                                        method: method.clone(),
                                        name: name.clone(),
                                        binding: Some(binding.clone()),
                                    }
                                }
                                SignatureCallableKey::Constructor(constructor) => {
                                    SignatureDependencyNode::ConstructorLocal {
                                        constructor: constructor.clone(),
                                        name: name.clone(),
                                        binding: Some(binding.clone()),
                                    }
                                }
                                SignatureCallableKey::FieldInitializer(_) => return,
                            },
                            path: vec![],
                        }),
                        value,
                    ),
                    Stmt::Return(Some(value)) => (
                        match &frame {
                            SignatureCallableKey::Method(method) => Some(NativeSlotKey {
                                node: SignatureDependencyNode::MethodReturn {
                                    method: method.clone(),
                                },
                                path: vec![],
                            }),
                            _ => None,
                        },
                        value,
                    ),
                    Stmt::Assign { target, value } => {
                        (frame_target_slot(target, owner, &frame, state), value)
                    }
                    _ => return,
                };
                let Some(slot) = slot else {
                    return;
                };
                if !output.catalog.destinations.iter().any(|destination| {
                    destination.slot.node == slot.node
                        && destination.slot.path.starts_with(&slot.path)
                }) {
                    return;
                }
                let mut process_leaf = |slot: &NativeSlotKey,
                                        value: &Expr,
                                        original_leaf: Option<&Expr>,
                                        context: &str| {
                    if !output
                        .catalog
                        .destinations
                        .iter()
                        .any(|destination| destination.slot == *slot)
                    {
                        return;
                    }
                    if matches!(value, Expr::Literal(Literal::Null)) {
                        if original_leaf.is_some_and(|original| {
                            !matches!(original, Expr::Literal(Literal::Null))
                        }) {
                            output.catalog.unproved_producer(slot.clone());
                            output.unresolved.push(format!(
                                "conditional null leaf differs from ORIGINAL producer at {slot:?}"
                            ));
                        }
                        return;
                    }
                    if matches!(value, Expr::Var(..) | Expr::FieldAccess(..)) {
                        if original_leaf.is_some() {
                            output.catalog.unproved_producer(slot.clone());
                            output.unresolved.push(format!("{context} alias has no independent SOURCE producer proof at {slot:?}"));
                        }
                        // Top-level real alias/field handling remains unchanged.
                        return;
                    }
                    if let Expr::Call {
                        origin,
                        receiver,
                        resolved,
                        ..
                    } = value
                    {
                        if original_leaf.is_some() {
                            output.catalog.unproved_producer(slot.clone());
                            output.unresolved.push(format!("{context} call has no independent SOURCE producer proof at {slot:?}"));
                            return;
                        }
                        let source_call = resolved.as_ref().is_some_and(|call| {
                            source_types(program)
                                .iter()
                                .any(|owner| owner.name == call.declaring_type)
                        });
                        let Some(receiver) = receiver else {
                            if !source_call {
                                output.catalog.unproved_producer(slot.clone());
                                output
                                    .unresolved
                                    .push(format!("unproved native value producer at {slot:?}"));
                            }
                            return;
                        };
                        let Some(receiver_slot) = frame_target_slot(receiver, owner, &frame, state)
                        else {
                            if !source_call {
                                output.catalog.unproved_producer(slot.clone());
                                output.unresolved.push(format!(
                                    "unproved native receiver storage producer at {slot:?}"
                                ));
                            }
                            return;
                        };
                        let Some(destination) = output
                            .catalog
                            .destinations
                            .iter()
                            .find(|destination| destination.slot == receiver_slot)
                        else {
                            if !source_call {
                                output.catalog.unproved_producer(slot.clone());
                                output.unresolved.push(format!(
                                    "non-SOURCE/iterator value producer at {slot:?}"
                                ));
                            }
                            return;
                        };
                        let Ok(receiver_type) =
                            crate::instantiated_native_ancestry::native_parent_java_type(
                                &destination.parent,
                                &HashMap::new(),
                            )
                        else {
                            return;
                        };
                        let originals = original_calls
                            .iter()
                            .filter(|(site, _)| site == origin)
                            .collect::<Vec<_>>();
                        let [(_, original)] = originals.as_slice() else {
                            output.catalog.unproved_producer(slot.clone());
                            output.unresolved.push(format!(
                                "missing/ambiguous original split call for {slot:?}"
                            ));
                            return;
                        };
                        if same_original_expression(value, original)
                            && crate::native_spliterator_call::selected_default_operation(
                                value,
                                &receiver_type,
                                &env,
                                facts,
                            ) == Some(crate::native_spliterator_call::Operation::Split)
                        {
                            split_transfers.push(SplitTransfer {
                                receiver: receiver_slot,
                                produced: slot.clone(),
                            });
                        } else {
                            output.catalog.unproved_producer(slot.clone());
                            output.unresolved.push(format!(
                                "unproved selected native split descriptor/body for {slot:?}"
                            ));
                        }
                        return;
                    }
                    let Expr::New { origin, .. } = value else {
                        output.catalog.unproved_producer(slot.clone());
                        output
                            .unresolved
                            .push(format!("unproved non-null value leaf at {slot:?}"));
                        return;
                    };
                    let original = originals
                        .iter()
                        .filter(|(span, _)| span.is_some() && *span == origin.source_span())
                        .collect::<Vec<_>>();
                    let [(_, site_original)] = original.as_slice() else {
                        output.catalog.unproved_producer(slot.clone());
                        output.unresolved.push(format!(
                            "ambiguous/missing original Source birth for {slot:?}"
                        ));
                        return;
                    };
                    let original = original_leaf.unwrap_or(site_original);
                    let Some(provider) = replay_original_birth(
                        value,
                        original,
                        unit,
                        &original_owner.source_names.as_ref().unwrap().canonical,
                        original_method,
                        hierarchy,
                        program,
                        prepared,
                        binding_units,
                    ) else {
                        output.catalog.unproved_producer(slot.clone());
                        output.unresolved.push(format!(
                            "unproved original Source constructor replay for {slot:?}"
                        ));
                        return;
                    };
                    let candidates = plans
                        .iter()
                        .filter(|plan| plan.owner == provider.name)
                        .collect::<Vec<_>>();
                    let [plan] = candidates.as_slice() else {
                        output.catalog.unproved_producer(slot.clone());
                        output
                            .unresolved
                            .push(format!("unproved Source protocol for {slot:?}"));
                        return;
                    };
                    if !output.catalog.seed(&slot, &provider, plan, facts) {
                        output.catalog.unproved_producer(slot.clone());
                        output
                            .unresolved
                            .push(format!("Source protocol/facet refusal for {slot:?}"));
                    }
                };
                if matches!(
                    value,
                    Expr::ArrayInitializer(_)
                        | Expr::ArrayCreation {
                            initializer: Some(_),
                            ..
                        }
                ) {
                    let original = match stmt {
                        Stmt::VarDecl { original_span, .. } => original_initializers
                            .iter()
                            .filter(|(span, _)| span == original_span)
                            .map(|(_, value)| value)
                            .collect::<Vec<_>>(),
                        _ => Vec::new(),
                    };
                    let mut leaves = Vec::new();
                    if !matches!(original.as_slice(), [original] if array_value_leaves(&slot, value, original, &mut leaves))
                    {
                        let children = output
                            .catalog
                            .destinations
                            .iter()
                            .filter(|destination| {
                                destination.slot.node == slot.node
                                    && destination.slot.path.starts_with(&slot.path)
                            })
                            .map(|destination| destination.slot.clone())
                            .collect::<Vec<_>>();
                        for child in children {
                            output.catalog.unproved_producer(child);
                        }
                        output.unresolved.push(format!("array initializer lacks exact ORIGINAL declaration/structure at {slot:?}"));
                        return;
                    }
                    for (child, value, original) in leaves {
                        process_leaf(&child, value, Some(original), "array");
                    }
                } else if let Expr::Ternary { origin, .. } = value {
                    let saved = original_conditionals
                        .iter()
                        .filter(|(saved, _)| saved == origin)
                        .collect::<Vec<_>>();
                    let [(_, original)] = saved.as_slice() else {
                        output.catalog.unproved_producer(slot.clone());
                        output.unresolved.push(format!(
                            "missing/ambiguous ORIGINAL conditional producer at {slot:?}"
                        ));
                        return;
                    };
                    let mut leaves = Vec::new();
                    if !conditional_value_leaves(value, original, &mut leaves) {
                        output.catalog.unproved_producer(slot.clone());
                        output.unresolved.push(format!(
                            "conditional structure/condition differs from ORIGINAL at {slot:?}"
                        ));
                        return;
                    }
                    for (leaf, original) in leaves {
                        process_leaf(&slot, leaf, Some(original), "conditional");
                    }
                } else {
                    process_leaf(&slot, value, None, "value");
                }
            });
        }
    }
    split_transfers
}

fn collect_field_birth(
    program: &Program,
    prepared: &PreparedOriginalTypeReplay,
    state: &SignatureConstraintState,
    hierarchy: &mut crate::instantiated_native_ancestry::BoundHierarchy,
    facts: &FactSet,
    plans: &[SourceSpliteratorProtocolPlan],
    binding_units: &[Program],
    owner: &TypeDecl,
    field: &FieldDecl,
    output: &mut Collected,
) {
    let slot = NativeSlotKey {
        node: SignatureDependencyNode::Field {
            field: FieldKey::source_field(owner, field),
        },
        path: vec![],
    };
    if !output
        .catalog
        .destinations
        .iter()
        .any(|destination| destination.slot == slot)
    {
        return;
    }
    let Some(value) = &field.initializer else {
        return;
    };
    if !matches!(value, Expr::New { .. }) {
        let proved_source_call = matches!(value, Expr::Call { resolved: Some(call), .. }
            if source_types(program).iter().any(|owner| owner.name == call.declaring_type));
        if !proved_source_call
            && !matches!(
                value,
                Expr::Literal(Literal::Null) | Expr::Var(..) | Expr::FieldAccess(..)
            )
        {
            output.catalog.unproved_producer(slot.clone());
            output
                .unresolved
                .push(format!("unproved field value producer for {slot:?}"));
        }
        return;
    }
    let Some(origin) = state.original_storage_origins.get(&slot.node) else {
        return;
    };
    let mut saved = Vec::new();
    for unit in prepared.units() {
        for original_owner in source_types(unit) {
            for member in &original_owner.members {
                if let Member::Field(original) = member {
                    if original.original_type_use.as_ref() == Some(origin) {
                        saved.push((unit, original_owner, original));
                    }
                }
            }
        }
    }
    let [(unit, original_owner, original)] = saved.as_slice() else {
        output.unresolved.push(format!(
            "missing/ambiguous original field birth for {slot:?}"
        ));
        return;
    };
    let replayed_values = binding_units
        .iter()
        .flat_map(source_types)
        .flat_map(|owner| &owner.members)
        .filter_map(|member| match member {
            Member::Field(field) if field.original_type_use.as_ref() == Some(origin) => {
                field.initializer.as_ref()
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let [original_value] = replayed_values.as_slice() else {
        return;
    };
    let Some(provider) = replay_original_birth(
        value,
        original_value,
        unit,
        &original_owner.source_names.as_ref().unwrap().canonical,
        None,
        hierarchy,
        program,
        prepared,
        binding_units,
    ) else {
        output.unresolved.push(format!(
            "unproved original field constructor replay for {slot:?}"
        ));
        return;
    };
    let candidates = plans
        .iter()
        .filter(|plan| plan.owner == provider.name)
        .collect::<Vec<_>>();
    let [plan] = candidates.as_slice() else {
        return;
    };
    if !output.catalog.seed(&slot, &provider, plan, facts) {
        output
            .unresolved
            .push(format!("field protocol/facet refusal for {slot:?}"));
    }
}

fn frame_target_slot(
    expr: &Expr,
    owner: &TypeDecl,
    frame: &SignatureCallableKey,
    state: &SignatureConstraintState,
) -> Option<NativeSlotKey> {
    match frame {
        SignatureCallableKey::Method(method) => method_target_slot(expr, owner, method, state),
        SignatureCallableKey::Constructor(constructor) => match expr {
            Expr::ArrayAccess(array, _) => {
                let mut slot = frame_target_slot(array, owner, frame, state)?;
                slot.path.push(0);
                Some(slot)
            }
            Expr::Var(name, _) => {
                let set = state.constructors.get(constructor)?;
                let mut nodes = set
                    .locals
                    .iter()
                    .filter(|local| local.name == *name)
                    .map(|local| SignatureDependencyNode::ConstructorLocal {
                        constructor: constructor.clone(),
                        name: local.name.clone(),
                        binding: Some(local.binding.clone()),
                    })
                    .collect::<Vec<_>>();
                nodes.extend(
                    set.param_names
                        .iter()
                        .enumerate()
                        .filter(|(_, candidate)| *candidate == name)
                        .map(|(index, name)| SignatureDependencyNode::ConstructorParam {
                            constructor: constructor.clone(),
                            name: name.clone(),
                            index,
                        }),
                );
                match nodes.as_slice() {
                    [node] => Some(NativeSlotKey {
                        node: node.clone(),
                        path: vec![],
                    }),
                    [] => field_key_for_resolved_source(state, &owner.name, name).map(|field| {
                        NativeSlotKey {
                            node: SignatureDependencyNode::Field { field },
                            path: vec![],
                        }
                    }),
                    _ => None,
                }
            }
            Expr::FieldAccess(receiver, name, _) if matches!(receiver.as_ref(), Expr::This) => {
                field_key_for_resolved_source(state, &owner.name, name).map(|field| NativeSlotKey {
                    node: SignatureDependencyNode::Field { field },
                    path: vec![],
                })
            }
            _ => None,
        },
        SignatureCallableKey::FieldInitializer(_) => None,
    }
}

fn method_target_slot(
    expr: &Expr,
    owner: &TypeDecl,
    method: &MethodKey,
    state: &SignatureConstraintState,
) -> Option<NativeSlotKey> {
    match expr {
        Expr::ArrayAccess(array, _) => {
            let mut slot = method_target_slot(array, owner, method, state)?;
            slot.path.push(0);
            Some(slot)
        }
        Expr::Var(name, _) => {
            let set = state.methods.get(method)?;
            let mut candidates = set
                .locals
                .iter()
                .filter(|local| local.name == *name)
                .map(|local| SignatureDependencyNode::MethodLocal {
                    method: method.clone(),
                    name: local.name.clone(),
                    binding: Some(local.binding.clone()),
                })
                .collect::<Vec<_>>();
            candidates.extend(
                set.param_names
                    .iter()
                    .enumerate()
                    .filter(|(_, param)| *param == name)
                    .map(|(index, name)| SignatureDependencyNode::MethodParam {
                        method: method.clone(),
                        name: name.clone(),
                        index,
                    }),
            );
            match candidates.as_slice() {
                [node] => Some(NativeSlotKey {
                    node: node.clone(),
                    path: vec![],
                }),
                [] => field_key_for_resolved_source(state, &owner.name, name).map(|field| {
                    NativeSlotKey {
                        node: SignatureDependencyNode::Field { field },
                        path: vec![],
                    }
                }),
                _ => None,
            }
        }
        Expr::FieldAccess(receiver, name, _) if matches!(receiver.as_ref(), Expr::This) => {
            field_key_for_resolved_source(state, &owner.name, name).map(|field| NativeSlotKey {
                node: SignatureDependencyNode::Field { field },
                path: vec![],
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(name: &str) -> SignatureDependencyNode {
        SignatureDependencyNode::MethodReturn {
            method: MethodKey::rust_identity("Probe", name),
        }
    }
    fn native(facet: NativeFacet) -> BoundType {
        BoundType::Named {
            owner: BoundOwner::Native(facet),
            args: vec![],
        }
    }
    fn catalog_seed(catalog: &mut Catalog, name: &str) {
        // Transport-only test: no factory/admission authority is being tested.
        let parent = NativeParent {
            facet: NativeFacet::Int,
            item: None,
        };
        catalog.demands.push(Demand {
            slot: NativeSlotKey {
                node: node(name),
                path: vec![],
            },
            provider: "Cursor".into(),
            original_provider: "p.Cursor".into(),
            parent,
            provider_declaration: Arc::new(
                crate::parser::parse_java_source("package p; class Cursor {}")
                    .program
                    .types
                    .remove(0),
            ),
            ancestry: crate::java_spliterator_plan::SourceSpliteratorAncestryFact {
                owner: "Cursor".into(),
                original_owner: "p.Cursor".into(),
                original_unit_digest: 1,
                declaration_digest: 2,
                source_template: BoundType::Named {
                    owner: BoundOwner::Source("p.Cursor".into()),
                    args: vec![],
                },
                native_parents: vec![],
            },
        });
    }
    #[test]
    fn original_native_facet_binding_keeps_shadows_and_array_positions_distinct() {
        let mut catalog = Catalog::default();
        catalog.register_original_bound_type(
            node("native"),
            &BoundType::Nullable(Box::new(native(NativeFacet::Int))),
        );
        catalog.register_original_bound_type(
            node("array"),
            &BoundType::Array(Box::new(native(NativeFacet::Int))),
        );
        catalog.register_original_bound_type(
            node("shadow"),
            &BoundType::Named {
                owner: BoundOwner::Source("Spliterator.OfInt".into()),
                args: vec![],
            },
        );
        assert_eq!(catalog.destinations.len(), 2);
        assert_eq!(catalog.destinations[1].slot.path, vec![0]);
        assert!(catalog.demands().is_empty());
    }
    #[test]
    fn source_view_value_transport_requires_exact_facet_and_valid_array_path() {
        let mut catalog = Catalog::default();
        catalog.register_original_bound_type(node("root"), &native(NativeFacet::Int));
        catalog.register_original_bound_type(
            node("array"),
            &BoundType::Array(Box::new(native(NativeFacet::Int))),
        );
        catalog.register_original_bound_type(node("wrong"), &native(NativeFacet::Double));
        catalog_seed(&mut catalog, "root");
        let edge = |target, path| GenericAllocationEdge {
            source: node("root"),
            source_path: vec![],
            source_argument: None,
            target: node(target),
            target_path: path,
            target_argument: None,
        };
        catalog.propagate(&[
            edge("array", vec![0]),
            edge("array", vec![0, 99]),
            edge("wrong", vec![]),
        ]);
        assert_eq!(catalog.demands().len(), 2);
        assert_eq!(catalog.demands()[1].slot.path, vec![0]);
        assert!(
            catalog.demands()[0]
                .requirement(StoragePlacement::new(true, false, true))
                .is_none()
        );
        assert_eq!(
            catalog.demands()[0]
                .requirement(StoragePlacement::default())
                .unwrap()
                .placement,
            StoragePlacement::new(true, false, false)
        );
    }
    #[test]
    fn original_native_destination_replays_real_method_namespace_and_shadow() {
        use crate::instantiated_native_ancestry::BoundHierarchy;
        fn bound(source: &str) -> BoundType {
            let unit = crate::parser::parse_java_source(source).program;
            let owner = unit
                .types
                .iter()
                .find(|owner| owner.name == "Probe")
                .unwrap();
            let method = owner
                .members
                .iter()
                .find_map(|member| match member {
                    Member::Method(method) => Some(method),
                    _ => None,
                })
                .unwrap();
            let mut hierarchy = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
            hierarchy
                .bind_original_method_type(&unit, "Probe", method, &method.params[0].ty)
                .unwrap()
        }
        let native = bound(
            "import java.util.Spliterator; class Probe { void read(Spliterator.OfInt[] values) {} }",
        );
        let shadow = bound(
            "class Spliterator { interface OfInt {} } class Probe { void read(Spliterator.OfInt[] values) {} }",
        );
        let mut catalog = Catalog::default();
        catalog.register_original_bound_type(node("native"), &native);
        catalog.register_original_bound_type(node("shadow"), &shadow);
        assert_eq!(catalog.destinations.len(), 1);
        assert_eq!(catalog.destinations[0].slot.path, vec![0]);
        assert_eq!(catalog.destinations[0].parent.facet, NativeFacet::Int);
    }
    #[test]
    fn conflicting_original_bindings_invalidate_transported_demands() {
        let mut catalog = Catalog::default();
        catalog.register_original_bound_type(node("root"), &native(NativeFacet::Int));
        catalog_seed(&mut catalog, "root");
        catalog.register_original_bound_type(node("root"), &native(NativeFacet::Double));
        assert!(catalog.destinations.is_empty());
        assert!(catalog.demands().is_empty());
        catalog.register_original_bound_type(node("root"), &native(NativeFacet::Int));
        assert!(
            catalog.destinations.is_empty(),
            "a third registration cannot restore ambiguous original authority"
        );
    }
    #[test]
    fn source_view_backend_replay_refuses_same_rust_replacement_and_changed_provider() {
        let mut catalog = Catalog::default();
        catalog_seed(&mut catalog, "root");
        let demand = &catalog.demands()[0];
        let diagnostic = format!("{demand:?}");
        assert!(
            diagnostic.len() < 2048
                && !diagnostic.contains("provider_declaration")
                && !diagnostic.contains("OriginalSyntaxIndex"),
            "demand diagnostics must retain identities, not dump the sealed AST"
        );
        let mut current = demand.provider_declaration.as_ref().clone();
        assert!(demand.matches_current_provider(&current));
        current.implements.push("UnprovedProtocol".into());
        assert!(!demand.matches_current_provider(&current));
        let mut facts = FactSet::default();
        let parent = NativeParent {
            facet: NativeFacet::Int,
            item: None,
        };
        assert!(native_backend(&parent, &facts));
        assert!(source_backend("p.Cursor", &facts));
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.util.Spliterator.OfPrimitive".into(),
                rust_type_name: "SameExistingNativeView".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            });
        assert!(!native_backend(&parent, &facts));
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "p.Cursor".into(),
                rust_type_name: "Cursor".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            });
        assert!(!source_backend("p.Cursor", &facts));
    }

    fn prepared_collector_fixture(
        source: &str,
    ) -> (
        Program,
        FactSet,
        RepresentationPlan,
        UsageFacts,
        PreparedOriginalTypeReplay,
    ) {
        let (program, facts, reps, usage, prepared) =
            crate::lower::publication_test_planning_context(
                vec![("Probe.java", source)],
                "Probe",
                "run",
            );
        (
            program.clone(),
            facts.clone(),
            reps.clone(),
            usage.clone(),
            prepared,
        )
    }

    const COLLECTOR_SOURCE: &str = r#"
import java.util.Spliterator;
import java.util.function.IntConsumer;
class Cursor implements Spliterator.OfInt {
    int remaining;
    Cursor(int count) { remaining = count; }
    public boolean tryAdvance(IntConsumer action) {
        java.util.Objects.requireNonNull(action);
        if (remaining == 0) return false;
        remaining--; action.accept(7); return true;
    }
    public void forEachRemaining(IntConsumer action) {
        java.util.Objects.requireNonNull(action);
        while (remaining > 0) { remaining--; action.accept(7); }
    }
    public Spliterator.OfInt trySplit() {
        if (remaining < 2) return null;
        int half = remaining / 2; remaining -= half; return new Cursor(half);
    }
    public long estimateSize() { return remaining; }
    public int characteristics() { return 0; }
}
class Probe {
    static Spliterator.OfInt stored;
    Spliterator.OfInt initialized = new Cursor(1);
    Probe() { Spliterator.OfInt local = new Cursor(1); stored = local; }
    static Spliterator.OfInt born() { return new Cursor(2); }
    static Spliterator.OfInt nullable(boolean missing) { return missing ? null : new Cursor(2); }
    static Spliterator.OfInt pass(Spliterator.OfInt value) { stored = value; return value; }
    static void run() {
        Spliterator.OfInt first = new Cursor(4);
        Spliterator.OfInt alias = pass(first);
        Spliterator.OfInt child = alias.trySplit();
        Spliterator.OfInt[] holder = new Spliterator.OfInt[1];
        holder[0] = new Cursor(2);
        Spliterator.OfInt[] implicit = {new Cursor(2), null};
        Spliterator.OfInt[] explicit = new Spliterator.OfInt[]{new Cursor(2), null};
    }
}
"#;

    #[test]
    fn original_source_birth_collector_tracks_storage_and_reports_native_split_selection() {
        let (program, facts, reps, usage, prepared) = prepared_collector_fixture(COLLECTOR_SOURCE);
        let state =
            collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        let collected = collect(&program, &usage, &facts, Some(&prepared), &state);
        let demands = collected.catalog.demands();
        let has = |name: &str, path: &[usize]| {
            demands.iter().any(|demand| {
                demand.slot.path == path
                    && match &demand.slot.node {
                        SignatureDependencyNode::MethodLocal { name: local, .. }
                        | SignatureDependencyNode::ConstructorLocal { name: local, .. } => {
                            local == name
                        }
                        SignatureDependencyNode::Field { field } => field.field_name == name,
                        SignatureDependencyNode::MethodReturn { method } => {
                            method.rust_name == name
                        }
                        _ => false,
                    }
            })
        };
        for (name, path) in [
            ("first", vec![]),
            ("alias", vec![]),
            ("holder", vec![0]),
            ("implicit", vec![0]),
            ("explicit", vec![0]),
            ("local", vec![]),
            ("stored", vec![]),
            ("initialized", vec![]),
            ("born", vec![]),
            ("nullable", vec![]),
        ] {
            assert!(
                has(name, &path),
                "missing actual Source lineage at {name}{path:?}: {:?}; unresolved={:?}",
                demands,
                collected.unresolved
            );
        }
        assert!(demands.iter().any(|demand| matches!(&demand.slot.node, SignatureDependencyNode::MethodParam { method, index: 0, .. } if method.rust_name == "pass")), "actual call argument must transport the retained view: {demands:?}");
        assert!(!demands.iter().any(|demand| matches!(&demand.slot.node, SignatureDependencyNode::MethodLocal { name, .. } if name == "holder") && demand.slot.path.is_empty()), "the array root must retain its separate allocation domain");
        // A native split requires the actual selected invocation descriptor;
        // ORIGINAL TYPE alone must not fabricate it. Report this integration
        // seam explicitly if the prepared resolver has no native call model.
        if has("child", &[]) {
            assert!(demands.iter().filter(|demand| matches!(&demand.slot.node, SignatureDependencyNode::MethodLocal { name, .. } if name == "child"))
                .all(|demand| demand.provider == "Cursor"));
            assert!(
                collected
                    .nullable_split_results
                    .iter()
                    .any(|slot| matches!(&slot.node,
                SignatureDependencyNode::MethodLocal { name, .. } if name == "child")),
                "produced Split must keep its optional carrier"
            );
        } else {
            assert!(
                collected
                    .unresolved
                    .iter()
                    .any(|reason| reason.contains("selected native split")),
                "missing child lineage needs an explicit descriptor refusal: {:?}",
                collected.unresolved
            );
            eprintln!(
                "NATIVE_SPLIT_INGRESS_PENDING_ACTUAL_DESCRIPTOR: {:?}",
                collected.unresolved
            );
        }
    }

    #[test]
    fn original_source_birth_collector_refuses_mutated_new_and_provider_body() {
        let (mut program, facts, reps, usage, prepared) =
            prepared_collector_fixture(COLLECTOR_SOURCE);
        let pristine = program.clone();
        let owner = program
            .types
            .iter_mut()
            .find(|owner| owner.name == "Probe")
            .unwrap();
        let method = owner
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "born" => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(Expr::New { args, .. })) =
            &mut method.body.as_mut().unwrap().statements[0]
        else {
            panic!("original constructor return")
        };
        args[0] = Expr::Literal(Literal::Int(99));
        let state =
            collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        let collected = collect(&program, &usage, &facts, Some(&prepared), &state);
        assert!(!collected.catalog.demands().iter().any(|demand| matches!(&demand.slot.node, SignatureDependencyNode::MethodReturn { method } if method.rust_name == "born")));
        assert!(
            collected
                .unresolved
                .iter()
                .any(|reason| reason.contains("constructor replay")),
            "changed args must have an explicit refusal: {:?}",
            collected.unresolved
        );
        let cursor = program
            .types
            .iter_mut()
            .find(|owner| owner.name == "Cursor")
            .unwrap();
        let ctor = cursor
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        ctor.body.as_mut().unwrap().statements.push(Stmt::Assign {
            target: Expr::Var("remaining".into(), Default::default()),
            value: Expr::Literal(Literal::Int(99)),
        });
        let state =
            collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        let collected = collect(&program, &usage, &facts, Some(&prepared), &state);
        assert!(
            collected.catalog.demands().is_empty(),
            "a changed original constructor body cannot seed any provider birth: {:?}",
            collected.catalog.demands()
        );
        program = pristine;
        let cursor = program
            .types
            .iter_mut()
            .find(|owner| owner.name == "Cursor")
            .unwrap();
        let ctor = cursor
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        assert!(
            ctor.params[0].binding.is_some(),
            "actual resolved body owns its parameter identity"
        );
        ctor.params[0].binding = Some(BindingId::new(BindingKind::Param, "count", 99));
        let state =
            collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        let collected = collect(&program, &usage, &facts, Some(&prepared), &state);
        assert!(
            collected.catalog.demands().is_empty(),
            "changed current BindingId must be rejected, not erased: {:?}",
            collected.catalog.demands()
        );
    }

    #[test]
    fn unproved_iterator_producer_blocks_source_layout_promotion_across_real_aliases() {
        let mut catalog = Catalog::default();
        catalog.register_original_bound_type(node("source"), &native(NativeFacet::Int));
        catalog.register_original_bound_type(node("mixed"), &native(NativeFacet::Int));
        catalog_seed(&mut catalog, "source");
        catalog.unproved_producer(NativeSlotKey {
            node: node("mixed"),
            path: vec![],
        });
        let edge = |source, target| GenericAllocationEdge {
            source: node(source),
            source_path: vec![],
            source_argument: None,
            target: node(target),
            target_path: vec![],
            target_argument: None,
        };
        catalog.propagate(&[edge("source", "mixed"), edge("mixed", "source")]);
        assert!(
            catalog.demands().is_empty(),
            "a mixed iterator/SOURCE domain needs an actual interoperable carrier, not a SOURCE layout stamp"
        );
        assert_eq!(catalog.unproved_producers.len(), 2);
        let source = COLLECTOR_SOURCE.replace("static void run()", r#"
            static Spliterator.OfInt choose(boolean b, Spliterator.OfInt x) { return b ? new Cursor(2) : x; }
            static Spliterator.OfInt identity(Spliterator.OfInt x) { return x; }
            static Spliterator.OfInt chooseCall(boolean b, Spliterator.OfInt x) { return b ? new Cursor(2) : identity(x); }
            static Spliterator.OfInt mutual(boolean b, Spliterator.OfInt x) {
                Spliterator.OfInt a = b ? new Cursor(2) : x;
                Spliterator.OfInt c = b ? new Cursor(2) : x;
                return b ? a : c;
            }
            static void unknownArray(Spliterator.OfInt x) { Spliterator.OfInt[] mixed = {new Cursor(2), x}; }
            static void run()"#);
        let (program, facts, reps, usage, prepared) = prepared_collector_fixture(&source);
        let state =
            collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        let collected = collect(&program, &usage, &facts, Some(&prepared), &state);
        for name in ["choose", "choose_call", "mutual", "unknown_array"] {
            assert!(
                !collected
                    .catalog
                    .demands()
                    .iter()
                    .any(|demand| match &demand.slot.node {
                        SignatureDependencyNode::MethodReturn { method }
                        | SignatureDependencyNode::MethodLocal { method, .. }
                        | SignatureDependencyNode::MethodParam { method, .. } =>
                            method.rust_name == name,
                        _ => false,
                    }),
                "a fresh branch cannot certify unknown alias/call inputs, even through another destination: {name}"
            );
        }
        assert!(
            collected
                .unresolved
                .iter()
                .any(|reason| reason.contains("conditional alias has no independent"))
        );
        assert!(
            collected
                .unresolved
                .iter()
                .any(|reason| reason.contains("conditional call has no independent"))
        );
        assert!(
            collected
                .unresolved
                .iter()
                .any(|reason| reason.contains("array alias has no independent"))
        );
    }

    #[test]
    fn actual_native_int_fixture_replays_split_family_and_implicit_array_children() {
        let source =
            include_str!("../tests/fixtures/native_int_spliterator/NativeIntSpliteratorProbe.java");
        let (program, facts, reps, usage, prepared) =
            crate::lower::publication_test_planning_context(
                vec![("NativeIntSpliteratorProbe.java", source)],
                "NativeIntSpliteratorProbe",
                "run",
            );
        let state = collect_signature_constraints_with_representations(program, reps, usage, facts);
        let collected = collect(program, usage, facts, Some(&prepared), &state);
        let local = |name: &str| {
            state
                .original_storage_origins
                .iter()
                .find_map(|(node, origin)| match node {
                    SignatureDependencyNode::MethodLocal { method, .. }
                        if method.rust_name == "run"
                            && origin.declaration().original_name() == name =>
                    {
                        Some(node.clone())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("exact original fixture local {name}"))
        };
        let child = NativeSlotKey {
            node: local("child"),
            path: vec![],
        };
        let holder = NativeSlotKey {
            node: local("holder"),
            path: vec![0],
        };
        for slot in [&child, &holder] {
            assert!(
                collected
                    .catalog
                    .demands()
                    .iter()
                    .any(|demand| demand.slot == *slot),
                "actual NativeInt fixture lacks proved demand {slot:?}; demands={:?}; unresolved={:?}",
                collected.catalog.demands(),
                collected.unresolved
            );
        }
        assert!(
            collected.nullable_split_results.contains(&child),
            "Split result remains nullable independently of its parent"
        );
        assert!(
            !collected
                .catalog
                .demands()
                .iter()
                .any(|demand| demand.slot.node == holder.node && demand.slot.path.is_empty()),
            "array root must not become a native operation header"
        );

        // Demand collection alone cannot prove the declaration ABI: the array
        // root renderer must retain the same solved child carrier used by an
        // actual element read and by the initializer.
        let (_, _, solved_facts, solved_reps, signatures, _) =
            crate::lower::publication_test_context(
                vec![("NativeIntSpliteratorProbe.java", source)],
                "NativeIntSpliteratorProbe",
                "run",
            );
        let crate::plan_contracts::SlotResolution::Resolved(holder_root) =
            signatures.native_contract_shape(&holder.node)
        else {
            panic!("actual holder binding has no unique solved local shape")
        };
        let element = crate::shape_projection::native_collection_stored_child_shape(
            holder_root,
            0,
            solved_facts,
            solved_reps,
        )
        .expect("actual holder's solved storage child");
        assert!(
            element.optional_element_type().is_some(),
            "reference-array storage must preserve Java null independently of the selected native view"
        );
        let render = |shape: &RustSlotShape| {
            crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                shape,
                solved_facts,
                solved_reps,
            )
        };
        let root_rust = render(holder_root);
        let element_rust = render(&element);
        fn array_element(ty: &crate::rust_ir::RustType) -> Option<&crate::rust_ir::RustType> {
            use crate::rust_ir::RustType;
            match ty {
                RustType::Vec(element) => Some(element),
                RustType::Option(inner) | RustType::Ref { inner, .. } => array_element(inner),
                RustType::Generic { base, args }
                    if matches!(
                        base.as_str(),
                        "std::rc::Rc"
                            | "std::cell::RefCell"
                            | "std::sync::Arc"
                            | "std::sync::Mutex"
                    ) && args.len() == 1 =>
                {
                    array_element(&args[0])
                }
                _ => None,
            }
        }
        let root_text = crate::emit::emit_type(&root_rust);
        assert!(root_text.contains("JavaLocalSpliterator<"), "{root_text}");
        assert!(!root_text.contains("Spliterator_OfInt"), "{root_text}");
        let Some(crate::rust_ir::RustType::Option(payload)) = array_element(&root_rust) else {
            panic!("actual holder Vec element must retain its Java null shell: {root_text}")
        };
        assert!(
            crate::emit::emit_type(payload).starts_with("JavaLocalSpliterator<"),
            "the nullable array child must contain the owning native view: {root_text}"
        );
        assert_eq!(
            array_element(&root_rust),
            Some(&element_rust),
            "solved holder declaration and actual stored child must have one ABI: {root_text}"
        );

        let mut changed = program.clone();
        fn mutate_split(types: &mut [TypeDecl]) -> bool {
            for owner in types {
                if owner
                    .source_names
                    .as_ref()
                    .is_some_and(|names| names.canonical == "NativeIntSpliteratorProbe.Cursor")
                {
                    let split = owner
                        .members
                        .iter_mut()
                        .find_map(|member| match member {
                            Member::Method(method) if method.name == "trySplit" => Some(method),
                            _ => None,
                        })
                        .unwrap();
                    let Stmt::Return(Some(Expr::New { args, .. })) =
                        split.body.as_mut().unwrap().statements.last_mut().unwrap()
                    else {
                        panic!("actual split's original New return")
                    };
                    args[0] = Expr::Literal(Literal::Long(99));
                    return true;
                }
                for member in &mut owner.members {
                    if let Member::Type(child) = member {
                        if mutate_split(std::slice::from_mut(child)) {
                            return true;
                        }
                    }
                }
            }
            false
        }
        assert!(mutate_split(&mut changed.types));
        let state =
            collect_signature_constraints_with_representations(&changed, reps, usage, facts);
        let rejected = collect(&changed, usage, facts, Some(&prepared), &state);
        assert!(
            !rejected
                .catalog
                .demands()
                .iter()
                .any(|demand| demand.slot == child),
            "qualified New replay must still reject changed split arguments/body"
        );
    }

    #[test]
    #[ignore = "planning diagnostic: needs an authenticated exact staged RNG8 + stream observer packet"]
    fn original_full_rng_stream_packet_requires_actual_source_ingress_lineages() {
        use sha2::Digest;
        use std::path::{Path, PathBuf};
        fn java_files(root: &Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(root).unwrap() {
                let entry = entry.unwrap();
                let kind = entry.file_type().unwrap();
                assert!(
                    !kind.is_symlink(),
                    "diagnostic packet cannot borrow mutable symlink inputs"
                );
                if kind.is_dir() {
                    java_files(&entry.path(), out);
                } else if entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "java")
                {
                    out.push(entry.path());
                }
            }
        }
        let root = PathBuf::from(
            std::env::var_os("RNG_STREAM_DIAGNOSTIC_SOURCE_ROOT")
                .expect("explicit authenticated staged9 RNG_STREAM_DIAGNOSTIC_SOURCE_ROOT"),
        );
        assert!(
            root.is_absolute(),
            "diagnostic source root must be explicit and absolute"
        );
        let mut paths = Vec::new();
        java_files(&root, &mut paths);
        paths.sort();
        let mut names = paths
            .iter()
            .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        names.sort();
        assert_eq!(
            names,
            [
                "ClientApiStreamOracle.java",
                "JumpableUniformRandomProvider.java",
                "LongJumpableUniformRandomProvider.java",
                "RandomProviderState.java",
                "RestorableUniformRandomProvider.java",
                "SplittableUniformRandomProvider.java",
                "UniformRandomProvider.java",
                "UniformRandomProviderSupport.java",
                "package-info.java"
            ]
        );
        let rows = paths
            .iter()
            .map(|path| {
                (
                    path.to_string_lossy().into_owned(),
                    std::fs::read_to_string(path).unwrap(),
                )
            })
            .collect::<Vec<_>>();
        for (path, source) in &rows {
            eprintln!(
                "RNG_STREAM_PLANNING_INPUT {} {:x}",
                path,
                sha2::Sha256::digest(source.as_bytes())
            );
        }
        // The maintained helper writes its own isolated input copy. Supply
        // basenames, never absolute staged paths (Path::join would escape its
        // scratch root and overwrite the guarded originals).
        let inputs = rows
            .iter()
            .zip(&paths)
            .map(|((_, source), path)| {
                (path.file_name().unwrap().to_str().unwrap(), source.as_str())
            })
            .collect();
        // Existing helper selects by emitted method spelling after resolving
        // the exact original SOURCE owner; it does not accept camelCase here.
        let (program, facts, reps, usage, prepared) =
            crate::lower::publication_test_planning_context(
                inputs,
                "org.apache.commons.rng.ClientApiStreamOracle",
                "cursor_metadata",
            );
        let state = collect_signature_constraints_with_representations(program, reps, usage, facts);
        let collected = collect(program, usage, facts, Some(&prepared), &state);
        for reason in &collected.unresolved {
            eprintln!("RNG_STREAM_INGRESS_REFUSAL {reason}");
        }
        for demand in collected.catalog.demands() {
            eprintln!(
                "RNG_STREAM_INGRESS_DEMAND {:?} provider={} original={}",
                demand.slot, demand.provider, demand.original_provider
            );
        }
        let owners = source_types(program)
            .into_iter()
            .filter(|owner| {
                owner.source_names.as_ref().is_some_and(|names| {
                    names.canonical == "org.apache.commons.rng.ClientApiStreamOracle"
                })
            })
            .collect::<Vec<_>>();
        let [owner] = owners.as_slice() else {
            panic!("exact original observer owner must be unique")
        };
        let mut missing = Vec::new();
        for (method_name, local_name, path) in [
            ("cursorMetadata", "ints", vec![]),
            ("cursorMetadata", "longs", vec![]),
            ("cursorMetadata", "doubles", vec![]),
            ("cursorMetadata", "refs", vec![]),
            ("abruptCommitsAndReentry", "holder", vec![0]),
        ] {
            let methods = owner
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Method(method)
                        if method
                            .original_type_context
                            .as_ref()
                            .and_then(|index| {
                                index.named_declaration_at(method.span, "method_declaration")
                            })
                            .is_some_and(|id| id.original_name() == method_name) =>
                    {
                        Some(method)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let [method] = methods.as_slice() else {
                panic!("exact original observer method must be unique: {method_name}")
            };
            let key = MethodKey::source_method(owner, method);
            let nodes = state
                .original_storage_origins
                .iter()
                .filter_map(|(node, origin)| match node {
                    SignatureDependencyNode::MethodLocal { method, .. }
                        if method == &key && origin.declaration().original_name() == local_name =>
                    {
                        Some(node)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let [node] = nodes.as_slice() else {
                panic!(
                    "exact original local must have one indexed storage node: {method_name}/{local_name}"
                )
            };
            let required = NativeSlotKey {
                node: (*node).clone(),
                path,
            };
            if !collected
                .catalog
                .demands()
                .iter()
                .any(|demand| demand.slot == required)
            {
                missing.push(required);
            }
        }
        for ((path, source), original_path) in rows.iter().zip(&paths) {
            assert_eq!(
                std::fs::read(original_path).unwrap(),
                source.as_bytes(),
                "planning input changed: {path}"
            );
        }
        eprintln!("RNG_STREAM_PLANNING_ONLY_NOT_EMISSION_OR_ACCEPTANCE missing={missing:?}");
        assert!(
            missing.is_empty(),
            "actual staged SOURCE constructor/New/array-cell ingress remains unproved: {missing:?}"
        );
    }

    #[test]
    fn original_nested_provider_header_requires_exact_ingress_replay() {
        let source = r#"
import java.util.Spliterator;
import java.util.function.IntConsumer;
class Host {
    static class Bounds { int remaining; Bounds(int n) { remaining = n; } }
    static class Cursor extends Bounds implements Spliterator.OfInt {
        Cursor(int n) { super(n); }
        public Spliterator.OfInt trySplit() { return null; }
        public boolean tryAdvance(IntConsumer action) {
            java.util.Objects.requireNonNull(action);
            if (remaining == 0) return false;
            remaining--; action.accept(7); return true;
        }
        public void forEachRemaining(IntConsumer action) {
            java.util.Objects.requireNonNull(action);
            while (remaining > 0) { remaining--; action.accept(7); }
        }
        public long estimateSize() { return remaining; }
        public int characteristics() { return 0; }
    }
}
class Probe {
    static Spliterator.OfInt born() { return new Host.Cursor(2); }
    static void run() {}
}
"#;
        let (program, facts, reps, usage, prepared) = prepared_collector_fixture(source);
        let state =
            collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        let collected = collect(&program, &usage, &facts, Some(&prepared), &state);
        for reason in &collected.unresolved {
            eprintln!("NESTED_SOURCE_INGRESS_REFUSAL {reason}");
        }
        for demand in collected.catalog.demands() {
            eprintln!(
                "NESTED_SOURCE_INGRESS_DEMAND {:?} provider={}",
                demand.slot, demand.provider
            );
        }
        let slot = state
            .original_storage_origins
            .iter()
            .find_map(|(node, origin)| match node {
                SignatureDependencyNode::MethodReturn { .. }
                    if origin.declaration().original_name() == "born" =>
                {
                    Some(node)
                }
                _ => None,
            })
            .expect("exact original born return slot");
        assert!(
            collected
                .catalog
                .demands()
                .iter()
                .any(|demand| demand.slot.node == *slot && demand.slot.path.is_empty()),
            "nested immutable header qualification still needs a proved replay; see fieldwise SOURCE_INGRESS_PROVIDER_HEADER_DETAIL and {:?}",
            collected.unresolved
        );
        // Pure header controls replay the immutable selected parent, not a
        // member-scope rebind of its original short spelling.
        let raw = crate::parser::parse_java_source("class Host { static class Bounds<T> {} static class Cursor extends Bounds<int[]> {} } class Shadow { static class Bounds<T> {} }").program;
        let hierarchy =
            crate::instantiated_native_ancestry::BoundHierarchy::bind_original_units(&[&raw])
                .unwrap();
        let original = source_types(&raw)
            .into_iter()
            .find(|owner| {
                owner
                    .source_names
                    .as_ref()
                    .is_some_and(|names| names.canonical == "Host.Cursor")
            })
            .unwrap();
        let mut qualified = original.clone();
        qualified.extends = Some("Host.Bounds<int[]>".into());
        assert!(original_provider_parents_match(
            &qualified, original, &raw, &raw, &hierarchy
        ));
        for wrong in [
            "Shadow.Bounds<int[]>",
            "foreign.Host.Bounds<int[]>",
            "Host.Bounds<long[]>",
        ] {
            let mut changed = qualified.clone();
            changed.extends = Some(wrong.into());
            assert!(
                !original_provider_parents_match(&changed, original, &raw, &raw, &hierarchy),
                "changed parent/arguments must refuse: {wrong}"
            );
        }
        let mut relation = qualified.clone();
        relation.extends = None;
        relation.implements.push("Host.Bounds<int[]>".into());
        assert!(!original_provider_parents_match(
            &relation, original, &raw, &raw, &hierarchy
        ));
        let mut identities = raw.clone();
        let foreign_id = source_types(&identities)
            .into_iter()
            .find(|owner| {
                owner
                    .source_names
                    .as_ref()
                    .is_some_and(|names| names.canonical == "Shadow.Bounds")
            })
            .unwrap()
            .original_declaration
            .clone();
        fn change_parent_identity(
            types: &mut [TypeDecl],
            id: &Option<crate::original_java_authority::OriginalDeclarationId>,
        ) {
            for owner in types {
                if owner
                    .source_names
                    .as_ref()
                    .is_some_and(|names| names.canonical == "Host.Bounds")
                {
                    owner.original_declaration = id.clone();
                    owner.source_names.as_mut().unwrap().original_declaration = id.clone();
                }
                for member in &mut owner.members {
                    if let Member::Type(child) = member {
                        change_parent_identity(std::slice::from_mut(child), id);
                    }
                }
            }
        }
        change_parent_identity(&mut identities.types, &foreign_id);
        assert!(
            !original_provider_parents_match(&qualified, original, &raw, &identities, &hierarchy),
            "copied canonical spelling cannot borrow another original declaration"
        );
    }
}
