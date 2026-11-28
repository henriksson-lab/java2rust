//! Coordinates for an authenticated SOURCE producer's invocation result.
//! These are not fields in its nongeneric concrete implementor.
use super::*;
#[derive(Clone, Debug, Default)]
pub(super) struct Coordinates {
    sources: HashMap<SignatureDependencyNode, (String, usize)>,
    targets: HashMap<SignatureDependencyNode, String>,
    results: HashMap<(String, String), ResultTarget>,
    headers: HashMap<SignatureDependencyNode, crate::source_callback_erasure::SourceProducerResultHeader>,
}
#[derive(Clone, Debug)]
struct ResultTarget {
    ty: JavaType,
    method: MethodKey,
    selection: crate::source_callback_erasure::SelectedProducerResult,
    callback: TypeDecl,
    provider: Option<TypeDecl>,
}
impl Coordinates {
    pub(super) fn collect(program: &Program,
        slots: &[crate::source_generic_allocations::GenericAllocationSlot],
        facts: &FactSet, reps: &RepresentationPlan) -> Self {
        fn types<'a>(decls: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
            for ty in decls { out.push(ty); for member in &ty.members {
                if let Member::Type(inner) = member { types(std::slice::from_ref(inner), out); }
            } }
        }
        let mut all=Vec::new();types(&program.types,&mut all);
        let mut out=Self::default();
        for interface in &all {
            let Some(proof)=reps.source_producer_declaration(interface,program,facts) else { continue; };
            let ordinal=proof.result_ordinal();
            for class in all.iter().copied().filter(|ty|ty.kind==TypeKind::Class && ty.type_params.is_empty()
                && !ty.modifiers.contains(&Modifier::Abstract)) {
                if reps.current_source_owner_in_program(&class.name,facts,program)!=Some(class.name.as_str()) { continue; }
                // Parsed SOURCE capability headers were published independently
                // by resolution. A changed implements/extends edge must not
                // acquire this relation from current names alone.
                let current_implements=class.implements.iter().map(|edge|crate::parser::parse_hierarchy_type(edge)).collect::<Vec<_>>();
                let current_extends=class.extends.as_ref().map(|edge|crate::parser::parse_hierarchy_type(edge));
                let headers=facts.type_capability_overrides.iter().filter(|fact|
                    fact.provenance==crate::facts::FactProvenance::ParsedSource && fact.type_name==class.name).collect::<Vec<_>>();
                if headers.is_empty() || headers.iter().any(|fact|fact.implements!=current_implements||fact.extends!=current_extends)
                    {continue;}
                let Some(args)=crate::representation_lowering::interface_type_arguments_in_target(program,class,interface) else { continue; };
                let substitutions=interface.type_params.iter().cloned().zip(args).collect::<HashMap<_,_>>();
                let mut method=proof.method().clone();
                method.return_type=crate::resolve::substitute_method_type_variables(&method.return_type,&substitutions);
                for param in &mut method.params {
                    param.ty=crate::resolve::substitute_method_type_variables(&param.ty,&substitutions);
                }
                let Some((implementation_owner,implementation))=crate::representation_lowering::selected_interface_implementation_with_facts(class,&method,program,facts) else { continue; };
                // Selection returns the original declaration. An inherited
                // generic owner's U requires ancestor substitution, not a
                // same-spelled class lookup. Keep that case explicit.
                if !implementation_owner.type_params.is_empty() { continue; }
                let Some(selection)=crate::source_callback_erasure::SelectedProducerResult::capture(implementation_owner,implementation,program,facts,reps) else {continue;};
                let effective=EffectiveFacts::new(facts);
                let result=&implementation.return_type;
                if !implementation.type_params.is_empty() { continue; }
                let provider = if effective.has_parsed_source_definition(result) {
                    let JavaType::Named{name,args}=crate::types::without_nullable(result) else {continue;};
                    if !args.is_empty() {continue;}
                    let Some(owner)=reps.current_source_owner_in_program(name,facts,program) else {continue;};
                    let Some(decl)=crate::inherited_members::find_type_decl_for_owner_context(program,"",owner) else {continue;};
                    if decl.kind!=TypeKind::Class || !decl.type_params.is_empty()
                        || decl.modifiers.contains(&Modifier::Abstract)
                        || !decl.original_declaration.as_ref().is_some_and(|origin|origin.matches_type_declaration(decl)) {continue;}
                    Some(decl.clone())
                } else {
                    if !(matches!(crate::types::without_nullable(result),JavaType::Array(_))
                        || effective.native_erased_object_carrier(result))
                        || crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context(
                            class,program,program,facts,reps).is_none() {continue;}
                    None
                };
                out.results.insert((interface.name.clone(),class.name.clone()),ResultTarget {
                    ty:result.clone(),method:MethodKey::source_method(implementation_owner,implementation),
                    selection,
                    callback:class.clone(),provider,
                });
            }
            for slot in slots {
                let JavaType::Named{name,args}=crate::types::without_nullable(&slot.ty) else { continue; };
                if args.len()!=interface.type_params.len() || ordinal>=args.len()
                    || slot.scope.iter().any(|binder|binder==name)
                    || reps.current_source_owner_in_program(name,facts,program)!=Some(interface.name.as_str()) { continue; }
                out.sources.insert(slot.node.clone(),(interface.name.clone(),ordinal));
                if let Some(header)=crate::source_callback_erasure::SourceProducerResultHeader::capture(&slot.ty,&slot.scope,program,facts,reps) {
                    out.headers.insert(slot.node.clone(),header);
                }
            }
        }
        for slot in slots {
            let JavaType::Named{name,args}=crate::types::without_nullable(&slot.ty) else { continue; };
            if !args.is_empty() || slot.scope.iter().any(|binder|binder==name) { continue; }
            let Some(owner)=reps.current_source_owner_in_program(name,facts,program) else { continue; };
            if out.results.keys().any(|(_,class)|class==owner) { out.targets.insert(slot.node.clone(),owner.to_string()); }
        }
        out
    }
    pub(super) fn is_result_to_concrete(&self, source:&SignatureDependencyNode,
        target:&SignatureDependencyNode, path:&[usize]) -> bool {
        let Some((interface,ordinal))=self.sources.get(source) else { return false; };
        let Some(class)=self.targets.get(target) else { return false; };
        let Some(result)=self.results.get(&(interface.clone(),class.clone())) else { return false; };
        let Some((&head,suffix))=path.split_first() else { return false; };
        // Nested native/SOURCE/provider child proof is not supplied by a
        // structural JavaType path. Keep that case explicit until certified.
        head==*ordinal && suffix.is_empty()
            && ((result.provider.is_some() && self.headers.contains_key(source))
                || crate::source_generic_allocations::native_argument_allocation_target(&result.ty,suffix))
    }

    pub(super) fn seed_result_return_ownership(&self, state:&mut SignatureConstraintState) {
        for target in self.results.values().filter(|target|target.provider.is_some()) {
            if let Some(method)=state.methods.get_mut(&target.method) {
                push_unique_signature_constraints(&mut method.return_constraints,
                    &[SignatureConstraint::RequiredOwnership(OwnershipShape::Owned)]);
            }
        }
    }

    pub(super) fn publish(&self, state:&SignatureConstraintState,
        inventory:&mut crate::plan_contracts::NativeContractInventory,
        program:&Program, facts:&FactSet, reps:&RepresentationPlan,
    ) {
        use crate::plan_contracts::{NativeSlotKey,NativeRequirement,SourceProtocolProviderPlacement,SourceProducerResultDomain};
        for (node,header) in &self.headers {
            inventory.source_producer_result_headers.push((node.clone(),header.clone()));
            let Some((interface,ordinal))=self.sources.get(node) else {continue;};
            for requirement in collection_storage_node_constraints(state,node).unwrap_or_default() {
                let SignatureConstraint::RequiredNestedNativeAllocation{path,placement}=requirement else {continue;};
                if path!=&vec![*ordinal] {continue;}
                // Keep unsupported Sync/mutable-header requests visible on the
                // real interface coordinate; they are never silently dropped.
                for ((owner,_class),result) in &self.results {
                    let Some(provider)=&result.provider else {continue;};
                    if owner!=interface {continue;}
                    let result_slot=NativeSlotKey{node:SignatureDependencyNode::MethodReturn{method:result.method.clone()},path:vec![]};
                    // Universal selected dispatch-target obligations, NOT an
                    // assertion that this interface slot captures another
                    // concrete local with the same nominal type.
                        let domain=crate::storage_strategy::StoragePlacement::new(placement.shared(),false,placement.sync());
                        let evidence=SourceProducerResultDomain {
                            result_header:NativeSlotKey{node:node.clone(),path:path.clone()},
                            result:result_slot.clone(),
                            callback_owner:result.callback.clone(),provider:provider.clone(),
                            result_java_type:result.ty.clone(),placement:domain,
                            selection:result.selection.clone(),
                            callback_header:crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context(
                                &result.callback,program,program,facts,reps),
                            provider_header:crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context(
                                provider,program,program,facts,reps),
                        };
                        if !inventory.source_producer_result_domains.contains(&evidence) {inventory.source_producer_result_domains.push(evidence);}
                        for (slot,decl) in [(result_slot.clone(),provider)] {
                            let physical=crate::storage_strategy::effective_storage_placement(facts.storage_placement_for(&decl.name),reps.storage_placement_for(&decl.name));
                            let provider_row=SourceProtocolProviderPlacement{slot:slot.clone(),type_name:decl.name.clone(),physical};
                            if !inventory.source_protocol_providers.contains(&provider_row) {inventory.source_protocol_providers.push(provider_row);}
                            let required=NativeRequirement{slot,placement:domain};
                            if !inventory.requirements.contains(&required) {inventory.requirements.push(required);}
                            let instance=(decl.name.clone(),JavaType::Named{name:decl.name.clone(),args:vec![]});
                            if !inventory.source_storage_instances.contains(&instance){inventory.source_storage_instances.push(instance);}
                        }
                }
            }
        }
    }
}
