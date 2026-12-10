//! Checked Object calls on authenticated immutable generic SOURCE fields.

use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    java_ir::{Expr, JavaType, Member, Modifier, Program, TypeDecl},
    original_java_authority::{FieldReceiverRole, InvocationMode, OriginalCallSiteId,
        OriginalJavaTypeSelection, ReceiverRole, source_declaration_sites},
    original_string_type_binding::{PreparedConstructorBodyScope, PreparedOriginalTypeReplay},
};

const OBJECT: &str = "java.lang.Object";
const OBJECT_ERASURE: &str = "Ljava/lang/Object;";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation { Equals, HashCode }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Catalog(Vec<(OriginalCallSiteId, Operation)>);

fn call_parts(expr: &Expr) -> Option<(&Expr, &[Expr], &OriginalCallSiteId, Operation)> {
    let Expr::Call { receiver: Some(receiver), name, args, origin, type_args, .. } = expr else { return None; };
    if !type_args.is_empty() { return None; }
    let operation = match (name.as_str(), args.len()) {
        ("equals", 1) => Operation::Equals,
        ("hashCode" | "hash_code", 0) => Operation::HashCode,
        _ => return None,
    };
    Some((receiver, args, origin.original_site()?, operation))
}

impl Operation {
    fn descriptor(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Equals => ("equals", "(Ljava/lang/Object;)Z", "Z"),
            Self::HashCode => ("hashCode", "()I", "I"),
        }
    }

    fn default_backend(self, facts: &FactSet) -> bool {
        let (name, _, _) = self.descriptor();
        crate::native_operation_backend::default_owner(OBJECT, facts)
            && crate::native_operation_backend::default_member(OBJECT, name,
                usize::from(self == Self::Equals), &[], facts)
    }
}

impl Catalog {
    pub(crate) fn extend_from(&mut self, other: Self) {
        for entry in other.0 {
            if !self.0.contains(&entry) { self.0.push(entry); }
        }
    }

    pub(crate) fn operation(&self, expr: &Expr, facts: &FactSet) -> Option<Operation> {
        let (_, _, site, operation) = call_parts(expr)?;
        (operation.default_backend(facts)
            && self.0.iter().any(|(original, expected)| original == site && *expected == operation))
            .then_some(operation)
    }
}

fn observe(
    owner: &TypeDecl,
    expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> Option<(OriginalCallSiteId, Operation)> {
    let (receiver, args, site, operation) = call_parts(expr)?;
    if !operation.default_backend(facts) { return None; }
    let names = owner.source_names.as_ref()?;
    let selection = scope.method_selection(owner, expr).ok().flatten()?;
    let selected = selection.original_selection();
    let (name, descriptor, result) = operation.descriptor();
    if selected.target_binary_owner() != OBJECT || selected.target_module() != "java.base"
        || selected.target_origin() != "CLASS" || selected.receiver_role() != ReceiverRole::Expression
        || selected.invocation_mode() != InvocationMode::Virtual || selected.java_name() != name
        || selected.declared_erasure_descriptor() != descriptor || selected.instantiated_descriptor() != descriptor
        || selected.invocation_result_descriptor() != result || selected.declared_varargs()
    {
        return None;
    }
    let field_use = scope.field_selection_in_context(owner, selected.context(), receiver).ok().flatten()?;
    let field = field_use.original_selection();
    if field.target_origin() != "SOURCE_DECLARED"
        || field.target_source_owner() != names.original_declaration.as_ref()
        || field.is_volatile() || field.is_static() || !field.can_view_as_declared_storage()
        || field.declared_type() != field.use_type()
        || field.declared_erasure_descriptor() != OBJECT_ERASURE || field.use_erasure_descriptor() != OBJECT_ERASURE
        || !["PUBLIC", "FINAL"].iter().all(|wanted| field.modifiers().iter().any(|flag| flag == wanted))
    {
        return None;
    }
    let declared = owner.members.iter().find_map(|member| {
        let Member::Field(declared) = member else { return None; };
        (declared.original_type_use.as_ref().map(|origin| origin.declaration()) == field.target_source_declaration())
            .then_some(declared)
    })?;
    let JavaType::Named { name, args: parameters } = &declared.ty else { return None; };
    if !parameters.is_empty() || !owner.type_params.contains(name)
        || !declared.modifiers.contains(&Modifier::Public) || !declared.modifiers.contains(&Modifier::Final)
        || !matches!(field.declared_type(), OriginalJavaTypeSelection::TypeVariable { identity }
            if identity == &format!("{}:{name}", names.binary))
    {
        return None;
    }
    if let [peer] = args {
        let peer = scope.field_selection_in_context(owner, selected.context(), peer).ok().flatten()?;
        let peer = peer.original_selection();
        if peer.target_source_declaration() != field.target_source_declaration()
            || peer.receiver_role() != FieldReceiverRole::Value || peer.can_view_as_declared_storage()
            || !matches!(peer.use_type(), OriginalJavaTypeSelection::TypeVariable { identity }
                if identity == "#OTHER::<captured wildcard>")
        {
            return None;
        }
    }
    Some((site.clone(), operation))
}

pub(crate) fn collect(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    world: &WorldPlan,
) -> Catalog {
    if world.is_jvm() { return Catalog::default(); }
    let Some(prepared) = prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else { return Catalog::default(); };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return Catalog::default(); };
    let mut proven = Vec::new();
    for declaration in source_declaration_sites(program) {
        let owner = declaration.owner();
        if owner.type_params.is_empty() { continue; }
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    if let Some(operation) = observe(owner, expr, &scope, facts) { proven.push(operation); }
                });
            }
        }
    }
    Catalog(proven)
}
