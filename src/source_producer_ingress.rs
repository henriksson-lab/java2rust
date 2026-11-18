//! Owning concrete SOURCE reference -> emitted result-only producer vtable.
//! Physical evidence does not grant Java generic assignability or unchecked casts.
use crate::{facts::FactSet, java_ir::{JavaType, Member, Program, TypeDecl},
    representation::RepresentationPlan, signature::SignaturePlan,
    slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape}};

#[derive(Clone, Debug)]
pub(crate) struct SourceProducerIngressPlan {
    source: RustSlotShape,
    target: RustSlotShape,
    actual_interface: JavaType,
    source_header: String,
    target_header: String,
    source_snapshot: TypeDecl,
    interface_snapshot: TypeDecl,
    interface_signature: crate::signature::MethodSignaturePlan,
    implementation_signatures: Vec<crate::signature::MethodSignaturePlan>,
}
impl SourceProducerIngressPlan {
    pub(crate) fn source(&self) -> &RustSlotShape { &self.source }
    pub(crate) fn target(&self) -> &RustSlotShape { &self.target }
    pub(crate) fn actual_interface(&self) -> &JavaType { &self.actual_interface }
    pub(crate) fn source_header(&self) -> &str { &self.source_header }
    pub(crate) fn target_header(&self) -> &str { &self.target_header }
    pub(crate) fn source_declaration(&self) -> &TypeDecl { &self.source_snapshot }
    pub(crate) fn interface_declaration(&self) -> &TypeDecl { &self.interface_snapshot }
    /// Input is the already evaluated required original owning header. This
    /// consumes/copies no Java payload and invokes no callback. Caller controls
    /// liveness header copies, nullable mapping, and completion propagation.
    pub(crate) fn emit_from(&self, original_header: &str) -> String {
        format!("std::convert::Into::<{}>::into({original_header})", self.target_header)
    }
    pub(crate) fn matches_current(&self, program: &Program, facts: &FactSet,
        reps: &RepresentationPlan, signatures: &SignaturePlan) -> bool {
        let Some(source) = unique_owner(program, &self.source_snapshot.name) else { return false; };
        let Some(interface) = unique_owner(program, &self.interface_snapshot.name) else { return false; };
        if source != &self.source_snapshot || interface != &self.interface_snapshot { return false; }
        let Some(next) = plan_physical(&self.source, &self.target, program, facts, reps, signatures) else { return false; };
        next.source_header == self.source_header && next.target_header == self.target_header
            && next.actual_interface == self.actual_interface
            && next.interface_signature == self.interface_signature
            && next.implementation_signatures == self.implementation_signatures
    }
}
fn unique_owner<'a>(program: &'a Program, name: &str) -> Option<&'a TypeDecl> {
    fn collect<'a>(types: &'a [TypeDecl], name: &str, out: &mut Vec<&'a TypeDecl>) {
        for ty in types {
            if ty.name == name { out.push(ty); }
            for member in &ty.members { if let Member::Type(inner) = member {
                collect(std::slice::from_ref(inner), name, out);
            } }
        }
    }
    let mut found = Vec::new(); collect(&program.types, name, &mut found);
    (found.len() == 1).then(|| found[0])
}
/// Only physical vtable construction authority. Callers MUST separately prove
/// the selected Java assignment/cast, lexical TYPE selection, and both actual
/// SOURCE emission memberships. In particular equal erased Rust types do not
/// allow Producer<String> -> Producer<Integer> assignment.
pub(crate) fn plan_physical(actual: &RustSlotShape, target: &RustSlotShape,
    program: &Program, facts: &FactSet, reps: &RepresentationPlan,
    signatures: &SignaturePlan) -> Option<SourceProducerIngressPlan> {
    if actual.ownership != OwnershipShape::Owned || target.ownership != OwnershipShape::Owned
        || actual.dispatch != DispatchShape::Concrete || actual.view != ViewShape::Native
    { return None; }
    let JavaType::Named { name, args } = crate::types::without_nullable(&actual.java_ty) else { return None; };
    if !args.is_empty() { return None; }
    let owner = reps.current_source_owner_in_program(name, facts, program)?;
    let JavaType::Named { name: nominal, args: nominal_args } = crate::types::without_nullable(actual.nominal_java_type()) else { return None; };
    if !nominal_args.is_empty() || reps.current_source_owner_in_program(nominal, facts, program)? != owner { return None; }
    let source = unique_owner(program, owner)?;
    let recipe = crate::source_callbacks::source_producer_header_recipe_for_slot(
        target, program, facts, reps, signatures)?;
    let interface = recipe.declaration.declaration();
    let endpoint = crate::representation_lowering::source_producer_from_endpoint(
        source, interface, program, facts, reps, signatures)?;
    if endpoint.target_header != recipe.header.owned_rust_type { return None; }
    let mut required = actual.clone(); required.java_ty = crate::types::without_nullable(&actual.java_ty).clone();
    required.nominal_java_ty = Some(crate::types::without_nullable(actual.nominal_java_type()).clone());
    let rendered = crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &required, facts, reps));
    if rendered != endpoint.source_header { return None; }
    let mut produced = recipe.header.owned_shape;
    if actual.optional_element_type().is_some() {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
    }
    Some(SourceProducerIngressPlan { source: actual.clone(), target: produced,
        actual_interface: endpoint.actual_interface, source_header: endpoint.source_header,
        target_header: endpoint.target_header, source_snapshot: source.clone(),
        interface_snapshot: interface.clone(), interface_signature: recipe.header.signature,
        implementation_signatures: endpoint.implementation_signatures })
}
/// Bounded invariant/unbounded-wildcard assignment tier. More complex capture
/// and checked/raw-cast authority stays with the existing selected caller.
pub(crate) fn plan_exact_assignment(actual: &RustSlotShape, target: &RustSlotShape,
    program: &Program, facts: &FactSet, reps: &RepresentationPlan,
    signatures: &SignaturePlan) -> Option<SourceProducerIngressPlan> {
    let plan = plan_physical(actual, target, program, facts, reps, signatures)?;
    let JavaType::Named { args: declared, .. } = &plan.actual_interface else { return None; };
    let JavaType::Named { args: wanted, .. } = crate::types::without_nullable(target.nominal_java_type()) else { return None; };
    if !wanted.is_empty() && (wanted.len() != declared.len() || !wanted.iter().zip(declared)
        .all(|(wanted, actual)| wanted == actual || matches!(wanted, JavaType::Wildcard(None)))) { return None; }
    Some(plan)
}

#[cfg(test)]
#[path = "source_producer_ingress_tests.rs"]
mod tests;
