//! Original-unit native ancestry and selected source protocol contracts.
//! Native ownership comes from bound declarations, never merged imports;
//! executable adapters additionally require canonical-copy/body-context proof.
use crate::{
    facts::FactSet,
    instantiated_native_ancestry::{BoundHierarchy, BoundType, NativeParent},
    java_ir::{JavaType, Member, Program, TypeDecl, TypeKind},
    java_signature::JavaCallableKey,
    storage_strategy::StoragePlacement,
    usage::UsageFacts,
};
use std::hash::{Hash, Hasher};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorAncestryFact {
    /// Stable canonical original declaration identity, never a short nested
    /// spelling captured before resolver qualification.
    pub owner: String,
    pub original_owner: String,
    pub original_unit_digest: u64,
    pub declaration_digest: u64,
    /// Instantiated scoped BoundType items retain BinderIds; no string T map.
    pub source_template: BoundType,
    pub native_parents: Vec<NativeParent>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeclaredNativeOutcome {
    Native,
    NoNativeProof,
    Rejected,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorMethodTypes {
    pub declaration:JavaCallableKey,
    pub original_context: Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>>,
    pub start: usize,
    pub end: usize,
    pub closed_action_uses: bool,
    pub closed_split_births: bool,
    pub return_type:Option<BoundType>,
    pub params:Vec<Option<BoundType>>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorDeclaration {
    pub original_unit_source: Option<std::sync::Arc<str>>,
    pub original_context: Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>>,
    pub original_owner: String,
    pub original_unit_digest: u64,
    pub declaration_digest: u64,
    pub outcome: DeclaredNativeOutcome,
    pub method_types:Vec<SourceSpliteratorMethodTypes>,
    pub known_factory_sites: Vec<crate::java_source_stream_factory::KnownSourceFactorySite>,
    pub interfaces:Vec<Option<BoundType>>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceSpliteratorAncestryFacts {
    /// Includes EVERY declaration, including plain/rejected owner updates.
    pub(crate) declarations: std::collections::BTreeMap<String, SourceSpliteratorDeclaration>,
    pub(crate) origins: Vec<SourceSpliteratorAncestryFact>,
    /// Structured tombstones propagate BEFORE merging any positive origins.
    pub(crate) blocked_owners: std::collections::BTreeSet<String>,
    pub(crate) blocked_original_owners: std::collections::BTreeSet<String>,
    pub(crate) rejections: Vec<String>,
}
impl SourceSpliteratorAncestryFacts {
    pub(crate) fn extend_from(&mut self, other: Self) {
        // Tombstones and declaration changes precede ALL positive origins.
        self.blocked_owners.extend(other.blocked_owners);
        self.blocked_original_owners
            .extend(other.blocked_original_owners);
        for (owner, incoming) in &other.declarations {
            if let Some(old) = self.declarations.get(owner) {
                if old != incoming {
                    self.blocked_owners.insert(owner.clone());
                    self.blocked_original_owners
                        .insert(old.original_owner.clone());
                    self.blocked_original_owners
                        .insert(incoming.original_owner.clone());
                    self.rejections
                        .push(format!("conflicting original-unit declaration for {owner}"));
                }
            } else {
                self.declarations.insert(owner.clone(), incoming.clone());
            }
            if incoming.outcome == DeclaredNativeOutcome::Rejected {
                self.blocked_owners.insert(owner.clone());
                self.blocked_original_owners
                    .insert(incoming.original_owner.clone());
            }
        }
        self.origins.retain(|old| {
            !self.blocked_owners.contains(&old.owner)
                && !self.blocked_original_owners.contains(&old.original_owner)
                && self
                    .declarations
                    .get(&old.owner)
                    .is_some_and(|d| d.outcome == DeclaredNativeOutcome::Native)
        });
        for incoming in other.origins {
            if self.blocked_owners.contains(&incoming.owner)
                || self
                    .blocked_original_owners
                    .contains(&incoming.original_owner)
                || !other.declarations.get(&incoming.owner).is_some_and(|d| {
                    d.outcome == DeclaredNativeOutcome::Native
                        && d.original_owner == incoming.original_owner
                        && d.original_unit_digest == incoming.original_unit_digest
                        && d.declaration_digest == incoming.declaration_digest
                })
            {
                continue;
            }
            if !self.origins.contains(&incoming) {
                self.origins.push(incoming);
            }
        }
        self.rejections.extend(other.rejections);
    }
}
fn digest(text: &str) -> u64 {
    let mut state = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut state);
    state.finish()
}
fn original_owner(ty: &TypeDecl, parent: &str) -> String {
    ty.source_names
        .as_ref()
        .map(|n| n.canonical.clone())
        .unwrap_or_else(|| {
            if parent.is_empty() || ty.name.contains('.') {
                ty.name.clone()
            } else {
                format!("{parent}.{}", ty.name)
            }
        })
}
/// Called only while ALL original Programs still have their separate imports.
/// This copies witnesses, never changes a MethodDecl/JavaCallableKey or AST.
pub(crate) fn collect_original_units(units: &[&Program]) -> SourceSpliteratorAncestryFacts {
    collect_original_units_with_owner_scope(units,None)
}
pub(crate) fn collect_original_units_with_owner_scope(units:&[&Program],
    owners:Option<&crate::original_java_authority::PreparedOriginalHierarchyOwners>)->SourceSpliteratorAncestryFacts{
    fn unit_context(unit:&Program)->Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>> {
        fn visit(ty:&TypeDecl)->Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>> {
            ty.members.iter().find_map(|member|match member {
                Member::Method(method)=>method.original_type_context.clone(),
                Member::Constructor(ctor)=>ctor.original_type_context.clone(),
                Member::Type(child)=>visit(child),_=>None,
            })
        }
        unit.types.iter().find_map(visit)
    }
    let mut output = SourceSpliteratorAncestryFacts::default();
    let (mut hierarchy, rejected_owners) = BoundHierarchy::bind_original_units_partial_with_owner_scope(units,owners);
    for (owner, reason) in rejected_owners {
        output.blocked_original_owners.insert(owner.clone());
        output.rejections.push(format!(
            "{owner} native ancestry binding declined: {reason:?}"
        ));
    }
    fn visit(
        ty: &TypeDecl,
        parent: &str,
        unit_digest: u64,
        hierarchy: &mut BoundHierarchy,
        original_unit:&Program,
        original_units: &[&Program],
        output: &mut SourceSpliteratorAncestryFacts,
    ) {
        let key = original_owner(ty, parent);
        let declaration_digest = digest(&format!("{ty:?}"));
        let mut outcome = DeclaredNativeOutcome::NoNativeProof;
        if output.blocked_original_owners.contains(&key) {
            outcome = DeclaredNativeOutcome::Rejected;
            output.blocked_owners.insert(key.clone());
        } else {
            match hierarchy.source_template(&key).and_then(|actual| {
                hierarchy
                    .instantiated_native_parents(actual.clone())
                    .map(|parents| (actual, parents))
            }) {
                Ok((source_template, native_parents)) if !native_parents.is_empty() => {
                    outcome = DeclaredNativeOutcome::Native;
                    output.origins.push(SourceSpliteratorAncestryFact {
                        owner: key.clone(),
                        original_owner: key.clone(),
                        original_unit_digest: unit_digest,
                        declaration_digest,
                        source_template,
                        native_parents,
                    })
                }
                Ok(_) => {}
                Err(reason) => {
                    outcome = DeclaredNativeOutcome::Rejected;
                    output.blocked_owners.insert(key.clone());
                    output.blocked_original_owners.insert(key.clone());
                    output
                        .rejections
                        .push(format!("{} native ancestry declined: {reason:?}", ty.name));
                }
            }
        }
        let method_types=ty.members.iter().filter_map(|member|match member {
            Member::Method(method) if matches!((method.name.as_str(),method.params.len()),
                ("tryAdvance",1)|("forEachRemaining",1)|("trySplit",0)|("estimateSize",0)|("characteristics",0)|("getExactSizeIfKnown",0)|("hasCharacteristics",1)|("getComparator",0))=>Some(SourceSpliteratorMethodTypes {
                declaration:JavaCallableKey::source_method_in_program(original_unit,ty,method),
                original_context:method.original_type_context.clone(),start:method.span.start(),end:method.span.end(),
                closed_action_uses:matches!(method.name.as_str(),"tryAdvance"|"forEachRemaining")
                    &&crate::java_source_stream_factory::closed_action_uses(original_units,original_unit,&key,method,hierarchy),
                closed_split_births:method.name=="trySplit"&&crate::java_source_stream_factory::closed_split_births(original_unit,&key,method,hierarchy),
                return_type:hierarchy.bind_original_method_type(original_unit,&key,method,&method.return_type).ok(),
                params:method.params.iter().map(|param|hierarchy.bind_original_method_type(original_unit,&key,method,&param.ty).ok()).collect(),
            }), _=>None,
        }).collect();
        let declaration = SourceSpliteratorDeclaration {
            original_unit_source: ty.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())
                .map(|original|original.original_source_arc()),
            original_context: unit_context(original_unit),
            original_owner: key.clone(),
            original_unit_digest: unit_digest,
            declaration_digest,
            outcome,
            method_types,
            known_factory_sites: crate::java_source_stream_factory::collect_for_owner(
                original_units, original_unit, ty, &key, hierarchy),
            interfaces:ty.implements.iter().enumerate().map(|(index,_)|hierarchy.original_parent_binding(original_unit,&key,usize::from(ty.extends.is_some())+index).ok()).collect(),
        };
        if let Some(previous) = output.declarations.insert(key.clone(), declaration.clone())
            && previous != declaration
        {
            output.blocked_owners.insert(key.clone());
            output.blocked_original_owners.insert(key.clone());
            output
                .rejections
                .push(format!("conflicting original-unit declaration for {key}"));
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, &key, unit_digest, hierarchy, original_unit, original_units, output)
            }
        }
    }
    for unit in units {
        let unit_digest = digest(&format!("{unit:?}"));
        for ty in &unit.types {
            visit(
                ty,
                unit.package.as_deref().unwrap_or(""),
                unit_digest,
                &mut hierarchy,
                unit,
                units,
                &mut output,
            )
        }
    }
    output.origins.retain(|origin| {
        !output.blocked_owners.contains(&origin.owner)
            && !output
                .blocked_original_owners
                .contains(&origin.original_owner)
    });
    output
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpliteratorOperation {
    Advance,
    Bulk,
    Split,
    EstimateSize,
    Characteristics,
    ExactSize,
    HasCharacteristics,
    Comparator,
}
impl SpliteratorOperation {
    fn candidate(self, method: &crate::java_ir::MethodDecl) -> bool {
        use SpliteratorOperation::*;
        let (name, arity) = match self {
            Advance => ("tryAdvance", 1),
            Bulk => ("forEachRemaining", 1),
            Split => ("trySplit", 0),
            EstimateSize => ("estimateSize", 0),
            Characteristics => ("characteristics", 0),
            ExactSize => ("getExactSizeIfKnown", 0),
            HasCharacteristics => ("hasCharacteristics", 1),
            Comparator => ("getComparator", 0),
        };
        method.name == name
            && method.params.len() == arity
            && !method.modifiers.contains(&crate::java_ir::Modifier::Static)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OperationCandidateSelection {
    /// Exact descriptor match under the original-unit native facet witness.
    Selected,
    Unselected { reason: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorOperationCandidate {
    pub operation: SpliteratorOperation,
    pub declaration: JavaCallableKey,
    pub return_type: JavaType,
    pub params: Vec<JavaType>,
    pub mutates_receiver: bool,
    pub selection: OperationCandidateSelection,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceSpliteratorPlanReadiness {
    /// Even a root-class canonical header certificate is not an executable
    /// protocol-operation/constructor/item-restorer certificate.
    PendingProtocolAdapter,
    PendingInheritedCopy,
    MissingInitialStorage,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorProtocolPlan {
    /// Current resolved engine owner; separate from original witness key.
    pub owner: String,
    pub ancestry: SourceSpliteratorAncestryFact,
    pub current_storage: StoragePlacement,
    /// A planning obligation only; do not mutate source ABI until certificate
    /// and native-operation conversion participate in the coordinated batch.
    pub proposed_canonical_storage: StoragePlacement,
    /// Structural single-owner construction evidence, independent of current
    /// source placement. It does not certify operation invocation or Item ABI.
    pub flattened_state_base: Option<crate::flattened_state_base::FlattenedStateBaseCertificate>,
    pub retention_uses:Vec<crate::usage::SourceSpliteratorRetentionUse>,
    /// Candidate only: activation additionally requires explicit body context.
    pub provider_storage_demand:Option<StoragePlacement>,
    pub operations: Vec<SourceSpliteratorOperationCandidate>,
    pub native_item: Option<JavaType>,
    /// Final physical split/view element slot, published after source ABI and
    /// transport finalization. Nominal Item alone is never an emitted ABI.
    pub native_item_slot: Option<crate::slot_shape::RustSlotShape>,
    pub native_action: Option<JavaType>,
    /// Logical descriptor from the unchanged original-unit BoundType proof.
    pub native_split: Option<JavaType>,
    /// Physical source names resolved by exact declaration identity, never by
    /// package stripping. None means the native view is not materializable.
    pub physical_native_split: Option<JavaType>,
    /// No omitted parsed source-interface default can supersede native defaults.
    pub native_defaults_only: bool,
    pub nullable_action_required: bool,
    pub typed_nullable_split_required: bool,
    pub readiness: SourceSpliteratorPlanReadiness,
}

impl SourceSpliteratorProtocolPlan {
    pub(crate) fn selected_operation(&self, operation:SpliteratorOperation)->Option<&SourceSpliteratorOperationCandidate> {
        self.operations.iter().find(|candidate|candidate.operation==operation && candidate.selection==OperationCandidateSelection::Selected)
    }
}

fn selected_native_parent(ancestry:&SourceSpliteratorAncestryFact)->Option<&NativeParent> {
    use crate::instantiated_native_ancestry::NativeFacet;
    // Specialized facet wins over its boxed/Object ancestry. Ambiguous distinct
    // primitive facets cannot share one Access ABI.
    let specialized=ancestry.native_parents.iter().filter(|p|matches!(p.facet,NativeFacet::Int|NativeFacet::Long|NativeFacet::Double)).collect::<Vec<_>>();
    let parent=if specialized.len()==1 {specialized[0]} else if specialized.is_empty() {
        let objects=ancestry.native_parents.iter().filter(|p|p.facet==NativeFacet::Object).collect::<Vec<_>>();
        if objects.len()!=1{return None;} objects[0]
    } else {return None;};
    Some(parent)
}

fn native_contract(ancestry:&SourceSpliteratorAncestryFact)->Option<(JavaType,JavaType,JavaType)> {
    use crate::instantiated_native_ancestry::NativeFacet;
    use crate::java_ir::PrimitiveType;
    let parent=selected_native_parent(ancestry)?;
    let split=crate::instantiated_native_ancestry::native_parent_java_type(parent,&Default::default()).ok()?;
    let (item,action)=match parent.facet {
        NativeFacet::Int=>(JavaType::Primitive(PrimitiveType::Int),JavaType::Named{name:"java.util.function.IntConsumer".into(),args:vec![]}),
        NativeFacet::Long=>(JavaType::Primitive(PrimitiveType::Long),JavaType::Named{name:"java.util.function.LongConsumer".into(),args:vec![]}),
        NativeFacet::Double=>(JavaType::Primitive(PrimitiveType::Double),JavaType::Named{name:"java.util.function.DoubleConsumer".into(),args:vec![]}),
        NativeFacet::Object=>{
            let JavaType::Named{args,..}=&split else{return None;};
            let item=args.first()?.clone();
            let action=JavaType::Named{name:"java.util.function.Consumer".into(),args:vec![JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(item.clone()))))]};
            (item,action)
        },
        _=>return None,
    };
    Some((item,action,split))
}

/// Only a Source bound may cross into a current source spelling. A same-leaf
/// external owner is not a source alias; missing or conflicting source context
/// is not evidence that a Rust trait with a sanitized package name exists.
fn physical_native_split(ancestry:&SourceSpliteratorAncestryFact,declarations:&[&TypeDecl])->Option<JavaType> {
    use crate::instantiated_native_ancestry::BoundOwner;
    fn materialize(bound:&BoundType,declarations:&[&TypeDecl])->Option<BoundType> {
        Some(match bound {
            BoundType::Named{owner:BoundOwner::Source(original),args}=>{
                let mut found=declarations.iter().filter(|decl|decl.source_names.as_ref()
                    .map_or(decl.name==*original,|names|names.canonical==*original));
                let declaration=found.next()?;
                if found.next().is_some() || !declaration.type_params.is_empty() || !args.is_empty() {return None;}
                BoundType::Named{owner:BoundOwner::Source(declaration.name.clone()),args:vec![]}
            },
            BoundType::Named{owner:BoundOwner::Native(facet),args}=>BoundType::Named{
                owner:BoundOwner::Native(*facet),args:args.iter().map(|arg|materialize(arg,declarations)).collect::<Option<_>>()?,
            },
            BoundType::Array(inner)=>BoundType::Array(Box::new(materialize(inner,declarations)?)),
            BoundType::Nullable(inner)=>BoundType::Nullable(Box::new(materialize(inner,declarations)?)),
            BoundType::Wildcard{is_super,bound}=>BoundType::Wildcard{is_super:*is_super,bound:match bound {Some(ty)=>Some(Box::new(materialize(ty,declarations)?)),None=>None}},
            BoundType::Atom(JavaType::Primitive(primitive))=>BoundType::Atom(JavaType::Primitive(*primitive)),
            // Opaque/external item projection and binder instantiation need a
            // separate executable contract; do not turn those names into a
            // parsed source type or assert an unchecked generic ABI.
            _=>return None,
        })
    }
    let logical=selected_native_parent(ancestry)?;
    let item=match &logical.item {Some(item)=>Some(materialize(item,declarations)?),None=>None};
    let physical=NativeParent{facet:logical.facet,item};
    crate::instantiated_native_ancestry::native_parent_java_type(&physical,&Default::default()).ok()
}

fn protocol_types_equal(a:&JavaType,b:&JavaType,symbols:&crate::resolve::SourceSymbols)->bool {
    fn native_key(name:&str)->String {
        match name {
            "Spliterator.OfInt"|"java.util.Spliterator.OfInt"=>"java.util.Spliterator.OfInt".into(),
            "Spliterator.OfLong"|"java.util.Spliterator.OfLong"=>"java.util.Spliterator.OfLong".into(),
            "Spliterator.OfDouble"|"java.util.Spliterator.OfDouble"=>"java.util.Spliterator.OfDouble".into(),
            _=>crate::stdlib::canonical_external_receiver_type_key(name),
        }
    }
    match(a,b) {
        (JavaType::Named{name:a,args:aa},JavaType::Named{name:b,args:bb})=>{
            let a=symbols.source_type_name(a);let b=symbols.source_type_name(b);
            (a==b || (!symbols.has_source_type(a) && !symbols.has_source_type(b) && native_key(a)==native_key(b)))
                && aa.len()==bb.len() && aa.iter().zip(bb).all(|(a,b)|protocol_types_equal(a,b,symbols))
        },
        (JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(a))),JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(b))))=>protocol_types_equal(a,b,symbols),
        _=>a==b,
    }
}
/// Original facts and current engine owners are separate namespaces. All
/// declaration consumers cross through preserved source identity explicitly.
fn original_declaration_fact<'a>(declaring:&TypeDecl,facts:&'a FactSet)->Option<&'a SourceSpliteratorDeclaration> {
    let original=declaring.source_names.as_ref().map_or(declaring.name.as_str(),|names|names.canonical.as_str());
    facts.source_spliterator_ancestry.declarations.get(original)
        .filter(|fact|fact.original_owner==original)
}

fn typed_operation_matches(operation:SpliteratorOperation,declaring:&TypeDecl,method:&crate::java_ir::MethodDecl,action:&JavaType,split:&JavaType,facts:&FactSet,symbols:&crate::resolve::SourceSymbols)->bool {
    // Descriptor owner binding was captured before original units were merged.
    // Not finding a witness declines selection rather than re-inferring imports.
    let current_key=JavaCallableKey::source_method_for_type(declaring,method);
    let Some(owner_fact)=original_declaration_fact(declaring,facts) else {return false;};
    // Owner identity crosses original/canonical and current/engine boundaries
    // explicitly. Only the unchanged callable SLOT is compared within that
    // one declaration; no package guessing or leaf-owner alias fallback.
    let mut witnesses=owner_fact.method_types.iter().filter(|types|
        types.declaration.owner()==owner_fact.original_owner
            && types.declaration.slot()==current_key.slot());
    let Some(witness)=witnesses.next() else {return false;};
    if witnesses.next().is_some() {return false;}
    fn lower(bound:&BoundType)->Option<JavaType> {
        let parent=NativeParent{facet:crate::instantiated_native_ancestry::NativeFacet::Object,item:Some(bound.clone())};
        let JavaType::Named{mut args,..}=crate::instantiated_native_ancestry::native_parent_java_type(&parent,&Default::default()).ok()? else{return None;};
        args.pop()
    }
    let Some(return_type)=witness.return_type.as_ref().and_then(lower) else{return false;};
    let params=witness.params.iter().map(|ty|ty.as_ref().and_then(lower)).collect::<Option<Vec<_>>>();
    let Some(params)=params else{return false;};
    use crate::java_ir::{Modifier,PrimitiveType};
    if !method.modifiers.contains(&Modifier::Public)||method.body.is_none()||!method.type_params.is_empty()||method.params.iter().any(|p|p.is_varargs){return false;}
    use SpliteratorOperation::*;
    let scalar=|p|return_type==JavaType::Primitive(p);
    match operation {
        Advance|Bulk=>{
            let Some(param)=params.first() else{return false;};
            let effective=crate::effective_facts::EffectiveFacts::new(facts);
            if effective.native_functional_carrier(param).is_none(){return false;}
            protocol_types_equal(param,action,symbols)
                && if operation==Advance {scalar(PrimitiveType::Boolean)}else{return_type==JavaType::Void}
        },
        Split=>protocol_types_equal(&return_type,split,symbols),
        EstimateSize|ExactSize=>scalar(PrimitiveType::Long),
        Characteristics=>scalar(PrimitiveType::Int),
        HasCharacteristics=>scalar(PrimitiveType::Boolean)&&params[0]==JavaType::Primitive(PrimitiveType::Int),
        Comparator=>false, // default/native Comparator remains runtime protocol until exact generic override proof.
    }
}

/// Signature/provider inventory consumes original-unit descriptor witnesses.
/// Selected callable conformance is separate from executable adapter ownership.
/// No parsed source class is admitted from a suffix or merged import table.
pub(crate) fn plan(
    program: &Program,
    facts: &FactSet,
    usage: &UsageFacts,
) -> Vec<SourceSpliteratorProtocolPlan> {
    if facts.source_spliterator_ancestry.origins.is_empty() {return Vec::new();}
    fn visit<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
        for ty in types {
            out.push(ty);
            for m in &ty.members {
                if let Member::Type(n) = m {
                    visit(std::slice::from_ref(n), out)
                }
            }
        }
    }
    let mut declarations = Vec::new();
    visit(&program.types, &mut declarations);
    let mut plans = Vec::new();
    let symbols = crate::resolve::source_symbols_from_canonical_program(program);
    let retention_uses=crate::usage::source_spliterator_retention_uses(program,facts);
    for ancestry in &facts.source_spliterator_ancestry.origins {
        let current_owner = symbols.source_type_name(&ancestry.original_owner);
        let Some(ty) = declarations.iter().copied().find(|ty| {
            ty.source_names
                .as_ref()
                .is_some_and(|names| names.canonical == ancestry.original_owner)
                || ty.name == current_owner
        }) else {
            continue;
        };
        if !matches!(ty.kind, TypeKind::Class | TypeKind::Record) {
            continue;
        }
        // Inherited member inventory applies Java override precedence; each
        // candidate must additionally match a bound native descriptor. Name
        // and arity alone never select an executable source operation.
        let mut methods = ty
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Method(method) => Some((ty, method)),
                _ => None,
            })
            .collect::<Vec<_>>();
        for inherited in
            crate::inherited_members::inherited_instance_method_refs_for_type(ty, program)
        {
            methods.push((inherited.declaring_ty(), inherited.method()));
        }
        let contract=native_contract(ancestry);
        let physical_native_split=physical_native_split(ancestry,&declarations);
        let mut operations = Vec::new();
        for operation in [
            SpliteratorOperation::Advance,
            SpliteratorOperation::Bulk,
            SpliteratorOperation::Split,
            SpliteratorOperation::EstimateSize,
            SpliteratorOperation::Characteristics,
            SpliteratorOperation::ExactSize,
            SpliteratorOperation::HasCharacteristics,
            SpliteratorOperation::Comparator,
        ] {
            for (declaring, method) in &methods {
                if !operation.candidate(method) {
                    continue;
                }
                operations.push(SourceSpliteratorOperationCandidate {
                    operation,
                    declaration: JavaCallableKey::source_method_for_type(declaring, method),
                    return_type: method.return_type.clone(),
                    params: method.params.iter().map(|p| p.ty.clone()).collect(),
                    selection: if contract.as_ref().is_some_and(|(_,action,split)|typed_operation_matches(operation,declaring,method,action,split,facts,&symbols)) {
                        OperationCandidateSelection::Selected
                    } else {OperationCandidateSelection::Unselected { reason:"native descriptor/body/owner is not proven".into() }},
                    mutates_receiver: usage
                        .source_method_usage(declaring, method)
                        .is_some_and(|u| u.mutates_self()),
                });
            }
        }
        let current = facts.storage_strategies.facts(&ty.name);
        let proposed = current
            .cloned()
            .map(|s| s.with_locally_aliased(true).placement())
            .unwrap_or_default();
        let flattened_state_base=crate::flattened_state_base::flattened_state_base_certificate(ty,program,facts);
        let retained=retention_uses.iter().filter(|site| {
            let source=crate::types::without_nullable(&site.source_type);
            matches!(source,JavaType::Named{name,..} if symbols.source_type_name(name)==ty.name)
        }).cloned().collect::<Vec<_>>();
        // A real source value retained by a selected native boundary requires
        // one original owning header. The construction proof allows placement
        // to change; operation/native split/action signatures remain PENDING.
        // The backend itself retains this native Access provider. This demand
        // follows the witnessed facet and selected operations, not an unresolved
        // primitive StreamSupport spelling or a hardcoded source class name.
        let backend_retains=operations.iter().any(|op|op.operation==SpliteratorOperation::Advance && op.selection==OperationCandidateSelection::Selected)
            && operations.iter().any(|op|op.operation==SpliteratorOperation::Split && op.selection==OperationCandidateSelection::Selected);
        // A direct concrete SOURCE root needs no inherited-state flattening.
        // This remains only a candidate: the joint solver separately requires
        // complete emitted bodies and current original birth-derived ingress.
        let direct_root=ty.kind==TypeKind::Class && ty.extends.is_none()
            && ty.type_params.is_empty() && !ty.modifiers.contains(&crate::java_ir::Modifier::Abstract)
            && ty.original_declaration.as_ref().is_some_and(|id|id.matches_type_declaration(ty));
        let provider_storage_demand=((flattened_state_base.is_some() || direct_root) && backend_retains && physical_native_split.is_some()
            && proposed.is_implemented()).then(||StoragePlacement::new(true,false,proposed.sync()));
        let readiness = if current.is_none() {
            SourceSpliteratorPlanReadiness::MissingInitialStorage
        } else if ty.extends.is_some() && flattened_state_base.is_none() {
            SourceSpliteratorPlanReadiness::PendingInheritedCopy
        } else {
            SourceSpliteratorPlanReadiness::PendingProtocolAdapter
        };
        // Native defaults are safe only when no omitted external/source
        // subinterface could override them. Inspect original bound implements
        // trees across the entire certified source superclass replay chain.
        let native_defaults_only=(ty.extends.is_none() || flattened_state_base.is_some()) && std::iter::once(&ty.name)
            .chain(flattened_state_base.iter().flat_map(|certificate|certificate.ancestors.iter()))
            .all(|owner| {
                // Certificate.owner/ancestors are CURRENT engine names. Do
                // not mix those with another declaration's canonical name.
                let mut candidates=declarations.iter().filter(|decl|decl.name==*owner);
                let Some(declaration)=candidates.next() else{return false;};
                if candidates.next().is_some() {return false;}
                original_declaration_fact(declaration,facts).is_some_and(|fact|fact.interfaces.iter().all(|bound|
                    matches!(bound,Some(BoundType::Named{owner:crate::instantiated_native_ancestry::BoundOwner::Native(_),..}))))
            });
        plans.push(SourceSpliteratorProtocolPlan {
            owner: ty.name.clone(),
            ancestry: ancestry.clone(),
            current_storage: facts.storage_placement_for(&ty.name),
            proposed_canonical_storage: proposed,
            flattened_state_base,
            retention_uses:retained,
            provider_storage_demand,
            operations,
            native_item_slot:None,
            native_item:contract.as_ref().map(|c|c.0.clone()),
            native_action:contract.as_ref().map(|c|c.1.clone()),
            native_split:contract.map(|c|c.2),
            physical_native_split,
            native_defaults_only,
            nullable_action_required: true,
            typed_nullable_split_required: true,
            readiness,
        });
    }
    plans
}

#[cfg(test)]
mod tests {
    use super::*;
    fn published(source: &str) -> SourceSpliteratorAncestryFacts {
        let parsed = crate::parser::parse_java_source(source);
        collect_original_units(&[&parsed.program])
    }
    fn native() -> SourceSpliteratorAncestryFacts {
        published("import java.util.Spliterator; interface Source extends Spliterator<String> {}")
    }
    #[test]
    fn source_spliterator_origin_merge_plain_update_cannot_resurrect_native() {
        let original = native();
        assert_eq!(original.origins.len(), 1);
        let plain = published("interface Source {}");
        assert!(plain.origins.is_empty());
        assert!(plain.declarations.contains_key("Source"));
        for (mut first, second) in [(original.clone(), plain.clone()), (plain, original.clone())] {
            first.extend_from(second);
            assert!(first.origins.is_empty());
            assert!(first.blocked_owners.contains("Source"));
            first.extend_from(original.clone());
            assert!(first.origins.is_empty());
        }
    }
    #[test]
    fn source_spliterator_origin_merge_structured_tombstone_precedes_origins() {
        let original = native();
        let mut rejected = SourceSpliteratorAncestryFacts::default();
        rejected.blocked_owners.insert("Source".into());
        rejected.blocked_original_owners.insert("Source".into());
        for (mut first, second) in [
            (original.clone(), rejected.clone()),
            (rejected, original.clone()),
        ] {
            first.extend_from(second);
            assert!(first.origins.is_empty());
            first.extend_from(original.clone());
            assert!(first.origins.is_empty());
        }
    }

    #[test]
    fn source_spliterator_origin_collection_rejects_conflicts_in_one_context() {
        let native = crate::parser::parse_java_source(
            "import java.util.Spliterator; interface Source extends Spliterator<String> {}",
        )
        .program;
        let plain = crate::parser::parse_java_source("interface Source {}").program;
        for units in [vec![&native, &plain], vec![&plain, &native]] {
            let facts = collect_original_units(&units);
            assert!(facts.origins.is_empty());
            assert!(facts.blocked_owners.contains("Source"));
        }
    }
    #[test]
    fn source_spliterator_planning_consumes_inherited_operation_without_activating_abi() {
        let parsed = crate::parser::parse_java_source(
            "import java.util.Spliterator; import java.util.Comparator; class State { int position; public long estimateSize(){return position;} public int characteristics(){return 0;} public Comparator<String> getComparator(){return null;} } abstract class Source extends State implements Spliterator<String> {}",
        );
        let ancestry = collect_original_units(&[&parsed.program]);
        assert_eq!(ancestry.origins.len(), 1);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.source_spliterator_ancestry = ancestry;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program,
            &semantic.usage,
            &facts,
        );
        let before = facts.storage_strategies.clone();
        let plans = plan(&resolved.program, &facts, &semantic.usage);
        assert_eq!(plans.len(), 1);
        assert_eq!(
            plans[0].readiness,
            SourceSpliteratorPlanReadiness::PendingInheritedCopy
        );
        assert!(plans[0].proposed_canonical_storage.shared());
        assert!(plans[0].nullable_action_required && plans[0].typed_nullable_split_required);
        assert!(
            plans[0]
                .operations
                .iter()
                .any(|op| op.operation == SpliteratorOperation::Comparator)
        );
        assert!(
            plans[0]
                .operations
                .iter()
                .all(|op| matches!(op.selection, OperationCandidateSelection::Unselected { .. }))
        );
        assert_eq!(
            facts.storage_strategies, before,
            "planning never authorizes a new canonical owner or emitted protocol ABI"
        );
    }
}

#[cfg(test)]
mod nested_source_owner_tests {
    use super::*;
    #[test]
    fn source_spliterator_original_source_item_retains_its_typed_witness() {
        let source = "package example; import java.util.Spliterator; class Family { interface Provider {} static class State { long position; } abstract static class Objects extends State implements Spliterator<Provider> {} }";
        let mut parsed = crate::parser::parse_java_source(source);
        crate::prepare_program_after_parse(&mut parsed.program, source);
        let ancestry = collect_original_units(&[&parsed.program]);
        assert_eq!(ancestry.origins.len(), 1);
        let parent = ancestry.origins[0]
            .native_parents
            .iter()
            .find(|parent| parent.facet == crate::instantiated_native_ancestry::NativeFacet::Object)
            .unwrap();
        assert_eq!(
            crate::instantiated_native_ancestry::native_parent_java_type(
                parent,
                &Default::default()
            )
            .unwrap(),
            JavaType::Named {
                name: "java.util.Spliterator".into(),
                args: vec![JavaType::Named {
                    name: "example.Family.Provider".into(),
                    args: vec![],
                }]
            }
        );
    }

    #[test]
    fn source_spliterator_prepared_nested_family_survives_resolver_qualification() {
        let source = "package example; import java.util.Spliterator; class Family { static class State { long position; public long estimateSize(){return position;} public int characteristics(){return 0;} } abstract static class Objects extends State implements Spliterator<String> {} abstract static class Ints extends State implements Spliterator.OfInt {} abstract static class Longs extends State implements Spliterator.OfLong {} abstract static class Doubles extends State implements Spliterator.OfDouble {} }";
        let mut parsed = crate::parser::parse_java_source(source);
        crate::prepare_program_after_parse(&mut parsed.program, source);
        let ancestry = collect_original_units(&[&parsed.program]);
        assert_eq!(ancestry.origins.len(), 4, "{ancestry:?}");
        assert!(
            ancestry
                .origins
                .iter()
                .all(|a| a.owner.starts_with("example.Family."))
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.source_spliterator_ancestry = ancestry;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program,
            &semantic.usage,
            &facts,
        );
        let plans = plan(&resolved.program, &facts, &semantic.usage);
        assert_eq!(
            plans.len(),
            4,
            "all original native witnesses must reach their CURRENT resolved nested declaration: {plans:?}"
        );
        assert!(
            plans
                .iter()
                .all(|p| p.owner.starts_with("Family.") || p.owner.starts_with("example.Family."))
        );
        assert!(
            plans
                .iter()
                .all(|p| p.readiness == SourceSpliteratorPlanReadiness::PendingInheritedCopy)
        );
    }
}

#[cfg(test)]
mod certified_spliterator_provider_demand_tests {
    use super::*;
    const PREFIX:&str=r#"
        import java.util.Spliterator;
        import java.util.function.Consumer;
        import java.util.stream.Stream;
        import java.util.stream.StreamSupport;
        interface Item {}
        class State {
            long position;
            State(long start){position=start;}
            public long estimateSize(){return position;}
            public int characteristics(){return Spliterator.SIZED;}
        }
        class Cursor extends State implements Spliterator<Item> {
            Cursor(long start){super(start);}
            public Spliterator<Item> trySplit(){return null;}
            public boolean tryAdvance(Consumer<? super Item> action){position++;return false;}
        }
    "#;
    fn setup(source:&str)->(Program,FactSet,UsageFacts,crate::representation::RepresentationPlan) {
        let mut parsed=crate::parser::parse_java_source(source);
        crate::prepare_program_after_parse(&mut parsed.program,source);
        let ancestry=collect_original_units(&[&parsed.program]);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&resolved.facts,&FactSet::default());
        let mut facts=semantic.facts;facts.source_spliterator_ancestry=ancestry;
        facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&resolved.program,&semantic.usage,&facts);
        let reps=crate::representation::plan_representations(&resolved.program,&facts);
        (resolved.program,facts,semantic.usage,reps)
    }
    #[test]
    fn certified_spliterator_provider_demand_uses_actual_factory_argument() {
        let (program,facts,usage,_)=setup(&format!("{PREFIX} class Use {{ static Stream<Item> make(){{return StreamSupport.stream(new Cursor(0),false);}} }}"));
        let plans=plan(&program,&facts,&usage);let cursor=plans.iter().find(|p|p.owner=="Cursor").unwrap();
        assert!(cursor.flattened_state_base.is_some(),"{cursor:?}");
        assert_eq!(cursor.retention_uses.len(),1,"canonical native resolved factory metadata must identify its actual source producer: {cursor:?}");
        assert_eq!(cursor.provider_storage_demand,Some(StoragePlacement::new(true,false,false)));
        assert_eq!(cursor.readiness,SourceSpliteratorPlanReadiness::PendingProtocolAdapter);
        assert!(cursor.selected_operation(SpliteratorOperation::Advance).is_some());
        assert!(cursor.selected_operation(SpliteratorOperation::Split).is_some());
    }
    #[test]
    fn certified_spliterator_provider_demand_ignores_unused_or_source_factory() {
        let (program,facts,usage,_)=setup(PREFIX);
        assert!(plan(&program,&facts,&usage).iter().all(|p|p.retention_uses.is_empty()));
        assert!(plan(&program,&facts,&usage).iter().all(|p|p.provider_storage_demand.is_some()),"retained Access backend requires a header without inferring a factory owner");
        let source=PREFIX.replace("import java.util.stream.StreamSupport;","");
        let source=format!("{source} class StreamSupport {{static Object stream(Cursor source,boolean parallel){{return source;}}}} class Use {{static Object make(){{return StreamSupport.stream(new Cursor(0),false);}}}}");
        let (program,facts,usage,_)=setup(&source);
        assert!(plan(&program,&facts,&usage).iter().all(|p|p.retention_uses.is_empty()),"source-owned factory is not a native retention use");
    }
    #[test]
    fn certified_spliterator_provider_demand_requires_constructor_certificate() {
        let source=PREFIX.replace("Cursor(long start){super(start);}","Cursor(long start){super(start);touch();} static void touch(){}");
        let source=format!("{source} class Use {{static Stream<Item> make(){{return StreamSupport.stream(new Cursor(0),false);}}}}");
        let (program,facts,usage,_)=setup(&source);let plans=plan(&program,&facts,&usage);let cursor=&plans[0];
        assert_eq!(cursor.retention_uses.len(),1);
        assert!(cursor.flattened_state_base.is_none());assert!(cursor.provider_storage_demand.is_none());
        assert_eq!(cursor.readiness,SourceSpliteratorPlanReadiness::PendingInheritedCopy);
    }
    #[test]
    fn certified_spliterator_provider_demand_reaches_existing_storage_fixedpoint_only() {
        let (program,mut facts,usage,mut reps)=setup(&format!("{PREFIX} class Use {{static Stream<Item> make(){{return StreamSupport.stream(new Cursor(0),false);}}}}"));
        let before=crate::signature::solve_signatures_with_facts(&program,&reps,&usage,&facts);
        assert!(!facts.storage_placement_for("Cursor").shared(),"no alias/source field/capture manufactured the demand");
        let owner=program.types.iter().find(|t|t.name=="Cursor").unwrap();
        let split=owner.members.iter().find_map(|m|match m {Member::Method(m) if m.name=="trySplit"=>Some(m),_=>None}).unwrap();
        let before_return=before.required_method_signature(owner,split).return_shape_cloned();
        let solved=crate::signature::solve_signatures_and_provider_storage_with_body_context(&program,&mut reps,&usage,&mut facts,&program,&Program::default(),None);
        assert!(facts.storage_placement_for("Cursor").shared());
        assert!(facts.storage_placement_for("Cursor").interior_mutable(),"real tryAdvance receiver writes determine cell storage");
        let after_return=solved.plan().required_method_signature(owner,split).return_shape_cloned().unwrap();
        assert!(crate::types::nullable_element_type(&after_return.java_ty).is_some(),"native split is nullable: {after_return:?}");
        assert_eq!(before_return,Some(after_return),"storage fixedpoint must not change the already seeded native split contract");
        let cursor=solved.plan().native_contract_inventory().source_spliterator_plans.iter().find(|p|p.owner=="Cursor").unwrap();
        assert!(cursor.current_storage.shared());
        assert_eq!(cursor.readiness,SourceSpliteratorPlanReadiness::PendingProtocolAdapter);
    }
    #[test]
    fn certified_spliterator_retention_usage_sees_local_field_and_returned_source() {
        let source=format!("{PREFIX} class Use {{ Cursor field; Use(Cursor field){{this.field=field;}} static Cursor create(){{return new Cursor(0);}} Stream<Item> fromField(){{return StreamSupport.stream(field,false);}} static Stream<Item> fromLocal(){{Cursor local=new Cursor(0);return StreamSupport.stream(local,false);}} static Stream<Item> fromReturn(){{return StreamSupport.stream(create(),false);}}}}");
        let (program,facts,usage,_)=setup(&source);let plans=plan(&program,&facts,&usage);let cursor=plans.iter().find(|p|p.owner=="Cursor").unwrap();
        assert_eq!(cursor.retention_uses.len(),3,"{cursor:?}");
        assert!(cursor.retention_uses.iter().all(|site|matches!(&site.source_type,JavaType::Named{name,..} if name=="Cursor")));
    }
    #[test]
    fn certified_spliterator_provider_demand_legacy_wrapper_does_not_activate() {
        let (program,mut facts,usage,mut reps)=setup(&format!("{PREFIX} class Use {{static Stream<Item> make(){{return StreamSupport.stream(new Cursor(0),false);}}}}"));
        assert!(!facts.storage_placement_for("Cursor").shared());
        crate::signature::solve_signatures_and_provider_storage(&program,&mut reps,&usage,&mut facts,&program,None);
        assert!(!facts.storage_placement_for("Cursor").shared(),"unknown source provenance cannot activate candidate demand");
    }
    #[test]
    fn certified_spliterator_provider_demand_summary_overlap_does_not_activate() {
        let (program,mut facts,usage,mut reps)=setup(&format!("{PREFIX} class Use {{static Stream<Item> make(){{return StreamSupport.stream(new Cursor(0),false);}}}}"));
        let mut summaries=Program::default();
        summaries.types.push(program.types.iter().find(|ty|ty.name=="State").unwrap().clone());
        crate::signature::solve_signatures_and_provider_storage_with_body_context(&program,&mut reps,&usage,&mut facts,&program,&summaries,None);
        assert!(!facts.storage_placement_for("Cursor").shared(),"structural omitted-summary constructor is not body proof");
    }
    #[test]
    fn certified_spliterator_native_operation_four_facets_seed_nullable_action_and_typed_split() {
        let prefix=PREFIX.replace("import java.util.function.Consumer;","import java.util.function.Consumer; import java.util.function.IntConsumer; import java.util.function.LongConsumer; import java.util.function.DoubleConsumer;");
        let source=format!("{prefix} \
            class I extends State implements Spliterator.OfInt {{ I(long n){{super(n);}} public Spliterator.OfInt trySplit(){{return null;}} public boolean tryAdvance(IntConsumer action){{return false;}} public void forEachRemaining(IntConsumer action){{}} }} \
            class L extends State implements Spliterator.OfLong {{ L(long n){{super(n);}} public Spliterator.OfLong trySplit(){{return null;}} public boolean tryAdvance(LongConsumer action){{return false;}} public void forEachRemaining(LongConsumer action){{}} }} \
            class D extends State implements Spliterator.OfDouble {{ D(long n){{super(n);}} public Spliterator.OfDouble trySplit(){{return null;}} public boolean tryAdvance(DoubleConsumer action){{return false;}} public void forEachRemaining(DoubleConsumer action){{}} }}");
        let (program,mut facts,usage,mut reps)=setup(&source);
        let solved=crate::signature::solve_signatures_and_provider_storage_with_body_context(&program,&mut reps,&usage,&mut facts,&program,&Program::default(),None);
        let plans=&solved.plan().native_contract_inventory().source_spliterator_plans;
        assert_eq!(plans.len(),4,"{plans:?}");
        let report=solved.plan().resolved_native_contracts(&facts).check();
        assert!(!report.diagnostics.iter().any(|diagnostic|diagnostic.code=="native_contract_non_native_position"),"selected native view marker is a valid reference environment: {report:?}");
        for plan in plans {
            assert!(plan.current_storage.shared(),"{plan:?}");
            let owner=program.types.iter().find(|ty|ty.name==plan.owner).unwrap();
            for operation in [SpliteratorOperation::Advance,SpliteratorOperation::Split] {
                let selected=plan.selected_operation(operation).unwrap_or_else(||panic!("missing exact {operation:?}: {plan:?}"));
                let method=owner.members.iter().find_map(|m|match m {Member::Method(m) if JavaCallableKey::source_method_for_type(owner,m)==selected.declaration=>Some(m),_=>None}).unwrap();
                let signature=solved.plan().required_method_signature(owner,method);
                let slot=if operation==SpliteratorOperation::Advance {signature.params()[0].shape()} else {signature.return_shape().unwrap()};
                assert!(crate::types::nullable_element_type(&slot.java_ty).is_some(),"source native ingress/split nullable contract: {slot:?}");
                if operation==SpliteratorOperation::Split {
                    assert_eq!(slot.nominal_java_type(),plan.native_split.as_ref().unwrap());
                    let selected_slot=crate::plan_contracts::NativeSlotKey {
                        node:crate::signature::SignatureDependencyNode::MethodReturn {method:crate::signature::MethodKey::source_method(owner,method)},path:vec![],
                    };
                    assert!(solved.plan().native_spliterator_view_has_selected_source_origin(&selected_slot,&facts));
                    let mut unproven_child=selected_slot.clone();unproven_child.path.push(0);
                    assert!(!solved.plan().native_spliterator_view_has_selected_source_origin(&unproven_child,&facts),"a root view proof cannot authorize an arbitrary child path");
                }
            }
            assert!(plan.native_item_slot.is_some(),"view requires final physical child metadata: {plan:?}");
        }
    }
    #[test]
    fn certified_spliterator_native_operation_external_action_owner_is_not_native() {
        let source=PREFIX.replace("import java.util.function.Consumer;","import external.Consumer;");
        let (program,facts,usage,_)=setup(&source);
        let plans=plan(&program,&facts,&usage);let cursor=plans.iter().find(|p|p.owner=="Cursor").unwrap();
        assert!(cursor.selected_operation(SpliteratorOperation::Advance).is_none(),"an external imported same-leaf SAM is not native: {cursor:?}");
        assert!(cursor.provider_storage_demand.is_none());
    }
    #[test]
    fn certified_spliterator_native_operation_method_binder_does_not_gain_native_authority() {
        let source=PREFIX.replace("public boolean tryAdvance(Consumer<? super Item> action)","public <Consumer> boolean tryAdvance(Consumer action)");
        let (program,facts,usage,_)=setup(&source);
        let plans=plan(&program,&facts,&usage);let cursor=plans.iter().find(|p|p.owner=="Cursor").unwrap();
        assert!(cursor.selected_operation(SpliteratorOperation::Advance).is_none());
        assert!(cursor.provider_storage_demand.is_none());
    }

    #[test]
    fn certified_spliterator_native_defaults_require_complete_interface_authority() {
        let source=PREFIX.replace("implements Spliterator<Item>","implements Spliterator<Item>, external.Mixin");
        let (program,facts,usage,_)=setup(&source);
        let plans=plan(&program,&facts,&usage);
        if let Some(cursor)=plans.iter().find(|p|p.owner=="Cursor") {
            assert!(!cursor.native_defaults_only,"an omitted external interface can override native defaults");
        } else {
            assert_eq!(facts.source_spliterator_ancestry.declarations.get("Cursor").unwrap().outcome,DeclaredNativeOutcome::Rejected,
                "missing plan is acceptable only with explicit original-owner binding rejection");
        }
        let (program,facts,usage,_)=setup(PREFIX);
        let plans=plan(&program,&facts,&usage);let cursor=plans.iter().find(|p|p.owner=="Cursor").unwrap();
        assert!(cursor.native_defaults_only,"all source statebase interface trees positively native: {cursor:?}");
    }
    #[test]
    fn certified_spliterator_packaged_nested_operations_keep_original_owner_and_current_slot() {
        let source=r#"
package example;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.function.IntConsumer;
import java.util.function.LongConsumer;
import java.util.function.DoubleConsumer;
class Family {
    interface Item {}
    static class State {
        long position;
        final long end;
        State(long start,long end){position=start;this.end=end;}
        public long estimateSize(){return end-position;}
        public int characteristics(){return 16720;}
    }
    static class O extends State implements Spliterator<Item> {
        O(long start,long end){super(start,end);}
        public boolean tryAdvance(Consumer<? super Item> action){position++;return false;}
        public void forEachRemaining(Consumer<? super Item> action){position=end;}
        public Spliterator<Item> trySplit(){return null;}
    }
    static class I extends State implements Spliterator.OfInt {
        I(long start,long end){super(start,end);}
        public boolean tryAdvance(IntConsumer action){position++;return false;}
        public void forEachRemaining(IntConsumer action){position=end;}
        public Spliterator.OfInt trySplit(){return null;}
    }
    static class L extends State implements Spliterator.OfLong {
        L(long start,long end){super(start,end);}
        public boolean tryAdvance(LongConsumer action){position++;return false;}
        public void forEachRemaining(LongConsumer action){position=end;}
        public Spliterator.OfLong trySplit(){return null;}
    }
    static class D extends State implements Spliterator.OfDouble {
        D(long start,long end){super(start,end);}
        public boolean tryAdvance(DoubleConsumer action){position++;return false;}
        public void forEachRemaining(DoubleConsumer action){position=end;}
        public Spliterator.OfDouble trySplit(){return null;}
    }
}
"#;
        let (program,mut facts,usage,mut reps)=setup(source);
        let solved=crate::signature::solve_signatures_and_provider_storage_with_body_context(&program,&mut reps,&usage,&mut facts,&program,&Program::default(),None);
        let plans=&solved.plan().native_contract_inventory().source_spliterator_plans;
        assert_eq!(plans.len(),4,"{plans:?}");
        let family=&program.types[0];
        for provider in plans {
            let owner=family.members.iter().find_map(|member|match member {
                Member::Type(owner) if owner.source_names.as_ref().is_some_and(|names|names.canonical==provider.ancestry.original_owner)=>Some(owner),_=>None,
            }).unwrap();
            assert_ne!(owner.name,provider.ancestry.original_owner,"fixture must exercise package/current-engine identity distinction");
            assert!(provider.current_storage.shared() && provider.current_storage.interior_mutable(),"actual receiver mutation must settle canonical storage: {provider:?}");
            assert!(provider.native_defaults_only,"certified current owner must query ORIGINAL interface facts: {provider:?}");
            let original=facts.source_spliterator_ancestry.declarations.get(&provider.ancestry.original_owner).unwrap();
            for operation in [SpliteratorOperation::Advance,SpliteratorOperation::Bulk,SpliteratorOperation::Split] {
                let selected=provider.selected_operation(operation).unwrap_or_else(||panic!("missing packaged {operation:?}: {provider:?}"));
                assert_eq!(selected.declaration.owner(),owner.name,"emission/signature identity remains CURRENT engine owner");
                let witness=original.method_types.iter().find(|types|types.declaration.slot()==selected.declaration.slot()).unwrap();
                assert_eq!(witness.declaration.owner(),provider.ancestry.original_owner,"native binding remains ORIGINAL canonical owner");
                assert_eq!(witness.declaration.slot(),selected.declaration.slot(),"exact current callable slot, not leaf-name/arity matching");
                let method=owner.members.iter().find_map(|member|match member {Member::Method(method) if JavaCallableKey::source_method_for_type(owner,method)==selected.declaration=>Some(method),_=>None}).unwrap();
                let signature=solved.plan().required_method_signature(owner,method);
                if operation==SpliteratorOperation::Split {
                    let split=signature.return_shape().unwrap();
                    assert!(split.native_allocation.shared());
                    assert!(crate::types::nullable_element_type(&split.java_ty).is_some());
                    assert!(protocol_types_equal(split.nominal_java_type(),provider.native_split.as_ref().unwrap(),&crate::resolve::source_symbols_from_canonical_program(&program)),"native split descriptor retains exact source identity across original/current names: {split:?}");
                } else {
                    assert!(crate::types::nullable_element_type(&signature.params()[0].shape().java_ty).is_some(),"root Action must be nullable before emission");
                }
            }
            for operation in [SpliteratorOperation::EstimateSize,SpliteratorOperation::Characteristics] {
                assert!(provider.selected_operation(operation).is_some(),"inherited packaged statebase method needs original-owner descriptor: {provider:?}");
            }
        }
    }

    #[test]
    fn certified_spliterator_packaged_top_level_item_materializes_engine_trait_only() {
        let source=format!("package example.protocol; {PREFIX}");
        let (program,mut facts,usage,mut reps)=setup(&source);
        let original=facts.source_spliterator_ancestry.clone();
        let solved=crate::signature::solve_signatures_and_provider_storage_with_body_context(&program,&mut reps,&usage,&mut facts,&program,&Program::default(),None);
        assert_eq!(facts.source_spliterator_ancestry,original,"materializing source names must not rewrite original binding evidence");
        let provider=solved.plan().native_contract_inventory().source_spliterator_plans.iter().find(|p|p.ancestry.original_owner=="example.protocol.Cursor").unwrap();
        let logical=JavaType::Named{name:"java.util.Spliterator".into(),args:vec![JavaType::Named{name:"example.protocol.Item".into(),args:vec![]}]};
        let physical=JavaType::Named{name:"java.util.Spliterator".into(),args:vec![JavaType::Named{name:"Item".into(),args:vec![]}]};
        assert_eq!(provider.native_split.as_ref(),Some(&logical));
        assert_eq!(provider.physical_native_split.as_ref(),Some(&physical));
        let item=provider.native_item_slot.as_ref().unwrap();
        assert_eq!(item.java_ty,JavaType::Named{name:"Item".into(),args:vec![]});
        assert_eq!(item.nominal_java_type(),&JavaType::Named{name:"example.protocol.Item".into(),args:vec![]});
        let rendered=crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(item,&facts,&reps));
        assert_eq!(rendered,"Box<dyn Item>","use the actual current source trait, never a package-sanitized invented trait");
        let owner=program.types.iter().find(|ty|ty.name=="Cursor").unwrap();
        let method=owner.members.iter().find_map(|m|match m {Member::Method(m) if m.name=="trySplit"=>Some(m),_=>None}).unwrap();
        let shape=solved.plan().required_method_signature(owner,method).return_shape().unwrap();
        assert_eq!(shape.java_ty,crate::types::nullable_java_type(physical));
        assert_eq!(shape.nominal_java_type(),&logical);
    }
    #[test]
    fn certified_spliterator_physical_source_materialization_requires_exact_bound_identity() {
        let source=format!("package example.protocol; {PREFIX}");
        let (program,facts,_,_)=setup(&source);
        let origin=facts.source_spliterator_ancestry.origins.iter().find(|p|p.original_owner=="example.protocol.Cursor").unwrap();
        let declarations=program.types.iter().collect::<Vec<_>>();
        assert!(physical_native_split(origin,&declarations).is_some());
        let item=program.types.iter().find(|t|t.name=="Item").unwrap();
        let absent=declarations.iter().copied().filter(|t|t.name!="Item").collect::<Vec<_>>();
        assert!(physical_native_split(origin,&absent).is_none(),"missing original source context is not an imported/leaf alias");
        let mut duplicate=item.clone();duplicate.name="OtherEngineItem".into();
        let mut ambiguous=declarations.clone();ambiguous.push(&duplicate);
        assert!(physical_native_split(origin,&ambiguous).is_none(),"canonical declaration identity must be unique");
        let mut wrong_provenance=origin.clone();
        for parent in &mut wrong_provenance.native_parents {if parent.facet==crate::instantiated_native_ancestry::NativeFacet::Object {
            parent.item=Some(BoundType::Named{owner:crate::instantiated_native_ancestry::BoundOwner::External("example.protocol.Item".into()),args:vec![]});
        }}
        assert!(physical_native_split(&wrong_provenance,&declarations).is_none(),"an external bound cannot be rebound to a same-spelled parsed source declaration");
        let mut unknown=item.clone();unknown.source_names=None;
        let mut no_identity=absent.clone();no_identity.push(&unknown);
        assert!(physical_native_split(origin,&no_identity).is_none(),"do not infer package identity from the enclosing merged Program");
        let mut generic=item.clone();generic.type_params.push("T".into());
        let mut generic_context=absent;generic_context.push(&generic);
        assert!(physical_native_split(origin,&generic_context).is_none(),"generic source carrier instantiation needs a separate ABI proof");
        assert!(native_contract(origin).is_some(),"logical native ancestry proof remains intact after physical rejection");
    }

}
