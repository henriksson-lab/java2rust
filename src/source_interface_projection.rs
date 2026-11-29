//! Positively admitted, context-global erased source-interface projections.
//! This is an owned header factory, never a loan of a helper-local trait box.
use std::collections::BTreeSet;
use crate::facts::FactSet;
use crate::java_ir::{Block, Expr, JavaType, Member, Modifier, Program, Stmt, TypeDecl, TypeKind};
use crate::representation::RepresentationPlan;
use crate::slot_shape::{DispatchShape, OwnershipShape, RustSlotShape};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInterfaceProjectionArm {
    pub carrier: String,
    pub owned_value: String,
}

/// This proof is established from erasure ORIGINS, not a closed list of
/// concrete parsed implementors. Typed public interface input counts when its
/// erasure always attaches the exact original canonical interface capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceInterfaceNegativeCoverage {
    Unknown { reason: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInterfaceParentProjection {
    pub target: RustSlotShape,
    pub adapter_function: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInterfaceProjectionPlan {
    pub target: JavaType,
    pub owned_shape: RustSlotShape,
    pub parents: Vec<SourceInterfaceParentProjection>,
    pub parents_complete: bool,
    pub canonical_copy_contract: Option<String>,
    /// Narrow typed-producer copy capability; never opens erased casts/Consumer.
    pub typed_callback_copy_contract: Option<String>,
    pub negative_coverage: SourceInterfaceNegativeCoverage,
    pub target_aliases: Vec<JavaType>,
    pub target_dispatch: DispatchShape,
    pub owned_rust_type: String,
    pub factory: String,
    pub predicate: String,
    pub marker: String,
    pub arms: Vec<SourceInterfaceProjectionArm>,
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

fn contains_creation(expr: &Expr) -> bool {
    let block = Block { statements: vec![Stmt::Expr(expr.clone())] };
    let mut found = false;
    crate::semantic_analysis::walk_block_exprs(&block, &mut |expr| {
        found |= matches!(expr, Expr::Lambda { .. } | Expr::MethodReference { .. });
    });
    found
}

fn mentions(ty: &JavaType, target_owners: &BTreeSet<String>, symbols: &crate::resolve::SourceSymbols) -> bool {
    match ty {
        JavaType::Nullable(inner) | JavaType::Array(inner) => mentions(inner, target_owners, symbols),
        JavaType::Named { name, args } => target_owners.contains(symbols.source_type_name(name))
            || args.iter().any(|arg| mentions(arg, target_owners, symbols)),
        JavaType::Intersection(bounds) => bounds.iter().any(|bound| mentions(bound, target_owners, symbols)),
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)
            | crate::java_ir::WildcardBound::Super(bound))) => mentions(bound, target_owners, symbols),
        JavaType::Primitive(_) | JavaType::String | JavaType::Void
        | JavaType::Unknown(_) | JavaType::Wildcard(None) => false,
    }
}

/// Interface membership is erased with respect to generic arguments. A
/// lambda targeted at any parsed source subinterface is also a legal value of
/// its parents, even though its Rust closure type has no named registry arm.
/// Reuse the same instantiated source ancestry inventory as named implementors;
/// do not infer this relation from leaf names or external fallback guesses.
fn target_owner_names(
    program: &Program, target: &str, declarations: &[&TypeDecl],
    symbols: &crate::resolve::SourceSymbols,
) -> BTreeSet<String> {
    let mut owners = BTreeSet::from([target.to_string()]);
    for declaration in declarations {
        if crate::representation_lowering::implemented_interfaces_for_type(program, declaration)
            .iter().any(|parent| symbols.source_type_name(parent) == target)
        {
            owners.insert(declaration.name.clone());
        }
    }
    owners
}

/// `program` must contain the complete canonical source context, not just the
/// primary unit. Call only after storage and interface representations settle.
pub(crate) fn plan(
    program: &Program, facts: &FactSet, representations: &RepresentationPlan,
) -> Vec<SourceInterfaceProjectionPlan> {
    let mut all = Vec::new();
    declarations(&program.types, &mut all);
    let symbols = crate::resolve::source_symbols_from_canonical_program(program);
    let mut plans = Vec::new();
    for interface in all.iter().copied().filter(|ty| ty.kind == TypeKind::Interface && ty.type_params.is_empty()) {
        if facts.object_safe_trait_fact_for_name(&interface.name) != Some(true) { continue; }
        // Unregistered origins disable NEGATIVE conclusions; they do not
        // invalidate a positive capability already carried by an input.

        let target = JavaType::Named { name: interface.name.clone(), args: vec![] };
        let mut owned = crate::shape_projection::storage_shape_for_java_type(representations, target.clone());
        owned.ownership = OwnershipShape::Owned;
        owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        if !matches!(owned.dispatch, DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. }) { continue; }
        let owned_rust_type = crate::emit::emit_type(
            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(&owned, facts, representations));
        let mut arms = Vec::new();
        // Abstract declarations contribute contracts, never an executable
        // payload instance. Their concrete descendants carry their own arms.
        // Keep this inventory aligned with the canonical-copy publication.
        for source in all.iter().copied().filter(|ty|
            ty.kind != TypeKind::Interface && !ty.modifiers.contains(&Modifier::Abstract)) {
            let interfaces = crate::representation_lowering::implemented_interfaces_for_type(program, source);
            if !interfaces.iter().any(|name| symbols.source_type_name(name) == interface.name) { continue; }
            let placement = crate::storage_strategy::effective_storage_placement(
                facts.storage_placement_for(&source.name), representations.storage_placement_for(&source.name));
            if !source.type_params.is_empty() || source.kind != TypeKind::Class
                || !placement.shared() || !placement.is_implemented()
            { continue; }
            let source_ty = JavaType::Named { name: source.name.clone(), args: vec![] };
            let source_shape = crate::shape_projection::storage_shape_for_java_type(representations, source_ty);
            if source_shape.dispatch != DispatchShape::Concrete { continue; }
            let carrier = placement.wrap(crate::java_naming::rust_name_for_java_named_type(&source.name));
            let copied = "std::clone::Clone::clone(value)";
            let owned_value = match &owned.dispatch {
                DispatchShape::BoxedDynTrait { .. } => format!("Box::new({copied}) as {owned_rust_type}"),
                DispatchShape::ReferenceDynTrait { .. } => format!("std::convert::Into::<{owned_rust_type}>::into({copied})"),
                _ => unreachable!(),
            };
            arms.push(SourceInterfaceProjectionArm { carrier, owned_value });
        }
        let negative_coverage=SourceInterfaceNegativeCoverage::Unknown{reason:"positive-only catalog".into()};
        arms.sort_by(|a,b| a.carrier.cmp(&b.carrier));
        arms.dedup();
        let key = interface.name.as_bytes().iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let mut names = vec![interface.name.clone()];
        if let Some(original) = &interface.source_names {
            names.extend([original.canonical.clone(), original.binary.clone()]);
            if let Some(simple) = original.canonical.rsplit('.').next()
                && symbols.source_type_name(simple) == interface.name
            { names.push(simple.to_string()); }
        }
        names.sort(); names.dedup();
        let target_aliases = names.into_iter().map(|name| JavaType::Named { name, args: vec![] }).collect();
        plans.push(SourceInterfaceProjectionPlan {
            target, target_aliases, owned_shape: owned.clone(), parents: Vec::new(),
            negative_coverage, parents_complete: false, canonical_copy_contract: None, typed_callback_copy_contract: None, target_dispatch: owned.dispatch, owned_rust_type,
            factory: format!("__java_source_interface_project_{key}"),
            predicate: format!("__java_source_interface_test_{key}"),
            marker: format!("source_interface_{key}"), arms,
        });
    }
    for index in 0..plans.len() {
        let owner=match &plans[index].target { JavaType::Named{name,..}=>name.clone(),_=>continue };
        let declaration=all.iter().find(|ty|ty.name==owner).expect("catalog declaration");
        let mut parents=Vec::new(); let mut complete=true;
        for parent_owner in crate::representation_lowering::implemented_interfaces_for_type(program,declaration) {
            let Some(parent_decl)=all.iter().find(|ty|ty.kind==TypeKind::Interface && symbols.source_type_name(&parent_owner)==ty.name) else { continue; };
            if !parent_decl.type_params.is_empty() { complete=false; continue; }
            let Some(parent)=plans.iter().find(|candidate|matches!(&candidate.target,JavaType::Named{name,..} if name==&parent_decl.name)) else { complete=false;continue; };
            if let Some(adapter_function)=crate::conversion_plan::source_interface_capability_parent_adapter(
                &plans[index].owned_shape,&parent.owned_shape,facts,
            ) { parents.push(SourceInterfaceParentProjection {target:parent.owned_shape.clone(),adapter_function}); }
            else { complete=false; }
        }
        plans[index].parents=parents;plans[index].parents_complete=complete;
    }
    plans.sort_by(|a,b| a.factory.cmp(&b.factory));
    plans
}

/// Rebuild after the complete canonical source/storage/representation context
/// settles. Ordinary clones retain this published proof; extend_from clears it.
pub(crate) fn publish(program: &Program, facts: &mut FactSet, representations: &RepresentationPlan) {
    publish_in_context(program, None, facts, representations, None, None);
}

pub(crate) fn publish_with_body_context(
    program: &Program, summaries: &Program, facts: &mut FactSet, representations: &RepresentationPlan,
) {
    publish_in_context(program, Some(summaries), facts, representations, None, None);
}

/// Actual emission publication, after signatures and representations settle.
pub(crate) fn publish_with_signature_context(
    program: &Program, summaries: &Program, facts: &mut FactSet,
    representations: &RepresentationPlan, signatures: &crate::signature::SignaturePlan,
) {
    publish_in_context(program, Some(summaries), facts, representations, Some(signatures), None);
}

/// Raw-root evidence is published only with actual current source emission.
pub(crate) fn publish_with_signature_context_and_emission_plan(
    program: &Program, summaries: &Program, facts: &mut FactSet,
    representations: &RepresentationPlan, signatures: &crate::signature::SignaturePlan,
    emission: &crate::source_emission::SourceEmissionPlan,
) {
    publish_in_context(program, Some(summaries), facts, representations, Some(signatures), Some(emission));
}

fn publish_in_context(
    program: &Program, summaries: Option<&Program>, facts: &mut FactSet, representations: &RepresentationPlan,
    signatures: Option<&crate::signature::SignaturePlan>,
    emission: Option<&crate::source_emission::SourceEmissionPlan>,
) {
    facts.invalidate_source_interface_projection_catalog();
    let mut plans=plan(program,facts,representations);
    let mut all=Vec::new();declarations(&program.types,&mut all);
    let symbols=crate::resolve::source_symbols_from_canonical_program(program);
    let fact_stamp=current_fact_stamp(facts);
    let representation_dependencies=all.iter().map(|ty|JavaType::Named{name:ty.name.clone(),args:vec![]}).collect::<Vec<_>>();
    let representation_stamp=current_representation_stamp(&representation_dependencies,representations);
    let context_digest=digest(&format!("{program:?}|{summaries:?}|{fact_stamp}|{representation_stamp}"));
    let mut evidence=Vec::new();
    let mut raw_root_certificates=Vec::new();
    for candidate in &mut plans {
        let JavaType::Named{name,..}=&candidate.target else {continue};
        let mut known=Vec::new();let mut blockers=Vec::new();
        let mut raw_certificates=Vec::new();
        for source in all.iter().copied().filter(|ty|ty.kind!=TypeKind::Interface) {
            if !crate::representation_lowering::implemented_interfaces_for_type(program,source)
                .iter().any(|parent|symbols.source_type_name(parent)==name.as_str()) {continue}
            if source.modifiers.contains(&Modifier::Abstract) {continue}
            let copy = summaries.and_then(|summary| signatures.and_then(|signatures| crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
                source, program, summary, facts, representations, signatures))
                .or_else(|| crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context(
                    source, program, summary, facts, representations))).or_else(|| crate::representation_lowering::source_interface_canonical_header_impl_policy(source,facts,representations));
            let copy = copy.or_else(|| {
                let interface = all.iter().copied().find(|ty|ty.name == *name)?;
                let certificate = crate::representation_lowering::certify_emitted_closed_root_interface_header(
                    source, interface, program, facts, representations, signatures?, emission?)?;
                let header = certificate.header.clone();
                raw_certificates.push(certificate);
                Some(header)
            });
            match copy {
                Some(copy)=>known.push(copy),
                None=>blockers.push(format!("{} has no canonical nongeneric concrete source-header implementation",source.name)),
            }
        }
        let callback_recipe = signatures.and_then(|signatures| {
            let interface = all.iter().copied().find(|ty|ty.name==*name)?;
            crate::source_callbacks::typed_callback_header_recipe(interface,program,facts,representations,signatures)
        });
        let non_creation_blockers = blockers.clone();
        let old_creation_blocked = has_known_uncanonical_creation(program,name,&all,&symbols,None);
        if old_creation_blocked {
            blockers.push("known source-interface functional/anonymous creation has no canonical object-root certificate".into());
        }
        let external_abi=ExternalSourceInterfaceAbiContract {
            declared_interface:candidate.target.clone(),
            original_runtime_name:all.iter().find(|ty|ty.name==*name)
                .and_then(|ty|ty.source_names.as_ref()).map(|names|names.canonical.clone())
                .unwrap_or_else(||name.clone()),
            version:1,
        };
        if blockers.is_empty() {
            candidate.canonical_copy_contract=Some(digest(&format!("{context_digest}|{external_abi:?}|{known:?}|{raw_certificates:?}")));
        }
        // Keep the broad capability conservative. Only the signature-aware
        // consumers below may use this narrower original-header proof.
        let mut callback_recipes=Vec::new();
        if old_creation_blocked && non_creation_blockers.is_empty()
            && let Some(recipe)=callback_recipe
            && !has_known_uncanonical_creation(program,name,&all,&symbols,Some(&recipe))
        {
            candidate.typed_callback_copy_contract=Some(digest(&format!("{context_digest}|{external_abi:?}|{known:?}|{recipe:?}|{raw_certificates:?}")));
            callback_recipes.push(recipe);
        }
        if candidate.canonical_copy_contract.is_some() || candidate.typed_callback_copy_contract.is_some() {
            raw_root_certificates.extend(raw_certificates);
        }
        evidence.push(SourceInterfaceCopyEvidence{target:candidate.target.clone(),known_implementors:known,external_abi,blockers,callback_recipes});
        candidate.negative_coverage=SourceInterfaceNegativeCoverage::Unknown{reason:"positive capability catalog does not certify erased Object origins".into()};
    }
    facts.source_interface_projection_plans=plans;
    facts.source_interface_projection_context=Some(PublishedSourceInterfaceContext{context_digest,fact_stamp,representation_stamp,representation_dependencies,raw_root_certificates,copy_evidence:evidence});
}

pub(crate) fn selected_capability_plan<'a>(target:&RustSlotShape,facts:&'a FactSet)
    ->Option<&'a SourceInterfaceProjectionPlan> {
    // Unrelated conversions never scan/format semantic facts.
    if facts.source_interface_projection_plans.is_empty() {return None}
    let ty=crate::types::without_nullable(target.nominal_java_type());
    let JavaType::Named{args,..}=ty else{return None};
    if !args.is_empty(){return None}
    let candidate=facts.source_interface_projection_plans.iter().find(|plan|
        plan.target_aliases.contains(ty)&&plan.target_dispatch==target.dispatch)?;
    let publication=facts.source_interface_projection_context.as_ref()?;
    if !publication.raw_root_certificates.is_empty() && !catalog_has_source_frame(facts) {return None}
    if !catalog_is_leased(facts)&&publication.fact_stamp!=current_fact_stamp(facts) {return None}
    Some(candidate)
}

/// Current narrow header-copy permission. Broad consumers must continue using
/// canonical_copy_contract; typed callback evidence never certifies erasure.
pub(crate) fn current_header_copy_contract<'a>(
    target:&RustSlotShape, program:Option<&Program>, signatures:Option<&crate::signature::SignaturePlan>,
    facts:&'a FactSet, representations:&RepresentationPlan,
)->Option<&'a str> {
    // This is copy-only permission, not a generic erased Object cast catalog.
    // Exact current declaration + settled signature + actual owning root are
    // recomputed before the legacy nongeneric publication/argument veto.
    if let (Some(program), Some(signatures)) = (program, signatures)
        && let Some(recipe) = crate::source_callbacks::source_producer_header_recipe_for_slot(
            target, program, facts, representations, signatures)
    {
        let mut all = Vec::new(); declarations(&program.types, &mut all);
        let symbols = crate::resolve::source_symbols_from_canonical_program(program);
        let owner = &recipe.declaration.declaration().name;
        if !has_known_uncanonical_creation(program, owner, &all, &symbols, Some(&recipe.header)) {
            return Some("current-original-source-producer-owning-header-v1");
        }
    }
    let _lease=acquire_catalog_lease(facts,representations)?;
    let plan=selected_capability_plan(target,facts)?;
    if let Some(contract)=plan.canonical_copy_contract.as_deref(){return Some(contract);}
    let contract=plan.typed_callback_copy_contract.as_deref()?;
    let strict_owner=|ty:&JavaType| {
        let ty=match ty {JavaType::Nullable(inner)=>inner.as_ref(),ty=>ty};
        matches!(ty,JavaType::Named{args,..} if args.is_empty()) && plan.target_aliases.contains(ty)
    };
    if !strict_owner(&target.java_ty) || !strict_owner(target.nominal_java_type())
        || target.native_allocation!=plan.owned_shape.native_allocation
        || target.nested_native_allocations!=plan.owned_shape.nested_native_allocations
        || target.nested_collection_views!=plan.owned_shape.nested_collection_views
        || target.erased_reference_storage!=plan.owned_shape.erased_reference_storage
        || target.view!=plan.owned_shape.view {return None;}
    let publication=facts.source_interface_projection_context.as_ref()?;
    let evidence=publication.copy_evidence.iter().find(|evidence|evidence.target==plan.target)?;
    if evidence.callback_recipes.is_empty(){return None;}
    let (program,signatures)=(program?,signatures?);
    let mut all=Vec::new();declarations(&program.types,&mut all);
    for previous in &evidence.callback_recipes {
        let JavaType::Named{name,..}=&previous.owner else{return None};
        let declaration=all.iter().copied().find(|ty|ty.name==*name)?;
        let current=crate::source_callbacks::typed_callback_header_recipe(declaration,program,facts,representations,signatures)?;
        if current!=*previous{return None;}
    }
    Some(contract)
}

/// Positive query emits for admitted nongeneric interface declarations even
/// without a known concrete implementor. No factory call runs in instanceof.
pub(crate) fn support(plan: &SourceInterfaceProjectionPlan) -> String {
    let mut factory_arms=String::new(); let mut predicate_arms=String::new();
    for arm in &plan.arms {
        factory_arms.push_str(&format!("    if let Some(value) = __java_object.java_erased_object_downcast_ref::<{}>() {{ return Some({}); }}\n", arm.carrier, arm.owned_value));
        predicate_arms.push_str(&format!("    if let Some(_) = __java_object.java_erased_object_downcast_ref::<{}>() {{ return Some(true); }}\n", arm.carrier));
    }
    let positive_factory=format!("{}_positive",plan.factory);
    let positive_predicate=format!("{}_positive",plan.predicate);
    let mut text=format!("pub fn {positive_factory}<B: JavaErasedObjectBorrow + ?Sized>(__java_object: &B) -> Option<{owned}> {{\n    if let Some(value) = java_source_interface_projection::<{owned}, B>(__java_object) {{ return Some(value); }}\n{factory_arms}    None\n}}\n\npub fn {positive_predicate}<B: JavaErasedObjectBorrow + ?Sized>(__java_object: &B) -> Option<bool> {{\n    if let Some(answer) = java_source_interface_projection_type_test::<{owned}, B>(__java_object) {{ return Some(answer); }}\n{predicate_arms}    None\n}}\n",owned=plan.owned_rust_type);
    text
}

/// Select checked casts/negative instanceof only after full origin coverage.
/// Caller must emit an unsupported-source-interface-projection diagnostic for
/// an admitted positive plan whose coverage remains Unknown, not fall back to
/// Rust Any downcast of a trait wrapper or claim ClassCastException.
pub(crate) fn selected<'a>(_target:&RustSlotShape,_facts:&'a FactSet)
    -> Option<&'a SourceInterfaceProjectionPlan> {
    // Deliberately unimplemented until a separate checked-cast/negative-origin
    // proof protocol is integrated. Positive producer catalog is not that proof.
    None
}

/// Borrowed arguments must stage this owned result in their caller's frame.
pub(crate) fn owned_capability_projection_target(target: &RustSlotShape, facts: &FactSet) -> Option<RustSlotShape> {
    let mut owned = target.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if let DispatchShape::DynTrait { trait_name } = &owned.dispatch {
        owned.dispatch = DispatchShape::BoxedDynTrait { trait_name: trait_name.clone() };
    }
    selected_capability_plan(&owned, facts)?;
    Some(owned)
}


/// Existing borrowed-consumer staging requires a COMPLETE selected cast.
pub(crate) fn owned_projection_target(target:&RustSlotShape,facts:&FactSet)->Option<RustSlotShape> {
    let owned=owned_capability_projection_target(target,facts)?;
    selected(&owned,facts)?;
    Some(owned)
}

/// Required Java-reference contract of generated Rust source-interface ABIs.
/// Unknown concrete callers are admitted through this explicit contract, NOT
/// claimed to belong to the parsed named-class inventory. Java null ingress
/// remains an independent current implementation limitation, never a waiver.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ExternalSourceInterfaceAbiContract {
    pub declared_interface:JavaType,
    pub original_runtime_name:String,
    pub version:u32,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SourceInterfaceCopyEvidence {
    pub target:JavaType,
    pub known_implementors:Vec<crate::representation_lowering::CanonicalSourceHeaderImpl>,
    pub external_abi:ExternalSourceInterfaceAbiContract,
    pub blockers:Vec<String>,
    pub callback_recipes:Vec<crate::source_callbacks::SourceCallbackHeaderRecipe>,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct PublishedSourceInterfaceContext {
    pub context_digest:String,
    pub fact_stamp:String,
    pub representation_stamp:String,
    pub representation_dependencies:Vec<JavaType>,
    pub copy_evidence:Vec<SourceInterfaceCopyEvidence>,
    pub(crate) raw_root_certificates:Vec<crate::representation_lowering::RawRootInterfaceHeaderCertificate>,
}
fn digest(value:&str)->String {
    use std::hash::{Hash,Hasher};
    let mut state=std::collections::hash_map::DefaultHasher::new();value.hash(&mut state);
    format!("source-interface-context-v1:{:016x}",state.finish())
}
/// Deterministic, relevant semantic-state stamp; excludes derived catalogs and
/// mutable lookup caches. This is an invalidation token, not a security hash.
fn current_fact_stamp(facts:&FactSet)->String {
    #[cfg(test)] CATALOG_FACT_STAMP_SCANS.with(|n|n.set(n.get()+1));
    let mut rows=Vec::new();
    for (name,_) in facts.storage_strategies.iter() {
        rows.push(format!("storage:{name}:{:?}",facts.storage_placement_for(name)));
    }
    rows.extend(facts.object_safety_facts.iter().map(|fact|format!("safe:{fact:?}")));
    rows.extend(facts.type_capability_overrides.iter().map(|fact|format!("cap:{fact:?}")));
    rows.extend(facts.source_interface_upcast_facts.iter().map(|fact|format!("upcast:{fact:?}")));
    for (owner,variants) in &facts.source_hierarchy_carrier_variants {
        rows.push(format!("hierarchy:{owner}:{variants:?}"));
    }
    rows.sort();digest(&rows.join("\n"))
}

/// Detect known generated source-interface closures whose ordinary blanket
/// clone_box implementation clones the Rust closure rather than an owning Java
/// reference header. Do not conflate a native Supplier<Provider> with Provider.
fn has_known_uncanonical_creation(program:&Program,target:&str,all:&[&TypeDecl],symbols:&crate::resolve::SourceSymbols,
    recipe:Option<&crate::source_callbacks::SourceCallbackHeaderRecipe>)->bool {
    let owners=target_owner_names(program,target,all,symbols);
    let outer_target=|ty:&JavaType|match crate::types::without_nullable(ty) {
        JavaType::Named{name,..}|JavaType::Unknown(name)=>owners.contains(symbols.source_type_name(name)),
        JavaType::Array(inner)=>mentions(inner,&owners,symbols),
        JavaType::Intersection(bounds)=>bounds.iter().any(|ty|mentions(ty,&owners,symbols)),
        _=>false,
    };
    fn direct_creation(value:&Expr)->bool {
        match value {
            Expr::Lambda{..}|Expr::MethodReference{..}=>true,
            Expr::Cast{expr,..}=>direct_creation(expr),
            Expr::Ternary{then_expr,else_expr,..}=>direct_creation(then_expr)||direct_creation(else_expr),
            _=>false,
        }
    }
    let producer_arity = recipe.and_then(|recipe| recipe.producer_originals.as_ref()).and_then(|(original, _)| {
        let mut declarations = all.iter().filter(|owner| owner.name == target
            && owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(original));
        let declaration = declarations.next()?;
        declarations.next().is_none().then_some(declaration.type_params.len())
    });
    let exact_target=|ty:&JavaType| {
        let ty=match ty {JavaType::Nullable(inner)=>inner.as_ref(),ty=>ty};
        matches!(ty,JavaType::Named{name,args} if symbols.source_type_name(name)==target
            && (args.is_empty() || producer_arity==Some(args.len())))
    };
    fn typed_creation(value:&Expr,target:&str,producer_arity:Option<usize>)->bool {
        match value {
            Expr::Lambda{..}|Expr::MethodReference{..}=> {
                let mut creations=0;let mut anonymous=false;
                let mut inspect=|expr:&Expr| {
                    creations+=usize::from(matches!(expr,Expr::Lambda{..}|Expr::MethodReference{..}));
                    anonymous|=matches!(expr,Expr::New{body:Some(_),..});
                };
                crate::semantic_analysis::walk_block_exprs(&Block{statements:vec![Stmt::Expr(value.clone())]},&mut inspect);
                // The ordinary expression visitor treats a method-reference
                // receiver as a leaf; its retained source expression matters.
                if let Expr::MethodReference{receiver:Some(receiver),..}=value {
                    crate::semantic_analysis::walk_block_exprs(&Block{statements:vec![Stmt::Expr(receiver.as_ref().clone())]},&mut inspect);
                }
                creations==1 && !anonymous
            },
            Expr::Cast{ty:JavaType::Named{name,args},expr, .. } if name==target && (args.is_empty() || producer_arity==Some(args.len()))=>typed_creation(expr,target,producer_arity),
            Expr::Ternary{then_expr,else_expr,..}=>typed_creation(then_expr,target,producer_arity)&&typed_creation(else_expr,target,producer_arity),
            _=>false,
        }
    }
    let certified=|value:&Expr,ty:&JavaType| recipe.is_some() && exact_target(ty) && typed_creation(value,target,producer_arity);
    let mut blocked=false;
    crate::semantic_analysis::walk_program_exprs(program,&mut |expr|match expr {
        Expr::New{ty,body:Some(_),..} if outer_target(ty)=>blocked=true,
        Expr::Cast{ty,expr, .. } if outer_target(ty)&&contains_creation(expr)&&!certified(expr,ty)=>blocked=true,
        Expr::Call{args,resolved:Some(call),..}=>{
            blocked|=args.iter().zip(&call.arg_target_types).any(|(arg,ty)|outer_target(ty)&&direct_creation(arg)&&!certified(arg,ty));
            blocked|=call.arg_coercions.iter().any(|proof|outer_target(&proof.target)
                && args.get(proof.arg_index).is_some_and(|arg|direct_creation(arg)&&!certified(arg,&proof.target)));
        },
        Expr::New{args,resolved:Some(call),..}=>{
            blocked|=args.iter().zip(&call.params).any(|(arg,param)|outer_target(&param.ty)&&direct_creation(arg)&&!certified(arg,&param.ty));
            blocked|=call.arg_coercions.iter().any(|proof|outer_target(&proof.target)
                && args.get(proof.arg_index).is_some_and(|arg|direct_creation(arg)&&!certified(arg,&proof.target)));
        },
        _=>{},
    });
    // A name-only assignment hint cannot choose between declarations. Keep
    // every candidate, including lexical shadows, and require unanimous exact
    // target ownership before waiving the old conservative creation blocker.
    fn add_name(names:&mut std::collections::BTreeMap<String,Vec<JavaType>>,name:&str,ty:&JavaType) {
        let types=names.entry(name.to_string()).or_default();
        if !types.contains(ty){types.push(ty.clone());}
    }
    let mut source_names=std::collections::BTreeMap::new();
    for owner in all {
        for member in &owner.members {
            if let Member::Field(field)=member {add_name(&mut source_names,&field.name,&field.ty);}
        }
    }
    let mut inspect_body=|body:&Block,returned:Option<&JavaType>,params:&[crate::java_ir::Param]| {
        let mut names=source_names.clone();
        for param in params {add_name(&mut names,&param.name,&param.ty);}
        crate::semantic_analysis::walk_block_stmts(body,&mut |stmt| {
            if let Stmt::VarDecl{ty,name,..}=stmt {add_name(&mut names,name,ty);}
        });
        crate::semantic_analysis::walk_block_stmts(body,&mut |stmt|match stmt {
            Stmt::VarDecl{ty,initializer:Some(value),..} if outer_target(ty)&&contains_creation(value)&&!certified(value,ty)=>blocked=true,
            Stmt::Return(Some(value)) if returned.is_some_and(&outer_target)&&direct_creation(value) && !returned.is_some_and(|ty|certified(value,ty))=>blocked=true,
            Stmt::Assign{target,value} if direct_creation(value)=> {
                let name=match target {Expr::Var(name, _)|Expr::FieldAccess(_,name, _)=>Some(name),_=>None};
                if name.is_some_and(|name|names.get(name.strip_prefix("this.").unwrap_or(name))
                    .is_some_and(|types|types.iter().any(&outer_target)
                        && !types.iter().all(|ty|certified(value,ty)))) {blocked=true;}
            },
            Stmt::LocalType(_)=>blocked=true, // no named local-class header certificate yet
            _=>{},
        });
        crate::semantic_analysis::walk_block_exprs(body,&mut |expr| {
            if let Expr::Binary{op:crate::java_ir::BinaryOp::Assign,left,right}=expr
                && direct_creation(right)
            {
                let name=match left.as_ref(){Expr::Var(name, _)|Expr::FieldAccess(_,name, _)=>Some(name),_=>None};
                if name.is_some_and(|name|names.get(name.strip_prefix("this.").unwrap_or(name))
                    .is_some_and(|types|types.iter().any(&outer_target)
                        && !types.iter().all(|ty|certified(right,ty)))) {blocked=true;}
            }
        });
    };
    for owner in all {
        for block in &owner.static_init_blocks {inspect_body(&block.block,None,&[]);}
        let field_copies=crate::class_initialization::FieldInitializerCopies::capture(owner);
        for member in &owner.members {
            match member {
                Member::Method(method)=>{if let Some(body)=&method.body {
                    if crate::class_initialization::is_initializer(method)
                        && let Some(copies)=&field_copies
                    {
                        // These exact compiler-owned copies are inspected below
                        // through their original field declarations. Treating
                        // them as name-only method assignments would confuse
                        // unrelated owners' same-named fields. Real static
                        // blocks and any unauthenticated body stay inspected.
                        let remaining=Block{statements:body.statements.iter().enumerate()
                            .filter(|(ordinal,_)|!copies.contains(*ordinal))
                            .map(|(_,statement)|statement.clone()).collect()};
                        inspect_body(&remaining,Some(&method.return_type),&method.params);
                    }else{inspect_body(body,Some(&method.return_type),&method.params)}
                }},
                Member::Constructor(constructor)=>{if let Some(body)=&constructor.body {inspect_body(body,None,&constructor.params)}},
                _=>{},
            }
        }
    }
    drop(inspect_body);
    for owner in all {
        for member in &owner.members {
            if let Member::Field(field)=member && outer_target(&field.ty) {
                blocked|=field.initializer.as_ref().is_some_and(|value|contains_creation(value)&&!certified(value,&field.ty));
            }
        }
    }
    blocked
}

#[cfg(test)]
#[path = "source_interface_initializer_copy_tests.rs"]
mod initializer_copy_contracts;

thread_local! {
    static ACTIVE_CATALOG_LEASES:std::cell::RefCell<std::collections::HashMap<usize,usize>>=
        std::cell::RefCell::new(std::collections::HashMap::new());
    static ACTIVE_SOURCE_CATALOG_FRAMES:std::cell::RefCell<std::collections::HashMap<(usize,usize),usize>>=
        std::cell::RefCell::new(std::collections::HashMap::new());
    #[cfg(test)] static CATALOG_FACT_STAMP_SCANS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
}
/// Its immutable borrow makes mutation/move of this exact FactSet impossible
/// while trusted lookups run. Address registration is thread-local; clones
/// cannot inherit it. !Send guarantees Drop unregisters on the same thread.
pub(crate) struct SourceInterfaceCatalogLease<'a> {
    facts:&'a FactSet,
    _representations:&'a RepresentationPlan,
    _source_context:Option<(&'a Program, &'a crate::signature::SignaturePlan,
        &'a crate::source_emission::SourceEmissionPlan)>,
    _not_send:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Drop for SourceInterfaceCatalogLease<'_> {
    fn drop(&mut self) {
        if self._source_context.is_some() {
            ACTIVE_SOURCE_CATALOG_FRAMES.with(|frames| {
                let mut frames=frames.borrow_mut();
                let key=(self.facts as *const FactSet as usize,self._representations as *const RepresentationPlan as usize);
                if let Some(count)=frames.get_mut(&key) {
                    *count-=1;if *count==0 {frames.remove(&key);}
                }
            });
        }
        ACTIVE_CATALOG_LEASES.with(|leases| {
            let mut leases=leases.borrow_mut();let key=self.facts as *const FactSet as usize;
            if let Some(count)=leases.get_mut(&key) {
                *count-=1;if *count==0 {leases.remove(&key);}
            }
        });
    }
}
fn catalog_is_leased(facts:&FactSet)->bool {
    ACTIVE_CATALOG_LEASES.with(|leases|leases.borrow().contains_key(&(facts as *const FactSet as usize)))
}
fn catalog_has_source_frame(facts:&FactSet)->bool {
    let key=facts as *const FactSet as usize;
    ACTIVE_SOURCE_CATALOG_FRAMES.with(|frames|frames.borrow().keys().any(|(fact,_)|*fact==key))
}
fn catalog_has_source_frame_for(facts:&FactSet,representations:&RepresentationPlan)->bool {
    let key=(facts as *const FactSet as usize,representations as *const RepresentationPlan as usize);
    ACTIVE_SOURCE_CATALOG_FRAMES.with(|frames|frames.borrow().contains_key(&key))
}

/// Revalidate the structured raw-header recipe before lending this exact
/// immutable source/signature/emission context to expression-level consumers.
/// Ordinary facts-only leases never bootstrap this source-dependent frame.
pub(crate) fn acquire_catalog_lease_with_source_context<'a>(
    facts:&'a FactSet, representations:&'a RepresentationPlan, program:&'a Program,
    signatures:&'a crate::signature::SignaturePlan,
    emission:&'a crate::source_emission::SourceEmissionPlan,
)->Option<SourceInterfaceCatalogLease<'a>> {
    let publication=facts.source_interface_projection_context.as_ref()?;
    let mut all=Vec::new();declarations(&program.types,&mut all);
    for certificate in &publication.raw_root_certificates {
        let unique=|name:&str| {
            let mut selected=all.iter().copied().filter(|ty|ty.name==name);
            let owner=selected.next()?;selected.next().is_none().then_some(owner)
        };
        let current=crate::representation_lowering::certify_emitted_closed_root_interface_header(
            unique(&certificate.root_name)?,unique(&certificate.interface_name)?,program,
            facts,representations,signatures,emission)?;
        if &current!=certificate {return None;}
    }
    // This check still runs for a new supplied context inside an existing
    // frame. A valid outer borrow never blesses an omitted/changed emission.
    let mut lease=acquire_catalog_lease_checked(facts,representations,true)?;
    ACTIVE_SOURCE_CATALOG_FRAMES.with(|frames| {
        *frames.borrow_mut().entry((facts as *const FactSet as usize,
            representations as *const RepresentationPlan as usize)).or_default()+=1;
    });
    lease._source_context=Some((program,signatures,emission));
    Some(lease)
}

fn current_representation_stamp(types:&[JavaType],representations:&RepresentationPlan)->String {
    let mut rows=types.iter().map(|ty|format!("{ty:?}:{:?}:{:?}",
        representations.dispatch_for(ty),match ty {JavaType::Named{name,..}=>Some(representations.storage_placement_for(name)),_=>None})).collect::<Vec<_>>();
    rows.sort();digest(&rows.join("\n"))
}
/// Validate once per complete immutable emission scope. The source Program is
/// the final canonical publication context by the private lib->lower contract;
/// final representation dependencies are checked here, never per expression.
pub(crate) fn acquire_catalog_lease<'a>(facts:&'a FactSet,representations:&'a RepresentationPlan)
    ->Option<SourceInterfaceCatalogLease<'a>> {
    acquire_catalog_lease_checked(facts,representations,false)
}
fn acquire_catalog_lease_checked<'a>(facts:&'a FactSet,representations:&'a RepresentationPlan,
    source_context_replayed:bool)->Option<SourceInterfaceCatalogLease<'a>> {
    if facts.source_interface_projection_plans.is_empty(){return None}
    let context=facts.source_interface_projection_context.as_ref()?;
    if !context.raw_root_certificates.is_empty() && !source_context_replayed
        && !catalog_has_source_frame_for(facts,representations) {return None;}
    if context.representation_stamp!=current_representation_stamp(&context.representation_dependencies,representations)
        || (!catalog_is_leased(facts) && context.fact_stamp!=current_fact_stamp(facts))
    {return None}
    ACTIVE_CATALOG_LEASES.with(|leases| {
        *leases.borrow_mut().entry(facts as *const FactSet as usize).or_default()+=1;
    });
    Some(SourceInterfaceCatalogLease{facts,_representations:representations,_source_context:None,_not_send:std::marker::PhantomData})
}
#[cfg(test)]
mod source_interface_positive_catalog_contracts {
    use super::*;
    fn finalized(source:&str)->(Program,FactSet,RepresentationPlan) {
        let parsed=crate::parser::parse_java_source(source);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let program=resolved.program;
        let semantic=crate::semantic_analysis::analyze_program(&program,&resolved.facts,&FactSet::default());
        let mut facts=semantic.facts;
        facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(
            &program,&semantic.usage,&resolved.facts,
        );
        let mut representations=crate::representation::plan_representations(&program,&facts);
        representations.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures=crate::signature::solve_signatures_and_provider_storage(
            &program,&mut representations,&semantic.usage,&mut facts,&program,None,
        ).into_parts().0;
        representations.source_generic_allocations=signatures.source_generic_allocations.clone();
        representations.install_hierarchy_products(&program,&signatures);
        publish(&program,&mut facts,&representations);
        (program,facts,representations)
    }
    fn entry<'a>(facts:&'a FactSet,name:&str)->&'a SourceInterfaceProjectionPlan {
        facts.source_interface_projection_plans.iter().find(|p|matches!(&p.target,
            JavaType::Named{name:n,..} if n==name)).expect("declared nongeneric source interface")
    }
    const OPEN:&str=r#"
interface Parent { int read(); }
interface Child extends Parent { int childOnly(); }
class Bridge { static Object erase(Child value) { return value; } }
"#;
    const SHARED:&str=r#"
interface Provider { int read(); }
class Counter implements Provider { int n; public int read() { return ++n; } }
class Bridge { static Object erase(Provider value) { return value; }
    static Object make() { Counter value=new Counter(); return erase(value); } }
"#;
    #[test]
    fn positive_catalog_open_interface_has_canonical_abi_and_real_parent_without_concrete_class() {
        let (_,facts,_)=finalized(OPEN);
        let child=entry(&facts,"Child");
        assert!(child.arms.is_empty());
        assert!(child.canonical_copy_contract.is_some());
        assert!(child.parents_complete);
        assert_eq!(child.parents.len(),1);
        assert!(matches!(&child.parents[0].target.java_ty,JavaType::Named{name,..} if name=="Parent"));
        assert!(!child.parents[0].adapter_function.is_empty());
        assert!(matches!(child.negative_coverage,SourceInterfaceNegativeCoverage::Unknown{..}));
        assert!(selected(&child.owned_shape,&facts).is_none(),"no checked-cast or negative-origin claim");
        let evidence=&facts.source_interface_projection_context.as_ref().unwrap().copy_evidence;
        assert!(evidence.iter().all(|p|p.known_implementors.is_empty()));
        assert!(evidence.iter().any(|p|p.external_abi.original_runtime_name.ends_with("Child")));
    }
    #[test]
    fn positive_catalog_does_not_confuse_raw_generic_declaration_with_nongeneric() {
        let (_,facts,_)=finalized("interface Generic<T> { T read(); } interface Plain { int read(); }");
        assert!(!facts.source_interface_projection_plans.iter().any(|p|matches!(&p.target,
            JavaType::Named{name,..} if name=="Generic")));
        assert!(entry(&facts,"Plain").canonical_copy_contract.is_some());
    }
    #[test]
    fn positive_catalog_requires_actual_canonical_known_implementation() {
        let (_,plain,_)=finalized("interface Provider { int read(); } class Counter implements Provider { public int read(){return 1;} }");
        assert!(entry(&plain,"Provider").canonical_copy_contract.is_none(),"inline payload Clone is not reference copy proof");
        let (_,shared,_)=finalized(SHARED);
        assert!(entry(&shared,"Provider").canonical_copy_contract.is_some());
        let evidence=&shared.source_interface_projection_context.as_ref().unwrap().copy_evidence;
        let provider=evidence.iter().find(|p|matches!(&p.target,JavaType::Named{name,..} if name=="Provider")).unwrap();
        assert_eq!(provider.known_implementors.len(),1);
        assert!(provider.known_implementors[0].physical_header.contains("Rc<") || provider.known_implementors[0].physical_header.contains("Arc<"));
    }
    #[test]
    fn positive_catalog_source_functional_creation_stays_pending_but_native_supplier_does_not() {
        let (_,functional,_)=finalized("interface Provider { int read(); } class Use { static Provider make(){return () -> 1;} }");
        assert!(entry(&functional,"Provider").canonical_copy_contract.is_none());
        let (_,native,_)=finalized(r#"
interface Provider { int read(); }
class Use { static java.util.function.Supplier<Provider> supplier=()->null; }
"#);
        assert!(entry(&native,"Provider").canonical_copy_contract.is_some());
    }
    #[test]
    fn positive_catalog_rng_native_stream_method_reference_does_not_block_provider_abi() {
        let (_,facts,_)=finalized(r#"
interface UniformRandomProvider { long nextLong(); }
interface JumpableUniformRandomProvider extends UniformRandomProvider {
    UniformRandomProvider jump();
    default java.util.stream.Stream<UniformRandomProvider> jumps() {
        return java.util.stream.Stream.<UniformRandomProvider>generate(this::jump);
    }
}
"#);
        for name in ["UniformRandomProvider","JumpableUniformRandomProvider"] {
            assert!(entry(&facts,name).canonical_copy_contract.is_some(),"native Supplier methodref is not a source provider allocation");
        }
        assert!(entry(&facts,"JumpableUniformRandomProvider").parents_complete);
    }
    #[test]
    fn positive_catalog_clone_preserves_but_union_and_storage_solver_invalidate() {
        let (program,mut facts,mut reps)=finalized(OPEN);
        let copied=facts.clone();
        assert_eq!(copied.source_interface_projection_context,facts.source_interface_projection_context);
        facts.extend_from(FactSet::default());
        assert!(facts.source_interface_projection_context.is_none());
        assert!(facts.source_interface_projection_plans.is_empty());
        let mut raw=FactSet::default();raw.extend_from(copied.clone());
        assert!(raw.source_interface_projection_context.is_none());
        let mut copied=copied;let usage=crate::usage::analyze_usage(&program);
        let _=crate::signature::solve_signatures_and_provider_storage(&program,&mut reps,&usage,&mut copied,&program,None);
        assert!(copied.source_interface_projection_context.is_none());
    }
    #[test]
    fn positive_catalog_lease_is_nested_clone_safe_and_preserves_direct_mutation_detection() {
        let (_,mut facts,reps)=finalized(SHARED);
        let target=entry(&facts,"Provider").owned_shape.clone();
        CATALOG_FACT_STAMP_SCANS.with(|n|n.set(0));
        let first=acquire_catalog_lease(&facts,&reps).expect("valid immutable context");
        assert_eq!(CATALOG_FACT_STAMP_SCANS.with(|n|n.get()),1);
        let second=acquire_catalog_lease(&facts,&reps).unwrap();
        for _ in 0..100 {assert!(selected_capability_plan(&target,&facts).is_some());}
        assert_eq!(CATALOG_FACT_STAMP_SCANS.with(|n|n.get()),1,"no per-conversion fact scan");
        assert!(catalog_is_leased(&facts));drop(second);assert!(catalog_is_leased(&facts));
        let mut cloned=facts.clone();assert!(!catalog_is_leased(&cloned));
        cloned.storage_strategies=crate::storage_strategy::StoragePlan::default();
        assert!(selected_capability_plan(&target,&cloned).is_none());
        assert!(selected_capability_plan(&target,&facts).is_some());
        assert!(acquire_catalog_lease(&facts,&RepresentationPlan::default()).is_none(),"different representation context cannot borrow proof");
        drop(first);assert!(!catalog_is_leased(&facts));
        facts.storage_strategies=crate::storage_strategy::StoragePlan::default();
        assert!(selected_capability_plan(&target,&facts).is_none());
    }
}

#[cfg(test)]
mod typed_source_callback_header_contracts {
    use super::*;
    fn finalized(source:&str)->(Program,FactSet,RepresentationPlan,crate::signature::SignaturePlan) {
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let program=resolved.program;
        let semantic=crate::semantic_analysis::analyze_program(&program,&resolved.facts,&FactSet::default());
        let mut facts=semantic.facts;
        facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(
            &program,&semantic.usage,&resolved.facts,
        );
        let mut reps=crate::representation::plan_representations(&program,&facts);
        reps.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures=crate::signature::solve_signatures_and_provider_storage(
            &program,&mut reps,&semantic.usage,&mut facts,&program,None,
        ).into_parts().0;
        reps.source_generic_allocations=signatures.source_generic_allocations.clone();
        reps.install_hierarchy_products(&program,&signatures);
        publish_with_signature_context(&program,&program,&mut facts,&reps,&signatures);
        (program,facts,reps,signatures)
    }
    fn entry<'a>(facts:&'a FactSet,name:&str)->&'a SourceInterfaceProjectionPlan {
        facts.source_interface_projection_plans.iter().find(|p|matches!(&p.target,
            JavaType::Named{name:n,..} if n==name)).expect("actual source SAM catalogue entry")
    }
    #[test]
    fn typed_callback_copy_rechecks_signature_and_retains_creation_boundaries() {
        let source="interface Op { int get(); } class Use { static int read(){return 7;} static Op a(){return ()->1;} static Op b(){return Use::read;} static Op c(boolean yes){return yes ? (Op)(()->2) : (Op)(()->3);} }";
        let (program,facts,reps,signatures)=finalized(source);
        let plan=entry(&facts,"Op");
        assert!(plan.canonical_copy_contract.is_none(),"erased Object/Consumer capability stays conservative");
        assert!(plan.typed_callback_copy_contract.is_some(),"same typed callback header producer");
        assert!(current_header_copy_contract(&plan.owned_shape,Some(&program),Some(&signatures),&facts,&reps).is_some());
        assert!(current_header_copy_contract(&plan.owned_shape,None,None,&facts,&reps).is_none());
        assert!(current_header_copy_contract(&plan.owned_shape,Some(&program),Some(&crate::signature::SignaturePlan::default()),&facts,&reps).is_none());
        let (_,_,_,changed)=finalized("interface Op { long get(); } class Use { static Op a(){return ()->1L;} }");
        assert!(current_header_copy_contract(&plan.owned_shape,Some(&program),Some(&changed),&facts,&reps).is_none(),"same Facts/Reps cannot conceal changed actual method ABI");
        let mut changed_program=program.clone();
        let interface=changed_program.types.iter_mut().find(|ty|ty.name=="Op").unwrap();
        let method=interface.members.iter_mut().find_map(|member|match member{Member::Method(method)=>Some(method),_=>None}).unwrap();
        method.throws.push(JavaType::Named{name:"java.lang.Exception".into(),args:vec![]});
        assert!(current_header_copy_contract(&plan.owned_shape,Some(&changed_program),Some(&signatures),&facts,&reps).is_none(),"changed declared effect ABI cannot reuse creation recipe");
        assert!(selected(&plan.owned_shape,&facts).is_none());
        let mut absent=facts.clone();publish(&program,&mut absent,&reps);
        assert!(entry(&absent,"Op").typed_callback_copy_contract.is_none(),"publication without actual signatures cannot certify creations");
        let (_,native_facts,_,_)=finalized("interface Op{int get();} class NativeUse{static java.util.function.Supplier<Op> factory=()->null;}");
        assert!(entry(&native_facts,"Op").canonical_copy_contract.is_some(),"native Supplier root is not a source Op creation");
        let (assigned,assigned_facts,assigned_reps,assigned_signatures)=finalized("interface P{int get();} class Use{P out;P make(){return out=()->1;}}");
        let assigned_plan=entry(&assigned_facts,"P");
        assert!(assigned_plan.canonical_copy_contract.is_none(),"expression assignment cannot bypass typed creation evidence");
        assert!(current_header_copy_contract(&assigned_plan.owned_shape,Some(&assigned),Some(&assigned_signatures),&assigned_facts,&assigned_reps).is_some());
        for source in [
            "interface P{int get();} interface C extends P{} class First{C callback;void set(){this.callback=()->1;}} class Last{P callback;}",
            "interface P{int get();} interface C extends P{} class Last{P callback;} class First{C callback;void set(){this.callback=()->1;}}",
            "interface P{int get();} interface C<T> extends P{} class First{P callback;void set(){C<String> callback;callback=()->1;}}",
            "interface P{int get();} interface C extends P{} class First{P callback;void set(){callback=(P)(C)(()->1);}}",
            "interface P{int get();} class First{static P make(){return new P(){public int get(){return 1;}};}}",
            "interface P{int get();} class First{static P make(){return ()->{P nested=()->1;return nested.get();};}}",
            "interface P{int get();} class First{static P make(){return ()->{P nested=new P(){public int get(){return 1;}};return nested.get();};}}",
            "interface P{int get();} interface C<T> extends P{} class First{C<String> callback;P set(){return callback=()->1;}} class Last{P callback;}",
        ] {
            let (_,facts,_reps,_signatures)=finalized(source);
            assert!(entry(&facts,"P").typed_callback_copy_contract.is_none(),"unproved/ambiguous creation must remain blocked: {source}");
        }
    }
}

#[cfg(test)]
mod raw_root_header_certificate_contracts {
    use super::*;
    const SOURCE: &str = include_str!("../tests/fixtures/RawRootHeaderCertificateProbe.java");
    fn finalized() -> (
        Program,
        FactSet,
        RepresentationPlan,
        crate::signature::SignaturePlan,
        crate::source_emission::SourceEmissionPlan,
    ) {
        finalized_source(SOURCE)
    }
    fn finalized_source(
        source: &str,
    ) -> (
        Program,
        FactSet,
        RepresentationPlan,
        crate::signature::SignaturePlan,
        crate::source_emission::SourceEmissionPlan,
    ) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let program = resolved.program;
        // This fixture has complete body-bearing inputs and no declaration-
        // only summaries, matching the real single-source translation path.
        let summaries = Program::default();
        let semantic = crate::semantic_analysis::analyze_program(
            &program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &program,
            &semantic.usage,
            &resolved.facts,
        );
        let mut reps = crate::representation::plan_representations(&program, &facts);
        reps.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures = crate::signature::solve_signatures_and_provider_storage(
            &program,
            &mut reps,
            &semantic.usage,
            &mut facts,
            &program,
            None,
        )
        .into_parts()
        .0;
        reps.source_generic_allocations = signatures.source_generic_allocations.clone();
        reps.install_hierarchy_products(&program, &signatures);
        reps.record_certified_flattened_state_base_edges(&program, &summaries, &facts);
        let mut emission = crate::source_emission::SourceEmissionPlan::default();
        emission.add_program(&program);
        publish_with_signature_context_and_emission_plan(
            &program,
            &summaries,
            &mut facts,
            &reps,
            &signatures,
            &emission,
        );
        (program, facts, reps, signatures, emission)
    }
    fn owner<'a>(program: &'a Program, leaf: &str) -> &'a TypeDecl {
        let mut all = Vec::new();
        declarations(&program.types, &mut all);
        let mut matches = all
            .into_iter()
            .filter(|ty| ty.name == leaf || ty.name.ends_with(&format!(".{leaf}")));
        let selected = matches.next().unwrap();
        assert!(matches.next().is_none());
        selected
    }
    fn entry<'a>(facts: &'a FactSet, leaf: &str) -> &'a SourceInterfaceProjectionPlan {
        facts.source_interface_projection_plans.iter().find(|plan|
            matches!(&plan.target,JavaType::Named{name,..}if name==leaf||name.ends_with(&format!(".{leaf}")))).unwrap()
    }
    #[test]
    fn genuine_raw_root_copy_requires_borrowed_source_frame_and_preserves_parent_gates() {
        let (program, facts, reps, signatures, emission) = finalized();
        let root = owner(&program, "Root");
        assert_eq!(
            reps.type_representation(&root.name).unwrap().provenance(),
            crate::representation::RepresentationProvenance::ConservativeFallback,
            "the real source hierarchy's fallback strategy is not source-ownership provenance"
        );
        assert!(
            crate::representation_lowering::source_interface_canonical_header_impl_policy(
                root, &facts, &reps
            )
            .is_none()
        );
        assert!(
            !facts
                .source_interface_projection_context
                .as_ref()
                .unwrap()
                .raw_root_certificates
                .is_empty()
        );
        let parent = entry(&facts, "Parent");
        let child = entry(&facts, "Child");
        assert!(parent.canonical_copy_contract.is_some());
        assert!(selected_capability_plan(&parent.owned_shape, &facts).is_none());
        assert!(acquire_catalog_lease(&facts, &reps).is_none());
        let outer = acquire_catalog_lease_with_source_context(
            &facts,
            &reps,
            &program,
            &signatures,
            &emission,
        )
        .unwrap();
        let nested = acquire_catalog_lease(&facts, &reps).unwrap();
        assert!(selected_capability_plan(&parent.owned_shape, &facts).is_some());
        let mut erased = RustSlotShape::for_storage(JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        });
        erased.dispatch = DispatchShape::ErasedObject;
        assert!(matches!(
            crate::source_interface_erasure::plan(&child.owned_shape, &erased, &facts),
            crate::source_interface_erasure::TypedInterfaceErasure::Admitted(_)
        ));
        drop(outer);
        assert!(
            selected_capability_plan(&parent.owned_shape, &facts).is_none(),
            "an ordinary nested lease cannot extend the source-frame grant"
        );
        assert!(acquire_catalog_lease(&facts, &reps).is_none());
        drop(nested);
    }
    #[test]
    fn source_frame_replays_each_current_context_and_cannot_transfer_to_facts_or_repr_clones() {
        let (program, facts, reps, signatures, emission) = finalized();
        let omitted = crate::source_emission::SourceEmissionPlan::default();
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &program,
                &signatures,
                &omitted
            )
            .is_none()
        );
        let outer = acquire_catalog_lease_with_source_context(
            &facts,
            &reps,
            &program,
            &signatures,
            &emission,
        )
        .unwrap();
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &program,
                &signatures,
                &omitted
            )
            .is_none()
        );
        let cloned = facts.clone();
        let cloned_reps = reps.clone();
        assert!(selected_capability_plan(&entry(&cloned, "Parent").owned_shape, &cloned).is_none());
        assert!(acquire_catalog_lease(&cloned, &reps).is_none());
        assert!(acquire_catalog_lease(&facts, &cloned_reps).is_none());
        assert!(
            acquire_catalog_lease_with_source_context(
                &cloned,
                &reps,
                &program,
                &signatures,
                &omitted
            )
            .is_none()
        );
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &program,
                &crate::signature::SignaturePlan::default(),
                &emission
            )
            .is_none()
        );
        let (_, _, _, changed_signatures, _) =
            finalized_source(&SOURCE.replace("int next()", "long next()"));
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &program,
                &changed_signatures,
                &emission
            )
            .is_none(),
            "a matching owner name cannot lend a changed actual method ABI"
        );
        let mut changed = program.clone();
        fn change(types: &mut [TypeDecl]) {
            for ty in types {
                if ty.name.ends_with("Root") {
                    ty.modifiers.push(Modifier::Abstract);
                }
                for member in &mut ty.members {
                    if let Member::Type(nested) = member {
                        change(std::slice::from_mut(nested));
                    }
                }
            }
        }
        change(&mut changed.types);
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &changed,
                &signatures,
                &emission
            )
            .is_none()
        );
        let extra = crate::parser::parse_java_source("class UnrelatedHeaderContext {}").program;
        let mut expanded = program.clone();
        expanded.types.extend(extra.types);
        let mut expanded_emission = emission.clone();
        expanded_emission.add_program(&expanded);
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &expanded,
                &signatures,
                &expanded_emission
            )
            .is_some()
        );
        drop(outer);
    }
    #[test]
    fn conservative_publication_and_wrong_emission_or_mapper_do_not_certify_raw_root() {
        let (program, mut facts, reps, signatures, emission) = finalized();
        let summaries = Program::default();
        let mut mislabeled = facts.clone();
        publish_with_signature_context_and_emission_plan(
            &program,
            &program,
            &mut mislabeled,
            &reps,
            &signatures,
            &emission,
        );
        assert!(
            entry(&mislabeled, "Parent")
                .canonical_copy_contract
                .is_none(),
            "body-bearing inputs mislabeled as summaries cannot certify inherited header replay"
        );
        assert!(
            mislabeled
                .source_interface_projection_context
                .as_ref()
                .unwrap()
                .raw_root_certificates
                .is_empty(),
            "one blocked implementor prevents publishing a partial raw-root copy grant"
        );
        let leaf = owner(&program, "Leaf");
        assert!(
            mislabeled
                .source_interface_projection_context
                .as_ref()
                .unwrap()
                .copy_evidence
                .iter()
                .filter(|e| e.target == entry(&mislabeled, "Parent").target)
                .any(|e| e.blockers.iter().any(|reason| reason.contains(&leaf.name)))
        );
        publish_with_signature_context(&program, &summaries, &mut facts, &reps, &signatures);
        assert!(
            facts
                .source_interface_projection_context
                .as_ref()
                .unwrap()
                .raw_root_certificates
                .is_empty()
        );
        assert!(entry(&facts, "Parent").canonical_copy_contract.is_none());
        publish_with_signature_context_and_emission_plan(
            &program,
            &summaries,
            &mut facts,
            &reps,
            &signatures,
            &crate::source_emission::SourceEmissionPlan::default(),
        );
        assert!(entry(&facts, "Parent").canonical_copy_contract.is_none());
        let root = owner(&program, "Root");
        let interface = owner(&program, "Parent");
        let mut mapped = facts.clone();
        mapped
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: root.name.clone(),
                rust_type_name: "ForeignRoot".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                root,
                interface,
                &program,
                &mapped,
                &reps,
                &signatures,
                &emission
            )
            .is_none()
        );
    }
    #[test]
    fn raw_root_producer_rejects_bodyless_selected_method_wrong_variant_and_ambiguous_owner() {
        let (program, facts, reps, signatures, emission) = finalized();
        let root = owner(&program, "Root");
        let interface = owner(&program, "Parent");
        let mut missing_source = facts.clone();
        missing_source.type_capability_overrides.retain(|fact| {
            !(fact.provenance == crate::facts::FactProvenance::ParsedSource
                && fact.type_name == root.name)
        });
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                root,
                interface,
                &program,
                &missing_source,
                &reps,
                &signatures,
                &emission
            )
            .is_none()
        );
        let actual_source = facts
            .type_capability_overrides
            .iter()
            .find(|fact| {
                fact.provenance == crate::facts::FactProvenance::ParsedSource
                    && fact.type_name == root.name
            })
            .unwrap()
            .clone();
        let mut ambiguous_source = facts.clone();
        ambiguous_source
            .type_capability_overrides
            .push(actual_source.clone());
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                root,
                interface,
                &program,
                &ambiguous_source,
                &reps,
                &signatures,
                &emission
            )
            .is_none()
        );
        let mut false_source = missing_source.clone();
        let mut incorrect = actual_source;
        incorrect.implements.clear();
        false_source.type_capability_overrides.push(incorrect);
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                root,
                interface,
                &program,
                &false_source,
                &reps,
                &signatures,
                &emission
            )
            .is_none()
        );
        let mut foreign_source = missing_source.clone();
        let mut foreign = facts
            .type_capability_overrides
            .iter()
            .find(|fact| {
                fact.provenance == crate::facts::FactProvenance::ParsedSource
                    && fact.type_name == root.name
            })
            .unwrap()
            .clone();
        foreign.type_name = "foreign.Root".into();
        foreign_source.type_capability_overrides.push(foreign);
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                root,
                interface,
                &program,
                &foreign_source,
                &reps,
                &signatures,
                &emission
            )
            .is_none()
        );
        fn alter_origin(
            types: &mut [TypeDecl],
            replacement: Option<crate::original_java_authority::OriginalDeclarationId>,
        ) {
            for ty in types {
                if ty.name.ends_with(".Root") {
                    ty.source_names.as_mut().unwrap().original_declaration = replacement.clone();
                }
                for member in &mut ty.members {
                    if let Member::Type(nested) = member {
                        alter_origin(std::slice::from_mut(nested), replacement.clone());
                    }
                }
            }
        }
        for replacement in [
            None,
            interface
                .source_names
                .as_ref()
                .unwrap()
                .original_declaration
                .clone(),
        ] {
            let mut forged = program.clone();
            alter_origin(&mut forged.types, replacement);
            assert!(
                crate::representation_lowering::certify_emitted_closed_root_interface_header(
                    owner(&forged, "Root"),
                    owner(&forged, "Parent"),
                    &forged,
                    &facts,
                    &reps,
                    &signatures,
                    &emission
                )
                .is_none()
            );
        }
        let copied_root = root.clone();
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                &copied_root,
                interface,
                &program,
                &facts,
                &reps,
                &signatures,
                &emission
            )
            .is_none(),
            "a structurally cloned declaration is not current selected membership"
        );
        let mut changed = program.clone();
        fn erase_body(types: &mut [TypeDecl]) {
            for ty in types {
                for member in &mut ty.members {
                    match member {
                        Member::Method(method)
                            if ty.name.ends_with("Root") && method.name == "next" =>
                        {
                            method.body = None
                        }
                        Member::Type(nested) => erase_body(std::slice::from_mut(nested)),
                        _ => {}
                    }
                }
            }
        }
        erase_body(&mut changed.types);
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                owner(&changed, "Root"),
                owner(&changed, "Parent"),
                &changed,
                &facts,
                &reps,
                &signatures,
                &emission
            )
            .is_none()
        );
        let mut ambiguous = emission.clone();
        let raw = crate::item_assembly::rust_use_name_for_source_type(root);
        let foreign = crate::parser::parse_java_source(&format!("class {raw} {{}}"));
        ambiguous.add_program(&foreign.program);
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                root,
                interface,
                &program,
                &facts,
                &reps,
                &signatures,
                &ambiguous
            )
            .is_none()
        );
        // A representation with no current raw-root variant cannot borrow a
        // source owner's naming/emission certificate from another context.
        assert!(
            crate::representation_lowering::certify_emitted_closed_root_interface_header(
                root,
                interface,
                &program,
                &facts,
                &RepresentationPlan::default(),
                &signatures,
                &emission
            )
            .is_none()
        );
    }

    #[test]
    fn inherited_default_contract_is_replayed_from_actual_emitted_owner() {
        let source = SOURCE.replace(
            "interface Parent { int next(); }",
            "interface Parent { int next(); default int twice(){return next()+next();} }",
        );
        let (program, facts, reps, signatures, emission) = finalized_source(&source);
        assert!(entry(&facts, "Parent").canonical_copy_contract.is_some());
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &program,
                &signatures,
                &emission
            )
            .is_some()
        );
        let mut changed = program.clone();
        fn change_default(types: &mut [TypeDecl]) {
            for ty in types {
                for member in &mut ty.members {
                    match member {
                        Member::Method(method) if method.name == "twice" => {
                            method.throws.push(JavaType::Named {
                                name: "java.lang.Exception".into(),
                                args: vec![],
                            })
                        }
                        Member::Type(nested) => change_default(std::slice::from_mut(nested)),
                        _ => {}
                    }
                }
            }
        }
        change_default(&mut changed.types);
        assert!(
            acquire_catalog_lease_with_source_context(
                &facts,
                &reps,
                &changed,
                &signatures,
                &emission
            )
            .is_none(),
            "changed selected default declaration cannot replay its old header recipe"
        );
    }
}
