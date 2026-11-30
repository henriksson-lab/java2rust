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

/// Exact concrete SOURCE storage is provenance transit only. Its Java/Rust
/// payload is never a native allocation position merely because it reaches
/// a separately bound platform view.
#[derive(Clone, Debug, PartialEq)]
struct SourceTransit {
    slot: NativeSlotKey,
    provider: Arc<TypeDecl>,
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
    transits: Vec<SourceTransit>,
    transit_origins: Vec<Demand>,
    null_origins: Vec<NativeSlotKey>,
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
        self.transit_origins.retain(|demand| demand.slot != slot);
        self.null_origins.retain(|origin| origin != &slot);
        if !self.unproved_producers.contains(&slot) {
            self.unproved_producers.push(slot);
        }
    }
    fn unproved_subtree(&mut self, root:&NativeSlotKey) {
        let slots=self.destinations.iter().map(|row|&row.slot).chain(self.transits.iter().map(|row|&row.slot))
            .filter(|slot|slot.node==root.node&&slot.path.starts_with(&root.path)).cloned().collect::<Vec<_>>();
        for slot in slots {self.unproved_producer(slot);}
    }
    fn contains_slot(&self, slot:&NativeSlotKey)->bool {
        self.destinations.iter().any(|row|row.slot==*slot)
            || self.transits.iter().any(|row|row.slot==*slot)
    }
    fn has_slot_under(&self,slot:&NativeSlotKey)->bool {
        self.destinations.iter().map(|row|&row.slot).chain(self.transits.iter().map(|row|&row.slot))
            .any(|row|row.node==slot.node && row.path.starts_with(&slot.path))
    }
    fn receives(&self,slot:&NativeSlotKey,origin:&Demand)->bool {
        self.destinations.iter().any(|row|row.slot==*slot && row.parent==origin.parent)
            || self.transits.iter().any(|row|row.slot==*slot && row.parent==origin.parent
                && row.provider.as_ref()==origin.provider_declaration.as_ref())
    }
    fn push_origin(&mut self,origin:Demand)->bool {
        let destination=if self.destinations.iter().any(|row|row.slot==origin.slot && row.parent==origin.parent) {
            &mut self.demands
        } else {&mut self.transit_origins};
        if destination.contains(&origin){false}else{destination.push(origin);true}
    }
    fn record_null(&mut self,slot:&NativeSlotKey){
        if !self.unproved_producers.contains(slot) && !self.null_origins.contains(slot){self.null_origins.push(slot.clone());}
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
            self.transit_origins.clear();
            self.transits.retain(|row|row.slot.node!=node);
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

    fn register_source_transits(
        &mut self,program:&Program,prepared:&PreparedOriginalTypeReplay,
        hierarchy:&crate::instantiated_native_ancestry::BoundHierarchy,
        plans:&[SourceSpliteratorProtocolPlan],facts:&FactSet,
    ) {
        fn leaves<'a>(bound:&'a BoundType,path:&mut Vec<usize>,out:&mut Vec<(Vec<usize>,&'a str)>){
            match bound {
                BoundType::Nullable(inner)=>leaves(inner,path,out),
                BoundType::Array(inner)=>{path.push(0);leaves(inner,path,out);path.pop();},
                BoundType::Named{owner:BoundOwner::Source(owner),args} if args.is_empty()=>out.push((path.clone(),owner)),
                _=>{},
            }
        }
        for (node,bound) in &self.bindings {
            if self.conflicting.contains(node){continue;}
            let mut bound_leaves=Vec::new();leaves(bound,&mut Vec::new(),&mut bound_leaves);
            for (path,original_owner) in bound_leaves {
                let candidates=plans.iter().filter(|plan|plan.ancestry.original_owner==original_owner).collect::<Vec<_>>();
                let [plan]=candidates.as_slice() else{continue;};
                let current=source_types(program).into_iter().filter(|ty|ty.name==plan.owner).collect::<Vec<_>>();
                let [current]=current.as_slice() else{continue;};
                if current.kind!=TypeKind::Class || !current.type_params.is_empty()
                    ||current.modifiers.contains(&Modifier::Abstract){continue;}
                let saved=prepared.units().iter().flat_map(|unit|source_types(unit).into_iter().map(move |ty|(unit,ty)))
                    .filter(|(_,ty)|ty.source_names.as_ref().is_some_and(|names|names.canonical==original_owner)).collect::<Vec<_>>();
                let [(unit,saved)]=saved.as_slice() else{continue;};
                if current.source_names!=saved.source_names ||current.original_declaration!=saved.original_declaration
                    ||current.kind!=saved.kind ||current.modifiers!=saved.modifiers
                    ||current.type_params!=saved.type_params ||current.type_param_bounds!=saved.type_param_bounds
                    ||!original_provider_parents_match(current,saved,unit,program,prepared.namespace(),hierarchy){continue;}
                let kind=plan.native_split.as_ref().and_then(crate::java_spliterator_shape::NativeSpliteratorKind::for_java_type);
                let facet=match kind {
                    Some(crate::java_spliterator_shape::NativeSpliteratorKind::Object)=>NativeFacet::Object,
                    Some(crate::java_spliterator_shape::NativeSpliteratorKind::Int)=>NativeFacet::Int,
                    Some(crate::java_spliterator_shape::NativeSpliteratorKind::Long)=>NativeFacet::Long,
                    Some(crate::java_spliterator_shape::NativeSpliteratorKind::Double)=>NativeFacet::Double,
                    None=>continue,
                };
                let parents=plan.ancestry.native_parents.iter().filter(|parent|parent.facet==facet).collect::<Vec<_>>();
                let [parent]=parents.as_slice() else{continue;};
                if !protocol_matches(plan,parent,facts){continue;}
                let snapshot=self.transits.iter().find(|row|row.provider.as_ref()==*current)
                    .map(|row|Arc::clone(&row.provider)).unwrap_or_else(||Arc::new((*current).clone()));
                self.transits.push(SourceTransit{slot:NativeSlotKey{node:node.clone(),path},provider:snapshot,parent:(*parent).clone()});
            }
        }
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
        let parent = self.destinations.iter().find(|row| &row.slot == slot).map(|row|row.parent.clone())
            .or_else(||self.transits.iter().find(|row|&row.slot==slot && row.provider.as_ref()==provider).map(|row|row.parent.clone()));
        let Some(parent) = parent else {
            return false;
        };
        if provider.name != plan.owner
            || provider
                .source_names
                .as_ref()
                .is_none_or(|names| names.canonical != plan.ancestry.original_owner)
            || !protocol_matches(plan, &parent, facts)
        {
            return false;
        }
        let snapshot = self
            .demands
            .iter().chain(&self.transit_origins)
            .find(|demand| demand.matches_current_provider(provider))
            .map(|demand| demand.provider_declaration.clone())
            .unwrap_or_else(|| Arc::new(provider.clone()));
        let demand = Demand {
            slot: slot.clone(),
            provider: plan.owner.clone(),
            original_provider: plan.ancestry.original_owner.clone(),
            ancestry: plan.ancestry.clone(),
            parent,
            provider_declaration: snapshot,
        };
        self.push_origin(demand);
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
                    if self.contains_slot(&slot)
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
            for demand in self.demands.iter().chain(&self.transit_origins) {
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
                    if !self.receives(&slot,demand) {
                        continue;
                    }
                    let mut next = demand.clone();
                    next.slot = slot;
                    if !self.demands.contains(&next) && !self.transit_origins.contains(&next) && !added.contains(&next) {
                        added.push(next);
                    }
                }
            }
            let mut nulls=Vec::new();
            for source in &self.null_origins {
                for edge in value_edges {
                    if edge.source!=source.node || !source.path.starts_with(&edge.source_path){continue;}
                    let mut path=edge.target_path.clone();path.extend_from_slice(&source.path[edge.source_path.len()..]);
                    let target=NativeSlotKey{node:edge.target.clone(),path};
                    if self.contains_slot(&target) && !self.unproved_producers.contains(&target)
                        &&!self.null_origins.contains(&target)&&!nulls.contains(&target){nulls.push(target);}
                }
            }
            if added.is_empty() && nulls.is_empty() {
                break;
            }
            for origin in added {self.push_origin(origin);}
            self.null_origins.extend(nulls);
        }
    }

    /// A known sibling birth cannot certify an unknown reference flowing into
    /// the same storage. Provenance follows directed value edges, independently
    /// of the symmetric allocation/nullability solver.
    fn reject_unproved_inputs(&mut self,edges:&[GenericAllocationEdge]) {
        loop {
            let mut blocked=Vec::new();
            for edge in edges {
                let sources=self.transits.iter().map(|row|&row.slot)
                    .chain(self.destinations.iter().map(|row|&row.slot));
                for source in sources {
                    if source.node!=edge.source ||!source.path.starts_with(&edge.source_path){continue;}
                    let mut path=edge.target_path.clone();path.extend_from_slice(&source.path[edge.source_path.len()..]);
                    let target=NativeSlotKey{node:edge.target.clone(),path};
                    if !self.contains_slot(&target)||self.unproved_producers.contains(&target){continue;}
                    let proved=self.demands.iter().chain(&self.transit_origins).any(|origin|origin.slot==*source)
                        ||self.null_origins.contains(source);
                    if !proved && !blocked.contains(&target){blocked.push(target);}
                }
            }
            if blocked.is_empty(){break;}
            for slot in blocked {self.unproved_producer(slot);}
            self.propagate(edges);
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
pub(super) fn same_original_expression(a: &Expr, b: &Expr) -> bool {
    let (mut a, mut b) = (a.clone(), b.clone());
    clear_resolution_expr(&mut a);
    clear_resolution_expr(&mut b);
    a == b
}

/// A closed ORIGINAL type descriptor, not a spelling lookup in the caller.
/// Binders, unknown erasures and wildcard-dependent input inference decline.
fn closed_callback_java_type(bound: &BoundType) -> Option<JavaType> {
    Some(match bound {
        BoundType::Named {
            owner: BoundOwner::Source(name) | BoundOwner::External(name),
            args,
        } => JavaType::Named {
            name: name.clone(),
            args: args
                .iter()
                .map(closed_callback_java_type)
                .collect::<Option<Vec<_>>>()?,
        },
        BoundType::Array(inner) => JavaType::Array(Box::new(closed_callback_java_type(inner)?)),
        BoundType::Nullable(inner) => {
            crate::types::nullable_java_type(closed_callback_java_type(inner)?)
        }
        BoundType::Atom(ty @ JavaType::Primitive(_)) => ty.clone(),
        _ => return None,
    })
}

/// Replay only resolver-inserted types of originally implicit parameters.
/// The formal belongs to the already authenticated original SOURCE ctor;
/// inferred raw input names therefore remain in that provider's TYPE scope.
fn replay_constructor_callback_annotations(
    current_args: &[Expr],
    original_args: &mut [Expr],
    formal_params: &[Param],
    provider_unit: &Program,
    provider_owner: &str,
    hierarchy: &crate::instantiated_native_ancestry::BoundHierarchy,
    facts: &FactSet,
) -> Option<()> {
    if current_args.len() != original_args.len() || current_args.len() != formal_params.len() {
        return None;
    }
    for ((current, original), formal) in current_args.iter().zip(original_args).zip(formal_params) {
        let (
            Expr::Lambda { params, .. },
            Expr::Lambda {
                params: saved_params,
                ..
            },
        ) = (current, &mut *original)
        else {
            continue;
        };
        if !saved_params
            .iter()
            .zip(params)
            .any(|(saved, current)| saved.ty.is_none() && current.ty.is_some())
        {
            continue;
        }
        let bound = hierarchy
            .bind_original_type(provider_unit, provider_owner, &formal.ty)
            .ok()?;
        let BoundType::Named {
            owner: BoundOwner::External(native_owner),
            ..
        } = &bound
        else {
            return None;
        };
        if !native_owner.starts_with("java.util.function.")
            || !crate::native_operation_backend::default_owner(native_owner, facts)
            || !crate::native_operation_backend::default_owner(
                native_owner.rsplit('.').next()?,
                facts,
            )
        {
            return None;
        }
        let canonical_formal = closed_callback_java_type(&bound)?;
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        let sam = effective.native_functional_carrier(&canonical_formal)?;
        let (
            JavaType::Named {
                args: canonical_args,
                ..
            },
            JavaType::Named { args: raw_args, .. },
        ) = (&canonical_formal, &formal.ty)
        else {
            return None;
        };
        let canonical_inputs = sam.input_types(canonical_args)?;
        let raw_inputs = sam.input_types(raw_args)?;
        for owner in [native_owner.as_str(), native_owner.rsplit('.').next()?] {
            if !crate::native_operation_backend::default_member(
                owner,
                sam.method(),
                raw_inputs.len(),
                &raw_inputs,
                facts,
            ) {
                return None;
            }
        }
        if params.len() != saved_params.len()
            || params.len() != raw_inputs.len()
            || params.len() != canonical_inputs.len()
        {
            return None;
        }
        for (((current, saved), raw_input), canonical_input) in params
            .iter()
            .zip(saved_params)
            .zip(raw_inputs)
            .zip(canonical_inputs)
        {
            if saved.ty.is_some() {
                continue;
            }
            if current.ty.as_ref() != Some(&raw_input) {
                return None;
            }
            let original_input = hierarchy
                .bind_original_type(provider_unit, provider_owner, &raw_input)
                .ok()?;
            if closed_callback_java_type(&original_input)? != canonical_input {
                return None;
            }
            saved.ty = Some(raw_input);
        }
    }
    Some(())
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

/// Qualification can replay an already selected ORIGINAL owner, never select
/// a new owner by rebinding a short name in the merged/member namespace.
fn original_parent_owner_matches(
    current: &str, saved: &str, bound: &BoundOwner,
    program: &Program, original_namespace: &Program,
) -> bool {
    if current == saved { return true; }
    match bound {
        BoundOwner::Source(expected) => {
            let actual = source_types(program).into_iter().filter(|ty| {
                ty.name == current || ty.source_names.as_ref().is_some_and(|n| n.canonical == current)
            }).collect::<Vec<_>>();
            let original = source_types(original_namespace).into_iter().filter(|ty| {
                ty.source_names.as_ref().is_some_and(|n| n.canonical == *expected)
            }).collect::<Vec<_>>();
            let ([actual], [original]) = (actual.as_slice(), original.as_slice()) else { return false; };
            actual.source_names.as_ref().is_some_and(|n| n.canonical == *expected
                && n.original_declaration.as_ref().is_some_and(|id| id.matches_type_declaration(actual)))
                && actual.source_names == original.source_names
                && actual.original_declaration == original.original_declaration
                && actual.kind == original.kind
        }
        BoundOwner::Native(facet) => current == match facet {
            NativeFacet::Object => "java.util.Spliterator",
            NativeFacet::OfPrimitive => "java.util.Spliterator.OfPrimitive",
            NativeFacet::Int => "java.util.Spliterator.OfInt",
            NativeFacet::Long => "java.util.Spliterator.OfLong",
            NativeFacet::Double => "java.util.Spliterator.OfDouble",
        },
        BoundOwner::External(expected) => current == expected,
    }
}

fn original_parent_argument_matches(
    current: &JavaType, saved: &JavaType, bound: &BoundType,
    program: &Program, original_namespace: &Program,
) -> bool {
    // Identical syntax retains the original scoped binder/atom witness. Only
    // nominal qualification is projected; shells, variance and rank stay exact.
    if current == saved { return true; }
    match (current, saved, bound) {
        (JavaType::Named { name: cn, args: ca }, JavaType::Named { name: sn, args: sa },
            BoundType::Named { owner, args: ba }) => {
            ca.len() == sa.len() && ca.len() == ba.len()
                && original_parent_owner_matches(cn, sn, owner, program, original_namespace)
                && ca.iter().zip(sa).zip(ba).all(|((c,s),b)|
                    original_parent_argument_matches(c,s,b,program,original_namespace))
        }
        (JavaType::Array(c), JavaType::Array(s), BoundType::Array(b))
        | (JavaType::Nullable(c), JavaType::Nullable(s), BoundType::Nullable(b)) =>
            original_parent_argument_matches(c,s,b,program,original_namespace),
        (JavaType::Intersection(c), JavaType::Intersection(s), BoundType::Intersection(b)) =>
            c.len() == s.len() && c.len() == b.len() && c.iter().zip(s).zip(b).all(|((c,s),b)|
                original_parent_argument_matches(c,s,b,program,original_namespace)),
        (JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(c))),
         JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(s))),
         BoundType::Wildcard { is_super:false, bound:Some(b) })
        | (JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(c))),
           JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(s))),
           BoundType::Wildcard { is_super:true, bound:Some(b) }) =>
            original_parent_argument_matches(c,s,b,program,original_namespace),
        _ => false,
    }
}

/// The saved parent's binding was selected in ORIGINAL header scope. Its
/// immutable namespace is used only as a declaration census, never for rebind.
fn original_provider_parents_match(
    current: &TypeDecl, saved: &TypeDecl, saved_unit: &Program,
    program: &Program, original_namespace: &Program,
    hierarchy: &crate::instantiated_native_ancestry::BoundHierarchy,
) -> bool {
    if current.extends.is_some() != saved.extends.is_some()
        || current.implements.len() != saved.implements.len() { return false; }
    let Some(names) = &saved.source_names else { return false; };
    for (position, (current, saved)) in current.extends.iter().chain(&current.implements)
        .zip(saved.extends.iter().chain(&saved.implements)).enumerate() {
        let Ok(bound) = hierarchy.original_parent_binding(saved_unit, &names.canonical, position)
            else { return false; };
        let current = crate::parser::parse_hierarchy_type(current);
        let saved = crate::parser::parse_hierarchy_type(saved);
        if !original_parent_argument_matches(&current,&saved,&bound,program,original_namespace) {
            return false;
        }
    }
    true
}

/// Normalize only positively replayed written TYPE fields. The caller supplies
/// the immutable lexical scope (provider ctor body versus caller arguments).
fn replay_written_type<F: FnMut(&JavaType) -> Option<BoundType>>(
    current: &mut JavaType, saved: &JavaType, bind: &mut F,
    program: &Program, namespace: &Program,
) -> bool {
    if current == saved { return true; }
    let Some(bound) = bind(saved) else { return false; };
    if !original_parent_argument_matches(current,saved,&bound,program,namespace) { return false; }
    *current = saved.clone(); true
}
fn replay_written_params<F: FnMut(&JavaType) -> Option<BoundType>>(
    current: &[Param], saved: &[Param], bind: &mut F, program: &Program, namespace: &Program,
) -> bool {
    if current.len()!=saved.len() { return false; }
    let mut projected=current.to_vec();
    for (index,(actual,original)) in projected.iter_mut().zip(saved).enumerate() {
        if !replay_written_type(&mut actual.ty,&original.ty,bind,program,namespace) || actual!=original {
            #[cfg(test)]
            eprintln!("SOURCE_INGRESS_CTOR_PARAM_DETAIL index={} name_equal={} source_name_equal={} binding_equal={} varargs_equal={} current_type={:?} original_type={:?}",
                index,current[index].name==original.name,current[index].source_name==original.source_name,
                current[index].binding==original.binding,current[index].is_varargs==original.is_varargs,
                current[index].ty,original.ty);
            let _=index;
            return false;
        }
    }
    true
}
fn replay_written_type_list<F: FnMut(&JavaType) -> Option<BoundType>>(
    current: &mut [JavaType], saved: &[JavaType], bind: &mut F, program:&Program, namespace:&Program,
) -> bool {
    current.len()==saved.len() && current.iter_mut().zip(saved).all(|(c,s)|replay_written_type(c,s,bind,program,namespace))
}
fn replay_written_exprs<F: FnMut(&JavaType) -> Option<BoundType>>(
    current:&mut [Expr],saved:&[Expr],bind:&mut F,program:&Program,namespace:&Program,
)->bool {
    current.len()==saved.len() && current.iter_mut().zip(saved).all(|(c,s)|replay_written_expr(c,s,bind,program,namespace))
}
fn replay_written_expr<F: FnMut(&JavaType) -> Option<BoundType>>(
    current:&mut Expr,saved:&Expr,bind:&mut F,program:&Program,namespace:&Program,
)->bool {
    match (current,saved) {
        (Expr::Cast{ty:c,expr:ce,..},Expr::Cast{ty:s,expr:se,..})
        |(Expr::InstanceOf{ty:c,expr:ce,..},Expr::InstanceOf{ty:s,expr:se,..})=>
            replay_written_type(c,s,bind,program,namespace)&&replay_written_expr(ce,se,bind,program,namespace),
        (Expr::ClassLiteral(c,_),Expr::ClassLiteral(s,_))=>replay_written_type(c,s,bind,program,namespace),
        (Expr::Call{type_args:c,args:ca,receiver:cr,..},Expr::Call{type_args:s,args:sa,receiver:sr,..})=> {
            if !replay_written_type_list(c,s,bind,program,namespace) || !replay_written_exprs(ca,sa,bind,program,namespace){return false;}
            match(cr,sr){(Some(c),Some(s))=>replay_written_expr(c,s,bind,program,namespace),(None,None)=>true,_=>false}
        }
        (Expr::New{ty:c,args:ca,qualifier:cq,body:None,..},Expr::New{ty:s,args:sa,qualifier:sq,body:None,..})=> {
            if !replay_written_type(c,s,bind,program,namespace)||!replay_written_exprs(ca,sa,bind,program,namespace){return false;}
            match(cq,sq){(Some(c),Some(s))=>replay_written_expr(c,s,bind,program,namespace),(None,None)=>true,_=>false}
        }
        (Expr::ArrayCreation{element_type:c,dimensions:cd,initializer:ci},Expr::ArrayCreation{element_type:s,dimensions:sd,initializer:si})=> {
            if !replay_written_type(c,s,bind,program,namespace)||!replay_written_exprs(cd,sd,bind,program,namespace){return false;}
            match(ci,si){(Some(c),Some(s))=>replay_written_exprs(c,s,bind,program,namespace),(None,None)=>true,_=>false}
        }
        (Expr::ArrayInitializer(c),Expr::ArrayInitializer(s))=>replay_written_exprs(c,s,bind,program,namespace),
        (Expr::FieldAccess(c,..),Expr::FieldAccess(s,..))
        |(Expr::Unary{expr:c,..},Expr::Unary{expr:s,..})=>replay_written_expr(c,s,bind,program,namespace),
        (Expr::ArrayAccess(ca,cb),Expr::ArrayAccess(sa,sb))
        |(Expr::Binary{left:ca,right:cb,..},Expr::Binary{left:sa,right:sb,..})=>
            replay_written_expr(ca,sa,bind,program,namespace)&&replay_written_expr(cb,sb,bind,program,namespace),
        (Expr::Ternary{condition:c,then_expr:ct,else_expr:ce,..},Expr::Ternary{condition:s,then_expr:st,else_expr:se,..})=>
            replay_written_expr(c,s,bind,program,namespace)&&replay_written_expr(ct,st,bind,program,namespace)&&replay_written_expr(ce,se,bind,program,namespace),
        (Expr::Lambda{params:cp,body:cb,..},Expr::Lambda{params:sp,body:sb,..})=> {
            if cp.len()!=sp.len(){return false;}
            for(c,s)in cp.iter_mut().zip(sp){
                // Implicit SAM annotations retain the separate logical callback
                // replay. They are not written TYPE sites in this projector.
                match(&mut c.ty,&s.ty){(Some(c),Some(s))=>if !replay_written_type(c,s,bind,program,namespace){return false;},(None,Some(_))=>return false,_=>{}}
            }
            match(cb,sb){(LambdaBody::Expr(c),LambdaBody::Expr(s))=>replay_written_expr(c,s,bind,program,namespace),
                (LambdaBody::Block(c),LambdaBody::Block(s))=>replay_written_block(c,s,bind,program,namespace),_=>false}
        }
        (Expr::MethodReference{receiver:Some(c),..},Expr::MethodReference{receiver:Some(s),..})=>replay_written_expr(c,s,bind,program,namespace),
        // Anonymous/local declarations have their own lexical scopes. Leave
        // them unchanged so final whole-syntax equality refuses any drift.
        _=>true,
    }
}
fn replay_written_block<F: FnMut(&JavaType) -> Option<BoundType>>(
    current:&mut Block,saved:&Block,bind:&mut F,program:&Program,namespace:&Program,
)->bool {
    if current.statements.len()!=saved.statements.len(){return false;}
    // A body-local class can shadow the provider's member TYPE scope for
    // later statements. This slice does not manufacture its lexical binding.
    if saved.statements.iter().any(|stmt|matches!(stmt,Stmt::LocalType(_))) {
        return current==saved;
    }
    for(c,s)in current.statements.iter_mut().zip(&saved.statements){
        if !replay_written_stmt(c,s,bind,program,namespace){return false;}
    }
    true
}
fn replay_written_stmt<F: FnMut(&JavaType) -> Option<BoundType>>(
    current:&mut Stmt,saved:&Stmt,bind:&mut F,program:&Program,namespace:&Program,
)->bool {
    match(current,saved){
        (Stmt::VarDecl{ty:c,initializer:ci,..},Stmt::VarDecl{ty:s,initializer:si,..})=>{
            if !replay_written_type(c,s,bind,program,namespace){return false;}
            match(ci,si){(Some(c),Some(s))=>replay_written_expr(c,s,bind,program,namespace),(None,None)=>true,_=>false}
        }
        (Stmt::Assign{target:ct,value:cv},Stmt::Assign{target:st,value:sv})=>
            replay_written_expr(ct,st,bind,program,namespace)&&replay_written_expr(cv,sv,bind,program,namespace),
        (Stmt::Expr(c),Stmt::Expr(s))|(Stmt::Throw(c),Stmt::Throw(s))
        |(Stmt::Return(Some(c)),Stmt::Return(Some(s)))=>replay_written_expr(c,s,bind,program,namespace),
        (Stmt::If{condition:c,then_block:ct,else_block:ce},Stmt::If{condition:s,then_block:st,else_block:se})=>{
            if !replay_written_expr(c,s,bind,program,namespace)||!replay_written_block(ct,st,bind,program,namespace){return false;}
            match(ce,se){(Some(c),Some(s))=>replay_written_block(c,s,bind,program,namespace),(None,None)=>true,_=>false}
        }
        (Stmt::While{condition:c,body:cb,..},Stmt::While{condition:s,body:sb,..})
        |(Stmt::DoWhile{condition:c,body:cb,..},Stmt::DoWhile{condition:s,body:sb,..})=>
            replay_written_expr(c,s,bind,program,namespace)&&replay_written_block(cb,sb,bind,program,namespace),
        (Stmt::Block(c),Stmt::Block(s))|(Stmt::LabeledBlock{body:c,..},Stmt::LabeledBlock{body:s,..})=>replay_written_block(c,s,bind,program,namespace),
        (Stmt::EnhancedFor{var_type:c,iterable:ci,body:cb,..},Stmt::EnhancedFor{var_type:s,iterable:si,body:sb,..})=>
            replay_written_type(c,s,bind,program,namespace)&&replay_written_expr(ci,si,bind,program,namespace)&&replay_written_block(cb,sb,bind,program,namespace),
        (Stmt::ConstructorInvocation{args:c,..},Stmt::ConstructorInvocation{args:s,..})=>replay_written_exprs(c,s,bind,program,namespace),
        (Stmt::For{init:ci,condition:cc,update:cu,body:cb,..},Stmt::For{init:si,condition:sc,update:su,body:sb,..})=>{
            if ci.len()!=si.len() || !ci.iter_mut().zip(si).all(|(c,s)|replay_written_stmt(c,s,bind,program,namespace))
                || !replay_written_exprs(cu,su,bind,program,namespace)||!replay_written_block(cb,sb,bind,program,namespace){return false;}
            match(cc,sc){(Some(c),Some(s))=>replay_written_expr(c,s,bind,program,namespace),(None,None)=>true,_=>false}
        }
        (Stmt::Try{resources:cr,body:cb,catches:cc,finally_block:cf},Stmt::Try{resources:sr,body:sb,catches:sc,finally_block:sf})=>{
            if cr.len()!=sr.len()||cc.len()!=sc.len()||!cr.iter_mut().zip(sr).all(|(c,s)|replay_written_stmt(c,s,bind,program,namespace))
                ||!replay_written_block(cb,sb,bind,program,namespace){return false;}
            for(c,s)in cc.iter_mut().zip(sc){if !replay_written_type_list(&mut c.types,&s.types,bind,program,namespace)||!replay_written_block(&mut c.body,&s.body,bind,program,namespace){return false;}}
            match(cf,sf){(Some(c),Some(s))=>replay_written_block(c,s,bind,program,namespace),(None,None)=>true,_=>false}
        }
        _=>true,
    }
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
    facts: &FactSet,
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
        || !original_provider_parents_match(current, saved, saved_unit, program, prepared.namespace(), hierarchy)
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
        || !saved_ctor.type_params.is_empty()
        || current_ctor.type_param_bounds != saved_ctor.type_param_bounds
        || current_ctor.modifiers != saved_ctor.modifiers
        || crate::java_signature::source_constructor_rust_name(current, current_ctor)
            != call.rust_name
    {
        refuse!("constructor-declaration-header");
    }
    let mut provider_bind = |ty: &JavaType| hierarchy.bind_original_type(saved_unit,&target,ty).ok();
    let mut throws=current_ctor.throws.clone();
    if !replay_written_type_list(&mut throws,&saved_ctor.throws,&mut provider_bind,program,prepared.namespace()) {
        refuse!("constructor-original-throws-type");
    }
    if !replay_written_params(&current_ctor.params,&replayed_ctor.params,&mut provider_bind,program,prepared.namespace()) {
        refuse!("constructor-binding-replay-params");
    }
    // Invocation formals belong to the sealed SOURCE symbol declaration,
    // not to the callee body's newly assigned local-binding frame.
    if !replay_written_params(&call.params,&saved_ctor.params,&mut provider_bind,program,prepared.namespace()) {
        refuse!("constructor-selected-symbol-params");
    }
    let (mut current_body, mut saved_body) =
        (current_ctor.body.clone()?, replayed_ctor.body.clone()?);
    if !replay_written_block(&mut current_body,&saved_body,&mut provider_bind,program,prepared.namespace()) {
        refuse!("constructor-original-body-type");
    }
    clear_resolution_block(&mut current_body);
    clear_resolution_block(&mut saved_body);
    if current_body != saved_body {
        refuse!("constructor-binding-replay-body");
    }
    let mut current_syntax = expression.clone();
    if let Expr::New { ty, .. } = &mut current_syntax {
        *ty = saved_type.clone();
    }
    let mut original_syntax = original.clone();
    {
        // Written TYPEs in constructor arguments belong to the ORIGINAL
        // caller frame, not the constructed provider's member namespace.
        let mut caller_bind = |ty: &JavaType| match method {
            Some(method) => hierarchy.bind_original_method_type(unit,owner,method,ty).ok(),
            None => hierarchy.bind_original_type(unit,owner,ty).ok(),
        };
        if !replay_written_expr(&mut current_syntax,&original_syntax,&mut caller_bind,program,prepared.namespace()) {
            refuse!("original-new-written-argument-type");
        }
    }
    let Expr::New {
        args: original_args,
        ..
    } = &mut original_syntax
    else {
        unreachable!()
    };
    if replay_constructor_callback_annotations(
        args,
        original_args,
        &saved_ctor.params,
        saved_unit,
        &target,
        hierarchy,
        facts,
    )
    .is_none()
        || !same_original_expression(&current_syntax, &original_syntax)
    {
        refuse!("original-new-structure");
    }
    Some((*current).clone())
}

/// Publish only an actual reference expression edge. Generic Item-domain
/// edges are deliberately not inputs to this operation.
fn push_whole_reference_edge(
    source:NativeSlotKey,target:&NativeSlotKey,catalog:&mut Catalog,
    edges:&mut Vec<GenericAllocationEdge>,
) {
    let parents=|slot:&NativeSlotKey| {
        let mut parents=Vec::new();
        for parent in catalog.destinations.iter().filter(|row|row.slot==*slot).map(|row|&row.parent)
            .chain(catalog.transits.iter().filter(|row|row.slot==*slot).map(|row|&row.parent)) {
            if !parents.contains(parent){parents.push(parent.clone());}
        }
        parents
    };
    let (a,b)=(parents(&source),parents(target));
    if a.len()!=1||a!=b {catalog.unproved_producer(target.clone());return;}
    let edge=GenericAllocationEdge{source:source.node,source_path:source.path,source_argument:None,
        target:target.node.clone(),target_path:target.path.clone(),target_argument:None};
    if !edges.contains(&edge){edges.push(edge);}
}

/// Transfer a reference value into its real storage root. A fresh constructor
/// seeds that target through the existing birth receipt; a call aliases only
/// its selected RETURN slot, never the receiver of a native operation.
fn collect_whole_reference_value(
    value:&Expr,original:&Expr,target:&NativeSlotKey,
    caller:&TypeDecl,frame:&SignatureCallableKey,unit:&Program,original_owner:&TypeDecl,
    original_method:Option<&MethodDecl>,program:&Program,prepared:&PreparedOriginalTypeReplay,
    binding_units:&[Program],state:&SignatureConstraintState,
    hierarchy:&mut crate::instantiated_native_ancestry::BoundHierarchy,
    plans:&[SourceSpliteratorProtocolPlan],facts:&FactSet,output:&mut Collected,
    edges:&mut Vec<GenericAllocationEdge>, statement_result_proof:bool,
) {
    if !output.catalog.contains_slot(target){return;}
    if matches!(value,Expr::New{..}) {
        let provider=replay_original_birth(value,original,unit,
            &original_owner.source_names.as_ref().unwrap().canonical,original_method,
            hierarchy,program,prepared,binding_units,facts);
        if !provider.is_some_and(|provider| {
            let matches=plans.iter().filter(|plan|plan.owner==provider.name).collect::<Vec<_>>();
            matches!(matches.as_slice(),[plan] if output.catalog.seed(target,&provider,plan,facts))
        }) {output.catalog.unproved_producer(target.clone());}
        return;
    }
    if let Expr::Call{resolved,..}=value
        && !resolved.as_ref().is_some_and(|call|source_types(program).iter().any(|owner|owner.name==call.declaring_type)) {
        // Only a statement destination already participated in the dedicated
        // producer/split pass. A fresh formal argument has no such result
        // slot: do not borrow its header from another call's known producer.
        if !statement_result_proof {output.catalog.unproved_subtree(target);}
        return;
    }
    let mut projected=value.clone();
    let mut bind=|ty:&JavaType|match original_method {
        Some(method)=>hierarchy.bind_original_method_type(unit,&original_owner.source_names.as_ref().unwrap().canonical,method,ty).ok(),
        None=>hierarchy.bind_original_type(unit,&original_owner.source_names.as_ref().unwrap().canonical,ty).ok(),
    };
    if !replay_written_expr(&mut projected,original,&mut bind,program,prepared.namespace())
        ||!same_original_expression(&projected,original) {
        output.catalog.unproved_producer(target.clone());return;
    }
    if matches!(value,Expr::Literal(Literal::Null)){output.catalog.record_null(target);return;}
    let source=match value {
        Expr::Var(..)|Expr::FieldAccess(..)|Expr::ArrayAccess(..)=>
            value_target_slot(value,caller,frame,state,&output.catalog,program,facts),
        Expr::Call{..}=>selected_source_return_slot(value,program,state,&output.catalog,
            prepared,binding_units,hierarchy,facts),
        _=>None,
    };
    if let Some(source)=source {
        push_whole_reference_edge(source,target,&mut output.catalog,edges);
    } else {output.catalog.unproved_producer(target.clone());}
}

/// Whole-header flows follow original reference syntax independently of the
/// solver's child-domain graph. The original slot bindings remain the type
/// authority at both ends; no generic child path is stripped or promoted.
fn collect_original_reference_edges(
    program:&Program,prepared:&PreparedOriginalTypeReplay,binding_units:&[Program],
    state:&SignatureConstraintState,hierarchy:&mut crate::instantiated_native_ancestry::BoundHierarchy,
    plans:&[SourceSpliteratorProtocolPlan],facts:&FactSet,output:&mut Collected,
)->Vec<GenericAllocationEdge> {
    let mut edges=Vec::new();
    for owner in source_types(program) {
        for member in &owner.members {
            let (body,id,frame)=match member {
                Member::Method(method)=>{
                    let Some(body)=&method.body else{continue;};
                    let Some(id)=method.original_type_context.as_ref().and_then(|index|index.named_declaration_at(method.span,"method_declaration"))else{continue;};
                    (body,id,SignatureCallableKey::Method(MethodKey::source_method(owner,method)))
                }
                Member::Constructor(ctor)=>{
                    let Some(body)=&ctor.body else{continue;};
                    let Some(id)=ctor.original_type_context.as_ref().and_then(|index|index.named_declaration_at(ctor.span,"constructor_declaration"))else{continue;};
                    (body,id,SignatureCallableKey::Constructor(ConstructorKey::source_constructor(owner,ctor)))
                }
                _=>continue,
            };
            let Some(original_body)=binding_replayed_body(binding_units,id)else{continue;};
            let originals=prepared.units().iter().flat_map(|unit|source_types(unit).into_iter().map(move|owner|(unit,owner)))
                .filter_map(|(unit,owner)|owner.members.iter().find_map(|member|match member {
                    Member::Method(method) if method.original_type_context.as_ref().and_then(|index|index.named_declaration_at(method.span,"method_declaration"))==Some(id)=>Some((unit,owner,Some(method))),
                    Member::Constructor(ctor) if ctor.original_type_context.as_ref().and_then(|index|index.named_declaration_at(ctor.span,"constructor_declaration"))==Some(id)=>Some((unit,owner,None)),
                    _=>None,
                })).collect::<Vec<_>>();
            let [(unit,original_owner,original_method)]=originals.as_slice()else{continue;};
            if owner.source_names!=original_owner.source_names||owner.original_declaration!=original_owner.original_declaration
                ||owner.kind!=original_owner.kind||owner.modifiers!=original_owner.modifiers
                ||owner.type_params!=original_owner.type_params||owner.type_param_bounds!=original_owner.type_param_bounds {continue;}
            let header_matches=match (member,*original_method) {
                (Member::Method(current),Some(saved))=>{
                    let replayed=binding_units.iter().flat_map(source_types).flat_map(|owner|&owner.members)
                        .filter_map(|member|match member {
                            Member::Method(method) if method.original_type_context.as_ref().and_then(|index|
                                index.named_declaration_at(method.span,"method_declaration"))==Some(id)=>Some(method),_=>None,
                        }).collect::<Vec<_>>();
                    let [replayed]=replayed.as_slice()else{continue;};
                    let mut bind=|ty:&JavaType|hierarchy.bind_original_method_type(unit,
                        &original_owner.source_names.as_ref().unwrap().canonical,saved,ty).ok();
                    let mut result=current.return_type.clone();
                    let mut throws=current.throws.clone();
                    current.name==saved.name&&current.modifiers==saved.modifiers
                        &&current.type_params==saved.type_params&&current.type_param_bounds==saved.type_param_bounds
                        &&replay_written_params(&current.params,&replayed.params,&mut bind,program,prepared.namespace())
                        &&replay_written_type(&mut result,&saved.return_type,&mut bind,program,prepared.namespace())
                        &&replay_written_type_list(&mut throws,&saved.throws,&mut bind,program,prepared.namespace())
                }
                (Member::Constructor(current),None)=>{
                    let saved=original_owner.members.iter().find_map(|member|match member {
                        Member::Constructor(saved) if saved.original_type_context.as_ref().and_then(|index|
                            index.named_declaration_at(saved.span,"constructor_declaration"))==Some(id)=>Some(saved),_=>None,
                    });
                    let replayed=binding_units.iter().flat_map(source_types).flat_map(|owner|&owner.members)
                        .filter_map(|member|match member {
                            Member::Constructor(ctor) if ctor.original_type_context.as_ref().and_then(|index|
                                index.named_declaration_at(ctor.span,"constructor_declaration"))==Some(id)=>Some(ctor),_=>None,
                        }).collect::<Vec<_>>();
                    let (Some(saved),[replayed])=(saved,replayed.as_slice())else{continue;};
                    let mut bind=|ty:&JavaType|hierarchy.bind_original_type(unit,
                        &original_owner.source_names.as_ref().unwrap().canonical,ty).ok();
                    let mut throws=current.throws.clone();
                    current.modifiers==saved.modifiers&&current.type_params.is_empty()&&saved.type_params.is_empty()
                        &&current.type_param_bounds==saved.type_param_bounds
                        &&replay_written_params(&current.params,&replayed.params,&mut bind,program,prepared.namespace())
                        &&replay_written_type_list(&mut throws,&saved.throws,&mut bind,program,prepared.namespace())
                }
                _=>false,
            };
            if !header_matches {continue;}
            let mut original_statements=Vec::new();
            crate::semantic_analysis::walk_block_stmts(original_body,&mut|stmt|original_statements.push(stmt.clone()));
            crate::semantic_analysis::walk_block_stmts(body,&mut|stmt|{
                let (target,value)=match stmt {
                    Stmt::VarDecl{binding:Some(binding),name,initializer:Some(value),..}=>{
                        let node=match &frame {
                            SignatureCallableKey::Method(method)=>SignatureDependencyNode::MethodLocal{method:method.clone(),name:name.clone(),binding:Some(binding.clone())},
                            SignatureCallableKey::Constructor(constructor)=>SignatureDependencyNode::ConstructorLocal{constructor:constructor.clone(),name:name.clone(),binding:Some(binding.clone())},
                            _=>return,
                        };
                        (Some(NativeSlotKey{node,path:vec![]}),value)
                    }
                    Stmt::Return(Some(value))=>{
                        let SignatureCallableKey::Method(method)=&frame else{return;};
                        (Some(NativeSlotKey{node:SignatureDependencyNode::MethodReturn{method:method.clone()},path:vec![]}),value)
                    }
                    Stmt::Assign{target,value}=>(value_target_slot(target,owner,&frame,state,&output.catalog,program,facts),value),
                    _=>return,
                };
                let Some(target)=target else{return;};
                if !output.catalog.contains_slot(&target)||matches!(value,Expr::New{..}|Expr::Ternary{..}|Expr::ArrayInitializer(_)|Expr::ArrayCreation{..}){return;}
                let matches=original_statements.iter().filter(|saved|{
                    let mut current=stmt.clone();
                    let mut bind=|ty:&JavaType|match original_method {
                        Some(method)=>hierarchy.bind_original_method_type(unit,&original_owner.source_names.as_ref().unwrap().canonical,method,ty).ok(),
                        None=>hierarchy.bind_original_type(unit,&original_owner.source_names.as_ref().unwrap().canonical,ty).ok(),
                    };
                    if !replay_written_stmt(&mut current,saved,&mut bind,program,prepared.namespace()){return false;}
                    let mut saved=(**saved).clone();clear_resolution_stmt(&mut current);clear_resolution_stmt(&mut saved);current==saved
                }).collect::<Vec<_>>();
                if matches.is_empty(){output.catalog.unproved_producer(target);return;}
                let original=match matches[0] {
                    Stmt::VarDecl{initializer:Some(value),..}|Stmt::Return(Some(value))|Stmt::Assign{value,..}=>value,
                    _=>return,
                };
                collect_whole_reference_value(value,original,&target,owner,&frame,unit,original_owner,*original_method,
                    program,prepared,binding_units,state,hierarchy,plans,facts,output,&mut edges,true);
            });
            let mut original_calls=Vec::new();
            crate::semantic_analysis::walk_block_exprs(original_body,&mut|expr|{
                if let Expr::Call{origin,..}=expr{original_calls.push((origin.clone(),expr.clone()));}
            });
            crate::semantic_analysis::walk_block_exprs(body,&mut|expr|{
                let Expr::Call{origin,args,resolved:Some(call),..}=expr else{return;};
                if !source_types(program).iter().any(|owner|owner.name==call.declaring_type){return;}
                let Some((callee,method,key))=selected_source_reference_call(expr,program,state,&output.catalog,
                    prepared,binding_units,hierarchy,facts)else{
                    // A rejected invocation must not borrow a parameter's
                    // known producer from another call to the same method.
                    let key=MethodKey::resolved_call(call);
                    let targets=output.catalog.bindings.iter().filter_map(|(node,_)|match node {
                        SignatureDependencyNode::MethodParam{method,..} if method==&key=>
                            Some(NativeSlotKey{node:node.clone(),path:vec![]}),_=>None,
                    }).collect::<Vec<_>>();
                    for target in targets {output.catalog.unproved_subtree(&target);}
                    return;
                };
                let Some(receipt)=&call.invocation else{return;};
                let candidates=original_calls.iter().filter(|(site,_)|site==origin).collect::<Vec<_>>();
                let originals=match candidates.as_slice(){[(_,Expr::Call{args,..})]=>Some(args),_=>None};
                let targets=method.params.iter().enumerate().map(|(index,param)|NativeSlotKey{
                    node:SignatureDependencyNode::MethodParam{method:key.clone(),name:param.name.clone(),index},path:vec![],
                }).collect::<Vec<_>>();
                let valid=matches!(receipt.layout,crate::java_ir::InvocationLayout::Fixed)
                    &&callee.type_params.is_empty()&&method.type_params.is_empty()
                    &&!method.params.iter().any(|param|param.is_varargs)
                    &&receipt.declaration.java_name==method.name
                    &&args.len()==targets.len()&&originals.is_some_and(|args|args.len()==targets.len());
                if !valid {
                    for target in targets {output.catalog.unproved_subtree(&target);}
                    return;
                }
                let saved_id=method.original_type_context.as_ref().and_then(|index|index.named_declaration_at(method.span,"method_declaration")).unwrap();
                let saved=prepared.selected_original_method(saved_id).unwrap();
                let formal_types_match=receipt.declaration.declared_params.len()==saved.method.params.len()
                    &&call.arg_target_types.len()==saved.method.params.len()
                    &&saved.method.params.iter().zip(&receipt.declaration.declared_params).zip(&call.arg_target_types).all(|((saved_param,declared),target)|{
                        let mut bind=|ty|hierarchy.bind_original_method_type(saved.unit,&saved.owner.source_names.as_ref().unwrap().canonical,saved.method,ty).ok();
                        bind(&saved_param.ty).is_some()&&bind(&saved_param.ty)==bind(&declared.ty)&&bind(&saved_param.ty)==bind(target)
                    });
                if !formal_types_match {
                    for target in targets {output.catalog.unproved_subtree(&target);}
                    return;
                }
                for ((value,original),target) in args.iter().zip(originals.unwrap()).zip(targets) {
                    collect_whole_reference_value(value,original,&target,owner,&frame,unit,original_owner,*original_method,
                        program,prepared,binding_units,state,hierarchy,plans,facts,output,&mut edges,false);
                }
            });
        }
    }
    edges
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
    #[cfg(test)]
    let foreign_item_trace = std::env::var_os("RNG_FOREIGN_ITEM_TRACE").is_some()
        && source_types(program).iter().any(|ty|ty.source_names.as_ref().is_some_and(|n|n.canonical=="caller.Probe"));
    if !prepared.matches_current_declaration_census(program)
        || prepared.namespace().package != program.package
        || prepared.namespace().imports != program.imports
    {
        output
            .unresolved
            .push("SOURCE Spliterator ingress original namespace/census changed".into());
        #[cfg(test)]
        if foreign_item_trace { eprintln!("RNG_FOREIGN_ITEM_COLLECT early=namespace-census census_equal={} package_equal={} imports_equal={}",
            prepared.matches_current_declaration_census(program),prepared.namespace().package==program.package,prepared.namespace().imports==program.imports); }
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
    output.catalog.register_source_transits(program,prepared,&hierarchy,&plans,facts);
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
    let mut edges = collection_storage_edges(state, usage, CollectionStorageEdgeKind::All)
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
        .map(|(left, right, _, _)| {
            GenericAllocationEdge {
                source: left.0.clone(),
                source_path: left.1.clone(),
                source_argument: Some(left.2.clone()),
                target: right.0.clone(),
                target_path: right.1.clone(),
                target_argument: Some(right.2.clone()),
            }
        })
        .collect::<Vec<_>>();
    for edge in collect_original_reference_edges(program,prepared,&binding_units,state,&mut hierarchy,&plans,facts,&mut output) {
        if !edges.contains(&edge){edges.push(edge);}
    }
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
    output.catalog.reject_unproved_inputs(&edges);
    // Split is a fresh result, not a value-alias edge. Its positive transfer
    // above required the closed body proof; invalidating the receiver must
    // nevertheless invalidate every result derived from that receiver.
    loop {
        let before=output.catalog.unproved_producers.len();
        for transfer in &split_transfers {
            if !output.catalog.demands.iter().any(|origin|origin.slot==transfer.receiver) {
                output.catalog.unproved_producer(transfer.produced.clone());
            }
        }
        output.catalog.propagate(&edges);
        output.catalog.reject_unproved_inputs(&edges);
        if before==output.catalog.unproved_producers.len(){break;}
    }
    output.nullable_split_results.retain(|slot| {
        output
            .catalog
            .demands
            .iter()
            .any(|demand| demand.slot == *slot)
    });
    #[cfg(test)]
    if foreign_item_trace {
        let current=source_types(program);
        let original=source_types(prepared.namespace());
        let declarations=current.iter().filter(|ty|ty.source_names.as_ref().is_some_and(|n|
            matches!(n.canonical.as_str(),"caller.Probe"|"caller.Probe.Cursor"|"foreign.Item")))
            .map(|ty| {
                let names=ty.source_names.as_ref().unwrap();
                let saved=original.iter().filter(|s|s.source_names.as_ref().is_some_and(|n|n.canonical==names.canonical)).collect::<Vec<_>>();
                (ty.name.as_str(),names.canonical.as_str(),saved.len(),saved.len()==1
                    &&saved[0].source_names==ty.source_names&&saved[0].original_declaration==ty.original_declaration)
            }).collect::<Vec<_>>();
        let native_item_count=current.iter().filter(|ty|ty.source_names.as_ref().is_some_and(|n|n.canonical=="foreign.Item")).count();
        let parent_bound=facts.source_spliterator_ancestry.origins.iter().filter(|o|o.original_owner=="caller.Probe.Cursor")
            .map(|o|(&o.owner,&o.original_owner,&o.native_parents)).collect::<Vec<_>>();
        let selected_plans=plans.iter().filter(|p|p.ancestry.original_owner=="caller.Probe.Cursor")
            .map(|p|(&p.owner,&p.native_item,&p.native_action,&p.native_split,&p.physical_native_split,p.native_defaults_only,
                [SpliteratorOperation::Advance,SpliteratorOperation::Bulk,SpliteratorOperation::Split].map(|op|p.selected_operation(op).is_some()),p.provider_storage_demand))
            .collect::<Vec<_>>();
        let bindings=output.catalog.bindings.iter().filter(|(_,b)|format!("{b:?}").contains("foreign.Item")).collect::<Vec<_>>();
        let destinations=output.catalog.destinations.iter().filter(|d|format!("{:?}",d.parent).contains("foreign.Item"))
            .map(|d|(&d.slot,&d.parent)).collect::<Vec<_>>();
        let lineage=output.catalog.demands.iter().filter(|d|d.original_provider=="caller.Probe.Cursor")
            .map(|d|(&d.slot,&d.provider)).collect::<Vec<_>>();
        let unproved=output.catalog.unproved_producers.iter().filter(|slot|destinations.iter().any(|(s,_)|**s==**slot)).collect::<Vec<_>>();
        let relevant_edges=edges.iter().filter(|edge|destinations.iter().any(|(slot,_)|
            (slot.node==edge.source&&slot.path==edge.source_path)||(slot.node==edge.target&&slot.path==edge.target_path)))
            .map(|edge|(&edge.source,&edge.source_path,&edge.target,&edge.target_path)).collect::<Vec<_>>();
        eprintln!("RNG_FOREIGN_ITEM_COLLECT nativeItemCount={native_item_count} declarations={declarations:?} parentBound={parent_bound:?} plans={selected_plans:?} originalBindingJoins={bindings:?} destinations={destinations:?} lineage={lineage:?} unproved={unproved:?} edges={relevant_edges:?} unresolved={:?}",output.unresolved.iter().take(12).collect::<Vec<_>>());
    }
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
            facts,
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
            Stmt::Return(Some(Expr::New { origin, ty, .. }))
            |Stmt::VarDecl{initializer:Some(Expr::New{origin,ty,..}),..}
            |Stmt::Assign{value:Expr::New{origin,ty,..},..}
            |Stmt::Expr(Expr::New{origin,ty,..}) => {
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
                        (value_target_slot(target, owner, &frame, state,&output.catalog,program,facts), value)
                    }
                    _ => return,
                };
                let Some(slot) = slot else {
                    return;
                };
                if !output.catalog.has_slot_under(&slot) {
                    return;
                }
                let mut process_leaf = |slot: &NativeSlotKey,
                                        value: &Expr,
                                        original_leaf: Option<&Expr>,
                                        context: &str| {
                    if !output.catalog.contains_slot(slot) {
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
                        output.catalog.record_null(slot);
                        return;
                    }
                    if matches!(value, Expr::Var(..) | Expr::FieldAccess(..) | Expr::ArrayAccess(..)) {
                        if original_leaf.is_some() {
                            output.catalog.unproved_producer(slot.clone());
                            output.unresolved.push(format!("{context} alias has no independent SOURCE producer proof at {slot:?}"));
                        }
                        if value_target_slot(value,owner,&frame,state,&output.catalog,program,facts).is_none_or(|source|!output.catalog.contains_slot(&source)) {
                            output.catalog.unproved_producer(slot.clone());
                            output.unresolved.push(format!("unregistered original reference input at {slot:?}"));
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
                        if source_call {
                            let original=original_calls.iter().filter(|(site,_)|site==origin).collect::<Vec<_>>();
                            if selected_source_return_slot(value,program,state,&output.catalog,prepared,binding_units,hierarchy,facts).is_none()
                                ||!matches!(original.as_slice(),[(_,saved)] if same_original_expression(value,saved)) {
                                output.catalog.unproved_producer(slot.clone());
                                output.unresolved.push(format!("unproved original concrete SOURCE return transport at {slot:?}"));
                            }
                            return;
                        }
                        let Some(receiver) = receiver else {
                            if !source_call {
                                output.catalog.unproved_producer(slot.clone());
                                output
                                    .unresolved
                                    .push(format!("unproved native value producer at {slot:?}"));
                            }
                            return;
                        };
                        let Some(receiver_slot) = value_target_slot(receiver, owner, &frame, state,&output.catalog,program,facts)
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
                        facts,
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
    if !output.catalog.contains_slot(&slot) {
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
    let value=match (&field.initializer,&original.initializer) {
        (None,None)=>{output.catalog.record_null(&slot);return;},
        (Some(value),Some(saved)) if !matches!(value,Expr::New{..})=>{
            let known=match value {
                Expr::Literal(Literal::Null)=>true,
                Expr::Var(name,_)=>field_key_for_resolved_source(state,&owner.name,name)
                    .is_some_and(|field|output.catalog.contains_slot(&NativeSlotKey{node:SignatureDependencyNode::Field{field},path:vec![]})),
                Expr::Call{..}=>selected_source_return_slot(value,program,state,&output.catalog,prepared,binding_units,hierarchy,facts).is_some(),
                _=>false,
            };
            if !known||!same_original_expression(value,saved){
                output.catalog.unproved_producer(slot.clone());
                output.unresolved.push(format!("unproved ORIGINAL field reference input at {slot:?}"));
            }else if matches!(value,Expr::Literal(Literal::Null)){output.catalog.record_null(&slot);}
            return;
        },
        (Some(value @ Expr::New{..}),Some(_))=>value,
        _=>{output.catalog.unproved_producer(slot.clone());return;},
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
        facts,
    ) else {
        output.catalog.unproved_producer(slot.clone());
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
        output.catalog.unproved_producer(slot.clone());
        return;
    };
    if !output.catalog.seed(&slot, &provider, plan, facts) {
        output.catalog.unproved_producer(slot.clone());
        output
            .unresolved
            .push(format!("field protocol/facet refusal for {slot:?}"));
    }
}

fn selected_source_return_slot(
    value:&Expr,program:&Program,state:&SignatureConstraintState,catalog:&Catalog,
    prepared:&PreparedOriginalTypeReplay,binding_units:&[Program],
    hierarchy:&mut crate::instantiated_native_ancestry::BoundHierarchy,facts:&FactSet,
)->Option<NativeSlotKey>{
    let (_,_,key)=selected_source_reference_call(value,program,state,catalog,prepared,binding_units,hierarchy,facts)?;
    let result=NativeSlotKey{node:SignatureDependencyNode::MethodReturn{method:key},path:vec![]};
    catalog.contains_slot(&result).then_some(result)
}

fn selected_source_reference_call<'a>(
    value:&Expr,program:&'a Program,state:&SignatureConstraintState,catalog:&Catalog,
    prepared:&PreparedOriginalTypeReplay,binding_units:&[Program],
    hierarchy:&mut crate::instantiated_native_ancestry::BoundHierarchy,facts:&FactSet,
)->Option<(&'a TypeDecl,&'a MethodDecl,MethodKey)>{
    let Expr::Call{resolved:Some(call),args,..}=value else{return None;};
    if !call.invocation_is_consistent()||call.invocation.is_none()||call.arg_target_types.len()!=args.len(){return None;}
    let key=MethodKey::resolved_call(call);
    if !state.methods.contains_key(&key){return None;}
    let key_ref=&key;
    let selected=source_types(program).into_iter().filter(|ty|ty.name==call.declaring_type)
        .flat_map(|ty|ty.members.iter().filter_map(move |member|match member {
            Member::Method(method) if &MethodKey::source_method(ty,method)==key_ref=>Some((ty,method)),_=>None,
        })).collect::<Vec<_>>();
    let [(owner,method)]=selected.as_slice() else{return None;};
    let id=method.original_type_context.as_ref()?.named_declaration_at(method.span,"method_declaration")?;
    let saved=prepared.selected_original_method(id)?;
    // This bounded body-replay lane has no immutable overload-resolution
    // receipt. A consistent current receipt alone cannot choose among an
    // original overload family (including inherited SOURCE alternatives).
    let unique=|owner:&TypeDecl|owner.members.iter().filter(|member|
        matches!(member,Member::Method(candidate) if candidate.name==saved.method.name)).count()==1;
    if !unique(owner)||!unique(saved.owner)||!owner.type_params.is_empty()||!method.type_params.is_empty()
        ||method.params.iter().any(|param|param.is_varargs)||method.params.len()!=args.len()
        ||!matches!(call.invocation.as_ref()?.layout,crate::java_ir::InvocationLayout::Fixed)
    {return None;}
    for (ordinal,_) in saved.owner.extends.iter().chain(&saved.owner.implements).enumerate() {
        match hierarchy.original_parent_binding(saved.unit,&saved.owner.source_names.as_ref()?.canonical,ordinal).ok()? {
            BoundType::Named{owner:BoundOwner::Native(_),..}=>{},
            BoundType::Named{owner:BoundOwner::External(ref name),..} if name=="java.lang.Object"=>{},
            _=>return None,
        }
    }
    let Expr::Call{origin,..}=value else{return None;};
    if origin.original_site().is_none_or(|site|site.original_name()!=saved.method.name)
        ||!source_getter_receiver_matches_original_owner(value,saved.owner,program,state,catalog,prepared,facts){return None;}
    let replayed=binding_units.iter().flat_map(source_types).flat_map(|owner|&owner.members)
        .filter_map(|member|match member{Member::Method(method) if method.original_type_context.as_ref()
            .and_then(|context|context.named_declaration_at(method.span,"method_declaration"))==Some(id)=>Some(method),_=>None}).collect::<Vec<_>>();
    let [replayed]=replayed.as_slice() else{return None;};
    if method.params.len()!=replayed.params.len()||method.params.iter().zip(&replayed.params)
        .any(|(a,b)|a.name!=b.name||a.binding!=b.binding){return None;}
    let original_name=&saved.owner.source_names.as_ref()?.canonical;
    if owner.source_names!=saved.owner.source_names ||owner.original_declaration!=saved.owner.original_declaration
        ||owner.kind!=saved.owner.kind||owner.modifiers!=saved.owner.modifiers
        ||owner.type_params!=saved.owner.type_params||owner.type_param_bounds!=saved.owner.type_param_bounds
        ||owner.permits!=saved.owner.permits
        ||!original_provider_parents_match(owner,saved.owner,saved.unit,program,prepared.namespace(),hierarchy)
        ||method.name!=saved.method.name||method.modifiers!=saved.method.modifiers
        ||method.type_params!=saved.method.type_params||method.type_param_bounds!=saved.method.type_param_bounds
        ||method.params.len()!=saved.method.params.len()||method.throws.len()!=saved.method.throws.len()
    {return None;}
    let mut bound=|ty:&JavaType|hierarchy.bind_original_method_type(saved.unit,original_name,saved.method,ty).ok();
    if bound(&method.return_type).is_none()||bound(&method.return_type)!=bound(&saved.method.return_type)
        ||method.params.iter().zip(&saved.method.params).any(|(a,b)|a.source_name!=b.source_name||a.is_varargs!=b.is_varargs
            ||bound(&a.ty).is_none()||bound(&a.ty)!=bound(&b.ty))
        ||method.throws.iter().zip(&saved.method.throws).any(|(a,b)|bound(a).is_none()||bound(a)!=bound(b))
    {return None;}
    for name in [&owner.name,original_name] {
        if !source_backend(name,facts)||!crate::native_operation_backend::default_member(
            name,&saved.method.name,saved.method.params.len(),&call.arg_target_types,facts){return None;}
    }
    if matches!(call.kind,crate::java_ir::CallKind::Static)!=saved.method.modifiers.contains(&Modifier::Static){return None;}
    // Dispatch authority comes from the immutable declaring header, never a
    // flag added to the current method or a different runtime receiver class.
    if !(saved.method.modifiers.iter().any(|m|matches!(m,Modifier::Static|Modifier::Final|Modifier::Private))
        ||saved.owner.modifiers.contains(&Modifier::Final)){return None;}
    if !source_return_body_matches_original(method,&saved,program,prepared,binding_units,hierarchy,facts){return None;}
    Some((owner,method,key))
}

/// Receipt consistency cannot bind a call to its lexical receiver. Join the
/// actual original receiver storage type before consuming any callee body.
fn source_getter_receiver_matches_original_owner(
    value:&Expr,callee:&TypeDecl,program:&Program,state:&SignatureConstraintState,
    catalog:&Catalog,prepared:&PreparedOriginalTypeReplay,facts:&FactSet,
)->bool {
    let Expr::Call{origin,receiver,..}=value else{return false;};
    let Some(crate::original_java_authority::OriginalExecutableContext::NamedCallable(id))=
        origin.original_site().map(|site|site.executable_context()) else{return false;};
    let Some(saved_caller)=prepared.selected_original_method(id) else{return false;};
    let current=source_types(program).into_iter().flat_map(|owner|owner.members.iter().filter_map(move |member|match member {
        Member::Method(method) if method.original_type_context.as_ref().and_then(|context|
            context.named_declaration_at(method.span,"method_declaration"))==Some(id)=>Some((owner,method)),_=>None,
    })).collect::<Vec<_>>();
    let [(owner,method)]=current.as_slice() else{return false;};
    if owner.source_names!=saved_caller.owner.source_names||owner.original_declaration!=saved_caller.owner.original_declaration
        ||owner.modifiers!=saved_caller.owner.modifiers||owner.type_params!=saved_caller.owner.type_params
        ||owner.type_param_bounds!=saved_caller.owner.type_param_bounds
        ||method.name!=saved_caller.method.name||method.modifiers!=saved_caller.method.modifiers
        ||method.type_params!=saved_caller.method.type_params||method.type_param_bounds!=saved_caller.method.type_param_bounds{return false;}
    let Some(expected)=callee.source_names.as_ref().map(|names|names.canonical.as_str()) else{return false;};
    let Some(receiver)=receiver else{return saved_caller.owner.source_names.as_ref().is_some_and(|names|names.canonical==expected);};
    if matches!(receiver.as_ref(),Expr::This){return saved_caller.owner.source_names.as_ref().is_some_and(|names|names.canonical==expected);}
    let frame=SignatureCallableKey::Method(MethodKey::source_method(owner,method));
    let Some(slot)=value_target_slot(receiver,owner,&frame,state,catalog,program,facts) else{return false;};
    if catalog.conflicting.contains(&slot.node){return false;}
    let bindings=catalog.bindings.iter().filter(|(node,_)|*node==slot.node).collect::<Vec<_>>();
    let [row]=bindings.as_slice() else{return false;};
    let mut bound=&row.1;
    for index in &slot.path {
        while let BoundType::Nullable(inner)=bound{bound=inner;}
        bound=match bound{BoundType::Array(inner)if *index==0=>inner,_=>return false,};
    }
    while let BoundType::Nullable(inner)=bound{bound=inner;}
    matches!(bound,BoundType::Named{owner:BoundOwner::Source(actual),args}if actual==expected&&args.is_empty())
}

fn statement_new_value(stmt:&Stmt)->Option<&Expr>{
    match stmt {
        Stmt::Return(Some(value @ Expr::New{..}))
        |Stmt::VarDecl{initializer:Some(value @ Expr::New{..}),..}
        |Stmt::Assign{value:value @ Expr::New{..},..}
        |Stmt::Expr(value @ Expr::New{..})=>Some(value),
        _=>None,
    }
}

/// Compare the whole getter body, admitting only separately replayed SOURCE
/// constructor TYPE qualification. Arguments, effects, control flow, bindings
/// and every unsupported expression remain part of exact equality.
fn source_return_body_matches_original(
    current:&MethodDecl,saved:&crate::original_string_type_binding::PreparedOriginalMethod<'_>,
    program:&Program,prepared:&PreparedOriginalTypeReplay,binding_units:&[Program],
    hierarchy:&mut crate::instantiated_native_ancestry::BoundHierarchy,facts:&FactSet,
)->bool {
    let Some(id)=current.original_type_context.as_ref().and_then(|context|context.named_declaration_at(current.span,"method_declaration")) else{return false;};
    let (Some(mut a),Some(mut b))=(current.body.clone(),binding_replayed_body(binding_units,id).cloned()) else{return false;};
    let mut originals=Vec::new();
    crate::semantic_analysis::walk_block_stmts(&b,&mut |stmt|{
        if let Some(value @ Expr::New{origin,ty,..})=statement_new_value(stmt){originals.push((origin.source_span(),ty.clone(),value.clone()));}
    });
    let mut valid=true;let mut projections=Vec::new();
    crate::semantic_analysis::walk_block_stmts(&a,&mut |stmt|{
        let Some(value @ Expr::New{origin,..})=statement_new_value(stmt) else{return;};
        let matches=originals.iter().filter(|(site,_,_)|site.is_some()&&*site==origin.source_span()).collect::<Vec<_>>();
        let [(site,ty,original)]=matches.as_slice() else{valid=false;return;};
        if replay_original_birth(value,original,saved.unit,&saved.owner.source_names.as_ref().unwrap().canonical,
            Some(saved.method),hierarchy,program,prepared,binding_units,facts).is_none(){valid=false;return;}
        projections.push((site.unwrap(),ty.clone()));
    });
    if !valid{return false;}
    project_proved_return_new_types(&mut a.statements,&projections);
    clear_resolution_block(&mut a);clear_resolution_block(&mut b);a==b
}

fn value_target_slot(
    expr:&Expr,owner:&TypeDecl,frame:&SignatureCallableKey,state:&SignatureConstraintState,
    catalog:&Catalog,program:&Program,facts:&FactSet,
)->Option<NativeSlotKey>{
    if let Some(slot)=frame_target_slot(expr,owner,frame,state){return Some(slot);}
    let Expr::FieldAccess(receiver,name,_)=expr else{return None;};
    let receiver=value_target_slot(receiver,owner,frame,state,catalog,program,facts)?;
    let mut bindings=catalog.bindings.iter().filter(|(node,_)|*node==receiver.node);
    let row=bindings.next()?;let mut bound=&row.1;
    if bindings.next().is_some(){return None;}
    for index in &receiver.path {
        while let BoundType::Nullable(inner)=bound {bound=inner;}
        bound=match bound {BoundType::Array(inner) if *index==0=>inner,_=>return None,};
    }
    while let BoundType::Nullable(inner)=bound {bound=inner;}
    let BoundType::Named{owner:BoundOwner::Source(original_owner),args}=bound else{return None;};
    if !args.is_empty(){return None;}
    let owners=source_types(program).into_iter().filter(|ty|ty.source_names.as_ref()
        .is_some_and(|names|names.canonical==*original_owner)).collect::<Vec<_>>();
    let [receiver_owner]=owners.as_slice() else{return None;};
    if !source_backend(&receiver_owner.name,facts)||!source_backend(original_owner,facts){return None;}
    let field=field_key_for_resolved_source(state,&receiver_owner.name,name)?;
    Some(NativeSlotKey{node:SignatureDependencyNode::Field{field},path:vec![]})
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
    fn original_constructor_native_callback_annotations_require_exact_selected_formals() {
        let source = r#"
import java.util.Spliterator;
import java.util.function.IntConsumer;
import java.util.function.ToIntFunction;
class Port { int nextInt() { return 7; } }
class Cursor implements Spliterator.OfInt {
    int remaining;
    Port source;
    ToIntFunction<Port> generator;
    Cursor(int count, Port source, ToIntFunction<Port> generator) {
        remaining=count; this.source=source; this.generator=generator;
    }
    public boolean tryAdvance(IntConsumer action) {
        java.util.Objects.requireNonNull(action);
        if (remaining==0) return false;
        remaining--; action.accept(generator.applyAsInt(source)); return true;
    }
    public void forEachRemaining(IntConsumer action) {
        java.util.Objects.requireNonNull(action);
        while (remaining>0) { remaining--; action.accept(generator.applyAsInt(source)); }
    }
    public Spliterator.OfInt trySplit() {
        if (remaining<2) return null;
        int half=remaining/2; remaining-=half; return new Cursor(half,source,generator);
    }
    public long estimateSize() { return remaining; }
    public int characteristics() { return 0; }
}
class Probe {
    static void run() {
        Port port=new Port();
        int[] calls={0};
        IllegalStateException sentinel=new IllegalStateException("generator");
        Spliterator.OfInt captured=new Cursor(2,port,rng->{
            calls[0]++; if (calls[0]==1) throw sentinel; return rng.nextInt();
        });
    }
}
"#;
        let (program, facts, reps, usage, prepared) = prepared_collector_fixture(source);
        fn callback_birth(program: &Program) -> Expr {
            let owner = source_types(program)
                .into_iter()
                .find(|ty| {
                    ty.source_names
                        .as_ref()
                        .is_some_and(|names| names.canonical == "Probe")
                })
                .expect("original Probe");
            let method = owner
                .members
                .iter()
                .find_map(|member| match member {
                    Member::Method(method) if method.name == "run" => Some(method),
                    _ => None,
                })
                .unwrap();
            let mut births = Vec::new();
            crate::semantic_analysis::walk_block_exprs(
                method.body.as_ref().unwrap(),
                &mut |expr| {
                    if matches!(expr, Expr::New { args, .. } if args.iter().any(|arg| matches!(arg, Expr::Lambda { .. })))
                    {
                        births.push(expr.clone());
                    }
                },
            );
            assert_eq!(births.len(), 1, "one original callback constructor site");
            births.pop().unwrap()
        }
        let original_units = prepared
            .units()
            .iter()
            .map(|unit| crate::resolve::replay_local_binding_annotations(unit))
            .collect::<Vec<_>>();
        let mut current = callback_birth(&program);
        let mut original = callback_birth(&original_units[0]);
        clear_resolution_expr(&mut current);
        clear_resolution_expr(&mut original);
        let (
            Expr::New {
                args: current_args,
                ty: current_type,
                ..
            },
            Expr::New {
                args: original_args,
                ty: original_type,
                ..
            },
        ) = (&current, &mut original)
        else {
            unreachable!()
        };
        // TYPE qualification is already an independently checked birth rule.
        *original_type = current_type.clone();
        assert_eq!(current_args.len(), original_args.len());
        for (index, (current, original)) in current_args.iter().zip(original_args).enumerate() {
            if let (
                Expr::Lambda {
                    origin,
                    params,
                    body,
                },
                Expr::Lambda {
                    origin: old_origin,
                    params: old_params,
                    body: old_body,
                },
            ) = (current, &mut *original)
            {
                assert_eq!(origin, old_origin);
                assert_eq!(
                    body, old_body,
                    "measured original callback body remains unchanged"
                );
                assert_eq!(params.len(), old_params.len());
                for (param, old) in params.iter().zip(old_params) {
                    assert_eq!(param.binding, old.binding);
                    assert_eq!(param.name, old.name);
                    assert_eq!(param.source_name, old.source_name);
                    assert!(old.ty.is_none(), "fixture parameter is originally implicit");
                    assert!(
                        param.ty.is_some(),
                        "observe actual selected ctor SAM annotation"
                    );
                    old.ty = param.ty.clone();
                }
            } else {
                assert_eq!(
                    current, original,
                    "non-functional constructor argument {index}"
                );
            }
        }
        assert_eq!(
            current, original,
            "all remaining original/current constructor syntax must match"
        );
        let state =
            collect_signature_constraints_with_representations(&program, &reps, &usage, &facts);
        let collected = collect(&program, &usage, &facts, Some(&prepared), &state);
        let captured = state
            .original_storage_origins
            .iter()
            .find_map(|(node, origin)| {
                (origin.declaration().original_name() == "captured").then_some(node.clone())
            })
            .expect("exact original captured destination");
        let proved = |collected: &Collected| {
            collected
                .catalog
                .demands()
                .iter()
                .any(|demand| demand.slot.node == captured && demand.slot.path.is_empty())
        };
        assert!(
            proved(&collected),
            "selected native ctor SAM annotation replay: {:?}",
            collected.unresolved
        );

        fn change_callback(program: &mut Program, change_type: bool) {
            let owner = program
                .types
                .iter_mut()
                .find(|ty| ty.name == "Probe")
                .unwrap();
            let method = owner
                .members
                .iter_mut()
                .find_map(|member| match member {
                    Member::Method(method) if method.name == "run" => Some(method),
                    _ => None,
                })
                .unwrap();
            fn change(block: &mut Block, change_type: bool) -> bool {
                for stmt in &mut block.statements {
                    match stmt {
                        Stmt::VarDecl {
                            initializer: Some(Expr::New { args, .. }),
                            ..
                        } => {
                            for arg in args {
                                if let Expr::Lambda { params, body, .. } = arg {
                                    if change_type {
                                        params[0].ty = Some(JavaType::Named {
                                            name: "java.lang.String".into(),
                                            args: vec![],
                                        });
                                    } else {
                                        *body = crate::java_ir::LambdaBody::Expr(Box::new(
                                            Expr::Literal(Literal::Int(9)),
                                        ));
                                    }
                                    return true;
                                }
                            }
                        }
                        Stmt::Block(child) => {
                            if change(child, change_type) {
                                return true;
                            }
                        }
                        _ => {}
                    }
                }
                false
            }
            assert!(change(method.body.as_mut().unwrap(), change_type));
        }
        for change_type in [false, true] {
            let mut changed = program.clone();
            change_callback(&mut changed, change_type);
            let rejected = collect(&changed, &usage, &facts, Some(&prepared), &state);
            assert!(
                !proved(&rejected),
                "same origin cannot admit a changed callback body or inferred input type"
            );
        }
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.util.function.ToIntFunction".into(),
                rust_type_name: "ToIntFunction".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            },
        );
        assert!(
            !proved(&collect(
                &program,
                &usage,
                &replaced,
                Some(&prepared),
                &state
            )),
            "same Rust spelling cannot borrow the default native SAM annotation contract"
        );
        let mut replaced_member = facts.clone();
        replaced_member.external_crate_api_mapping_facts.push(
            crate::facts::ExternalCrateApiMappingFact {
                receiver_type: "java.util.function.ToIntFunction".into(),
                method_name: "applyAsInt".into(),
                arg_count: Some(1),
                rust_name: "apply_as_int".into(),
                provenance: FactProvenance::ExternalLibraryPack,
            },
        );
        assert!(
            !proved(&collect(
                &program,
                &usage,
                &replaced_member,
                Some(&prepared),
                &state
            )),
            "same native owner/Rust method spelling cannot borrow a replaced SAM member contract"
        );
    }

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
            ("abruptCommitsAndReentry", "i", vec![]),
            ("abruptCommitsAndReentry", "bulk", vec![]),
            ("nullEvenExhausted", "refs", vec![]),
            ("splitting", "refs", vec![]),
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
    fn constructor_type_replay_preserves_original_formals_body_and_argument_syntax() {
        let source=r#"
package sample;
class Host {
    interface Item {}
    static final class Cell implements Item {}
    static class Cursor {
        Item saved;
        Cursor(Item item) {
            Item local=(Item)item;
            Item[] values=new Item[]{local};
            this.saved=values[0];
        }
    }
    static Cursor born(Item item) { return new Cursor((Item)item); }
}
"#;
        let parsed=crate::parser::parse_java_source(source);
        let raw=parsed.program;
        let resolved=crate::resolve::resolve_program(&raw,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let program=&resolved.program;
        let hierarchy=crate::instantiated_native_ancestry::BoundHierarchy::bind_original_units(&[&raw]).unwrap();
        let get=|program:&Program| source_types(program).into_iter().find(|ty|
            ty.source_names.as_ref().is_some_and(|n|n.canonical=="sample.Host.Cursor")).unwrap().clone();
        let original=get(&raw); let current=get(program);
        let ctor=|ty:&TypeDecl|ty.members.iter().find_map(|m|match m{Member::Constructor(c)=>Some(c.clone()),_=>None}).unwrap();
        let saved=ctor(&original); let actual=ctor(&current);
        let replay=crate::resolve::replay_local_binding_annotations(&raw);
        let expected=ctor(&get(&replay));
        assert_ne!(actual.params[0].ty,expected.params[0].ty,"exercise real production nested TYPE qualification");
        let mut bind=|ty:&JavaType|hierarchy.bind_original_type(&raw,"sample.Host.Cursor",ty).ok();
        assert!(replay_written_params(&actual.params,&expected.params,&mut bind,program,&raw));
        // Symbol formals retain their ORIGINAL binding baseline independently
        // of the body frame; qualification alone must not replace that baseline.
        let mut selected=saved.params.clone(); selected[0].ty=actual.params[0].ty.clone();
        assert!(replay_written_params(&selected,&saved.params,&mut bind,program,&raw));
        let mut body=actual.body.clone().unwrap();let mut saved_body=expected.body.clone().unwrap();
        assert!(replay_written_block(&mut body,&saved_body,&mut bind,program,&raw));
        clear_resolution_block(&mut body);clear_resolution_block(&mut saved_body);
        assert_eq!(body,saved_body,"all non-TYPE statement/argument/binding data remains exact");
        for field in 0..4 {
            let mut bad=actual.params.clone();
            match field {0=>bad[0].ty=JavaType::Named{name:"foreign.Item".into(),args:vec![]},
                1=>bad[0].name.push_str("changed"),2=>bad[0].is_varargs=true,_=>bad[0].binding=None}
            assert!(!replay_written_params(&bad,&expected.params,&mut bind,program,&raw));
        }
        let mut changed_body=body.clone();changed_body.statements.push(Stmt::Return(None));
        assert!(!replay_written_block(&mut changed_body,&saved_body,&mut bind,program,&raw));
        let mut changed_arg=body.clone();
        let Stmt::VarDecl{initializer:Some(Expr::Cast{expr,..}),..}=&mut changed_arg.statements[0]else{panic!("actual cast initializer")};
        *expr=Box::new(Expr::Literal(Literal::Null));
        assert!(replay_written_block(&mut changed_arg,&saved_body,&mut bind,program,&raw));
        assert_ne!(changed_arg,saved_body,"TYPE projection never approves changed argument semantics");
        let generic=crate::parser::parse_java_source("class Binder<T> { Binder(T item) {} }").program;
        let generic_hierarchy=crate::instantiated_native_ancestry::BoundHierarchy::bind_original_units(&[&generic]).unwrap();
        let mut binder=|ty:&JavaType|generic_hierarchy.bind_original_type(&generic,"Binder",ty).ok();
        let mut wrong=JavaType::Named{name:"sample.Host.Item".into(),args:vec![]};
        assert!(!replay_written_type(&mut wrong,&JavaType::Named{name:"T".into(),args:vec![]},&mut binder,program,&raw));
    }

    #[test]
    fn original_parent_arguments_replay_exact_nested_and_cross_unit_source_identity() {
        let item = crate::parser::parse_java_source("package external; public class Item {} ").program;
        let unit = crate::parser::parse_java_source(r#"
import java.util.Spliterator;
import external.Item;
class Host {
    static class Local {}
    static class Cursor implements Spliterator<Local> {}
    static class Imported implements Spliterator<Item> {}
    static class Generic<T> implements Spliterator<T> {}
}
class Shadow { static class Local {} }
"#).program;
        let hierarchy = crate::instantiated_native_ancestry::BoundHierarchy::bind_original_units(&[&unit,&item]).unwrap();
        let mut namespace=unit.clone(); namespace.types.extend(item.types.clone());
        let find=|name:&str|source_types(&unit).into_iter().find(|ty|
            ty.source_names.as_ref().is_some_and(|n|n.canonical==name)).unwrap();
        let original=find("Host.Cursor");
        let mut qualified=original.clone();
        qualified.implements=vec!["Spliterator<Host.Local>".into()];
        assert!(original_provider_parents_match(&qualified,original,&unit,&namespace,&namespace,&hierarchy),
            "unchanged short native outer owner must permit proved nested argument qualification");
        qualified.implements=vec!["java.util.Spliterator<Host.Local>".into()];
        assert!(original_provider_parents_match(&qualified,original,&unit,&namespace,&namespace,&hierarchy));
        for wrong in ["Spliterator<Shadow.Local>","Spliterator<foreign.Host.Local>",
            "Spliterator<Host.Local, Host.Local>","Spliterator<? extends Host.Local>",
            "Spliterator<Host.Local[]>","Spliterator<long>","foreign.Spliterator<Host.Local>"] {
            let mut changed=qualified.clone(); changed.implements=vec![wrong.into()];
            assert!(!original_provider_parents_match(&changed,original,&unit,&namespace,&namespace,&hierarchy),"{wrong}");
        }
        let imported=find("Host.Imported"); let mut current=imported.clone();
        current.implements=vec!["Spliterator<external.Item>".into()];
        assert!(original_provider_parents_match(&current,imported,&unit,&namespace,&namespace,&hierarchy),
            "cross-unit declaration census must retain the selected original identity");
        assert!(!original_provider_parents_match(&current,imported,&unit,&namespace,&unit,&hierarchy),
            "missing immutable external declaration cannot be inferred from its name");
        let generic=find("Host.Generic"); let mut changed=generic.clone();
        changed.implements=vec!["Spliterator<Host.Local>".into()];
        assert!(!original_provider_parents_match(&changed,generic,&unit,&namespace,&namespace,&hierarchy),
            "a lexical binder cannot become a SOURCE declaration");
        let original_arg=JavaType::Named{name:"Local".into(),args:vec![]};
        let qualified_arg=JavaType::Named{name:"Host.Local".into(),args:vec![]};
        let bound=BoundType::Named{owner:BoundOwner::Source("Host.Local".into()),args:vec![]};
        assert!(!original_parent_argument_matches(&JavaType::Nullable(Box::new(qualified_arg.clone())),
            &original_arg,&bound,&namespace,&namespace),"qualification cannot add a null shell");
        assert!(!original_parent_argument_matches(&JavaType::Array(Box::new(JavaType::Array(Box::new(qualified_arg)))),
            &JavaType::Array(Box::new(original_arg)),&BoundType::Array(Box::new(bound)),&namespace,&namespace),
            "qualification cannot change array rank");
        let wildcard_saved=crate::parser::parse_hierarchy_type("Box<? extends Local>");
        let wildcard_changed=crate::parser::parse_hierarchy_type("Box<? super Host.Local>");
        let wildcard_bound=BoundType::Named{owner:BoundOwner::External("Box".into()),args:vec![BoundType::Wildcard{
            is_super:false,bound:Some(Box::new(BoundType::Named{owner:BoundOwner::Source("Host.Local".into()),args:vec![]}))}]};
        assert!(!original_parent_argument_matches(&wildcard_changed,&wildcard_saved,&wildcard_bound,&namespace,&namespace),
            "variance must remain exact");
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
            &qualified, original, &raw, &raw, &raw, &hierarchy
        ));
        for wrong in [
            "Shadow.Bounds<int[]>",
            "foreign.Host.Bounds<int[]>",
            "Host.Bounds<long[]>",
        ] {
            let mut changed = qualified.clone();
            changed.extends = Some(wrong.into());
            assert!(
                !original_provider_parents_match(&changed, original, &raw, &raw, &raw, &hierarchy),
                "changed parent/arguments must refuse: {wrong}"
            );
        }
        let mut relation = qualified.clone();
        relation.extends = None;
        relation.implements.push("Host.Bounds<int[]>".into());
        assert!(!original_provider_parents_match(
            &relation, original, &raw, &raw, &raw, &hierarchy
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
            !original_provider_parents_match(&qualified, original, &raw, &identities, &raw, &hierarchy),
            "copied canonical spelling cannot borrow another original declaration"
        );
    }
}

#[cfg(test)]
mod source_transit_contracts {
    use super::*;

    #[test]
    fn original_whole_reference_boundaries_preserve_aliases_and_refuse_unknown_or_retargeted_inputs() {
        let additions=r#"
 static Spliterator.OfInt absent;
 static Spliterator.OfInt keep(Spliterator.OfInt value){return value;}
 static Spliterator.OfInt mixed(Spliterator.OfInt value){return value;}
 static Spliterator.OfInt splitInput(Spliterator.OfInt value){return value;}
 static Spliterator.OfInt fresh(Spliterator.OfInt value){return new Cursor(1);}
 static Spliterator.OfInt packed(Spliterator.OfInt... values){return values[0];}
 static Spliterator.OfInt pick(int n,Spliterator.OfInt value){return absent;}
 static Spliterator.OfInt pick(long n,Spliterator.OfInt value){return value;}
 static void boundaries(Spliterator.OfInt incoming){
  Spliterator.OfInt seed=new Cursor(4);
  Spliterator.OfInt kept=keep(seed);
  Spliterator.OfInt nullView=keep(null);
  Spliterator.OfInt freshView=fresh(seed);
  Spliterator.OfInt splitView=seed.trySplit();
  Spliterator.OfInt mixedKnown=mixed(seed);
  Spliterator.OfInt mixedUnknown=mixed(incoming);
  Spliterator.OfInt splitKnown=splitInput(seed);
  Spliterator.OfInt splitUnknown=splitInput(seed.trySplit());
  Spliterator.OfInt packedView=packed(seed);
  Spliterator.OfInt overloaded=pick(1,seed);
  Spliterator.OfInt overloadDonor=pick(1L,seed);
 }
"#;
        let source=SOURCE.replacen(" static long run()",&format!("{additions}\n static long run()"),1);
        assert_ne!(source,SOURCE);
        let (program,facts,reps,usage,prepared,signatures)=crate::lower::publication_test_planning_context_with_signatures(
            vec![("Probe.java",&source)],"Probe","run");
        let state=collect_signature_constraints_with_representations(program,reps,usage,facts);
        let collected=collect(program,usage,facts,Some(&prepared),&state);
        let local=|name:&str|state.original_storage_origins.iter().find_map(|(node,origin)|match node {
            SignatureDependencyNode::MethodLocal{method,..} if method.rust_name=="boundaries"&&origin.declaration().original_name()==name=>
                Some(NativeSlotKey{node:node.clone(),path:vec![]}),_=>None,
        }).unwrap_or_else(||panic!("exact original boundaries/{name}"));
        let selected=|name:&str,collected:&Collected|collected.catalog.demands().iter().any(|demand|demand.slot==local(name));
        for name in ["seed","kept","nullView","freshView","splitView"] {
            assert!(selected(name,&collected),"known reference boundary {name}: {:?}",collected.unresolved);
        }
        for name in ["mixedKnown","mixedUnknown","splitKnown","splitUnknown","packedView","overloaded","overloadDonor"] {
            assert!(!selected(name,&collected),"unproved call input/layout/overload must remain visible: {name}");
        }
        let null_slot=local("nullView");
        let crate::plan_contracts::SlotResolution::Resolved(null_shape)=signatures.native_contract_shape(&null_slot.node)else{panic!("actual nullable relay result");};
        assert!(null_shape.optional_element_type().is_some(),"null reference transport is distinct from provider identity: {null_shape:?}");
        let units=prepared.units().iter().collect::<Vec<_>>();let scope=prepared.hierarchy_owner_scope();
        let (mut hierarchy,_)=crate::instantiated_native_ancestry::BoundHierarchy::bind_original_units_partial_with_owner_scope(&units,scope.as_ref());
        let bindings=prepared.units().iter().map(crate::resolve::replay_local_binding_annotations).collect::<Vec<_>>();
        let plans=crate::java_spliterator_plan::plan(program,facts,usage);
        let mut observed=collect(program,usage,facts,Some(&prepared),&state);
        let edges=collect_original_reference_edges(program,&prepared,&bindings,&state,&mut hierarchy,&plans,facts,&mut observed);
        assert!(!edges.iter().any(|edge|edge.source==local("seed").node&&edge.target==local("splitView").node),
            "native Split must never become an ordinary receiver/reference edge");
        assert!(!edges.iter().any(|edge|matches!((&edge.source,&edge.target),
            (SignatureDependencyNode::MethodParam{method:a,..},SignatureDependencyNode::MethodReturn{method:b})
                if a.rust_name=="fresh"&&b.rust_name=="fresh")),"fresh constructor return is not its input header");
        let owner=source_types(program).into_iter().find(|owner|owner.name=="Probe").unwrap();
        let body=owner.members.iter().find_map(|member|match member {
            Member::Method(method) if method.name=="boundaries"=>method.body.as_ref(),_=>None,
        }).unwrap();
        let mut donor=None;let mut split_argument_selected=false;
        crate::semantic_analysis::walk_block_exprs(body,&mut|expr|{
            if let Expr::Call{name,args,resolved:Some(call),..}=expr {
                if name=="pick"&&matches!(args.first(),Some(Expr::Literal(Literal::Long(1)))){donor=Some(call.clone());}
                if name=="splitInput"&&matches!(args.first(),Some(Expr::Call{name,..})if name=="trySplit"){
                    split_argument_selected=call.invocation_is_consistent()&&call.invocation.is_some();
                }
            }
        });
        assert!(split_argument_selected,"negative must have an actual selected SOURCE call around the native result");
        let donor=donor.expect("real selected long overload receipt");
        let mut changed=program.clone();
        fn retarget(block:&mut Block,donor:&crate::java_ir::ResolvedCall)->bool {
            for stmt in &mut block.statements {
                match stmt {
                    Stmt::VarDecl{initializer:Some(Expr::Call{name,args,resolved,..}),..}
                        if name=="pick"&&matches!(args.first(),Some(Expr::Literal(Literal::Int(1))))=>{
                        *resolved=Some(donor.clone());assert!(resolved.as_ref().unwrap().invocation_is_consistent());return true;
                    }
                    Stmt::Block(child)=>if retarget(child,donor){return true;},_=>{},
                }
            }
            false
        }
        let body=changed.types.iter_mut().find(|owner|owner.name=="Probe").unwrap().members.iter_mut().find_map(|member|match member {
            Member::Method(method) if method.name=="boundaries"=>method.body.as_mut(),_=>None,
        }).unwrap();
        assert!(retarget(body,&donor));
        let denied=collect(&changed,usage,facts,Some(&prepared),&state);
        assert!(!selected("overloaded",&denied),"same owner/name and a self-consistent long receipt do not prove original int overload selection");
    }

    #[test]
    fn actual_local_read_relay_storage_boundary_diagnostic() {
        let source = include_str!(
            "../tests/fixtures/native_source_spliterator_read/NativeSourceSpliteratorLocalReadProbe.java"
        );
        let (program, facts, reps, usage, prepared, signatures) =
            crate::lower::publication_test_planning_context_with_signatures(
                vec![("NativeSourceSpliteratorLocalReadProbe.java", source)],
                "NativeSourceSpliteratorLocalReadProbe",
                "run",
            );
        let state = collect_signature_constraints_with_representations(program, reps, usage, facts);
        let collected = collect(program, usage, facts, Some(&prepared), &state);
        let mut targets = Vec::new();
        for (node, origin) in &state.original_storage_origins {
            let original_name = origin.declaration().original_name();
            let label = match node {
                SignatureDependencyNode::MethodLocal { method, .. }
                    if method.rust_name == "run"
                        && matches!(original_name, "parent" | "alias" | "bulk" | "once") =>
                {
                    Some(original_name)
                }
                SignatureDependencyNode::MethodParam {
                    method, index: 0, ..
                } if method.rust_name == "relay" => Some("relay-param"),
                SignatureDependencyNode::MethodReturn { method } if method.rust_name == "relay" => {
                    Some("relay-return")
                }
                SignatureDependencyNode::Field { .. } if original_name == "stored" => {
                    Some("stored")
                }
                _ => None,
            };
            if let Some(label) = label {
                targets.push((label, node.clone()));
            }
        }
        fn bounded(value: impl std::fmt::Debug) -> String {
            format!("{value:?}").chars().take(2400).collect()
        }
        for (label, node) in &targets {
            let slot = NativeSlotKey {
                node: node.clone(),
                path: vec![],
            };
            let binding = collected
                .catalog
                .bindings
                .iter()
                .filter(|(candidate, _)| candidate == node)
                .collect::<Vec<_>>();
            let destination = collected
                .catalog
                .destinations
                .iter()
                .filter(|row| row.slot == slot)
                .collect::<Vec<_>>();
            let origins = collected
                .catalog
                .demands()
                .iter()
                .filter(|origin| origin.slot == slot)
                .collect::<Vec<_>>();
            eprintln!(
                "LOCAL_READ_BOUNDARY label={label} node={node:?} original_bound={} destination={} unproved={} demands={} constraints={}",
                bounded(binding),
                bounded(destination),
                collected.catalog.unproved_producers.contains(&slot),
                bounded(origins),
                bounded(collection_storage_node_constraints(&state, node))
            );
            if let crate::plan_contracts::SlotResolution::Resolved(shape) =
                signatures.native_contract_shape(node)
            {
                let rendered =
                    crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                        shape, facts, reps,
                    );
                eprintln!(
                    "LOCAL_READ_SOLVED label={label} shape={} rust={}",
                    bounded(shape),
                    crate::emit::emit_type(&rendered)
                );
            } else {
                eprintln!("LOCAL_READ_SOLVED label={label} missing-or-ambiguous");
            }
        }
        for (left, right, _, projection) in
            collection_storage_edges(&state, usage, CollectionStorageEdgeKind::All)
                .into_iter()
                .skip(state.method_generic_bound_edges.len())
        {
            if targets
                .iter()
                .any(|(_, node)| node == &left.0 || node == &right.0)
            {
                eprintln!(
                    "LOCAL_READ_EDGE {:?}{:?} -> {:?}{:?} projection={projection:?}",
                    left.0, left.1, right.0, right.1
                );
            }
        }
        let units = prepared.units().iter().collect::<Vec<_>>();
        let owner_scope = prepared.hierarchy_owner_scope();
        let (mut hierarchy,_)=crate::instantiated_native_ancestry::BoundHierarchy::bind_original_units_partial_with_owner_scope(&units,owner_scope.as_ref());
        let binding_units = prepared
            .units()
            .iter()
            .map(crate::resolve::replay_local_binding_annotations)
            .collect::<Vec<_>>();
        for owner in source_types(program) {
            for member in &owner.members {
                let Member::Method(method) = member else {
                    continue;
                };
                let Some(body) = &method.body else {
                    continue;
                };
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    if let Expr::Call {
                        name,
                        resolved,
                        receiver,
                        ..
                    } = expr
                        && name == "relay"
                    {
                        let selected = selected_source_return_slot(
                            expr,
                            program,
                            &state,
                            &collected.catalog,
                            &prepared,
                            &binding_units,
                            &mut hierarchy,
                            facts,
                        );
                        let receiver_agrees = resolved.as_ref().and_then(|call| {
                            source_types(program).into_iter().find(|owner| owner.name == call.declaring_type)
                        }).is_some_and(|callee| source_getter_receiver_matches_original_owner(
                            expr, callee, program, &state, &collected.catalog, &prepared, facts,
                        ));
                        eprintln!(
                            "LOCAL_READ_RELAY_CALL receiver={} original_receiver_agrees={} selected_return={:?} call={}",
                            bounded(receiver),
                            receiver_agrees,
                            selected,
                            bounded(resolved.as_ref().map(|call| (
                                &call.declaring_type,
                                &call.rust_name,
                                call.kind,
                                call.invocation_is_consistent()
                            )))
                        );
                    }
                });
            }
        }
        for reason in &collected.unresolved {
            eprintln!("LOCAL_READ_UNRESOLVED {}", bounded(reason));
        }
        assert_eq!(targets.len(), 7, "one exact ORIGINAL node per observed boundary: {targets:?}");
        // This is an observation of the exact pipeline seam, not an assertion
        // that any missing native destination has been admitted or executed.
    }


    #[test]
    fn original_concrete_source_alias_field_and_getter_reach_only_native_destinations() {
        let source=include_str!("../tests/fixtures/native_source_spliterator_read/NativeSourceSpliteratorLocalReadProbe.java");
        let (program,facts,reps,usage,prepared,signatures)=crate::lower::publication_test_planning_context_with_signatures(
            vec![("NativeSourceSpliteratorLocalReadProbe.java",source)],"NativeSourceSpliteratorLocalReadProbe","run");
        let state=collect_signature_constraints_with_representations(program,reps,usage,facts);
        let collected=collect(program,usage,facts,Some(&prepared),&state);
        let mut seen=Vec::new();
        for (node,origin) in &state.original_storage_origins {
            let name=origin.declaration().original_name();
            let label=match node {
                SignatureDependencyNode::MethodLocal{method,..} if method.rust_name=="run"&&matches!(name,"parent"|"alias"|"bulk"|"once")=>Some(name),
                SignatureDependencyNode::MethodParam{method,index:0,..} if method.rust_name=="relay"=>Some("relay-param"),
                SignatureDependencyNode::MethodReturn{method} if method.rust_name=="relay"=>Some("relay-return"),
                SignatureDependencyNode::Field{..} if name=="stored"=>Some("stored"),_=>None,
            };
            let Some(label)=label else{continue;};seen.push(label);
            let slot=NativeSlotKey{node:node.clone(),path:vec![]};
            assert!(collected.catalog.demands().iter().any(|origin|origin.slot==slot),"missing native {label}: demands={:?}; unresolved={:?}",collected.catalog.demands(),collected.unresolved);
            let crate::plan_contracts::SlotResolution::Resolved(shape)=signatures.native_contract_shape(node)else{panic!("actual solved {label}");};
            assert!(shape.native_allocation.shared()&&!shape.native_allocation.interior_mutable()&&!shape.native_allocation.sync()
                &&shape.view==ViewShape::Native&&shape.dispatch==DispatchShape::Concrete,"{label}: {shape:?}");
            let rendered=crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape,facts,reps);
            fn payload(ty:&crate::rust_ir::RustType)->&crate::rust_ir::RustType {
                match ty {crate::rust_ir::RustType::Option(inner)|crate::rust_ir::RustType::Ref{inner,..}=>payload(inner),other=>other}
            }
            assert!(matches!(payload(&rendered),crate::rust_ir::RustType::Generic{base,..}if base=="JavaLocalSpliterator"),
                "final {label} must expose its solved native header, not BoxAny: {}",crate::emit::emit_type(&rendered));
        }
        seen.sort();assert_eq!(seen,["alias","bulk","once","parent","relay-param","relay-return","stored"]);
        for name in ["original","bulkSource","provider","sourceOnce"] {
            let transit=collected.catalog.transits.iter().find(|row|state.original_storage_origins.get(&row.slot.node)
                .is_some_and(|origin|origin.declaration().original_name()==name)).unwrap_or_else(||panic!("exact ORIGINAL concrete SOURCE storage {name}"));
            assert!(collected.catalog.transit_origins.iter().any(|origin|origin.slot==transit.slot),"missing transit producer {name}; {:?}",collected.unresolved);
            assert!(!collected.catalog.demands().iter().any(|origin|origin.slot==transit.slot),"SOURCE payload is not a native allocation slot: {name}");
        }
    }

    const SOURCE:&str=r#"
import java.util.Spliterator;
import java.util.function.IntConsumer;
class Bounds {int remaining;Bounds(int n){remaining=n;}}
final class Cursor extends Bounds implements Spliterator.OfInt {
 Cursor(int n){super(n);}
 public Spliterator.OfInt trySplit(){return null;}
 public boolean tryAdvance(IntConsumer action){java.util.Objects.requireNonNull(action);if(remaining==0)return false;remaining--;action.accept(7);return true;}
 public void forEachRemaining(IntConsumer action){java.util.Objects.requireNonNull(action);while(remaining>0){remaining--;action.accept(7);}}
 public long estimateSize(){return remaining;}
 public int characteristics(){return Spliterator.SIZED;}
}
final class Holder {Cursor value;Cursor get(){value=new Cursor(2);return value;}}
class Probe {
 static Cursor pass(Cursor value){return value;}
 static long run(){Cursor original=new Cursor(2);Cursor alias=pass(original);Spliterator.OfInt good=alias;Cursor[] rows={new Cursor(1),null};Spliterator.OfInt cell=rows[0];Holder holder=new Holder();Spliterator.OfInt getter=holder.get();return good.estimateSize()+cell.estimateSize()+getter.estimateSize();}
 static long unknown(Cursor incoming){Cursor known=new Cursor(2);known=incoming;Spliterator.OfInt rejected=known;return rejected.estimateSize();}
 static long cycle(Cursor incoming){Cursor first=incoming;Cursor second=first;first=second;Spliterator.OfInt rejectedCycle=second;return rejectedCycle.estimateSize();}
 static long mutual(Cursor incoming){Cursor first=new Cursor(1);Cursor second=new Cursor(1);first=incoming;second=first;Spliterator.OfInt rejectedMutual=second;return rejectedMutual.estimateSize();}
 static long nullOrBirth(boolean missing){Cursor value=null;if(!missing)value=new Cursor(2);Spliterator.OfInt nullable=value;return missing?0:nullable.estimateSize();}
}
"#;
    #[test]
    fn source_transit_bootstraps_without_factory_and_refuses_unknown_cycles_and_stale_births() {
        let (program,facts,reps,usage,prepared)=crate::lower::publication_test_planning_context(vec![("Probe.java",SOURCE)],"Probe","run");
        let state=collect_signature_constraints_with_representations(program,reps,usage,facts);
        let collected=collect(program,usage,facts,Some(&prepared),&state);
        let selected=|collected:&Collected,name:&str|collected.catalog.demands().iter().any(|origin|
            state.original_storage_origins.get(&origin.slot.node).is_some_and(|original|original.declaration().original_name()==name));
        for name in ["good","cell","getter","nullable"] {assert!(selected(&collected,name),"known original birth must reach {name}; {:?}",collected.unresolved);}
        for name in ["rejected","rejectedCycle","rejectedMutual"] {assert!(!selected(&collected,name),"unknown input cannot borrow sibling/backward birth at {name}");}
        assert!(collected.catalog.demands().iter().all(|demand|!collected.catalog.transits.iter().any(|source|source.slot==demand.slot)));
        for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
            let mut replaced=facts.clone();replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
                type_name:"Cursor".into(),rust_type_name:"Cursor".into(),reference_identity_method:None,provenance,
            });
            let denied=collect(program,usage,&replaced,Some(&prepared),&state);
            assert!(!selected(&denied,"good"),"same Rust backend replacement cannot donate original SOURCE provenance");
        }
        let mut changed=program.clone();
        let cursor=changed.types.iter_mut().find(|ty|ty.name=="Cursor").unwrap();
        let ctor=cursor.members.iter_mut().find_map(|member|match member{Member::Constructor(ctor)=>Some(ctor),_=>None}).unwrap();
        ctor.body.as_mut().unwrap().statements.push(Stmt::Expr(Expr::Literal(Literal::Int(99))));
        let denied=collect(&changed,usage,facts,Some(&prepared),&state);
        assert!(!selected(&denied,"good"),"changed constructor body cannot seed transit");
    }
}

#[cfg(test)]
mod source_getter_authority_contracts {
    use super::*;
    #[test]
    fn source_getter_dispatch_replays_original_flags_body_and_member_backend() {
        const SOURCE:&str=r#"
import java.util.Spliterator;
import java.util.function.IntConsumer;
class Bounds {int remaining;Bounds(int n){remaining=n;}}
final class Cursor extends Bounds implements Spliterator.OfInt {
 Cursor(int n){super(n);}
 public Spliterator.OfInt trySplit(){return null;}
 public boolean tryAdvance(IntConsumer action){java.util.Objects.requireNonNull(action);if(remaining==0)return false;remaining--;action.accept(7);return true;}
 public void forEachRemaining(IntConsumer action){java.util.Objects.requireNonNull(action);while(remaining>0){remaining--;action.accept(7);}}
 public long estimateSize(){return remaining;}
 public int characteristics(){return 0;}
}
final class FixedHolder {Cursor get(){return new Cursor(2);}}
final class OtherFixedHolder {Cursor value;Cursor get(){return value;}}
class VirtualHolder {Cursor get(){return new Cursor(2);}}
class OtherHolder extends VirtualHolder {Cursor get(){return null;}}
class Probe {
 static long run(){FixedHolder holder=new FixedHolder();OtherFixedHolder other=new OtherFixedHolder();Cursor ignored=other.get();Spliterator.OfInt fixed=holder.get();return fixed.estimateSize();}
 static long virtualUse(VirtualHolder holder){Spliterator.OfInt denied=holder.get();return denied.estimateSize();}
}
"#;
        let (program,facts,reps,usage,prepared)=crate::lower::publication_test_planning_context(vec![("Probe.java",SOURCE)],"Probe","run");
        let state=collect_signature_constraints_with_representations(program,reps,usage,facts);
        let collected=collect(program,usage,facts,Some(&prepared),&state);
        let call_for=|owner:&str|{
            let mut found=Vec::new();crate::semantic_analysis::walk_program_exprs(program,&mut |expr|{
                if matches!(expr,Expr::Call{resolved:Some(call),..}if call.declaring_type==owner&&call.rust_name=="get"){found.push(expr.clone());}
            });
            assert_eq!(found.len(),1);found.pop().unwrap()
        };
        let fixed=call_for("FixedHolder");let virtual_call=call_for("VirtualHolder");let other=call_for("OtherFixedHolder");
        let units=prepared.units().iter().collect::<Vec<_>>();let owner_scope=prepared.hierarchy_owner_scope();
        let (mut hierarchy,_)=crate::instantiated_native_ancestry::BoundHierarchy::bind_original_units_partial_with_owner_scope(&units,owner_scope.as_ref());
        let bindings=prepared.units().iter().map(crate::resolve::replay_local_binding_annotations).collect::<Vec<_>>();
        assert!(selected_source_return_slot(&fixed,program,&state,&collected.catalog,&prepared,&bindings,&mut hierarchy,facts).is_some(),"immutable final owner and original constructor body are a real positive");
        assert!(selected_source_return_slot(&virtual_call,program,&state,&collected.catalog,&prepared,&bindings,&mut hierarchy,facts).is_none(),"declaring virtual body cannot substitute for override dispatch");
        let mut retargeted=other.clone();
        let Expr::Call{resolved:Some(selected_fixed),..}=&fixed else{panic!("real selected A.get");};
        let Expr::Call{resolved,..}=&mut retargeted else{panic!("real B receiver");};
        *resolved=Some(selected_fixed.clone());
        assert!(resolved.as_ref().unwrap().invocation_is_consistent(),"counterexample keeps a coherent receipt, not malformed metadata");
        assert!(selected_source_return_slot(&retargeted,program,&state,&collected.catalog,&prepared,&bindings,&mut hierarchy,facts).is_none(),"original B receiver cannot borrow original final A.get body through coherent metadata replacement");

        for owner_final in [false,true] {
            let mut changed=program.clone();let owner=changed.types.iter_mut().find(|owner|owner.name=="VirtualHolder").unwrap();
            if owner_final {owner.modifiers.push(Modifier::Final);}else{
                let method=owner.members.iter_mut().find_map(|member|match member{Member::Method(method)if method.name=="get"=>Some(method),_=>None}).unwrap();method.modifiers.push(Modifier::Final);
            }
            assert!(selected_source_return_slot(&virtual_call,&changed,&state,&collected.catalog,&prepared,&bindings,&mut hierarchy,facts).is_none(),"added current final flag cannot create immutable dispatch proof");
        }
        let mut changed=program.clone();let owner=changed.types.iter_mut().find(|owner|owner.name=="FixedHolder").unwrap();
        let method=owner.members.iter_mut().find_map(|member|match member{Member::Method(method)if method.name=="get"=>Some(method),_=>None}).unwrap();
        method.body.as_mut().unwrap().statements.push(Stmt::Expr(Expr::Literal(Literal::Int(99))));
        assert!(selected_source_return_slot(&fixed,&changed,&state,&collected.catalog,&prepared,&bindings,&mut hierarchy,facts).is_none(),"changed getter effects cannot transport an original return body");
        for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
            let mut replaced=facts.clone();replaced.external_crate_api_mapping_facts.push(crate::facts::ExternalCrateApiMappingFact{
                receiver_type:"FixedHolder".into(),method_name:"get".into(),arg_count:Some(0),rust_name:"get".into(),provenance,
            });
            assert!(selected_source_return_slot(&fixed,program,&state,&collected.catalog,&prepared,&bindings,&mut hierarchy,&replaced).is_none(),"same Rust method spelling is still a selected replacement");
        }
    }
}
