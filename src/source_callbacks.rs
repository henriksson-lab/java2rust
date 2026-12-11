use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};

use crate::facts::FactSet;
use crate::java_ir::{
    Block, Expr, JavaType, Member, MethodDecl, Modifier, Program, Stmt, TypeDecl, TypeKind,
};
use crate::java_signature::{resolved_source_method_decl, source_method_rust_name};
use crate::signature::MethodKey;

/// The sole abstract method declared here, excluding concrete/default helpers.
/// This is deliberately a declaration query: inherited source/native contracts
/// are materialized on normalized surfaces before naming and analysis. Raw
/// parsed declarations still require that shared normalization first.
pub(crate) fn declared_single_abstract_method(ty: &TypeDecl) -> Option<&MethodDecl> {
    if ty.kind != TypeKind::Interface {
        return None;
    }
    let mut methods = ty.members.iter().filter_map(|member| match member {
        Member::Method(method)
            if method.body.is_none()
                && !method.modifiers.contains(&Modifier::Static)
                && !method.modifiers.contains(&Modifier::Private) =>
        {
            Some(method)
        }
        _ => None,
    });
    let method = methods.next()?;
    methods.next().is_none().then_some(method)
}

/// Exact settled ABI emitted by the typed source callback adapter. This is a
/// header-copy recipe, not a certificate for erased Object origins or casts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceCallbackHeaderRecipe {
    /// Present only for the independently authenticated result-only SOURCE tier.
    pub producer_originals: Option<(crate::original_java_authority::OriginalDeclarationId,
        crate::original_java_authority::OriginalDeclarationId)>,
    pub owner: JavaType,
    pub method: MethodKey,
    pub signature: crate::signature::MethodSignaturePlan,
    pub declared_inputs: Vec<JavaType>,
    pub declared_result: JavaType,
    pub declared_throws: Vec<JavaType>,
    pub inputs: Vec<crate::slot_shape::RustSlotShape>,
    pub result: crate::slot_shape::RustSlotShape,
    pub owned_shape: crate::slot_shape::RustSlotShape,
    pub owned_rust_type: String,
    pub sync: bool,
}

/// Post-signature proof for the exact original result-only SOURCE declaration.
/// Roles alone cannot grant a header copy. This settled recipe additionally
/// retains the final full slots and actual emitted owning trait header.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceProducerHeaderRecipe {
    pub declaration: crate::source_callback_erasure::SourceProducerDeclaration,
    pub header: SourceCallbackHeaderRecipe,
}

pub(crate) fn source_producer_header_recipe(
    interface: &TypeDecl, program: &Program, facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
) -> Option<SourceProducerHeaderRecipe> {
    use crate::slot_shape::{BorrowTarget, DispatchShape, OwnershipShape};
    let declaration = representations.source_producer_declaration(interface, program, facts)?.clone();
    if facts.object_safe_trait_fact_for_name(&interface.name) != Some(true) { return None; }
    let method = declared_single_abstract_method(interface)?;
    if !declaration.matches_method(method) { return None; }
    let signature = signatures.method_signature(interface, method)?.clone();
    let result = signature.return_shape()?.clone();
    if result.ownership != OwnershipShape::Owned
        || !crate::erased_reference_storage::canonical_header_slot(&result, facts)
        || result.nominal_java_type() != &method.return_type { return None; }
    let inputs = crate::representation_lowering::trait_method_param_shape_plan(interface, method, program, signatures);
    if inputs.len() != method.params.len() { return None; }
    let mut all = Vec::new(); collect_types(&program.types, &mut all);
    for source in all.into_iter().filter(|source| source.kind != TypeKind::Interface
        && !source.modifiers.contains(&Modifier::Abstract)) {
        if !crate::representation_lowering::implemented_interfaces_for_type(program, source)
            .iter().any(|owner| owner == &interface.name) { continue; }
        if representations.current_source_owner_in_program(&source.name, facts, program)? != source.name
            || crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context(
                source, program, program, facts, representations)
                .or_else(|| crate::representation_lowering::source_canonical_header_from_published_body_receipt(
                    source, program, facts, representations, signatures)).is_none() { return None; }
    }
    let owner = JavaType::Named { name: interface.name.clone(), args: interface.type_params.iter()
        .map(|name| JavaType::Named { name: name.clone(), args: vec![] }).collect() };
    let mut owned_shape = crate::shape_projection::storage_shape_for_java_type(representations, owner.clone());
    owned_shape.ownership = OwnershipShape::Owned; owned_shape.borrow_target = BorrowTarget::Carrier;
    if !matches!(owned_shape.dispatch, DispatchShape::BoxedDynTrait { .. }) { return None; }
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&owned_shape, facts, representations);
    if !matches!(&rendered, crate::rust_ir::RustType::Generic { base, args }
        if base == "Box" && matches!(args.as_slice(), [crate::rust_ir::RustType::DynTrait(_)])) { return None; }
    let header = SourceCallbackHeaderRecipe {
        producer_originals: Some((declaration.original_owner().clone(), declaration.original_sam().clone())),
        owner, method: MethodKey::source_method(interface, method), signature,
        declared_inputs: method.params.iter().map(|param| param.ty.clone()).collect(),
        declared_result: method.return_type.clone(), declared_throws: method.throws.clone(), inputs, result,
        owned_shape, owned_rust_type: crate::emit::emit_type(&rendered),
        sync: crate::representation_lowering::source_interface_requires_send(program, interface, representations, facts),
    };
    Some(SourceProducerHeaderRecipe { declaration, header })
}

/// Separate from copying a header: this protocol retains the original object
/// with its attributed Object operations. A metadata-limited interface keeps
/// its old copy-only ABI rather than acquiring an unproved erasure method.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceProducerOriginalReferenceRecipe {
    pub producer: SourceProducerHeaderRecipe,
    pub method_name: String,
}

pub(crate) fn source_producer_original_reference_enabled(facts: &FactSet) -> bool {
    facts.original_object_equals_context.is_some() && facts.original_object_hash_context.is_some()
}

pub(crate) fn source_producer_original_reference_recipe(
    interface: &TypeDecl, program: &Program, facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
) -> Option<SourceProducerOriginalReferenceRecipe> {
    if !source_producer_original_reference_enabled(facts) { return None; }
    let producer = source_producer_header_recipe(interface, program, facts, representations, signatures)?;
    let mut used = interface.members.iter().filter_map(|member| match member {
        Member::Method(method) => Some(crate::java_signature::source_method_rust_name(method)),
        _ => None,
    }).collect::<HashSet<_>>();
    for inherited in crate::inherited_members::inherited_instance_method_refs_for_type(interface, program) {
        used.insert(inherited.rust_name().to_string());
    }
    let base = "__java_original_reference";
    let mut method_name = base.to_string();
    let mut suffix = 2;
    while used.contains(&method_name) { method_name = format!("{base}_{suffix}"); suffix += 1; }
    Some(SourceProducerOriginalReferenceRecipe { producer, method_name })
}

pub(crate) fn source_producer_original_reference_recipe_for_slot(
    target: &crate::slot_shape::RustSlotShape, program: &Program, facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
) -> Option<SourceProducerOriginalReferenceRecipe> {
    let header = source_producer_header_recipe_for_slot(target, program, facts, representations, signatures)?;
    let mut recipe = source_producer_original_reference_recipe(
        header.declaration.declaration(), program, facts, representations, signatures)?;
    recipe.producer = header;
    Some(recipe)
}

/// Instantiate a settled producer header without equating its erased logical
/// result/effect arguments. Full actual nominal/nested metadata is retained;
/// only genuine physical root axes and rendered header must coincide.
pub(crate) fn source_producer_header_recipe_for_slot(
    target: &crate::slot_shape::RustSlotShape, program: &Program, facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
) -> Option<SourceProducerHeaderRecipe> {
    use crate::slot_shape::{BorrowTarget, OwnershipShape};
    let nominal = crate::types::without_nullable(target.nominal_java_type());
    let JavaType::Named { name, args } = nominal else { return None; };
    let owner = representations.current_source_owner_in_program(name, facts, program)?;
    fn find<'a>(types: &'a [TypeDecl], owner: &str, out: &mut Vec<&'a TypeDecl>) {
        for ty in types { if ty.name == owner { out.push(ty); }
            for member in &ty.members { if let Member::Type(child) = member { find(std::slice::from_ref(child), owner, out); } }
        }
    }
    let mut found = Vec::new(); find(&program.types, owner, &mut found);
    if found.len() != 1 { return None; }
    let interface = found[0];
    if !args.is_empty() && args.len() != interface.type_params.len() { return None; }
    let mut recipe = source_producer_header_recipe(interface, program, facts, representations, signatures)?;
    let template = &recipe.header.owned_shape;
    let mut actual = target.clone();
    let JavaType::Named { name: actual_owner, args: actual_args } = crate::types::without_nullable(&actual.java_ty) else { return None; };
    if representations.current_source_owner_in_program(actual_owner, facts, program)? != owner
        || !actual_args.is_empty() && actual_args.len() != interface.type_params.len() { return None; }
    actual.java_ty = crate::types::without_nullable(&actual.java_ty).clone();
    actual.nominal_java_ty = Some(nominal.clone());
    actual.ownership = OwnershipShape::Owned; actual.borrow_target = BorrowTarget::Carrier;
    if actual.dispatch != template.dispatch || actual.view != template.view
        || actual.native_allocation != template.native_allocation
        || actual.erased_reference_storage.root_only() != template.erased_reference_storage.root_only()
        || crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(&actual, facts, representations)) != recipe.header.owned_rust_type { return None; }
    recipe.header.owner = nominal.clone(); recipe.header.owned_shape = actual;
    Some(recipe)
}

/// Bounded nongeneric tier of the SAME adapter selected by callback lowering.
/// Invocation Result wrapping remains the independent exception planner's
/// responsibility: both Fn return ABIs own the same Rc/Arc identity header.
/// The final method signature is retained so a later signature edit invalidates
/// copying even when Facts and Representations have not changed.
pub(crate) fn typed_callback_header_recipe(
    interface: &TypeDecl, program: &Program, facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
) -> Option<SourceCallbackHeaderRecipe> {
    use crate::slot_shape::{BorrowTarget, DispatchShape, OwnershipShape};
    if !interface.type_params.is_empty() {
        return source_producer_header_recipe(interface, program, facts, representations, signatures).map(|recipe| recipe.header);
    }
    if facts.object_safe_trait_fact_for_name(&interface.name) != Some(true) { return None; }
    let method = declared_single_abstract_method(interface)?;
    if !method.type_params.is_empty() { return None; }
    let signature = signatures.method_signature(interface, method)?.clone();
    let owner = JavaType::Named { name: interface.name.clone(), args: vec![] };
    if representations.uses_erased_producer_result(&owner) { return None; }
    let mut owned_shape = crate::shape_projection::storage_shape_for_java_type(representations, owner.clone());
    owned_shape.ownership = OwnershipShape::Owned;
    owned_shape.borrow_target = BorrowTarget::Carrier;
    if !matches!(owned_shape.dispatch, DispatchShape::BoxedDynTrait { .. }) { return None; }
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &owned_shape, facts, representations,
    );
    if !matches!(&rendered, crate::rust_ir::RustType::Generic { base, args }
        if base == "Box" && matches!(args.as_slice(), [crate::rust_ir::RustType::DynTrait(_)])) { return None; }
    let inputs = crate::representation_lowering::trait_method_param_shape_plan(interface, method, program, signatures);
    if inputs.len() != method.params.len() { return None; }
    let mut result = match crate::representation_lowering::specialized_interface_method_return_shape(
        interface, method, &method.return_type, program, signatures, representations,
    ) {
        Some(result)=>result,
        None if method.return_type==JavaType::Void=>crate::slot_shape::RustSlotShape::for_storage(JavaType::Void),
        None=>return None,
    };
    result.retain_nominal_java_type(&method.return_type);
    Some(SourceCallbackHeaderRecipe {
        producer_originals: None,
        owner, method: MethodKey::source_method(interface, method), signature,
        declared_inputs: method.params.iter().map(|param|param.ty.clone()).collect(),
        declared_result: method.return_type.clone(), declared_throws: method.throws.clone(),
        inputs, result,
        owned_shape, owned_rust_type: crate::emit::emit_type(&rendered),
        sync: crate::representation_lowering::source_interface_requires_send(program, interface, representations, facts),
    })
}

/// Declaration-scoped callback representation, including source forwarding.
/// Escape evidence propagates backwards over forwarding edges once; no method
/// body is repeatedly rescanned to reach a global fixed point.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SourceCallbackPlan {
    inline: HashSet<(MethodKey, usize)>,
    invoked: HashSet<(MethodKey, usize)>,
    retained: HashSet<(MethodKey, usize)>,
    /// Virtual slots keep a native functional value ABI even if one known
    /// implementation only invokes the argument. This is not retention evidence.
    value_carrier: HashSet<(MethodKey, usize)>,
    resolved_owners: HashMap<MethodKey, Option<MethodKey>>,
}

impl SourceCallbackPlan {
    pub(crate) fn build(program: &Program, facts: &FactSet) -> Self {
        Self::build_with_native_protocols(program, facts, &[])
    }

    pub(crate) fn build_with_native_protocols(
        program: &Program,
        facts: &FactSet,
        protocols: &[crate::java_spliterator_plan::SourceSpliteratorProtocolPlan],
    ) -> Self {
        use crate::java_spliterator_plan::SpliteratorOperation;
        let native_value_methods = protocols.iter().flat_map(|plan| {
            [SpliteratorOperation::Advance, SpliteratorOperation::Bulk]
                .into_iter()
                .filter_map(|operation| plan.selected_operation(operation))
                .map(|operation| operation.declaration.clone())
        }).collect::<HashSet<_>>();
        let mut types = Vec::new();
        collect_types(&program.types, &mut types);
        let mut slots = Vec::new();
        let mut indices = HashMap::new();
        let mut resolved_owners: HashMap<MethodKey, Option<MethodKey>> = HashMap::new();
        for &owner in &types {
            for member in &owner.members {
                let Member::Method(method) = member else {
                    continue;
                };
                for (index, param) in method.params.iter().enumerate() {
                    if !is_functional_slot(&param.ty, facts) {
                        continue;
                    }
                    let key = (MethodKey::source_method(owner, method), index);
                    indices.insert(key, slots.len());
                    slots.push((owner, method, index));
                }
            }
        }
        if slots.is_empty() {
            return Self::default();
        }
        let callback_methods = slots
            .iter()
            .map(|(owner, method, _)| MethodKey::source_method(owner, method))
            .collect::<HashSet<_>>();
        let rust_names = slots
            .iter()
            .map(|(_, method, _)| source_method_rust_name(method))
            .collect::<HashSet<_>>();
        for &owner in &types {
            for member in &owner.members {
                let Member::Method(method) = member else {
                    continue;
                };
                let Some(body) = &method.body else {
                    continue;
                };
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    let Expr::Call {
                        resolved: Some(call),
                        ..
                    } = expr
                    else {
                        return;
                    };
                    if !rust_names.contains(&call.rust_name) {
                        return;
                    }
                    if let Some((target_owner, target_method)) =
                        resolved_source_method_decl(program, &owner.name, call)
                    {
                        let target = MethodKey::source_method(target_owner, target_method);
                        if !callback_methods.contains(&target) {
                            return;
                        }
                        resolved_owners
                            .entry(MethodKey::resolved_call(call))
                            .and_modify(|prior| {
                                if prior.as_ref() != Some(&target) {
                                    *prior = None;
                                }
                            })
                            .or_insert(Some(target));
                    }
                });
            }
        }
        // Inherited shells and lexical body replay share the declaring slot's
        // callback ABI. Reuse the hierarchy resolver, including its override
        // and overload selection, instead of guessing an owner alias.
        for owner in types {
            if owner.extends.is_none() && owner.implements.is_empty() {
                continue;
            }
            for inherited in
                crate::inherited_members::inherited_instance_method_refs_for_type(owner, program)
            {
                let canonical =
                    MethodKey::source_method(inherited.declaring_ty(), inherited.method());
                if !callback_methods.contains(&canonical) {
                    continue;
                }
                let alias = MethodKey::rust_identity(&owner.name, inherited.rust_name());
                if !callback_methods.contains(&alias) {
                    resolved_owners.entry(alias).or_insert(Some(canonical));
                }
            }
        }
        let mut inline = Vec::with_capacity(slots.len());
        let mut invoked = Vec::with_capacity(slots.len());
        let mut retained = Vec::with_capacity(slots.len());
        let virtual_methods = crate::exception_plan::override_groups_for_program(program)
            .into_iter()
            .flatten()
            .filter_map(|key| {
                key.method_identity_parts()
                    .map(|(owner, name)| MethodKey::rust_identity(owner, name))
            })
            .collect::<HashSet<_>>();
        let mut value_carrier = slots
            .iter()
            .map(|(owner, method, index)| {
                method.body.is_none()
                    || (owner.kind == crate::java_ir::TypeKind::Interface
                        && !method.modifiers.contains(&crate::java_ir::Modifier::Static))
                    || virtual_methods.contains(&MethodKey::source_method(owner, method))
                    // A selected native protocol slot has a concrete callback ABI,
                    // even when this body only invokes it. This is not retention.
                    || (*index == 0 && native_value_methods.contains(
                        &crate::java_signature::JavaCallableKey::source_method_for_type(owner, method),
                    ))
                    || (default_native_iterable_element(&method.params[*index].ty, facts).is_some()
                        && !owner.type_params.iter().chain(&method.type_params).any(|param| {
                            param == "Iterable"
                                && matches!(&method.params[*index].ty, JavaType::Named { name, .. } if name == "Iterable")
                        }))
                    || method_passes_ordering_comparator_value(owner, method, *index, facts)
            })
            .collect::<Vec<_>>();
        let mut predecessors = vec![Vec::new(); slots.len()];
        for (source_index, (owner, method, index)) in slots.iter().enumerate() {
            let targets = RefCell::new(HashSet::new());
            let forwarding = |expr: &Expr, argument: usize| {
                let Expr::Call {
                    resolved: Some(call),
                    ..
                } = expr
                else {
                    return false;
                };
                let Some((target_owner, target_method)) =
                    resolved_source_method_decl(program, &owner.name, call)
                else {
                    return false;
                };
                let key = (
                    MethodKey::source_method(target_owner, target_method),
                    argument,
                );
                let Some(target_index) = indices.get(&key) else {
                    return false;
                };
                targets.borrow_mut().insert(*target_index);
                true
            };
            let (safe, direct_invocation) =
                callback_parameter_use(method, &method.params[*index].name, Some(&forwarding))
                    .unwrap_or((false, false));
            inline.push(safe);
            invoked.push(direct_invocation);
            retained.push(method_stores_priority_queue_comparator_callback(
                method,
                &method.params[*index].name,
            ));
            for target in targets.into_inner() {
                predecessors[target].push(source_index);
            }
        }
        propagate_callback_evidence(&mut inline, &predecessors, false);
        propagate_callback_evidence(&mut invoked, &predecessors, true);
        propagate_callback_evidence(&mut retained, &predecessors, true);
        propagate_callback_evidence(&mut value_carrier, &predecessors, true);
        let mut plan = Self {
            resolved_owners,
            ..Self::default()
        };
        for (((((owner, method, index), safe), may_invoke), is_retained), value_abi) in slots
            .into_iter()
            .zip(inline)
            .zip(invoked)
            .zip(retained)
            .zip(value_carrier)
        {
            let key = (MethodKey::source_method(owner, method), index);
            // A concrete method that cannot use the inline FnMut ABI emits
            // the native functional value, just like a virtual contract.
            // Record that ABI explicitly so callers do not fall back to a
            // bare lambda merely because the method is non-virtual.
            let value_abi = value_abi || !safe;
            if safe && !value_abi {
                plan.inline.insert(key.clone());
            }
            if value_abi {
                plan.value_carrier.insert(key.clone());
            }
            if may_invoke {
                plan.invoked.insert(key.clone());
            }
            if is_retained {
                plan.retained.insert(key);
            }
        }
        plan
    }

    pub(crate) fn is_inline(&self, owner: &TypeDecl, method: &MethodDecl, index: usize) -> bool {
        self.inline_at(MethodKey::source_method(owner, method), index)
    }

    /// Only a proven non-escaping source contract can rule out execution.
    /// Unknown/retained callbacks keep conservative effect handling.
    pub(crate) fn invocation_for_call(
        &self,
        call: &crate::java_ir::ResolvedCall,
        index: usize,
    ) -> Option<bool> {
        let key = self.canonical_key(MethodKey::resolved_call(call))?;
        if self.retained.contains(&(key.clone(), index)) {
            return None;
        }
        self.inline
            .contains(&(key.clone(), index))
            .then(|| self.invoked.contains(&(key, index)))
    }

    fn canonical_key(&self, key: MethodKey) -> Option<MethodKey> {
        match self.resolved_owners.get(&key) {
            Some(canonical) => canonical.clone(),
            None => Some(key),
        }
    }

    pub(crate) fn callable_key_for_method(
        &self,
        owner: &str,
        rust_name: &str,
        index: usize,
    ) -> Option<crate::usage::CallableKey> {
        self.callable_key_at(MethodKey::rust_identity(owner, rust_name), index)
    }

    pub(crate) fn callable_key_for_call(
        &self,
        call: &crate::java_ir::ResolvedCall,
        index: usize,
    ) -> Option<crate::usage::CallableKey> {
        self.callable_key_at(MethodKey::resolved_call(call), index)
    }

    fn callable_key_at(&self, key: MethodKey, index: usize) -> Option<crate::usage::CallableKey> {
        let key = self.canonical_key(key)?;
        (self.inline.contains(&(key.clone(), index))
            || self.value_carrier.contains(&(key.clone(), index)))
        .then(|| crate::usage::CallableKey::CallbackParameter {
            owner: Box::new(key.callable_key()),
            index,
        })
    }

    pub(crate) fn uses_value_carrier(&self, key: &crate::usage::CallableKey) -> bool {
        let crate::usage::CallableKey::CallbackParameter { owner, index } = key else {
            return false;
        };
        owner
            .method_identity_parts()
            .and_then(|(owner, name)| self.canonical_key(MethodKey::rust_identity(owner, name)))
            .is_some_and(|method| self.value_carrier.contains(&(method, *index)))
    }

    pub(crate) fn retains_for_method(&self, owner: &str, rust_name: &str, index: usize) -> bool {
        self.canonical_key(MethodKey::rust_identity(owner, rust_name))
            .is_some_and(|key| self.retained.contains(&(key, index)))
    }

    pub(crate) fn retains_callback(&self, key: &crate::usage::CallableKey) -> bool {
        let crate::usage::CallableKey::CallbackParameter { owner, index } = key else {
            return false;
        };
        owner
            .method_identity_parts()
            .is_some_and(|(owner, method)| {
                self.retained
                    .contains(&(MethodKey::rust_identity(owner, method), *index))
            })
    }

    fn inline_at(&self, key: MethodKey, index: usize) -> bool {
        self.canonical_key(key)
            .is_some_and(|key| self.inline.contains(&(key, index)))
    }
}

/// Both escape and execution evidence flow backwards through the same source
/// forwarding graph. Each fact changes once; recursive SCCs need no rescans.
fn propagate_callback_evidence(values: &mut [bool], predecessors: &[Vec<usize>], evidence: bool) {
    let mut work = values
        .iter()
        .enumerate()
        .filter_map(|(index, value)| (*value == evidence).then_some(index))
        .collect::<VecDeque<_>>();
    while let Some(target) = work.pop_front() {
        for &source in &predecessors[target] {
            if values[source] != evidence {
                values[source] = evidence;
                work.push_back(source);
            }
        }
    }
}

fn method_passes_ordering_comparator_value(
    owner: &TypeDecl,
    method: &MethodDecl,
    index: usize,
    facts: &FactSet,
) -> bool {
    let Some(body) = &method.body else {
        return false;
    };
    let Some(parameter) = method.params.get(index) else {
        return false;
    };
    let mut types = crate::types::TypeEnv::new();
    for member in &owner.members {
        if let Member::Field(field) = member {
            types.insert_field(&field.name, field.ty.clone());
        }
    }
    for param in &method.params {
        types.insert_param(&param.name, param.ty.clone());
    }
    let mut required = false;
    crate::semantic_analysis::walk_block_exprs_with_types(body, &types, &mut |expr, types| {
        // Null is an ordering policy, not a callback invocation failure.
        // Keep its value identity through the existing forwarding graph.
        if let Some((_, _, Expr::Var(name, _))) =
            crate::call_plan::native_ordering_consumer(expr, facts, types)
        {
            required |= name == &parameter.name;
        }
    });
    required
}

fn collect_types<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
    for owner in types {
        out.push(owner);
        for member in &owner.members {
            if let Member::Type(nested) = member {
                collect_types(std::slice::from_ref(nested), out);
            }
        }
    }
}

pub(crate) fn default_native_iterable_element(ty: &JavaType, facts: &FactSet) -> Option<JavaType> {
    const OWNER: &str = "java.lang.Iterable";
    let JavaType::Named { name, .. } = crate::types::without_nullable(ty) else {
        return None;
    };
    if !matches!(name.as_str(), "Iterable" | OWNER)
        || !crate::native_operation_backend::default_owner(OWNER, facts)
        || !crate::native_operation_backend::default_member(OWNER, "iterator", 0, &[], facts)
    {
        return None;
    }
    crate::effective_facts::EffectiveFacts::new(facts).native_iterable_element_type(ty)
}

fn is_functional_slot(ty: &JavaType, facts: &FactSet) -> bool {
    let JavaType::Named { name, args } = ty else {
        return false;
    };
    if crate::call_plan::java_type_owner_is_parsed_source(
        name,
        &crate::types::TypeEnv::new(),
        facts,
    ) {
        return false;
    }
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    let Some(shape) = crate::stdlib::functional_interface_shape(&canonical) else {
        return false;
    };
    shape
        .inputs()
        .iter()
        .copied()
        .chain(shape.returns())
        .all(|source| {
            source
                .type_argument_index()
                .is_none_or(|index| args.get(index).is_some())
        })
}

#[cfg(test)]
pub(crate) fn method_param_is_nonescaping_functional_callback(
    method: &MethodDecl,
    param_name: &str,
) -> bool {
    method_param_is_nonescaping_functional_callback_with_forwarding(method, param_name, None)
}

/// A source-call contract may prove that a bare callback argument is forwarded
/// without escaping. Unknown calls, captures, returns and stores still use the
/// same conservative escape rules as direct callback parameters.
#[cfg(test)]
pub(crate) fn method_param_is_nonescaping_functional_callback_with_forwarding(
    method: &MethodDecl,
    param_name: &str,
    forwarding: Option<&dyn Fn(&Expr, usize) -> bool>,
) -> bool {
    callback_parameter_use(method, param_name, forwarding).is_some_and(|(safe, _)| safe)
}

fn callback_parameter_use(
    method: &MethodDecl,
    param_name: &str,
    forwarding: Option<&dyn Fn(&Expr, usize) -> bool>,
) -> Option<(bool, bool)> {
    let Some(callback_method) = method.params.iter().find_map(|param| {
        (param.name == param_name && is_functional_slot(&param.ty, &FactSet::default()))
            .then(|| functional_interface_method_name(&param.ty))
            .flatten()
    }) else {
        return None;
    };
    let Some(body) = &method.body else {
        return None;
    };
    let mut saw_callback_call = false;
    let mut escaped = false;
    scan_block_for_callback_param(
        body,
        param_name,
        callback_method,
        &mut saw_callback_call,
        &mut escaped,
        forwarding,
    );
    // An unused callback also stays within the call's lifetime. Requiring an
    // invocation conflated representation with execution and left these slots
    // as opaque facade objects instead of accepting ordinary Java lambdas.
    Some((!escaped, saw_callback_call))
}

/// The single abstract method a functional-interface parameter is called through.
fn functional_interface_method_name(java_ty: &JavaType) -> Option<&'static str> {
    let JavaType::Named { name, .. } = java_ty else {
        return None;
    };
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    let simple = canonical.rsplit('.').next().unwrap_or(name.as_str());
    crate::stdlib::functional_interface_shape(simple).map(|shape| shape.method())
}

fn scan_block_for_callback_param(
    block: &crate::java_ir::Block,
    param_name: &str,
    callback_method: &str,
    saw_callback_call: &mut bool,
    escaped: &mut bool,
    forwarding: Option<&dyn Fn(&Expr, usize) -> bool>,
) {
    for stmt in &block.statements {
        scan_stmt_for_callback_param(
            stmt,
            param_name,
            callback_method,
            saw_callback_call,
            escaped,
            forwarding,
        );
    }
}

fn scan_stmt_for_callback_param(
    stmt: &crate::java_ir::Stmt,
    param_name: &str,
    callback_method: &str,
    saw_callback_call: &mut bool,
    escaped: &mut bool,
    forwarding: Option<&dyn Fn(&Expr, usize) -> bool>,
) {
    match stmt {
        crate::java_ir::Stmt::VarDecl { initializer, .. } => {
            if let Some(expr) = initializer {
                scan_expr_for_callback_param(
                    expr,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        crate::java_ir::Stmt::Assign { target, value } => {
            scan_expr_for_callback_param(
                target,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            scan_expr_for_callback_param(
                value,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        crate::java_ir::Stmt::Expr(expr)
        | crate::java_ir::Stmt::Return(Some(expr))
        | crate::java_ir::Stmt::Throw(expr) => {
            scan_expr_for_callback_param(
                expr,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        crate::java_ir::Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            scan_expr_for_callback_param(
                condition,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            scan_block_for_callback_param(
                then_block,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            if let Some(block) = else_block {
                scan_block_for_callback_param(
                    block,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        crate::java_ir::Stmt::While {
            condition, body, ..
        }
        | crate::java_ir::Stmt::DoWhile {
            condition, body, ..
        } => {
            scan_expr_for_callback_param(
                condition,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            scan_block_for_callback_param(
                body,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        crate::java_ir::Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                scan_stmt_for_callback_param(
                    stmt,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            if let Some(expr) = condition {
                scan_expr_for_callback_param(
                    expr,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            for expr in update {
                scan_expr_for_callback_param(
                    expr,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            scan_block_for_callback_param(
                body,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        crate::java_ir::Stmt::EnhancedFor { iterable, body, .. } => {
            scan_expr_for_callback_param(
                iterable,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            scan_block_for_callback_param(
                body,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        crate::java_ir::Stmt::Switch { selector, cases } => {
            scan_expr_for_callback_param(
                selector,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            for case in cases {
                for label in &case.labels {
                    if let crate::java_ir::SwitchLabel::Expr(expr) = label {
                        scan_expr_for_callback_param(
                            expr,
                            param_name,
                            callback_method,
                            saw_callback_call,
                            escaped,
                            forwarding,
                        );
                    }
                }
                for stmt in &case.statements {
                    scan_stmt_for_callback_param(
                        stmt,
                        param_name,
                        callback_method,
                        saw_callback_call,
                        escaped,
                        forwarding,
                    );
                }
            }
        }
        crate::java_ir::Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for stmt in resources {
                scan_stmt_for_callback_param(
                    stmt,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            scan_block_for_callback_param(
                body,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            for catch in catches {
                scan_block_for_callback_param(
                    &catch.body,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            if let Some(block) = finally_block {
                scan_block_for_callback_param(
                    block,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        crate::java_ir::Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                scan_expr_for_callback_param(
                    arg,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        crate::java_ir::Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            scan_block_for_callback_param(
                block,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        crate::java_ir::Stmt::Return(None)
        | crate::java_ir::Stmt::LocalType(_)
        | crate::java_ir::Stmt::Break(_)
        | crate::java_ir::Stmt::Continue(_)
        | crate::java_ir::Stmt::Unsupported(_) => {}
    }
}

fn method_reference_target_is_callback_param(target: &str, param_name: &str) -> bool {
    // The parser leaves a single ambiguous expression/type name as a target.
    // Use the normal bound-receiver classifier with the known formal binding;
    // this also shares source-to-Rust identifier normalization with lowering.
    let mut env = crate::expr_shape::ShapeEnv::new();
    env.insert_local(param_name, JavaType::Unknown(param_name.into()));
    matches!(
        crate::method_reference_plan::bound_method_reference_receiver(target, &env),
        Some(crate::method_reference_plan::BoundMethodReferenceReceiver::Local(name))
            if name == param_name
    )
}

fn scan_expr_for_callback_param(
    expr: &Expr,
    param_name: &str,
    callback_method: &str,
    saw_callback_call: &mut bool,
    escaped: &mut bool,
    forwarding: Option<&dyn Fn(&Expr, usize) -> bool>,
) {
    match expr {
        Expr::Var(name, _) if name == param_name => *escaped = true,
        Expr::MethodReference {
            target,
            method,
            receiver: None,
         ..} if method != "new" && method_reference_target_is_callback_param(target, param_name) => {
            *escaped = true;
        }
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if matches!(receiver.as_ref(), Expr::Var(receiver_name, _) if receiver_name == param_name)
            // The interface's own single abstract method, from
            // `functional_interface_shape` -- not a list of names kept beside
            // it. The list held six and stopped at `Comparator::compare`, so a
            // comparator parameter was never recognised as a callback and stayed
            // an opaque struct that `.compare(..)` could not be called on.
            && name.as_str() == callback_method =>
        {
            *saw_callback_call = true;
            for arg in args {
                scan_expr_for_callback_param(
                    arg,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        Expr::Call {
            receiver,
            name,
            args,
            ..
        } if native_collections_sort_consumes_callback_param(
            receiver.as_deref(),
            name,
            args,
            param_name,
        ) =>
        {
            *saw_callback_call = true;
            if let Some(receiver) = receiver {
                scan_expr_for_callback_param(
                    receiver,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            if let Some(target) = args.first() {
                scan_expr_for_callback_param(
                    target,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::ArrayAccess(receiver, _)
        | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => {
            scan_expr_for_callback_param(
                receiver,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        Expr::Binary { left, right, .. } => {
            scan_expr_for_callback_param(
                left,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            scan_expr_for_callback_param(
                right,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            scan_expr_for_callback_param(
                condition,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            scan_expr_for_callback_param(
                then_expr,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            scan_expr_for_callback_param(
                else_expr,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
        }
        Expr::Switch { selector, cases } => {
            scan_expr_for_callback_param(
                selector,
                param_name,
                callback_method,
                saw_callback_call,
                escaped,
                forwarding,
            );
            for case in cases {
                for label in &case.labels {
                    if let crate::java_ir::SwitchLabel::Expr(expr) = label {
                        scan_expr_for_callback_param(
                            expr,
                            param_name,
                            callback_method,
                            saw_callback_call,
                            escaped,
                            forwarding,
                        );
                    }
                }
                scan_expr_for_callback_param(
                    &case.value,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                scan_expr_for_callback_param(
                    receiver,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            for (index, arg) in args.iter().enumerate() {
                if matches!(arg, Expr::Var(name, _) if name == param_name)
                    && forwarding.is_some_and(|accepts| accepts(expr, index))
                {
                    // Execution flows from the target contract, not from the
                    // act of forwarding this reference.
                } else {
                    scan_expr_for_callback_param(
                        arg,
                        param_name,
                        callback_method,
                        saw_callback_call,
                        escaped,
                        forwarding,
                    );
                }
            }
        }
        Expr::New { ty, args, body, .. }
            if priority_queue_constructor_consumes_callback_param(ty, args, param_name) =>
        {
            *saw_callback_call = true;
        }
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            if let Some(qualifier) = qualifier {
                scan_expr_for_callback_param(
                    qualifier,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            for arg in args {
                scan_expr_for_callback_param(
                    arg,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            if body
                .as_ref()
                .is_some_and(|members| members_capture_callback_param(members, param_name))
            {
                *escaped = true;
            }
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for expr in dimensions {
                scan_expr_for_callback_param(
                    expr,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
            if let Some(initializer) = initializer {
                for expr in initializer {
                    scan_expr_for_callback_param(
                        expr,
                        param_name,
                        callback_method,
                        saw_callback_call,
                        escaped,
                        forwarding,
                    );
                }
            }
        }
        Expr::ArrayInitializer(values) => {
            for expr in values {
                scan_expr_for_callback_param(
                    expr,
                    param_name,
                    callback_method,
                    saw_callback_call,
                    escaped,
                    forwarding,
                );
            }
        }
        Expr::Lambda { body, .. } => {
            if lambda_body_captures_callback_param(body, param_name) {
                *escaped = true;
            }
        }
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

fn members_capture_callback_param(members: &[Member], param_name: &str) -> bool {
    members.iter().any(|member| match member {
        Member::Field(field) => field
            .initializer
            .as_ref()
            .is_some_and(|expr| expr_references_callback_param(expr, param_name)),
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => method
            .body
            .as_ref()
            .is_some_and(|body| block_references_callback_param(body, param_name)),
        Member::Constructor(ctor) => ctor
            .body
            .as_ref()
            .is_some_and(|body| block_references_callback_param(body, param_name)),
        Member::Type(_) | Member::Unsupported { .. } => false,
    })
}

fn lambda_body_captures_callback_param(
    body: &crate::java_ir::LambdaBody,
    param_name: &str,
) -> bool {
    match body {
        crate::java_ir::LambdaBody::Expr(expr) => expr_references_callback_param(expr, param_name),
        crate::java_ir::LambdaBody::Block(block) => {
            block_references_callback_param(block, param_name)
        }
    }
}

fn block_references_callback_param(block: &crate::java_ir::Block, param_name: &str) -> bool {
    block
        .statements
        .iter()
        .any(|stmt| stmt_references_callback_param(stmt, param_name))
}

fn stmt_references_callback_param(stmt: &crate::java_ir::Stmt, param_name: &str) -> bool {
    match stmt {
        crate::java_ir::Stmt::VarDecl { initializer, .. } => initializer
            .as_ref()
            .is_some_and(|expr| expr_references_callback_param(expr, param_name)),
        crate::java_ir::Stmt::Assign { target, value } => {
            expr_references_callback_param(target, param_name)
                || expr_references_callback_param(value, param_name)
        }
        crate::java_ir::Stmt::Expr(expr)
        | crate::java_ir::Stmt::Return(Some(expr))
        | crate::java_ir::Stmt::Throw(expr) => expr_references_callback_param(expr, param_name),
        crate::java_ir::Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            expr_references_callback_param(condition, param_name)
                || block_references_callback_param(then_block, param_name)
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_references_callback_param(block, param_name))
        }
        crate::java_ir::Stmt::While {
            condition, body, ..
        }
        | crate::java_ir::Stmt::DoWhile {
            condition, body, ..
        } => {
            expr_references_callback_param(condition, param_name)
                || block_references_callback_param(body, param_name)
        }
        crate::java_ir::Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter()
                .any(|stmt| stmt_references_callback_param(stmt, param_name))
                || condition
                    .as_ref()
                    .is_some_and(|expr| expr_references_callback_param(expr, param_name))
                || update
                    .iter()
                    .any(|expr| expr_references_callback_param(expr, param_name))
                || block_references_callback_param(body, param_name)
        }
        crate::java_ir::Stmt::EnhancedFor { iterable, body, .. } => {
            expr_references_callback_param(iterable, param_name)
                || block_references_callback_param(body, param_name)
        }
        crate::java_ir::Stmt::Switch { selector, cases } => {
            expr_references_callback_param(selector, param_name)
                || cases.iter().any(|case| {
                    case.labels.iter().any(|label| match label {
                        crate::java_ir::SwitchLabel::Expr(expr) => {
                            expr_references_callback_param(expr, param_name)
                        }
                        crate::java_ir::SwitchLabel::Default => false,
                    }) || case
                        .statements
                        .iter()
                        .any(|stmt| stmt_references_callback_param(stmt, param_name))
                })
        }
        crate::java_ir::Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources
                .iter()
                .any(|resource| stmt_references_callback_param(resource, param_name))
                || block_references_callback_param(body, param_name)
                || catches
                    .iter()
                    .any(|catch| block_references_callback_param(&catch.body, param_name))
                || finally_block
                    .as_ref()
                    .is_some_and(|block| block_references_callback_param(block, param_name))
        }
        crate::java_ir::Stmt::ConstructorInvocation { args, .. } => args
            .iter()
            .any(|expr| expr_references_callback_param(expr, param_name)),
        crate::java_ir::Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            block_references_callback_param(block, param_name)
        }
        crate::java_ir::Stmt::Return(None)
        | crate::java_ir::Stmt::LocalType(_)
        | crate::java_ir::Stmt::Break(_)
        | crate::java_ir::Stmt::Continue(_)
        | crate::java_ir::Stmt::Unsupported(_) => false,
    }
}

pub(crate) fn expr_references_callback_param(expr: &Expr, param_name: &str) -> bool {
    match expr {
        Expr::Var(name, _) => name == param_name,
        Expr::MethodReference {
            target,
            method,
            receiver: None,
         ..} if method != "new" && method_reference_target_is_callback_param(target, param_name) => {
            true
        }
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::ArrayAccess(receiver, _)
        | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => {
            expr_references_callback_param(receiver, param_name)
        }
        Expr::Binary { left, right, .. } => {
            expr_references_callback_param(left, param_name)
                || expr_references_callback_param(right, param_name)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            expr_references_callback_param(condition, param_name)
                || expr_references_callback_param(then_expr, param_name)
                || expr_references_callback_param(else_expr, param_name)
        }
        Expr::Switch { selector, cases } => {
            expr_references_callback_param(selector, param_name)
                || cases.iter().any(|case| {
                    case.labels.iter().any(|label| match label {
                        crate::java_ir::SwitchLabel::Expr(expr) => {
                            expr_references_callback_param(expr, param_name)
                        }
                        crate::java_ir::SwitchLabel::Default => false,
                    }) || expr_references_callback_param(&case.value, param_name)
                })
        }
        Expr::Call { receiver, args, .. } => {
            receiver
                .as_ref()
                .is_some_and(|receiver| expr_references_callback_param(receiver, param_name))
                || args
                    .iter()
                    .any(|arg| expr_references_callback_param(arg, param_name))
        }
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            qualifier
                .as_ref()
                .is_some_and(|qualifier| expr_references_callback_param(qualifier, param_name))
                || args
                    .iter()
                    .any(|arg| expr_references_callback_param(arg, param_name))
                || body
                    .as_ref()
                    .is_some_and(|members| members_capture_callback_param(members, param_name))
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            dimensions
                .iter()
                .any(|expr| expr_references_callback_param(expr, param_name))
                || initializer.as_ref().is_some_and(|values| {
                    values
                        .iter()
                        .any(|expr| expr_references_callback_param(expr, param_name))
                })
        }
        Expr::ArrayInitializer(values) => values
            .iter()
            .any(|expr| expr_references_callback_param(expr, param_name)),
        Expr::Lambda { body, .. } => lambda_body_captures_callback_param(body, param_name),
        Expr::Literal(_)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => false,
    }
}

fn native_collections_sort_consumes_callback_param(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    param_name: &str,
) -> bool {
    if name != "sort" || args.len() != 2 {
        return false;
    }
    let Some(Expr::Var(receiver_name, _)) = receiver else {
        return false;
    };
    crate::stdlib::canonical_external_receiver_type_key(receiver_name) == "Collections"
        && matches!(&args[1], Expr::Var(arg_name, _) if arg_name == param_name)
}

fn priority_queue_constructor_consumes_callback_param(
    ty: &JavaType,
    args: &[Expr],
    param_name: &str,
) -> bool {
    let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = ty else {
        return false;
    };
    crate::stdlib::canonical_external_receiver_type_key(name)
        .rsplit('.')
        .next()
        .is_some_and(|simple| simple == "PriorityQueue")
        && matches!(args, [Expr::Var(arg_name, _)] if arg_name == param_name)
}

pub(crate) fn method_stores_priority_queue_comparator_callback(
    method: &MethodDecl,
    param_name: &str,
) -> bool {
    method
        .body
        .as_ref()
        .is_some_and(|body| block_stores_priority_queue_comparator_callback(body, param_name))
}

fn block_stores_priority_queue_comparator_callback(block: &Block, param_name: &str) -> bool {
    block
        .statements
        .iter()
        .any(|stmt| stmt_stores_priority_queue_comparator_callback(stmt, param_name))
}

fn stmt_stores_priority_queue_comparator_callback(stmt: &Stmt, param_name: &str) -> bool {
    match stmt {
        Stmt::Return(Some(expr)) | Stmt::Expr(expr) | Stmt::Throw(expr) => {
            expr_stores_priority_queue_comparator_callback(expr, param_name)
        }
        Stmt::VarDecl {
            initializer: Some(expr),
            ..
        } => expr_stores_priority_queue_comparator_callback(expr, param_name),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            expr_stores_priority_queue_comparator_callback(condition, param_name)
                || block_stores_priority_queue_comparator_callback(then_block, param_name)
                || else_block.as_ref().is_some_and(|block| {
                    block_stores_priority_queue_comparator_callback(block, param_name)
                })
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            body, condition, ..
        } => {
            expr_stores_priority_queue_comparator_callback(condition, param_name)
                || block_stores_priority_queue_comparator_callback(body, param_name)
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter()
                .any(|stmt| stmt_stores_priority_queue_comparator_callback(stmt, param_name))
                || condition.as_ref().is_some_and(|expr| {
                    expr_stores_priority_queue_comparator_callback(expr, param_name)
                })
                || update
                    .iter()
                    .any(|expr| expr_stores_priority_queue_comparator_callback(expr, param_name))
                || block_stores_priority_queue_comparator_callback(body, param_name)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            block_stores_priority_queue_comparator_callback(block, param_name)
        }
        _ => false,
    }
}

pub(crate) fn expr_stores_priority_queue_comparator_callback(
    expr: &Expr,
    param_name: &str,
) -> bool {
    match expr {
        Expr::New {
            ty,
            qualifier,
            args,
            ..
        } => {
            priority_queue_constructor_consumes_callback_param(ty, args, param_name)
                || qualifier.as_ref().is_some_and(|qualifier| {
                    expr_stores_priority_queue_comparator_callback(qualifier, param_name)
                })
                || args
                    .iter()
                    .any(|arg| expr_stores_priority_queue_comparator_callback(arg, param_name))
        }
        Expr::Call { receiver, args, .. } => {
            receiver.as_ref().is_some_and(|receiver| {
                expr_stores_priority_queue_comparator_callback(receiver, param_name)
            }) || args
                .iter()
                .any(|arg| expr_stores_priority_queue_comparator_callback(arg, param_name))
        }
        Expr::Binary { left, right, .. } => {
            expr_stores_priority_queue_comparator_callback(left, param_name)
                || expr_stores_priority_queue_comparator_callback(right, param_name)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            expr_stores_priority_queue_comparator_callback(condition, param_name)
                || expr_stores_priority_queue_comparator_callback(then_expr, param_name)
                || expr_stores_priority_queue_comparator_callback(else_expr, param_name)
        }
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::ArrayAccess(receiver, _)
        | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => {
            expr_stores_priority_queue_comparator_callback(receiver, param_name)
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            dimensions
                .iter()
                .any(|expr| expr_stores_priority_queue_comparator_callback(expr, param_name))
                || initializer.as_ref().is_some_and(|values| {
                    values.iter().any(|expr| {
                        expr_stores_priority_queue_comparator_callback(expr, param_name)
                    })
                })
        }
        Expr::ArrayInitializer(values) => values
            .iter()
            .any(|expr| expr_stores_priority_queue_comparator_callback(expr, param_name)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_callback_references_retain_the_normalized_formal_binding() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.function.DoubleSupplier;
            class Capture {
                static DoubleSupplier save(DoubleSupplier supplierValue) {
                    return supplierValue::getAsDouble;
                }
            }
        "#,
        );
        let method = parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let param = &method.params[0];
        assert_eq!(
            callback_parameter_use(method, &param.name, None),
            Some((false, false))
        );
        let Stmt::Return(Some(reference)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("method reference return")
        };
        assert!(expr_references_callback_param(reference, &param.name));
    }

    #[test]
    fn ordering_policy_keeps_nullable_comparator_values_without_retention() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.*;
            class Orders {
                static void sort(List<Integer> items, Comparator<Integer> order) { Collections.sort(items, order); }
                static void forward(List<Integer> items, Comparator<Integer> order) { sort(items, order); }
                static int invoke(Comparator<Integer> order) { return order.compare(1,2); }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            let index = method.params.len() - 1;
            let key = plan
                .callable_key_for_method(&owner.name, &source_method_rust_name(method), index)
                .unwrap();
            assert_eq!(plan.uses_value_carrier(&key), method.name != "invoke");
            assert_eq!(
                plan.is_inline(owner, method, index),
                method.name == "invoke"
            );
            assert!(!plan.retains_callback(&key));
        }
    }

    #[test]
    fn iterable_formal_uses_value_abi_without_retention() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.Iterator;
            class Cursors {
                static Iterator<String> invoke(Iterable<String> source) { return source.iterator(); }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "invoke" => Some(method),
            _ => None,
        }).expect("iterator bridge");
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let key = plan
            .callable_key_for_method(&owner.name, &source_method_rust_name(method), 0)
            .expect("Iterable callback contract");
        assert!(plan.uses_value_carrier(&key));
        assert!(!plan.is_inline(owner, method, 0));
        assert!(!plan.retains_callback(&key));
    }

    #[test]
    fn concrete_stored_callback_forwarders_use_the_emitted_value_abi() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.Supplier;
class Keeper { Supplier<String> value; Keeper(Supplier<String> value) { this.value = value; } }
class CallbackForwarding {
    static Keeper wrap(Supplier<String> value) { return new Keeper(value); }
    static Keeper forward(Supplier<String> value) { return wrap(value); }
    static String invoke(Supplier<String> value) { return value.get(); }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[1];
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            let key = plan
                .callable_key_for_method(&owner.name, &source_method_rust_name(method), 0)
                .expect("every callback ABI must have its canonical contract");
            assert_eq!(plan.is_inline(owner, method, 0), method.name == "invoke");
            assert_eq!(plan.uses_value_carrier(&key), method.name != "invoke");
        }
    }

    #[test]
    fn virtual_value_abi_propagates_without_claiming_retention() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/virtual_callback_contracts.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let mut checked = 0;
        for owner in &resolved.program.types {
            if !matches!(
                owner.name.as_str(),
                "CallbackConsumer" | "InvokingConsumer" | "VirtualCallbackContracts"
            ) {
                continue;
            }
            for member in &owner.members {
                let Member::Method(method) = member else {
                    continue;
                };
                if !matches!(method.name.as_str(), "consume" | "forward") {
                    continue;
                }
                let key = plan
                    .callable_key_for_method(&owner.name, &source_method_rust_name(method), 0)
                    .expect(
                        "virtual declarations and their forwarders need value argument planning",
                    );
                assert!(plan.uses_value_carrier(&key), "{key:?}");
                assert!(!plan.is_inline(owner, method, 0), "{key:?}");
                assert!(
                    !plan.retains_callback(&key),
                    "ABI requirement is not retention evidence: {key:?}"
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 3);
    }

    #[test]
    fn execution_evidence_flows_from_invocations_not_forwarding_cycles() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.function.IntPredicate;
            class Routes {
                static boolean invoke(IntPredicate predicate) { return predicate.test(1); }
                static boolean forward(IntPredicate predicate) { return invoke(predicate); }
                static boolean unused(IntPredicate predicate) { return true; }
                static boolean unusedForward(IntPredicate predicate) { return unused(predicate); }
                static boolean cycleA(IntPredicate predicate) { return cycleB(predicate); }
                static boolean cycleB(IntPredicate predicate) { return cycleA(predicate); }
                static boolean probe() {
                    invoke(value -> true);
                    forward(value -> true);
                    unused(value -> true);
                    unusedForward(value -> true);
                    return cycleA(value -> true);
                }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let mut seen = HashSet::new();
        for member in &resolved.program.types[0].members {
            let Member::Method(method) = member else {
                continue;
            };
            crate::semantic_analysis::walk_block_exprs(
                method.body.as_ref().unwrap(),
                &mut |expr| {
                    let Expr::Call {
                        resolved: Some(call),
                        ..
                    } = expr
                    else {
                        return;
                    };
                    let expected = match call.rust_name.as_str() {
                        "invoke" | "forward" => true,
                        "unused" | "unused_forward" | "cycle_a" | "cycle_b" => false,
                        _ => return,
                    };
                    assert_eq!(
                        plan.invocation_for_call(call, 0),
                        Some(expected),
                        "{}",
                        call.rust_name
                    );
                    seen.insert(call.rust_name.clone());
                },
            );
        }
        assert_eq!(seen.len(), 6);
    }

    #[test]
    fn source_spliterator_value_abi_does_not_disable_ordinary_inline_callbacks() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.function.IntConsumer;
            class OrdinaryCallbacks {
                static void invoke(IntConsumer action) { action.accept(7); }
            }
        "#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "invoke" => Some(method),
            _ => None,
        }).unwrap();
        let ordinary = SourceCallbackPlan::build_with_native_protocols(
            &resolved.program, &resolved.facts, &[],
        );
        assert!(ordinary.is_inline(owner, method, 0));
        let key = (MethodKey::source_method(owner, method), 0);
        assert!(!ordinary.value_carrier.contains(&key));
        assert!(!ordinary.retained.contains(&key));
    }

    #[test]
    fn inherited_callback_shell_uses_the_declaring_contract() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.function.IntPredicate;
            class Base { boolean invoke(IntPredicate predicate) { return predicate.test(1); } }
            class Child extends Base {}
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let base = &resolved.program.types[0];
        let child = &resolved.program.types[1];
        let method = base
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "invoke" => Some(method),
                _ => None,
            })
            .unwrap();
        assert!(plan.is_inline(base, method, 0));
        assert!(plan.is_inline(child, method, 0));
    }

    #[test]
    fn source_functional_lookalike_keeps_source_object_contract() {
        let parsed = crate::parser::parse_java_source(
            r#"
            class IntPredicate { boolean test(int value) { return value > 0; } }
            class Use { static boolean invoke(IntPredicate predicate) { return predicate.test(1); } }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        assert!(plan.inline.is_empty());
    }

    #[test]
    fn forwarding_closure_propagates_escape_evidence_without_name_guessing() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.function.IntPredicate;
            class Routes {
                static IntPredicate stored;
                static boolean invoke(IntPredicate predicate) { return predicate.test(1); }
                static boolean forward(IntPredicate predicate) { return invoke(predicate); }
                static boolean twice(IntPredicate predicate) { return forward(predicate); }
                static boolean unused(IntPredicate predicate) { return true; }
                static void store(IntPredicate predicate) { stored = predicate; }
                static void escape(IntPredicate predicate) { store(predicate); }
                static void twiceEscape(IntPredicate predicate) { escape(predicate); }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let plan = SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            assert_eq!(
                plan.is_inline(owner, method, 0),
                matches!(
                    method.name.as_str(),
                    "invoke" | "forward" | "twice" | "unused"
                ),
                "{}",
                method.name
            );
        }
    }
}

#[cfg(test)]
#[path = "source_producer_header_tests.rs"]
mod source_producer_header_contracts;

/// A call through an existing producer vtable can retain its original object
/// even when the caller only holds &dyn Producer. This is not permission to
/// recover/copy an owning Box or clone a borrowed concrete payload.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceProducerOriginalReferenceInvocation {
    pub original: SourceProducerOriginalReferenceRecipe,
    pub borrowed_vtable: bool,
}
pub(crate) fn source_producer_original_reference_invocation_recipe_for_slot(
    actual: &crate::slot_shape::RustSlotShape, program: &Program, facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
) -> Option<SourceProducerOriginalReferenceInvocation> {
    use crate::slot_shape::{OwnershipShape, BorrowTarget};
    if actual.ownership == OwnershipShape::Owned || actual.borrow_target == BorrowTarget::Carrier {
        if let Some(original) = source_producer_original_reference_recipe_for_slot(
            actual, program, facts, representations, signatures,
        ) { return Some(SourceProducerOriginalReferenceInvocation { original, borrowed_vtable: false }); }
    }
    if !matches!(actual.ownership, OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow) { return None; }
    let JavaType::Named { name, .. } = crate::types::without_nullable(actual.nominal_java_type()) else { return None; };
    let selected = representations.current_source_owner_in_program(name, facts, program)?;
    fn find<'a>(types: &'a [TypeDecl], name: &str, found: &mut Vec<&'a TypeDecl>) {
        for ty in types { if ty.name == name { found.push(ty); }
            for member in &ty.members { if let Member::Type(inner) = member { find(std::slice::from_ref(inner), name, found); } }
        }
    }
    let mut found = Vec::new(); find(&program.types, selected, &mut found);
    let [interface] = found.as_slice() else { return None; };
    let JavaType::Named { name: physical, args: physical_args } = crate::types::without_nullable(&actual.java_ty) else { return None; };
    if representations.current_source_owner_in_program(physical, facts, program)? != selected
        || !physical_args.is_empty() && physical_args.len() != interface.type_params.len() { return None; }
    let JavaType::Named { args: nominal_args, .. } = crate::types::without_nullable(actual.nominal_java_type()) else { return None; };
    if !nominal_args.is_empty() && nominal_args.len() != interface.type_params.len() { return None; }
    let original = source_producer_original_reference_recipe(interface, program, facts, representations, signatures)?;
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &original.producer.header.owned_shape, facts, representations);
    let crate::rust_ir::RustType::Generic { base, args } = rendered else { return None; };
    if base != "Box" { return None; }
    let [crate::rust_ir::RustType::DynTrait(expected)] = args.as_slice() else { return None; };
    let mut required = actual.clone();
    required.java_ty = crate::types::without_nullable(&required.java_ty).clone();
    required.nominal_java_ty = Some(crate::types::without_nullable(actual.nominal_java_type()).clone());
    let borrowed = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&required, facts, representations);
    let crate::rust_ir::RustType::Ref { inner, .. } = borrowed else { return None; };
    if !matches!(inner.as_ref(), crate::rust_ir::RustType::DynTrait(name) if name == expected) { return None; }
    Some(SourceProducerOriginalReferenceInvocation { original, borrowed_vtable: true })
}

#[cfg(test)]
mod late_empty_derived_producer_tests {
    use super::*;
    const DERIVED: &str = r#"package producer;
class Token { int value; }
interface Converter<T,E extends Throwable> { T apply(String input) throws E; }
class Base { Object marker; }
class Derived extends Base implements Converter<Token,RuntimeException> {
    public Token apply(String input) { return null; }
}
class Holder { static Derived shared=new Derived(); static Converter<Token,RuntimeException> value=shared; }
"#;
fn finalized_derived() -> (Program, FactSet, crate::representation::RepresentationPlan, crate::signature::SignaturePlan) {
    let mut parsed = crate::parser::parse_java_source(DERIVED);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,DERIVED)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program,DERIVED).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
    let mut facts=crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation=true;
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&facts);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let program=resolved.program;
    let semantic=crate::semantic_analysis::analyze_program(&program,&facts,&FactSet::default());
    facts=semantic.facts;
    facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&program,&semantic.usage,&facts);
    let aliases=symbols.current_prepared_source_aliases(&program).unwrap();
    let mut reps=crate::representation::plan_representations_with_prepared_source_aliases(&program,&facts,Some(&aliases));
    reps.project_source_hierarchy_carriers_into_facts(&mut facts);
    let signatures=crate::signature::solve_signatures_and_provider_storage(&program,&mut reps,&semantic.usage,&mut facts,&program,None).into_parts().0;
    reps.source_generic_allocations=signatures.source_generic_allocations.clone(); reps.install_hierarchy_products(&program,&signatures);
    reps.complete_construction_headers(&program, &facts, &signatures);
    (program,facts,reps,signatures)
}
    #[test]
    fn late_empty_derived_producer_requires_real_published_body_context_and_same_header_endpoint() {
        let (program, facts, mut reps, signatures) = finalized_derived();
        let interface = program.types.iter().find(|ty| ty.kind == TypeKind::Interface).unwrap();
        let derived = program.types.iter().find(|ty| ty.name.ends_with("Derived")).unwrap();
        assert!(source_producer_header_recipe(interface, &program, &facts, &reps, &signatures).is_none(),
            "no summary-unaware late publication from completion alone");
        // This fixture supplies complete authored bodies, with no external summary input.
        let summaries = Program::default();
        reps.record_certified_flattened_state_base_edges_with_signatures(&program, &summaries, &facts, &signatures);
        let recipe = source_producer_header_recipe(interface, &program, &facts, &reps, &signatures)
            .expect("derived original Converter producer uses published complete-body late lease");
        let endpoint = crate::representation_lowering::source_producer_from_endpoint(
            derived, interface, &program, &facts, &reps, &signatures,
        ).expect("actual From endpoint agrees with producer admission");
        let header = crate::representation_lowering::source_canonical_header_from_published_body_receipt(
            derived, &program, &facts, &reps, &signatures,
        ).unwrap();
        assert_eq!(endpoint.source_header, header.physical_header);
        assert_eq!(endpoint.target_header, recipe.header.owned_rust_type);
        let mut changed = program.clone();
        changed.types.iter_mut().find(|ty|ty.name.ends_with("Derived")).unwrap().modifiers.push(Modifier::Final);
        assert!(source_producer_header_recipe(interface, &changed, &facts, &reps, &signatures).is_none(),
            "changed original body owner cannot consume lease");
        assert!(crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
            derived, &program, &program, &facts, &reps, &signatures,
        ).is_none(), "explicit changed summaries reject even a formerly published lease");
        reps.publish_late_empty_headers(&program, &program, &facts, &signatures);
        assert!(source_producer_header_recipe(interface, &program, &facts, &reps, &signatures).is_none(),
            "republishing changed actual summaries invalidates body-only consumer lease");
    }
}
