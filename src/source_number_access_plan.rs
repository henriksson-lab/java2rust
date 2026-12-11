//! Number operation ABI completion. Ancestry eligibility is not a positive
//! registration certificate; only original owner/backend + emitted companions
//! can produce that stronger receipt.
use super::*;
use crate::original_java_authority::{OriginalDeclarationId, OriginalHierarchyRelation, OriginalHierarchySelectedOwner};
use crate::source_emission::SourceCallableEmissionInventory;

#[derive(Clone, Debug)]
struct TypedOriginalNativeNumber {
    owner: crate::java_ir::SourceTypeNames,
    ancestry: Vec<OriginalDeclarationId>,
    backend: &'static str,
}
#[derive(Clone, Debug)]
enum NumberOperationEmission {
    Source {
        operation: &'static str,
        declaration: crate::java_signature::JavaCallableKey,
        rust_owner: String,
        rust_name: String,
        return_type: Option<RustType>,
        where_bounds: Vec<String>,
    },
    NativeDefault { operation: &'static str, recipe: &'static str },
    MaterializedNativeDefault {
        origin: crate::java_ir::MaterializedNumberDefaultOrigin,
        emitted: Box<NumberOperationEmission>,
    },
}
/// Private construction: this receipt exists only after the corresponding
/// completed item has been appended. It grants no allocation/copy permission.
#[derive(Clone, Debug)]
pub(super) struct SourceNumberAccessEmissionReceipt {
    original: TypedOriginalNativeNumber,
    header: RustType,
    operations: Vec<NumberOperationEmission>,
    impl_parameters: Vec<String>,
    where_bounds: Vec<String>,
    placement: crate::storage_strategy::StoragePlacement,
}
impl SourceNumberAccessEmissionReceipt {
    pub(super) fn header(&self) -> &RustType { &self.header }
    pub(super) fn original_owner(&self) -> &crate::java_ir::SourceTypeNames { &self.original.owner }
    pub(super) fn placement(&self) -> crate::storage_strategy::StoragePlacement { self.placement }
    pub(super) fn compiled_local_projection_arm(&self) -> Option<String> {
        // Any dispatch requires one concrete Rust header. A generic declaration
        // does not certify the TypeId or operations of an arbitrary instance.
        if !self.impl_parameters.is_empty() || !self.placement.shared() || !self.placement.is_implemented() {
            return None;
        }
        let header = emit::emit_type(&self.header);
        Some(format!(
            "    if let Some(original) = value.downcast_ref::<{header}>() {{ return Some(JavaLocalNumber::from_source(<{header} as std::clone::Clone>::clone(original))); }}"
        ))
    }

    pub(super) fn descriptor_identity(&self) -> String {
        use sha2::Digest;
        let mut digest = sha2::Sha256::new();
        digest.update(format!("source-number-access/v1|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            self.original, self.header, self.operations, self.impl_parameters, self.where_bounds, self.placement));
        format!("{:x}", digest.finalize())
    }
}
pub(super) struct SourceNumberAccessAppend {
    pub(super) emitted: bool,
    pub(super) receipt: Option<SourceNumberAccessEmissionReceipt>,
}
struct SourceNumberAccessEmissionPlan {
    item: String,
    receipt: Option<SourceNumberAccessEmissionReceipt>,
    // The exact ABI/classification stays inspectable even when a legacy raw
    // entry cannot publish owned native membership authority.
    operations: Vec<NumberOperationEmission>,
}

fn native_backend_selected(facts: &FactSet) -> bool {
    let names = ["java.lang.Number", "Number"];
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    // This is the canonical backend selected by an owned CLASS hierarchy
    // receipt, not the lexical meaning of an unrelated simple `Number`.
    // All explicit backend overrides below remain vetoes under either key.
    if !effective.allows_platform_hierarchy_fallback("java.lang.Number")
        || names.iter().any(|name| facts.hierarchy_overrides.iter().any(|fact|
            fact.type_name == *name && fact.provenance == crate::facts::FactProvenance::UserOverride)
        || effective.external_crate_rust_type_name_for(name).is_some()
        || effective.external_rust_crate_mapping_pack_for_type(name).is_some()) { return false; }
    let selected_member = |owner: Option<&str>, name: &str| owner.is_some_and(|owner| names.contains(&owner))
        && crate::java_number_plan::NUMBER_CONVERSIONS.iter().any(|operation|
            name == operation.java_name || name == operation.rust_name);
    !facts.facade_abi_facts.iter().any(|fact| selected_member(Some(fact.key.owner_type()), fact.key.member_name()))
        && !facts.external_crate_api_mapping_facts.iter().any(|fact| selected_member(Some(&fact.receiver_type), &fact.method_name))
        && !facts.external_api_effect_facts.iter().any(|fact| fact.provenance == crate::facts::FactProvenance::UserOverride
            && selected_member(fact.receiver_type.as_deref(), &fact.method_name))
        && !facts.external_rust_result_facts.iter().any(|fact| fact.provenance == crate::facts::FactProvenance::UserOverride
            && selected_member(fact.receiver_type.as_deref(), &fact.method_name))
        && !facts.external_rust_return_type_facts.iter().any(|fact| fact.provenance == crate::facts::FactProvenance::UserOverride
            && selected_member(fact.receiver_type.as_deref(), &fact.method_name))
}
fn all_declarations(program: &Program) -> Vec<&TypeDecl> {
    fn visit<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
        out.push(ty);
        for member in &ty.members { if let Member::Type(child) = member { visit(child, out); } }
    }
    let mut out = Vec::new();
    for ty in &program.types { visit(ty, &mut out); }
    out
}
fn exact_saved_type<'a>(
    prepared: &'a crate::original_string_type_binding::PreparedOriginalTypeUnits,
    names: &crate::java_ir::SourceTypeNames,
) -> Option<(&'a Program, &'a TypeDecl)> {
    let mut matches = prepared.units().iter().flat_map(|unit|
        all_declarations(unit).into_iter().map(move |ty| (unit, ty)))
        .filter(|(_, ty)| ty.source_names.as_ref() == Some(names));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}
fn typed_original_native_number(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<TypedOriginalNativeNumber> {
    if !native_backend_selected(ctx.facts) || !ctx.source_emission.contains_declaration(ty)
        || !ctx.representations.matches_current_source_identity(ty, ctx.facts) { return None; }
    let prepared = ctx.prepared_original_types?;
    if !prepared.matches_current_declaration_census(ctx.support_local_type_program) { return None; }
    let scope = prepared.hierarchy_owner_scope()?;
    let owner = ty.source_names.as_ref()?.clone();
    let mut current = ty;
    let mut ancestry = Vec::new();
    loop {
        let names = current.source_names.as_ref()?;
        let id = names.original_declaration.as_ref()?;
        if ancestry.contains(id) { return None; }
        ancestry.push(id.clone());
        if !ctx.representations.matches_current_source_identity(current, ctx.facts) { return None; }
        let (unit, saved) = exact_saved_type(prepared, names)?;
        if saved.kind != current.kind || saved.type_params.len() != current.type_params.len()
            || saved.modifiers != current.modifiers { return None; }
        let original_edge = crate::parser::parse_hierarchy_type(saved.extends.as_deref()?);
        match scope.selected_owner(unit, saved, OriginalHierarchyRelation::Extends, 0, &original_edge)? {
            OriginalHierarchySelectedOwner::Class { canonical, binary, module }
                if canonical == "java.lang.Number" && binary == "java.lang.Number" && module == "java.base" => {
                    // Current spelling may be bound, but must still select the
                    // same admitted native backend and no source declaration.
                    let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(current.extends.as_deref()?) else { return None; };
                    if !args.is_empty() || name != "java.lang.Number" { return None; }
                    // This branch already owns the exact JDK Class/module
                    // selection. Compatibility leaf lookup would incorrectly
                    // capture an unrelated p.Number. Only an exact current
                    // source identity for that qualified owner can veto it.
                    if all_declarations(ctx.support_local_type_program).iter().any(|source|
                        source.name == name || source.source_names.as_ref().is_some_and(|identity|
                            identity.canonical == name || identity.binary == name))
                    { return None; }
                    return Some(TypedOriginalNativeNumber { owner, ancestry, backend: "java.base/java.lang.Number/JavaNumberAccess-v1" });
                }
            OriginalHierarchySelectedOwner::Source { canonical, binary, declaration } => {
                let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(current.extends.as_deref()?) else { return None; };
                let parent = crate::inherited_members::find_type_decl_for_owner_context(ctx.support_local_type_program, &current.name, &name)?;
                let identity = parent.source_names.as_ref()?;
                if &identity.canonical != canonical || &identity.binary != binary
                    || identity.original_declaration.as_ref() != Some(declaration) { return None; }
                current = parent;
            }
            _ => return None,
        }
    }
}
fn primitive_type(operation: crate::java_number_plan::NumberConversion) -> RustType {
    match operation.primitive {
        PrimitiveType::Byte => RustType::I8, PrimitiveType::Short => RustType::I16,
        PrimitiveType::Int => RustType::I32, PrimitiveType::Long => RustType::I64,
        PrimitiveType::Float => RustType::F32, PrimitiveType::Double => RustType::F64,
        _ => unreachable!("Number conversion inventory contains only numeric primitives"),
    }
}
fn original_operation_matches(owner: &TypeDecl, method: &MethodDecl, operation: crate::java_number_plan::NumberConversion, ctx: LowerCtx<'_>) -> bool {
    let Some(prepared) = ctx.prepared_original_types else { return false; };
    let Some(id) = method.original_type_context.as_ref().and_then(|context| context.named_declaration_at(method.span, "method_declaration")) else { return false; };
    let Some(saved) = prepared.selected_original_method(id) else { return false; };
    saved.owner.source_names == owner.source_names && operation.matches(saved.method)
        && saved.method.body.is_some()
}
/// Reparse immutable original parser bytes, never a mutated prepared class.
/// The source syntax itself grants no native authority: caller must already
/// own the typed Class/backend ancestry. Cache one parse per original unit.
fn original_written_ancestry(proof: &TypedOriginalNativeNumber) -> Option<Vec<TypeDecl>> {
    let mut units: Vec<(std::sync::Arc<str>, Program)> = Vec::new();
    let mut owners = Vec::new();
    for id in &proof.ancestry {
        let source = id.original_source_arc();
        let index = if let Some(index) = units.iter().position(|(old, _)|
            std::sync::Arc::ptr_eq(old, &source) || old == &source) { index } else {
            let parsed = crate::parser::parse_java_source(&source);
            if parsed.diagnostics.has_errors() { return None; }
            units.push((source, parsed.program)); units.len() - 1
        };
        let mut matching = all_declarations(&units[index].1).into_iter().filter(|owner|
            owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(id));
        let owner = matching.next()?;
        if matching.next().is_some() { return None; }
        owners.push(owner.clone());
    }
    Some(owners)
}
fn original_narrow_override_absent(owners: &[TypeDecl], operation: crate::java_number_plan::NumberConversion) -> bool {
    !owners.iter().any(|owner| owner.members.iter().any(|member|
        matches!(member, Member::Method(method) if method.name == operation.java_name && method.params.is_empty())))
}
/// The recipe contains a virtual intValue declaration slot, not a static
/// call to a guessed implementation. It must belong to this declared owner's
/// source ancestry; current emitted H chooses the most-derived actual accessor.
fn recipe_int_value_selected(owner: &TypeDecl, call: &crate::java_ir::ResolvedCall, ctx: LowerCtx<'_>) -> bool {
    let declarations = all_declarations(ctx.support_local_type_program);
    let exact = |name: &str| {
        let mut matching = declarations.iter().copied().filter(|ty| ty.name == name
            || ty.source_names.as_ref().is_some_and(|id| id.canonical == name || id.binary == name));
        let first = matching.next()?; matching.next().is_none().then_some(first)
    };
    let Some(selected_owner) = exact(&call.declaring_type) else { return false; };
    let mut current = owner;
    let mut seen = Vec::new();
    loop {
        let identity = (current.name.clone(), current.source_names.clone(), current.span);
        if seen.contains(&identity) { return false; } seen.push(identity);
        let same = match (&current.source_names, &selected_owner.source_names) {
            (Some(left), Some(right)) => left == right,
            (None, None) => current.name == selected_owner.name && current.span == selected_owner.span
                && current.compiler_anonymous_origin == selected_owner.compiler_anonymous_origin,
            _ => false,
        };
        if same { break; }
        let Some(edge) = current.extends.as_deref() else { return false; };
        let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(edge) else { return false; };
        let Some(parent) = exact(&name) else { return false; }; current = parent;
    }
    let mut methods = selected_owner.members.iter().filter_map(|member| match member {
        Member::Method(method) if crate::java_number_plan::NUMBER_CONVERSIONS[0].matches(method)
            && crate::java_signature::source_method_rust_name(method) == call.rust_name => Some(method),
        _ => None,
    });
    methods.next().is_some() && methods.next().is_none()
}
impl SourceNumberAccessEmissionPlan {
    fn complete(ty: &TypeDecl, ctx: LowerCtx<'_>, inventory: &SourceCallableEmissionInventory,
        runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<Self> {
        if !matches!(ty.kind, TypeKind::Class | TypeKind::Record)
            || ty.modifiers.contains(&Modifier::Abstract)
            || !ctx.source_emission.contains_declaration(ty)
            || !crate::java_number_plan::source_type_extends_native_number(ty, ctx.support_local_type_program, ctx.facts) { return None; }
        let placement = source_shared_storage_placement(&ty.name, ctx);
        if !placement.shared() || !placement.is_implemented() { return None; }
        let target = placement.wrap(rust_use_name_for_source_type(ty));
        let parameters = crate::item_assembly::rust_impl_params_for_source_type(ty, ctx.support_local_type_program, Some(ctx.representations));
        let prefix = if parameters.is_empty() { "impl".into() } else { format!("impl<{}>", parameters.join(", ")) };
        let mut bounds = vec![format!("{target}: 'static")];
        let mut operations = Vec::new();
        let mut methods = Vec::new();
        let mut proof = typed_original_native_number(ty, ctx);
        let original_owners = proof.as_ref().and_then(original_written_ancestry);
        if proof.is_some() && original_owners.is_none() { proof = None; }
        for operation in crate::java_number_plan::NUMBER_CONVERSIONS {
            let direct = ty.members.iter().filter_map(|member| match member {
                Member::Method(method) if operation.matches(method) => Some((ty, method)), _ => None,
            }).collect::<Vec<_>>();
            let candidates = if direct.is_empty() {
                crate::inherited_members::inherited_instance_method_refs_for_type(ty, ctx.support_local_type_program)
                    .into_iter().filter(|entry| operation.matches(entry.method()))
                    .map(|entry| (entry.declaring_ty(), entry.method())).collect::<Vec<_>>()
            } else { direct };
            let (owner, method) = match candidates.as_slice() {
                [] if operation.has_native_default => {
                    if proof.is_some() && !original_owners.as_ref().is_some_and(|owners|
                        original_narrow_override_absent(owners, operation)) { return None; }
                    operations.push(NumberOperationEmission::NativeDefault { operation: operation.java_name,
                        recipe: "JavaNumberAccess-v1/checked-intValue/narrow" });
                    continue;
                }
                [(owner, method)] => (*owner, *method),
                _ => return None,
            };
            let key = crate::java_signature::JavaCallableKey::source_method_for_type(owner, method);
            let emitted = inventory.exact_companion(&key, &[])?;
            let call = source_protocol_method_call_from_emission(ty, owner, method, Vec::new(), &[], inventory, ctx)?;
            if call.source_ok_type != primitive_type(operation) { return None; }
            let source_emission = NumberOperationEmission::Source {
                operation: operation.java_name, declaration: key, rust_owner: emitted.rust_owner.clone(), rust_name: emitted.rust_name.clone(),
                return_type: emitted.return_type.clone(), where_bounds: emitted.where_bounds.clone(),
            };
            if method.modifiers.iter().any(|modifier| matches!(modifier, Modifier::MaterializedNumberDefault(_))) {
                let (origin, selected_int) = crate::java_number_plan::materialized_number_default_call(owner, method, operation)?;
                if !recipe_int_value_selected(owner, selected_int, ctx) { return None; }
                if proof.is_some() && !original_owners.as_ref().is_some_and(|owners|
                    original_narrow_override_absent(owners, operation)) { return None; }
                operations.push(NumberOperationEmission::MaterializedNativeDefault { origin: origin.clone(), emitted: Box::new(source_emission) });
            } else {
                if !original_operation_matches(owner, method, operation, ctx) { proof = None; }
                operations.push(source_emission);
            }
            for bound in &call.where_bounds { if !bounds.contains(bound) { bounds.push(bound.clone()); } }
            methods.push(format!("fn {}_result(&self) -> Result<{}, JavaException> {{ {} }}", operation.rust_name,
                operation.rust_type, runtime_fragments.render_expr(&call.checked_call)));
        }
        let receipt = proof.map(|original| SourceNumberAccessEmissionReceipt {
            original, header: shared_storage_handle_rust_type(ty, ctx), operations: operations.clone(),
            impl_parameters: parameters, where_bounds: bounds.clone(), placement,
        });
        let item = format!("{prefix} JavaNumberAccess for {target} where {} {{\n{}\nfn number_class(&self) -> JavaClass<()> {{ JavaClass::literal({:?}) }}\nfn number_original_reference(&self) -> Box<dyn std::any::Any> {{ Box::new(std::clone::Clone::clone(self)) }}\nfn number_original_reference_borrow(&self) -> &dyn std::any::Any {{ self }}\n}}\n{prefix} JavaNumberInstanceOf for {target} where {} {{fn java_is_number(&self) -> bool {{true}}}}",
            bounds.join(", "), methods.join("\n"), source_object_java_class_name(ty, ctx), bounds.join(", "));
        Some(Self { item, receipt, operations })
    }
}
/// The sole publication point: certificate cannot escape before its trait
/// implementation item is appended. Legacy eligibility can emit a verified ABI
/// but never becomes a positive registration proof without original authority.
pub(super) fn append(ty: &TypeDecl, ctx: LowerCtx<'_>, inventory: &SourceCallableEmissionInventory,
    file: &mut RustFile, runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> SourceNumberAccessAppend {
    let completed = runtime_fragments.transaction(|fragments| SourceNumberAccessEmissionPlan::complete(ty, ctx, inventory, fragments));
    let Some(completed) = completed else { return SourceNumberAccessAppend { emitted: false, receipt: None }; };
    file.items.push(RustItem::Raw(completed.item));
    SourceNumberAccessAppend { emitted: true, receipt: completed.receipt }
}

#[cfg(test)]
#[path = "source_number_access_tests.rs"]
mod tests;
