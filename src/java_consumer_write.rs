//! Selected source-protocol Consumer WRITE inputs. Original declaration
//! authority and final transport permission are deliberately separate.
use crate::original_string_type_binding::PreparedOriginalTypeReplay;
use crate::{
    facts::FactSet,
    instantiated_native_ancestry::{BoundOwner, BoundType},
    java_ir::{JavaType, Member, Program, TypeDecl, TypeKind},
    java_signature::JavaCallableKey,
    slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Origin {
    owner: String,
    unit_digest: u64,
    declaration_digest: u64,
    method: JavaCallableKey,
}
/// Opaque original selected Action authority, not a requested Rust type token.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeConsumerWriteWitness {
    origin: Origin,
    original_item_owner: String,
    item_declaration_digest: u64,
    item_unit_digest: u64,
    physical_item_name: String,
    item_seed: Box<RustSlotShape>,
    allowed_origins: Vec<crate::original_java_authority::OriginalTypeUseId>,
}
impl NativeConsumerWriteWitness {
    pub(crate) fn permits_original_origin(
        &self,
        origin: Option<&crate::original_java_authority::OriginalTypeUseId>,
    ) -> bool {
        origin.is_some_and(|origin| self.allowed_origins.contains(origin))
    }
}
fn origin_bound<'a>(origin: &Origin, facts: &'a FactSet) -> Option<&'a BoundType> {
    let context = &facts.source_spliterator_ancestry;
    if context.blocked_owners.contains(&origin.owner)
        || context.blocked_original_owners.contains(&origin.owner)
    {
        return None;
    }
    let declaration = context.declarations.get(&origin.owner)?;
    if declaration.original_unit_digest != origin.unit_digest
        || declaration.declaration_digest != origin.declaration_digest
    {
        return None;
    }
    let mut methods = declaration
        .method_types
        .iter()
        .filter(|method| method.declaration == origin.method && method.closed_action_uses);
    let method = methods.next()?;
    if methods.next().is_some() {
        return None;
    }
    method.params.first()?.as_ref()
}
fn source_input(bound: &BoundType) -> Option<&str> {
    let BoundType::Named {
        owner: BoundOwner::External(owner),
        args,
    } = bound
    else {
        return None;
    };
    if owner != "java.util.function.Consumer" || args.len() != 1 {
        return None;
    }
    let mut item = &args[0];
    if let BoundType::Wildcard {
        is_super: true,
        bound: Some(inner),
    } = item
    {
        item = inner;
    }
    match item {
        BoundType::Named {
            owner: BoundOwner::Source(owner),
            args,
        } if args.is_empty() => Some(owner),
        _ => None,
    }
}
fn declarations<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
    for ty in types {
        out.push(ty);
        for member in &ty.members {
            if let Member::Type(nested) = member {
                declarations(std::slice::from_ref(nested), out);
            }
        }
    }
}
fn create_witness(
    item: &RustSlotShape,
    original_item: &str,
    program: &Program,
    facts: &FactSet,
    origin: Origin,
) -> Option<NativeConsumerWriteWitness> {
    // First slice is a Local nongeneric source-interface reference. This is
    // not an admission for unknown Object/native/generic or Sync transports.
    if item.native_allocation.sync() {
        return None;
    }
    let mut all = Vec::new();
    declarations(&program.types, &mut all);
    let mut found = all.into_iter().filter(|ty| {
        ty.source_names
            .as_ref()
            .is_some_and(|names| names.canonical == original_item)
    });
    let declaration = found.next()?;
    if found.next().is_some()
        || declaration.kind != TypeKind::Interface
        || !declaration.type_params.is_empty()
    {
        return None;
    }
    let JavaType::Named { name, args } = crate::types::without_nullable(&item.java_ty) else {
        return None;
    };
    if name != &declaration.name || !args.is_empty() {
        return None;
    }
    let original = facts
        .source_spliterator_ancestry
        .declarations
        .get(original_item)?;
    if source_input(origin_bound(&origin, facts)?) != Some(original_item) {
        return None;
    }
    let mut seed = item.clone();
    seed.java_ty = crate::types::without_nullable(&item.java_ty).clone();
    seed.ownership = OwnershipShape::Owned;
    seed.borrow_target = BorrowTarget::Carrier;
    if !matches!(seed.view, ViewShape::Native | ViewShape::DynTraitView)
        || !seed.nested_native_allocations.is_empty()
    {
        return None;
    }
    // This first Item is a nongeneric interface reference, not a container or
    // an arbitrary view. Native/DynTraitView and local loan mutability denote
    // the same owning interface header here; its class/domain/dispatch remain.
    if seed.nested_collection_views.iter().any(|(key,view)|{
        let root=crate::types::without_nullable(key);
        !matches!(root,JavaType::Named{name,args} if args.is_empty()&&(name==&declaration.name||name==original_item))
            || !matches!(view,ViewShape::Native|ViewShape::DynTraitView)
    }) {return None;}
    seed.nested_collection_views.clear();
    seed.view = ViewShape::DynTraitView;
    seed.mutability = crate::slot_shape::MutabilityShape::Mutable;
    seed.nominal_java_ty = None;
    seed.retain_nominal_java_type(&JavaType::Named {
        name: original_item.into(),
        args: vec![],
    });
    if let DispatchShape::DynTrait { trait_name } = &seed.dispatch {
        seed.dispatch = DispatchShape::BoxedDynTrait {
            trait_name: trait_name.clone(),
        };
    }
    if !matches!(
        seed.dispatch,
        DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { sync: false, .. }
    ) {
        return None;
    }
    Some(NativeConsumerWriteWitness {
        origin,
        original_item_owner: original_item.into(),
        item_declaration_digest: original.declaration_digest,
        item_unit_digest: original.original_unit_digest,
        physical_item_name: declaration.name.clone(),
        item_seed: Box::new(seed),
        allowed_origins: Vec::new(),
    })
}
fn qualify(
    shape: &RustSlotShape,
    item: &RustSlotShape,
    witness: NativeConsumerWriteWitness,
) -> Option<RustSlotShape> {
    if shape.native_allocation.sync() {
        return None;
    }
    for (path, allocation) in &shape.nested_native_allocations {
        if path.as_slice() != [0] || *allocation != item.native_allocation {
            return None;
        }
    }
    for (key, view) in &shape.nested_collection_views {
        if crate::types::without_nullable(key) != crate::types::without_nullable(&item.java_ty)
            || !matches!(view, ViewShape::Native | ViewShape::DynTraitView)
        {
            return None;
        }
    }
    let nullable = item.optional_element_type().is_some();
    let mut item = *witness.item_seed.clone();
    // Preserve actual solved nullability; the witness seed itself has no
    // synthetic outer wrapper so equivalent rounds have identical authority.
    if nullable {
        item.java_ty = crate::types::nullable_java_type(item.java_ty);
    }
    let mut result =
        crate::expr_shape::native_cursor_shape_with_element("java.util.function.Consumer", item);
    if shape.optional_element_type().is_some() {
        result.java_ty = crate::types::nullable_java_type(result.java_ty);
    }
    result.retain_nominal_java_type(shape.nominal_java_type());
    result.native_allocation = shape.native_allocation;
    result.ownership = shape.ownership;
    result.borrow_target = shape.borrow_target;
    result.mutability = shape.mutability;
    result.view = ViewShape::NativeConsumerWrite(Box::new(witness));
    Some(result)
}
/// Materialize a previously admitted physical requirement while solving. It
/// may retain a discovered synthetic Item null shell but cannot reinterpret an
/// Object/raw/different Item declaration as this WRITE contract.
pub(crate) fn materialize_requirement(
    shape: &RustSlotShape,
    witness: &NativeConsumerWriteWitness,
) -> Option<RustSlotShape> {
    let JavaType::Named { name, args } = crate::types::without_nullable(&shape.java_ty) else {
        return None;
    };
    if !matches!(name.as_str(), "Consumer" | "java.util.function.Consumer") || args.len() != 1 {
        return None;
    }
    let mut input = args[0].clone();
    let mut nullable = false;
    if let Some(inner) = crate::types::nullable_element_type(&input) {
        nullable = true;
        input = inner;
    }
    if let JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(inner))) = input {
        input = *inner;
    }
    nullable |= crate::types::nullable_element_type(&input).is_some();
    let JavaType::Named { name, args } = crate::types::without_nullable(&input) else {
        return None;
    };
    if !args.is_empty()
        || (name != &witness.physical_item_name && name != &witness.original_item_owner)
    {
        return None;
    }
    let mut item = *witness.item_seed.clone();
    if nullable {
        item.java_ty = crate::types::nullable_java_type(item.java_ty);
    }
    qualify(shape, &item, witness.clone())
}

pub(crate) fn input_shape_structural(
    parent: &RustSlotShape,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
) -> Option<RustSlotShape> {
    let ViewShape::NativeConsumerWrite(witness) = &parent.view else {
        return None;
    };
    if parent.native_allocation.sync() {
        return None;
    }
    let original = facts
        .source_spliterator_ancestry
        .declarations
        .get(&witness.original_item_owner)?;
    if facts
        .source_spliterator_ancestry
        .blocked_owners
        .contains(&witness.original_item_owner)
        || facts
            .source_spliterator_ancestry
            .blocked_original_owners
            .contains(&witness.original_item_owner)
        || original.original_unit_digest != witness.item_unit_digest
        || original.declaration_digest != witness.item_declaration_digest
        || source_input(origin_bound(&witness.origin, facts)?)
            != Some(witness.original_item_owner.as_str())
    {
        return None;
    }
    // The opaque physical carrier cannot contradict the retained original
    // input descriptor. A same-Rust-type nominal relabel is not authority.
    let JavaType::Named {
        name: nominal_owner,
        args: nominal_args,
    } = crate::types::without_nullable(parent.nominal_java_type())
    else {
        return None;
    };
    if !matches!(
        nominal_owner.as_str(),
        "Consumer" | "java.util.function.Consumer"
    ) || nominal_args.len() != 1
    {
        return None;
    }
    let nominal_input = crate::types::without_nullable(&nominal_args[0]);
    let nominal_input = match nominal_input {
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(inner))) => {
            crate::types::without_nullable(inner)
        }
        other => other,
    };
    if !matches!(nominal_input,JavaType::Named{name,args}if args.is_empty()&&(name==&witness.original_item_owner||name==&witness.physical_item_name))
    {
        return None;
    }
    let ty = crate::types::without_nullable(&parent.java_ty);
    let JavaType::Named { name, args } = ty else {
        return None;
    };
    if name != "java.util.function.Consumer" || args.len() != 1 {
        return None;
    }
    let sam = crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(ty)?;
    if sam.method() != "accept"
        || sam.inputs() != [crate::stdlib::FunctionalTypeSource::TypeArgument(0)]
        || sam.returns().is_some()
    {
        return None;
    }
    let JavaType::Named {
        name,
        args: inner_args,
    } = crate::types::without_nullable(&args[0])
    else {
        return None;
    };
    if name != &witness.physical_item_name || !inner_args.is_empty() {
        return None;
    }
    // Validate the parent before generic child inheritance can discard entries
    // that it cannot associate with this nongeneric Item.
    if parent
        .nested_native_allocations
        .iter()
        .any(|(path, placement)| {
            path.as_slice() != [0] || *placement != witness.item_seed.native_allocation
        })
    {
        return None;
    }
    if parent.nested_collection_views.iter().any(|(key,view)| {
        !matches!(crate::types::without_nullable(key),JavaType::Named{name,args}if args.is_empty()&&(name==&witness.physical_item_name||name==&witness.original_item_owner))
        || !matches!(view,ViewShape::Native|ViewShape::DynTraitView)
    }) {return None;}
    let mut item = *witness.item_seed.clone();
    item.java_ty = args[0].clone();
    crate::shape_projection::inherit_native_functional_value_domain(
        &mut item,
        parent,
        crate::stdlib::FunctionalTypeSource::TypeArgument(0),
    );
    // Collection views are keyed by subtrees. Do not accidentally put the
    // parent's own WRITE marker inside its Item and grow self-referential
    // witness trees on each qualifier round.
    if item.nested_collection_views.iter().any(|(key,view)|{
        let key=crate::types::without_nullable(key);
        !matches!(key,JavaType::Named{name,args} if args.is_empty()&&(name==&witness.physical_item_name||name==&witness.original_item_owner))
            || !matches!(view,ViewShape::Native|ViewShape::DynTraitView)
    }) {return None;}
    item.nested_collection_views.clear();
    item.nominal_java_ty = witness.item_seed.nominal_java_ty.clone();
    item.view = ViewShape::DynTraitView;
    item.ownership = OwnershipShape::Owned;
    item.borrow_target = BorrowTarget::Carrier;
    if item.native_allocation.sync() || !item.nested_native_allocations.is_empty() {
        return None;
    }
    // Planning/rendering validates the CURRENT representation without
    // claiming a finalized canonical-copy/erasure transport receipt.
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let current = crate::shape_projection::storage_arg_shape_with_effective_facts(
        item.java_ty.clone(),
        &effective,
    );
    let current = crate::shape_projection::native_collection_storage_value_shape(
        current,
        facts,
        representations,
    );
    if item.dispatch != current.dispatch
        || item.native_allocation != current.native_allocation
        || item.nested_native_allocations != current.nested_native_allocations
        || item.erased_reference_storage != current.erased_reference_storage
        || !matches!(current.view, ViewShape::Native | ViewShape::DynTraitView)
    {
        return None;
    }
    Some(item)
}

/// Executable transport permission is separate from a structural WRITE view.
/// Only adapters/providers/factories may consume this finalized receipt.
pub(crate) struct CheckedConsumerWriteInput {
    pub item: RustSlotShape,
}
pub(crate) fn checked_input_contract(
    parent: &RustSlotShape,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
) -> Option<CheckedConsumerWriteInput> {
    let item = input_shape_structural(parent, facts, representations)?;
    let _lease = crate::source_interface_projection::acquire_catalog_lease(facts, representations)?;
    let payload = match item.optional_element_type() {
        Some(ty) => crate::conversion_plan::optional_element_slot_shape(&item, ty),
        None => item.clone(),
    };
    let current = crate::source_interface_projection::selected_capability_plan(&payload, facts)?;
    let shape = &current.owned_shape;
    if current.canonical_copy_contract.is_none()
        || payload.native_allocation != shape.native_allocation
        || payload.nested_native_allocations != shape.nested_native_allocations
        || payload.dispatch != shape.dispatch
        || payload.erased_reference_storage != shape.erased_reference_storage
        || !matches!(shape.view, ViewShape::Native | ViewShape::DynTraitView)
        || !shape.nested_collection_views.is_empty()
    {
        return None;
    }
    let rust = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &payload,
        facts,
        representations,
    );
    if crate::emit::emit_type(&rust) != current.owned_rust_type {
        return None;
    }
    Some(CheckedConsumerWriteInput { item })
}

/// Internal selected source Split ABI. It cannot authorize a public field,
/// parameter or arbitrary same-Item provider by being copied onto that slot.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSpliteratorWriteWitness {
    action: NativeConsumerWriteWitness,
    original_provider: String,
    provider_unit: u64,
    provider_declaration: u64,
    split: JavaCallableKey,
    actions: [JavaCallableKey; 2],
    split_origin: crate::original_java_authority::OriginalTypeUseId,
}
impl SourceSpliteratorWriteWitness {
    pub(crate) fn permits_original_origin(
        &self,
        origin: Option<&crate::original_java_authority::OriginalTypeUseId>,
    ) -> bool {
        origin == Some(&self.split_origin)
    }
    fn original_authority_current(&self, facts: &FactSet) -> bool {
        let ancestry = &facts.source_spliterator_ancestry;
        if ancestry.blocked_owners.contains(&self.original_provider)
            || ancestry
                .blocked_original_owners
                .contains(&self.original_provider)
        {
            return false;
        }
        let Some(declaration) = ancestry.declarations.get(&self.original_provider) else {
            return false;
        };
        if declaration.original_unit_digest != self.provider_unit
            || declaration.declaration_digest != self.provider_declaration
        {
            return false;
        }
        let mut origins=ancestry.origins.iter().filter(|origin|
            origin.original_owner==self.original_provider&&origin.original_unit_digest==self.provider_unit
                &&origin.declaration_digest==self.provider_declaration
                &&origin.native_parents.iter().any(|parent|
                    parent.facet==crate::instantiated_native_ancestry::NativeFacet::Object
                    &&matches!(&parent.item,Some(BoundType::Named{owner:BoundOwner::Source(owner),args})
                        if owner==&self.action.original_item_owner&&args.is_empty())));
        if origins.next().is_none() || origins.next().is_some() {
            return false;
        }
        ancestry.declarations.iter().any(|(owner, declaration)| {
            !ancestry.blocked_owners.contains(owner)
                && !ancestry.blocked_original_owners.contains(owner)
                && declaration.known_factory_sites.iter().any(|site| {
                    site.factory_method == "stream" && site.provider_owner == self.original_provider
                })
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SelectedSourceWriteRequirement {
    witness: SourceSpliteratorWriteWitness,
    item_nullable: bool,
}
impl SelectedSourceWriteRequirement {
    pub(crate) fn split(&self) -> &JavaCallableKey {
        &self.witness.split
    }
    pub(crate) fn split_view(&self) -> ViewShape {
        ViewShape::SourceSpliteratorWrite(Box::new(self.witness.clone()))
    }
    pub(crate) fn action_view(&self, key: &JavaCallableKey) -> Option<ViewShape> {
        self.witness
            .actions
            .contains(key)
            .then(|| ViewShape::NativeConsumerWrite(Box::new(self.witness.action.clone())))
    }
    pub(crate) fn current(&self, program: &Program, facts: &FactSet) -> bool {
        self.current_with_original_types(program,facts,None)
    }
    pub(crate) fn current_with_original_types(&self, program: &Program, facts: &FactSet, prepared: Option<&PreparedOriginalTypeReplay>) -> bool {
        let keys = [
            self.witness.actions[0].clone(),
            self.witness.actions[1].clone(),
            self.witness.split.clone(),
        ];
        self.witness.original_authority_current(facts)
            && crate::java_source_stream_factory::selected_original_bodies_match_with_original_types(
                &keys,
                &self.witness.action.original_item_owner,
                program,
                facts,
                prepared,
            )
    }
    /// Only the exact known birth returned directly as its original native
    /// Stream<I> declaration can seed the caller's child nullability. Object,
    /// foreign/source Stream and opaque ingress declarations gain no schema.
    pub(crate) fn nullable_factory_returns(&self,program:&Program,facts:&FactSet)->Vec<JavaCallableKey>{
        self.nullable_factory_returns_with_original_types(program,facts,None)
    }
    pub(crate) fn nullable_factory_returns_with_original_types(&self,program:&Program,facts:&FactSet, prepared: Option<&PreparedOriginalTypeReplay>)->Vec<JavaCallableKey>{
        if !self.item_nullable {return vec![];}
        let sites=facts.source_spliterator_ancestry.declarations.values()
            .flat_map(|decl|decl.known_factory_sites.iter())
            .filter(|site|site.factory_method=="stream"
                &&site.provider_owner==self.witness.original_provider
                &&site.declared_stream_item_owner()==Some(self.witness.action.original_item_owner.as_str()))
            .collect::<Vec<_>>();
        fn visit(ty:&TypeDecl,sites:&[&crate::java_source_stream_factory::KnownSourceFactorySite],program:&Program,facts:&FactSet,prepared:Option<&PreparedOriginalTypeReplay>,out:&mut Vec<JavaCallableKey>){
            for member in &ty.members {match member {
                Member::Type(child)=>visit(child,sites,program,facts,prepared,out),
                Member::Method(method)=>{
                    let Some(crate::java_ir::Stmt::Return(Some(expr)))=method.body.as_ref().and_then(|body|body.statements.last())else{continue;};
                    if sites.iter().any(|site|site.replay_with_original_types(expr,ty,method,program,facts,prepared).is_some()){
                        let key=JavaCallableKey::source_method_for_type(ty,method);if !out.contains(&key){out.push(key);}
                    }
                },_=>{},
            }}
        }
        let mut out=vec![];for ty in &program.types{visit(ty,&sites,program,facts,prepared,&mut out);}out
    }
    pub(crate) fn item_nullable(&self) -> bool {
        self.item_nullable
    }
}
/// A declaration/key proof plus a closed source Action transport. Final copy
/// admission is intentionally deferred to checked_input_contract.
pub(crate) fn selected_source_write_requirement(
    plan: &crate::java_spliterator_plan::SourceSpliteratorProtocolPlan,
    item: &RustSlotShape,
    program: &Program,
    facts: &FactSet,
) -> Option<SelectedSourceWriteRequirement> {
        selected_source_write_requirement_with_original_types(plan,item,program,facts,None)
    }
pub(crate) fn selected_source_write_requirement_with_original_types(
    plan: &crate::java_spliterator_plan::SourceSpliteratorProtocolPlan,
    item: &RustSlotShape,
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> Option<SelectedSourceWriteRequirement> {
    use crate::java_spliterator_plan::SpliteratorOperation as Op;
    if !facts
        .source_spliterator_ancestry
        .declarations
        .iter()
        .any(|(owner, declaration)| {
            !facts
                .source_spliterator_ancestry
                .blocked_owners
                .contains(owner)
                && !facts
                    .source_spliterator_ancestry
                    .blocked_original_owners
                    .contains(owner)
                && declaration.known_factory_sites.iter().any(|site| {
                    site.factory_method == "stream"
                        && site.provider_owner == plan.ancestry.original_owner
                })
        })
    {
        return None;
    }
    if !crate::java_source_stream_factory::selected_bodies_match_original_with_original_types(plan, program, facts, prepared) {
        return None;
    }
    if plan.current_storage.sync() || item.native_allocation.sync() {
        return None;
    }
    if !plan.native_defaults_only
        || plan
            .operations
            .iter()
            .any(|op| op.operation == Op::Comparator)
        || crate::java_spliterator_shape::NativeSpliteratorKind::for_java_type(
            plan.physical_native_split.as_ref()?,
        ) != Some(crate::java_spliterator_shape::NativeSpliteratorKind::Object)
    {
        return None;
    }
    let mut owners = Vec::new();
    declarations(&program.types, &mut owners);
    let mut providers = owners.iter().filter(|owner| {
        owner.name == plan.owner
            && owner
                .source_names
                .as_ref()
                .is_some_and(|n| n.canonical == plan.ancestry.original_owner)
    });
    providers.next()?;
    if providers.next().is_some() {
        return None;
    }
    let mut origins = facts
        .source_spliterator_ancestry
        .origins
        .iter()
        .filter(|origin| *origin == &plan.ancestry);
    origins.next()?;
    if origins.next().is_some() {
        return None;
    }
    let mut allowed_origins = Vec::new();
    let mut action_origin = None;
    let mut original_item = None;
    let actions = [
        plan.selected_operation(Op::Advance)?.declaration.clone(),
        plan.selected_operation(Op::Bulk)?.declaration.clone(),
    ];
    for key in &actions {
        let mut selected = owners.iter().flat_map(|owner| {
            owner.members.iter().filter_map(move |member| match member {
                Member::Method(method)
                    if JavaCallableKey::source_method_for_type(owner, method) == *key =>
                {
                    Some((*owner, method))
                }
                _ => None,
            })
        });
        let (owner, method) = selected.next()?;
        if selected.next().is_some() {
            return None;
        }
        let original = &owner.source_names.as_ref()?.canonical;
        let ancestry = &facts.source_spliterator_ancestry;
        if ancestry.blocked_owners.contains(original)
            || ancestry.blocked_original_owners.contains(original)
        {
            return None;
        }
        let declaration = ancestry.declarations.get(original)?;
        let mut recorded = declaration.method_types.iter().filter(|record| {
            record.declaration.slot() == key.slot()
                && record.declaration.owner() == original
                && record.start == method.span.start()
                && record.end == method.span.end()
        });
        let record = recorded.next()?;
        if recorded.next().is_some()
            || !record.closed_action_uses
            || record.original_context.is_none()
            || record.original_context != method.original_type_context
        {
            return None;
        }
        allowed_origins.push(
            record
                .original_context
                .as_ref()?
                .parameter_at(method.span, 0)?
                .clone(),
        );
        let input = source_input(record.params.first()?.as_ref()?)?;
        if original_item.as_ref().is_some_and(|old| old != input) {
            return None;
        }
        original_item = Some(input.to_owned());
        action_origin.get_or_insert_with(|| Origin {
            owner: original.clone(),
            unit_digest: declaration.original_unit_digest,
            declaration_digest: declaration.declaration_digest,
            method: record.declaration.clone(),
        });
    }
    let split_key = &plan.selected_operation(Op::Split)?.declaration;
    let mut split_methods = owners.iter().flat_map(|owner| {
        owner.members.iter().filter_map(move |member| match member {
            Member::Method(method)
                if JavaCallableKey::source_method_for_type(owner, method) == *split_key =>
            {
                Some((*owner, method))
            }
            _ => None,
        })
    });
    let (split_owner, split_method) = split_methods.next()?;
    if split_methods.next().is_some()
        || split_owner.source_names.as_ref()?.canonical != plan.ancestry.original_owner
    {
        return None;
    }
    let split_declaration = facts
        .source_spliterator_ancestry
        .declarations
        .get(&plan.ancestry.original_owner)?;
    let mut records = split_declaration.method_types.iter().filter(|record| {
        record.declaration.slot() == split_key.slot()
            && record.start == split_method.span.start()
            && record.end == split_method.span.end()
    });
    let recorded_split = records.next()?;
    if records.next().is_some()
        || !recorded_split.closed_split_births
        || recorded_split.original_context.is_none()
        || recorded_split.original_context != split_method.original_type_context
    {
        return None;
    }
    let mut action = create_witness(item, &original_item?, program, facts, action_origin?)?;
    action.allowed_origins = allowed_origins;
    let witness = SourceSpliteratorWriteWitness {
        action,
        original_provider: plan.ancestry.original_owner.clone(),
        provider_unit: plan.ancestry.original_unit_digest,
        provider_declaration: plan.ancestry.declaration_digest,
        split: plan.selected_operation(Op::Split)?.declaration.clone(),
        split_origin: recorded_split
            .original_context
            .as_ref()?
            .return_at(split_method.span)?
            .clone(),
        actions,
    };
    if !witness.original_authority_current(facts) {
        return None;
    }
    Some(SelectedSourceWriteRequirement {
        witness,
        item_nullable: item.optional_element_type().is_some(),
    })
}

pub(crate) fn materialize_source_split_requirement(
    shape: &RustSlotShape,
    witness: &SourceSpliteratorWriteWitness,
) -> Option<RustSlotShape> {
    let JavaType::Named { name, args } = crate::types::without_nullable(&shape.java_ty) else {
        return None;
    };
    if !matches!(
        name.as_str(),
        "Spliterator" | "java.util.Spliterator" | "JavaUtilSpliterator"
    ) || args.len() != 1
    {
        return None;
    }
    let JavaType::Named {
        name: item,
        args: applied,
    } = crate::types::without_nullable(&args[0])
    else {
        return None;
    };
    if !applied.is_empty()
        || (item != &witness.action.original_item_owner
            && item != &witness.action.physical_item_name)
    {
        return None;
    }
    let mut current = JavaType::Named {
        name: witness.action.physical_item_name.clone(),
        args: vec![],
    };
    if crate::types::nullable_element_type(&args[0]).is_some() {
        current = crate::types::nullable_java_type(current);
    }
    let native = JavaType::Named {
        name: "java.util.Spliterator".into(),
        args: vec![current],
    };
    let mut result = shape.clone();
    result.java_ty = if shape.optional_element_type().is_some() {
        crate::types::nullable_java_type(native)
    } else {
        native
    };
    result.retain_nominal_java_type(shape.nominal_java_type());
    result.dispatch = DispatchShape::Concrete;
    result.view = ViewShape::SourceSpliteratorWrite(Box::new(witness.clone()));
    Some(result)
}
/// Canonicalize only reference-interface roles already bound by this exact
/// source Item witness. All null/storage/domain/dispatch qualifiers survive;
/// foreign or deeper views are rejected instead of being discarded.
fn structural_item_schema(
    item: &RustSlotShape,
    witness: &NativeConsumerWriteWitness,
) -> Option<RustSlotShape> {
    let is_item = |ty: &JavaType| {
        matches!(crate::types::without_nullable(ty),JavaType::Named{name,args}
        if args.is_empty()&&(name==&witness.original_item_owner||name==&witness.physical_item_name))
    };
    if !is_item(&item.java_ty)
        || !is_item(item.nominal_java_type())
        || !matches!(item.view, ViewShape::Native | ViewShape::DynTraitView)
        || !item.nested_native_allocations.is_empty()
        || item.nested_collection_views.iter().any(|(ty, view)| {
            !is_item(ty) || !matches!(view, ViewShape::Native | ViewShape::DynTraitView)
        })
    {
        return None;
    }
    let mut item = item.clone();
    item.view = ViewShape::DynTraitView;
    item.nested_collection_views.clear();
    item.retain_nominal_java_type(&JavaType::Named {
        name: witness.original_item_owner.clone(),
        args: vec![],
    });
    if let DispatchShape::DynTrait { trait_name } = &item.dispatch {
        item.dispatch = DispatchShape::BoxedDynTrait {
            trait_name: trait_name.clone(),
        };
    }
    item.ownership = OwnershipShape::Owned;
    item.borrow_target = BorrowTarget::Carrier;
    item.mutability = crate::slot_shape::MutabilityShape::Mutable;
    Some(item)
}
pub(crate) fn action_for_source_view(
    slot: &RustSlotShape,
    item: &RustSlotShape,
    ordinary: &RustSlotShape,
    facts: &FactSet,
    reps: &crate::representation::RepresentationPlan,
) -> Option<RustSlotShape> {
    let ViewShape::SourceSpliteratorWrite(witness) = &slot.view else {
        return None;
    };
    if slot.native_allocation.sync() || !witness.original_authority_current(facts) {
        return None;
    }
    let action = qualify(ordinary, item, witness.action.clone())?;
    let actual = input_shape_structural(&action, facts, reps)?;
    let expected =
        crate::source_interface_projection::owned_capability_projection_target(item, facts)
            .unwrap_or_else(|| {
                let mut item = item.clone();
                if let DispatchShape::DynTrait { trait_name } = &item.dispatch {
                    item.dispatch = DispatchShape::BoxedDynTrait {
                        trait_name: trait_name.clone(),
                    };
                }
                item
            });
    (structural_item_schema(&actual, &witness.action)?
        == structural_item_schema(&expected, &witness.action)?)
    .then_some(action)
}
pub(crate) fn source_action_item_witness(
    action: &RustSlotShape,
    item: &RustSlotShape,
    facts: &FactSet,
    reps: &crate::representation::RepresentationPlan,
) -> Option<RustSlotShape> {
    let ViewShape::NativeConsumerWrite(witness) = &action.view else {
        return None;
    };
    let actual = input_shape_structural(action, facts, reps)?;
    let mut expected = item.clone();
    if actual.optional_element_type().is_some() && expected.optional_element_type().is_none() {
        expected.java_ty = crate::types::nullable_java_type(expected.java_ty);
    }
    (structural_item_schema(&actual, witness)? == structural_item_schema(&expected, witness)?)
        .then_some(actual)
}

pub(crate) fn source_view_matches_selected_provider(
    slot: &RustSlotShape,
    plan: &crate::java_spliterator_plan::SourceSpliteratorProtocolPlan,
    program: &Program,
    facts: &FactSet,
) -> bool {
        source_view_matches_selected_provider_with_original_types(slot,plan,program,facts,None)
    }
pub(crate) fn source_view_matches_selected_provider_with_original_types(
    slot: &RustSlotShape,
    plan: &crate::java_spliterator_plan::SourceSpliteratorProtocolPlan,
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> bool {
    if !crate::java_source_stream_factory::selected_bodies_match_original_with_original_types(plan, program, facts, prepared) {
        return false;
    }
    matches!(&slot.view,ViewShape::SourceSpliteratorWrite(witness)if witness.original_authority_current(facts)
        &&witness.original_provider==plan.ancestry.original_owner
        &&witness.provider_unit==plan.ancestry.original_unit_digest
        &&witness.provider_declaration==plan.ancestry.declaration_digest
        &&plan.selected_operation(crate::java_spliterator_plan::SpliteratorOperation::Split)
            .is_some_and(|split|split.declaration==witness.split))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = r#"
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.Objects;
import java.util.stream.StreamSupport;
interface Item { int value(); }
class State {
 long position; final long end;
 State(long start,long end){position=start;this.end=end;}
 public long estimateSize(){return end-position;}
 public int characteristics(){return Spliterator.SIZED;}
}
class Cursor extends State implements Spliterator<Item> {
 final Item value;
 Cursor(long start,long end,Item value){super(start,end);this.value=value;}
 public Spliterator<Item> trySplit(){return null;}
 public boolean tryAdvance(Consumer<? super Item> action){Objects.requireNonNull(action);if(position<end){position++;action.accept(value);return true;}return false;}
 public void forEachRemaining(Consumer<? super Item> action){Objects.requireNonNull(action);long start=position;position=end;for(long i=start;i<end;i++){action.accept(value);}}
}
class Api {Object make(long end,Item value){return StreamSupport.stream(new Cursor(0,end,value),false);}}
"#;
    fn setup(
        source: &str,
    ) -> (
        Program,
        FactSet,
        crate::usage::UsageFacts,
        crate::representation::RepresentationPlan,
        crate::signature::SignaturePlan,
    ) {
        let mut parsed = crate::parser::parse_java_source(source);
        crate::java_naming::record_source_type_names(
            parsed.program.package.as_deref(),
            &mut parsed.program.types,
        );
        let ancestry = crate::java_spliterator_plan::collect_original_units(&[&parsed.program]);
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
        let reps = crate::representation::plan_representations(&resolved.program, &facts);
        let signature = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &reps,
            &semantic.usage,
            &facts,
        );
        (resolved.program, facts, semantic.usage, reps, signature)
    }
    #[test]
    fn known_source_write_structural_projection_is_not_transport_permission() {
        let (program, facts, _, reps, signature) = setup(SOURCE);
        let plan = signature
            .native_contract_inventory()
            .source_spliterator_plans
            .iter()
            .find(|p| p.owner == "Cursor")
            .unwrap();
        let item = plan.native_item_slot.as_ref().unwrap();
        let requirement = selected_source_write_requirement(plan, item, &program, &facts)
            .expect("selected original closed source actions and exact known birth");
        let mut split = RustSlotShape::for_storage(crate::types::nullable_java_type(
            plan.physical_native_split.clone().unwrap(),
        ));
        crate::shape_projection::apply_required_view(&mut split, requirement.split_view());
        let protocol = crate::java_spliterator_shape::native_view_protocol_shapes_for_slot(
            crate::java_spliterator_shape::NativeSpliteratorKind::Object,
            item,
            &split,
            &facts,
            &reps,
        )
        .unwrap();
        let projected = input_shape_structural(&protocol.action, &facts, &reps).unwrap();
        assert_eq!(
            crate::types::without_nullable(&projected.java_ty),
            crate::types::without_nullable(&item.java_ty)
        );
        assert!(
            checked_input_contract(&protocol.action, &facts, &reps).is_none(),
            "no finalized catalog publication/copy transport receipt yet"
        );
        let mut wrong = protocol.action.clone();
        wrong.nominal_java_ty = Some(JavaType::Named {
            name: "java.util.function.Consumer".into(),
            args: vec![JavaType::String],
        });
        assert!(input_shape_structural(&wrong, &facts, &reps).is_none());
        let mut wrong = protocol.action.clone();
        wrong.nested_native_allocations.push((
            vec![0, 0],
            crate::storage_strategy::StoragePlacement::new(true, false, false),
        ));
        assert!(input_shape_structural(&wrong, &facts, &reps).is_none());
    }
    #[test]
    fn known_source_write_declines_unregistered_birth_and_action_escape() {
        for source in [
            SOURCE.replace(
                "StreamSupport.stream(new Cursor(0,end,value),false)",
                "null",
            ),
            SOURCE.replace("Objects.requireNonNull(action);if", "forward(action);if"),
        ] {
            let (program, facts, _, _, signature) = setup(&source);
            let plan = signature
                .native_contract_inventory()
                .source_spliterator_plans
                .iter()
                .find(|p| p.owner == "Cursor")
                .unwrap();
            assert!(
                selected_source_write_requirement(
                    plan,
                    plan.native_item_slot.as_ref().unwrap(),
                    &program,
                    &facts
                )
                .is_none()
            );
        }
    }
    #[test]
    fn known_source_write_replays_actual_bodies_and_original_namespace() {
        let (program, facts, _, _, signature) = setup(SOURCE);
        let plan = signature
            .native_contract_inventory()
            .source_spliterator_plans
            .iter()
            .find(|p| p.owner == "Cursor")
            .unwrap();
        let item = plan.native_item_slot.as_ref().unwrap();
        assert!(selected_source_write_requirement(plan, item, &program, &facts).is_some());
        for (method_name, replacement) in [
            ("tryAdvance", "{forward(action);return false;}"),
            (
                "forEachRemaining",
                r#"{((Consumer)action).accept("wrong");}"#,
            ),
            ("trySplit", "{return new Sibling();}"),
        ] {
            let mut changed = program.clone();
            let owner = changed
                .types
                .iter_mut()
                .find(|t| t.name == "Cursor")
                .unwrap();
            let method = owner
                .members
                .iter_mut()
                .find_map(|m| match m {
                    Member::Method(method) if method.name == method_name => Some(method),
                    _ => None,
                })
                .unwrap();
            let parsed = crate::parser::parse_java_source(&format!(
                "class Replacement {{void f(){replacement}}}"
            ));
            let Member::Method(body) = &parsed.program.types[0].members[0] else {
                panic!()
            };
            method.body = body.body.clone();
            assert!(
                selected_source_write_requirement(plan, item, &changed, &facts).is_none(),
                "old facts/span/context cannot bless changed {method_name} body"
            );
        }
        let mut changed = program.clone();
        let owner = changed
            .types
            .iter_mut()
            .find(|t| t.name == "Cursor")
            .unwrap();
        let mut field = match owner
            .members
            .iter()
            .find(|m| matches!(m, Member::Field(_)))
            .unwrap()
        {
            Member::Field(f) => f.clone(),
            _ => unreachable!(),
        };
        field.name = "Objects".into();
        owner.members.push(Member::Field(field));
        assert!(
            selected_source_write_requirement(plan, item, &changed, &facts).is_none(),
            "a current value shadow cannot be reauthorized by resolving both bodies in changed symbols"
        );
        let mut changed = program.clone();
        changed
            .types
            .iter_mut()
            .find(|t| t.name == "Item")
            .unwrap()
            .kind = TypeKind::Class;
        assert!(
            selected_source_write_requirement(plan, item, &changed, &facts).is_none(),
            "source Item declaration is independent original authority"
        );
    }
    #[test]
    #[ignore = "requires separately verified pinned RNG client-api source root"]
    fn known_source_write_pinned_rng_actual_final_item_contract() {
        let root = std::path::PathBuf::from(
            std::env::var("RNG_FACTORY_DIAGNOSTIC_SOURCE_ROOT")
                .expect("explicit pinned source root"),
        );
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, out)
                } else if path.extension().is_some_and(|e| e == "java") {
                    out.push(path)
                }
            }
        }
        let mut paths = Vec::new();
        walk(&root, &mut paths);
        paths.sort();
        assert_eq!(paths.len(), 8);
        let mut parsed = paths
            .iter()
            .map(|path| {
                let source = std::fs::read_to_string(path).unwrap();
                let mut parsed = crate::parser::parse_java_source(&source);
                crate::prepare_program_after_parse(&mut parsed.program, &source);
                parsed
            })
            .collect::<Vec<_>>();
        let ancestry = {
            let mut programs = parsed
                .iter_mut()
                .map(|p| &mut p.program)
                .collect::<Vec<_>>();
            crate::qualify_duplicate_program_type_names(&mut programs);
            let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
            for program in &mut programs {
                binders.normalize(program);
            }
            crate::resolve::normalize_native_optional_units(&mut programs);
            crate::java_spliterator_plan::collect_original_units(
                &programs.iter().map(|p| &**p).collect::<Vec<_>>(),
            )
        };
        let mut source_emission=crate::source_emission::SourceEmissionPlan::default();
        let mut expected_owners=std::collections::BTreeSet::new();
        for unit in &parsed {
            source_emission.add_program(&unit.program);
            let mut owners=Vec::new();declarations(&unit.program.types,&mut owners);
            for owner in owners {
                expected_owners.insert(owner.source_names.as_ref().unwrap().canonical.clone());
                assert!(source_emission.contains_declaration(owner));
            }
        }
        assert_eq!(source_emission.java_owners().map(str::to_owned).collect::<std::collections::BTreeSet<_>>(),expected_owners);
        assert_eq!(expected_owners.len(),ancestry.declarations.len());
        let mut source_program = Program::default();
        for parsed in parsed {
            crate::merge_program_context(&mut source_program, parsed.program);
        }
        let mut external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
        external.source_spliterator_ancestry = ancestry;
        let build = crate::build_batch_translation_context(
            source_program,
            Program::default(),
            true,
            &external,
            &source_emission,
            None,
            std::time::Instant::now(),
            None,
        );
        let context = &build.context;
        let facts = &context.semantic.facts;
        let program = &context.support_program;
        let reps = &context.representations;
        let source_symbols=crate::resolve::source_symbols_from_program(program);
        let mut graph=crate::usage::build_call_graph_with_source_callback_symbols(
            program,facts,Some(context.signatures.source_callback_plan()),&source_symbols,
        );
        crate::java_source_stream_factory::install_eager_birth_effects(program,facts,&context.signatures,reps,&mut graph);
        assert_eq!(graph.native_stream_births().len(),1,"one original object birth; primitive and supplier paths have no WRITE receipt");
        let mut pending=crate::usage::CallGraph::default();
        crate::java_source_stream_factory::install_eager_birth_effects(program,facts,&crate::signature::SignaturePlan::default(),reps,&mut pending);
        assert!(pending.native_stream_births().is_empty(),"no signature proof cannot mint eager source edges");
        let plan=context.signatures.native_contract_inventory().source_spliterator_plans.iter()
            .find(|p|p.ancestry.original_owner=="org.apache.commons.rng.UniformRandomProviderSupport.ProviderSplitsSpliterator").unwrap();
        let item = plan.native_item_slot.as_ref().unwrap();
        let rust = crate::emit::emit_type(
            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                item, facts, reps,
            ),
        );
        eprintln!("ACTUAL_ITEM {item:?} RUST={rust}");
        eprintln!(
            "OLD_UNIT_ONLY_HEADER_DELTA={:?}",
            crate::java_source_stream_factory::unit_only_header_delta(
                "org.apache.commons.rng.SplittableUniformRandomProvider",
                program,
                facts
            )
        );
        assert!(matches!(
            item.dispatch,
            DispatchShape::BoxedDynTrait { .. } | DispatchShape::DynTrait { .. }
        ));
        assert!(rust.contains("dyn SplittableUniformRandomProvider"));
        eprintln!(
            "ACTUAL_BODY_REPLAY={} DEFAULTS={} STORAGE={:?}",
            crate::java_source_stream_factory::selected_bodies_match_original(plan, program, facts),
            plan.native_defaults_only,
            plan.current_storage
        );
        let requirement = selected_source_write_requirement(plan, item, program, facts).expect(
            "actual pinned Item +selected source bodies and original per-site known producer",
        );
        let mut split = RustSlotShape::for_storage(crate::types::nullable_java_type(
            plan.physical_native_split.clone().unwrap(),
        ));
        crate::shape_projection::apply_required_view(&mut split, requirement.split_view());
        let protocol = crate::java_spliterator_shape::native_view_protocol_shapes_for_slot(
            crate::java_spliterator_shape::NativeSpliteratorKind::Object,
            item,
            &split,
            facts,
            reps,
        )
        .unwrap();
        let checked=checked_input_contract(&protocol.action,facts,reps).expect("actual final source-interface canonical-copy publication supports the open Item header");
        assert_eq!(
            crate::emit::emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    &checked.item,
                    facts,
                    reps
                )
            ),
            rust
        );
        // Exercise the actual final source-emission context, not a manually
        // tagged expression environment or a stand-in provider declaration.
        let lowered = crate::lower::lower_program_with_semantic_plans_support_context_and_callable_context(
            program, crate::diagnostics::DiagnosticBag::default(), facts,
            &context.semantic.usage, reps, &context.signatures,
            &context.semantic.control_flow_plans, program, program,
            &context.summary_program, true, &context.callable_context,
        );
        let emitted = crate::emit::emit_file(lowered.file());
        if let Some(path) = std::env::var_os("RNG_FACTORY_DIAGNOSTIC_EMIT") {
            std::fs::write(path, &emitted).unwrap();
        }
        assert!(emitted.contains("impl JavaLocalManagedSpliteratorAccess<"),
            "actual source provider must emit the real owned channel");
        assert!(emitted.contains("let __java_source_owner ="),
            "exact selected factory must consume the proved producer once");
        assert!(emitted.contains("into_owned_traversal_result()"),
            "factory must use the real lazy owned traversal");
        eprintln!("ACTUAL_OBJECT_FACTORY_PROVIDER_EMITTED (runtime not yet verified)");
    }
    #[test]
    fn known_source_write_solver_publishes_selected_concrete_managed_abi() {
        use crate::java_spliterator_plan::SpliteratorOperation as Op;
        let (program, mut facts, usage, mut reps, legacy) = setup(SOURCE);
        let cursor = legacy
            .native_contract_inventory()
            .source_spliterator_plans
            .iter()
            .find(|p| p.owner == "Cursor")
            .unwrap();
        let legacy_split = legacy
            .method_signature_by_java_key(
                &cursor.selected_operation(Op::Split).unwrap().declaration,
            )
            .unwrap()
            .return_shape()
            .unwrap();
        assert!(
            !matches!(legacy_split.view, ViewShape::SourceSpliteratorWrite(_)),
            "immutable compatibility solver cannot activate a provider ABI"
        );
        let solved = crate::signature::solve_signatures_and_provider_storage_with_body_context(
            &program,
            &mut reps,
            &usage,
            &mut facts,
            &program,
            &Program::default(),
            None,
        );
        let signature = solved.plan();
        let cursor = signature
            .native_contract_inventory()
            .source_spliterator_plans
            .iter()
            .find(|p| p.owner == "Cursor")
            .unwrap();
        assert!(cursor.current_storage.shared());
        let split = signature
            .method_signature_by_java_key(
                &cursor.selected_operation(Op::Split).unwrap().declaration,
            )
            .unwrap()
            .return_shape()
            .unwrap();
        assert!(
            matches!(split.view, ViewShape::SourceSpliteratorWrite(_)),
            "{split:?}"
        );
        assert!(matches!(split.dispatch, DispatchShape::Concrete));
        let rendered = crate::emit::emit_type(
            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                split, &facts, &reps,
            ),
        );
        assert!(
            rendered.contains("JavaLocalManagedSpliterator"),
            "{rendered}"
        );
        for op in [Op::Advance, Op::Bulk] {
            let action = signature
                .method_signature_by_java_key(&cursor.selected_operation(op).unwrap().declaration)
                .unwrap()
                .params()[0]
                .shape();
            assert!(
                action.optional_element_type().is_some(),
                "root Action null remains representable"
            );
            assert!(
                matches!(action.view, ViewShape::NativeConsumerWrite(_)),
                "{action:?}"
            );
            assert!(input_shape_structural(action, &facts, &reps).is_some());
        }
    }
    #[test]
    fn known_source_write_solver_cannot_retag_public_ordinary_action_field() {
        let source=SOURCE.replace("class Api {","class Api { Consumer<? super Item> ordinary; void drive(Cursor source){source.tryAdvance(ordinary);} ");
        let (program, mut facts, usage, mut reps, _) = setup(&source);
        let solved = crate::signature::solve_signatures_and_provider_storage_with_body_context(
            &program,
            &mut reps,
            &usage,
            &mut facts,
            &program,
            &Program::default(),
            None,
        );
        let field = solved.plan().field_shape("Api", "ordinary").unwrap();
        assert!(
            !matches!(field.view, ViewShape::NativeConsumerWrite(_)),
            "ordinary public field needs a real total call-site adapter, not declaration retagging"
        );
    }
}
