//! Selected erased Comparable operations on inherited generic fields.

use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    instantiated_native_ancestry::{BinderId, BinderOwner, BoundHierarchy, BoundOwner, BoundType},
    java_ir::{Expr, JavaType, Member, Modifier, Program, SourceTypeNames, TypeDecl},
    original_java_authority::{FieldReceiverRole, InvocationMode, OriginalCallSiteId,
        OriginalDeclarationId, OriginalExecutableContext, OriginalHierarchySelectedOwner, OriginalJavaTypeSelection,
        OriginalSelectedTypeOrigin, ReceiverRole, source_declaration_sites},
    original_string_type_binding::{
        MemberTypePosition, PreparedConstructorBodyScope, PreparedMemberTypeTransportScope,
        PreparedOriginalTypeReplay, named_executable_context,
    },
};

const COMPARABLE: &str = "java.lang.Comparable";
const COMPARABLE_ERASURE: &str = "Ljava/lang/Comparable;";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Catalog {
    fields: Vec<Call>,
    raw: Vec<RawCall>,
    bridges: Vec<SourceComparisonBridge>,
}

#[derive(Clone, Debug)]
pub(crate) struct RawCall {
    site: OriginalCallSiteId,
    receiver: RawReceiver,
    expression: Expr,
    pub(crate) left_producer: Option<OriginalDeclarationId>,
    pub(crate) right_producer: Option<OriginalDeclarationId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum RawReceiver {
    Cast(crate::original_java_authority::OriginalTypeOperationSiteId),
    Formal(usize),
}

impl RawCall {
    pub(crate) fn direct_formal(&self) -> Option<usize> {
        match self.receiver {
            RawReceiver::Formal(ordinal) => Some(ordinal),
            RawReceiver::Cast(_) => None,
        }
    }

    pub(crate) fn operands<'a>(&self, expr: &'a Expr, facts: &FactSet) -> Option<(&'a Expr, &'a Expr)> {
        match self.receiver {
            RawReceiver::Cast(_) => raw_operands(expr, facts),
            RawReceiver::Formal(_) => operands(expr).map(|(left, right, _)| (left, right)),
        }
    }
}

impl PartialEq for RawCall {
    fn eq(&self, other: &Self) -> bool {
        self.site == other.site && self.receiver == other.receiver
            && self.left_producer == other.left_producer && self.right_producer == other.right_producer
            && crate::original_java_authority::exact_expr_image(&self.expression, &other.expression)
    }
}

impl Eq for RawCall {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceComparisonBridge {
    declaration: OriginalDeclarationId,
    owner: SourceTypeNames,
    pub(crate) parent: SourceTypeNames,
    pub(crate) fields: Vec<OriginalDeclarationId>,
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Call {
    site: OriginalCallSiteId,
    owner: SourceTypeNames,
    binder: String,
    pub(crate) parent: SourceTypeNames,
    pub(crate) field: OriginalDeclarationId,
}

fn operands(expr: &Expr) -> Option<(&Expr, &Expr, &OriginalCallSiteId)> {
    let Expr::Call { receiver: Some(left), name, args, origin, type_args, .. } = expr else { return None; };
    let [right] = args.as_slice() else { return None; };
    if !matches!(name.as_str(), "compareTo" | "compare_to") || !type_args.is_empty() {
        return None;
    }
    Some((left, right, origin.original_site()?))
}

fn backend_current(facts: &FactSet) -> bool {
    crate::native_operation_backend::default_owner(COMPARABLE, facts)
        && crate::native_operation_backend::default_member(COMPARABLE, "compareTo", 1, &[], facts)
}

/// This recognition can request a refusal, but it never grants execution.
pub(crate) fn raw_operands<'a>(expr: &'a Expr, facts: &FactSet) -> Option<(&'a Expr, &'a Expr)> {
    let Expr::Call { receiver: Some(receiver), name, args, type_args, resolved, .. } = expr else {
        return None;
    };
    let [right] = args.as_slice() else { return None; };
    let Expr::Cast { ty: JavaType::Named { name: cast_owner, args: cast_args }, expr: left, .. } =
        receiver.as_ref() else { return None; };
    if !matches!(name.as_str(), "compareTo" | "compare_to") || !type_args.is_empty()
        || !cast_args.is_empty() || !backend_current(facts)
        || (cast_owner != COMPARABLE && !(cast_owner == "Comparable"
            && (resolved.as_ref().is_some_and(|resolved| resolved.declaring_type == COMPARABLE)
                || !crate::effective_facts::EffectiveFacts::new(facts)
                    .has_parsed_source_type_capability_for_name(cast_owner))))
    {
        return None;
    }
    Some((left, right))
}

impl Catalog {
    pub(crate) fn extend_from(&mut self, other: Self) {
        for call in other.fields {
            if !self.fields.contains(&call) { self.fields.push(call); }
        }
        for call in other.raw {
            if !self.raw.contains(&call) { self.raw.push(call); }
        }
        for bridge in other.bridges {
            if !self.bridges.contains(&bridge) { self.bridges.push(bridge); }
        }
    }

    pub(crate) fn source_bridge(
        &self,
        owner: &TypeDecl,
        method: &crate::java_ir::MethodDecl,
        facts: &FactSet,
    ) -> Option<&SourceComparisonBridge> {
        if !backend_current(facts) {
            return None;
        }
        let names = owner.source_names.as_ref()?;
        let declaration = method
            .original_type_context
            .as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        let mut bridges = self
            .bridges
            .iter()
            .filter(|bridge| &bridge.owner == names && &bridge.declaration == declaration);
        let bridge = bridges.next()?;
        bridges.next().is_none().then_some(bridge)
    }

    pub(crate) fn call(&self, expr: &Expr, facts: &FactSet) -> Option<&Call> {
        let (_, _, site) = operands(expr)?;
        if !backend_current(facts) { return None; }
        let mut matches = self.fields.iter().filter(|call| &call.site == site);
        let call = matches.next()?;
        matches.next().is_none().then_some(call)
    }

    pub(crate) fn raw_call(&self, expr: &Expr, facts: &FactSet) -> Option<&RawCall> {
        let (_, _, site) = operands(expr)?;
        if !backend_current(facts) { return None; }
        let mut matches = self.raw.iter().filter(|call| {
            &call.site == site && crate::original_java_authority::exact_expr_image(&call.expression, expr)
        });
        let call = matches.next()?;
        matches.next().is_none().then_some(call)
    }

    pub(crate) fn retains_binder(&self, owner: &TypeDecl, binder: &str) -> bool {
        owner.source_names.as_ref().is_some_and(|names| self.fields.iter().any(|call| {
            call.owner == *names && call.binder == binder
        }))
    }
}

fn observe_raw(
    owner: &TypeDecl,
    expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
    direct_formal: impl FnOnce(&str, &OriginalExecutableContext) -> Option<usize>,
) -> Option<RawCall> {
    let (receiver, original_right, site) = operands(expr)?;
    if !matches!(site.executable_context(), OriginalExecutableContext::NamedCallable(_)) {
        return None;
    }
    let (original_left, receiver) = if let Some((left, _)) = raw_operands(expr, facts) {
        let Expr::Cast { origin, .. } = receiver else { return None; };
        let cast = origin.original_site()?;
        if cast.executable_context() != site.executable_context()
            || !raw_bootstrap_comparable(&scope.written_type_operation_target(owner, receiver)?)
        {
            return None;
        }
        (left, RawReceiver::Cast(cast.clone()))
    } else {
        let Expr::Var(name, _) = receiver else { return None; };
        (receiver, RawReceiver::Formal(direct_formal(name, site.executable_context())?))
    };
    let method = scope.method_selection(owner, expr).ok().flatten()?;
    let selected = method.original_selection();
    if selected.target_binary_owner() != COMPARABLE || selected.target_module() != "java.base"
        || selected.target_origin() != "CLASS" || selected.invocation_mode() != InvocationMode::Interface
        || selected.receiver_role() != ReceiverRole::Expression || selected.java_name() != "compareTo"
        || selected.declared_erasure_descriptor() != "(Ljava/lang/Object;)I"
        || selected.instantiated_descriptor() != "(Ljava/lang/Object;)I"
        || selected.invocation_result_descriptor() != "I" || selected.argument_descriptors().len() != 1
        || selected.declared_varargs()
    {
        return None;
    }
    let descriptor = &selected.argument_descriptors()[0];
    if !(descriptor.starts_with('L') && descriptor.ends_with(';') || descriptor.starts_with('[')
        || (matches!(receiver, RawReceiver::Cast(_))
            && crate::types::is_null_reference_expression(original_right)))
    {
        return None;
    }
    let source_producer = |operand: &Expr| {
        let selection = scope.method_selection(owner, operand).ok().flatten()?;
        let original = selection.original_selection();
        if original.context() != site.executable_context()
            || original.invocation_mode() != InvocationMode::Static
            || original.invocation_result_descriptor() != "Ljava/lang/Object;"
        {
            return None;
        }
        original.target_source_declaration().cloned()
    };
    Some(RawCall {
        site: site.clone(), receiver, expression: expr.clone(),
        left_producer: source_producer(original_left),
        right_producer: source_producer(original_right),
    })
}

fn raw_bootstrap_comparable(selection: &OriginalJavaTypeSelection) -> bool {
    matches!(selection, OriginalJavaTypeSelection::Declared {
        binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None, arguments,
    } if binary_name == COMPARABLE && module == "java.base" && arguments.is_empty())
}

fn selected_raw_formal(
    owner: &TypeDecl,
    member: &Member,
    name: &str,
    saved_owner: Option<&TypeDecl>,
    types: Option<&PreparedMemberTypeTransportScope<'_>>,
) -> Option<usize> {
    let Member::Method(method) = member else { return None; };
    let mut formals = method.params.iter().enumerate()
        .filter(|(_, param)| param.name == name || param.source_name == name);
    let (ordinal, parameter) = formals.next()?;
    if formals.next().is_some() { return None; }

    let saved_owner = saved_owner.filter(|saved| saved.source_names == owner.source_names)?;
    let callable = named_executable_context(member)?;
    let mut saved_members = saved_owner.members.iter().filter(|saved| {
        named_executable_context(saved).as_ref() == Some(&callable)
    });
    let saved_member = saved_members.next()?;
    if saved_members.next().is_some() { return None; }
    let Member::Method(saved_method) = saved_member else { return None; };
    let saved = saved_method.params.get(ordinal)?;
    (saved.source_name == parameter.source_name
        && raw_bootstrap_comparable(types?.member_declaration_graph(
            saved_owner, saved_member, MemberTypePosition::MethodParameter(ordinal), &saved.ty,
        )?))
    .then_some(ordinal)
}

fn proved_self_bound(owner: &TypeDecl, index: usize, binder: &str) -> bool {
    let Some(Some(JavaType::Named { name, args })) = owner.type_param_bounds.get(index) else { return false; };
    matches!(name.as_str(), "Comparable" | COMPARABLE)
        && matches!(args.as_slice(), [JavaType::Named { name, args }] if name == binder && args.is_empty())
}

fn proved_original_binder(
    prepared: &PreparedOriginalTypeReplay,
    hierarchy: &mut BoundHierarchy,
    call: &Call,
) -> bool {
    let mut matching = prepared.units().iter().flat_map(|unit| {
        source_declaration_sites(unit).into_iter().map(move |site| (unit, site.owner()))
    }).filter(|(_, owner)| owner.source_names.as_ref() == Some(&call.owner));
    let Some((unit, owner)) = matching.next() else { return false; };
    if matching.next().is_some() { return false; }
    let Some(index) = owner.type_params.iter().position(|name| name == &call.binder) else { return false; };
    let Some(Some(bound)) = owner.type_param_bounds.get(index) else { return false; };
    let Ok(BoundType::Named { owner: BoundOwner::External(name), args }) =
        hierarchy.bind_original_type(unit, &call.owner.canonical, bound) else { return false; };
    // The raw unique Java binding leaves some implicit java.lang imports
    // in simple form. The selected interface call and field use erasure
    // independently authenticate the bootstrap owner at this exact site.
    matches!(name.as_str(), "Comparable" | COMPARABLE)
        && matches!(args.as_slice(), [BoundType::Binder(BinderId { owner: BinderOwner::Type(declaration), index: ordinal })]
            if declaration == &call.owner.canonical && *ordinal == index)
}

fn observe(
    owner: &TypeDecl,
    parent: &TypeDecl,
    parent_arguments: &[BoundType],
    expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
) -> Option<Call> {
    let (left, right, site) = operands(expr)?;
    let Expr::FieldAccess(_, _, _) = right else { return None; };
    let names = owner.source_names.as_ref()?;
    let parent_names = parent.source_names.as_ref()?;
    let method = scope.method_selection(owner, expr).ok().flatten()?;
    let selected = method.original_selection();
    if selected.target_binary_owner() != COMPARABLE || selected.target_module() != "java.base"
        || selected.target_origin() != "CLASS" || selected.invocation_mode() != InvocationMode::Interface
        || selected.receiver_role() != ReceiverRole::Expression || selected.java_name() != "compareTo"
        || selected.declared_erasure_descriptor() != "(Ljava/lang/Object;)I"
        || selected.instantiated_descriptor() != "(Ljava/lang/Comparable;)I"
        || selected.invocation_result_descriptor() != "I" || selected.argument_descriptors() != [COMPARABLE_ERASURE]
        || selected.declared_varargs()
    {
        return None;
    }
    let left = scope.field_selection_in_context(owner, selected.context(), left).ok().flatten()?;
    let right = scope.field_selection_in_context(owner, selected.context(), right).ok().flatten()?;
    let left = left.original_selection();
    let right = right.original_selection();
    let field_proved = |field: &crate::original_java_authority::PreparedOriginalFieldSelection| {
        field.target_origin() == "SOURCE_DECLARED"
            && field.target_source_owner() == parent_names.original_declaration.as_ref()
            && field.declared_erasure_descriptor() == "Ljava/lang/Object;"
            && field.use_erasure_descriptor() == COMPARABLE_ERASURE
            && !field.can_view_as_declared_storage() && !field.is_static() && !field.is_volatile()
            && ["PUBLIC", "FINAL"].iter().all(|wanted| field.modifiers().iter().any(|flag| flag == wanted))
    };
    if !field_proved(left) || !field_proved(right) || left.receiver_role() != FieldReceiverRole::Implicit
        || right.receiver_role() != FieldReceiverRole::Value
        || left.target_source_declaration() != right.target_source_declaration()
        || left.declared_type() != right.declared_type() || left.use_type() != right.use_type()
    {
        return None;
    }
    let field = left.target_source_declaration()?;
    let declared = parent.members.iter().find_map(|member| {
        let Member::Field(declared) = member else { return None; };
        (declared.original_type_use.as_ref()?.declaration() == field).then_some(declared)
    })?;
    let JavaType::Named { name: field_binder, args } = &declared.ty else { return None; };
    if !args.is_empty() || !declared.modifiers.contains(&Modifier::Public)
        || !declared.modifiers.contains(&Modifier::Final)
        || !matches!(left.declared_type(), OriginalJavaTypeSelection::TypeVariable { identity }
            if identity == &format!("{}:{field_binder}", parent_names.binary))
    {
        return None;
    }
    let parent_index = parent.type_params.iter().position(|name| name == field_binder)?;
    let BoundType::Binder(BinderId { owner: BinderOwner::Type(declaration), index }) = parent_arguments.get(parent_index)?
    else { return None; };
    let binder = owner.type_params.get(*index)?;
    if declaration != &names.canonical || !proved_self_bound(owner, *index, binder)
        || !matches!(left.use_type(), OriginalJavaTypeSelection::TypeVariable { identity }
            if identity == &format!("{}:{binder}", names.binary))
    {
        return None;
    }
    let Some(OriginalJavaTypeSelection::Declared { binary_name, origin: OriginalSelectedTypeOrigin::Source,
        arguments, .. }) = right.receiver_type() else { return None; };
    if binary_name != &names.binary || arguments.len() != owner.type_params.len()
        || !arguments.iter().zip(&owner.type_params).all(|(argument, binder)| {
            matches!(argument, OriginalJavaTypeSelection::TypeVariable { identity }
                if identity == &format!("{}:{binder}", names.binary))
        })
    {
        return None;
    }
    Some(Call { site: site.clone(), owner: names.clone(), binder: binder.clone(),
        parent: parent_names.clone(), field: field.clone() })
}

fn observe_parameterized_bridge(
    owner: &TypeDecl,
    method: &crate::java_ir::MethodDecl,
    calls: &[Call],
    prepared: &PreparedOriginalTypeReplay,
    hierarchy: &mut BoundHierarchy,
) -> Option<SourceComparisonBridge> {
    use crate::java_ir::PrimitiveType;
    use crate::original_java_authority::OriginalHierarchyRelation;
    let names = owner.source_names.as_ref()?;
    let owner_id = names.original_declaration.as_ref()?;
    let [formal] = method.params.as_slice() else {
        return None;
    };
    let body = method.body.as_ref()?;
    let declaration = method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    if method.name != "compareTo"
        || !declaration.is_direct_method_of(owner_id)
        || !method.modifiers.contains(&Modifier::Public)
        || method.modifiers.contains(&Modifier::Static)
        || method.modifiers.contains(&Modifier::Synchronized)
        || !method.type_params.is_empty()
        || formal.is_varargs()
        || method.return_type != JavaType::Primitive(PrimitiveType::Int)
    {
        return None;
    }
    let logical_self = BoundType::Named {
        owner: BoundOwner::Source(names.canonical.clone()),
        args: (0..owner.type_params.len())
            .map(|index| {
                BoundType::Binder(BinderId {
                    owner: BinderOwner::Type(names.canonical.clone()),
                    index,
                })
            })
            .collect(),
    };
    let original = prepared.selected_original_method(declaration)?;
    if original.owner.source_names.as_ref()? != names
        || original.method.params.as_slice().len() != 1
        || hierarchy
            .bind_original_method_type(
                original.unit,
                &names.canonical,
                original.method,
                &original.method.params[0].ty,
            )
            .ok()?
            != logical_self
    {
        return None;
    }
    let owners = prepared.hierarchy_owner_scope()?;
    let mut implemented_self = original.owner.implements.iter().enumerate()
        .filter_map(|(index, interface)| {
            let written = crate::parser::parse_hierarchy_type(interface);
            let selected = owners.selected_owner(
                original.unit, original.owner, OriginalHierarchyRelation::Implements, index, &written,
            )?;
            if !matches!(selected, OriginalHierarchySelectedOwner::Class { canonical, binary, module }
                if canonical == COMPARABLE && binary == COMPARABLE && module == "java.base")
            {
                return None;
            }
            let BoundType::Named { args, .. } = hierarchy.bind_original_type(
                original.unit, &names.canonical, &written,
            ).ok()? else { return None; };
            (args.as_slice() == std::slice::from_ref(&logical_self)).then_some(())
        });
    implemented_self.next()?;
    if implemented_self.next().is_some() {
        return None;
    }

    let lexical = OriginalExecutableContext::NamedCallable(declaration.clone());
    let mut qualifiers = std::collections::BTreeSet::new();
    let mut formal_reads = std::collections::BTreeSet::new();
    let mut selected_parent = None;
    let mut fields = Vec::new();
    let mut inconsistent = false;
    crate::semantic_analysis::walk_block_exprs(body, &mut |expression| {
        if matches!(expression, Expr::Var(name, _) if *name == formal.name) {
            formal_reads.insert(std::ptr::from_ref(expression));
        }
        let Some((_, right, site)) = operands(expression) else {
            return;
        };
        let Some(call) = calls.iter().find(|call| &call.site == site) else {
            return;
        };
        let Expr::FieldAccess(qualifier, _, _) = right else {
            return;
        };
        let Expr::Var(name, origin) = qualifier.as_ref() else {
            return;
        };
        let Some(use_site) = origin.field_selection_site() else {
            return;
        };
        if *name != formal.name
            || use_site.executable_context() != &lexical
            || use_site.original_name() != formal.source_name
        {
            return;
        }
        if selected_parent
            .as_ref()
            .is_some_and(|parent| parent != &call.parent)
        {
            inconsistent = true;
        }
        selected_parent = Some(call.parent.clone());
        qualifiers.insert(std::ptr::from_ref(qualifier.as_ref()));
        if !fields.contains(&call.field) {
            fields.push(call.field.clone());
        }
    });
    if inconsistent || qualifiers.is_empty() || qualifiers != formal_reads {
        return None;
    }
    Some(SourceComparisonBridge {
        declaration: declaration.clone(),
        owner: names.clone(),
        parent: selected_parent?,
        fields,
    })
}

pub(crate) fn collect(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    world: &WorldPlan,
) -> Catalog {
    if world.is_jvm() || !backend_current(facts) { return Catalog::default(); }
    let Some(prepared) = prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else { return Catalog::default(); };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return Catalog::default(); };
    let Some(owner_scope) = prepared.hierarchy_owner_scope() else { return Catalog::default(); };
    let units: Vec<_> = prepared.units().iter().collect();
    let (mut original_hierarchy, _) = BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, Some(&owner_scope));
    let declarations = source_declaration_sites(program);
    let namespace = prepared.namespace();
    let originals = source_declaration_sites(namespace);
    let member_types = prepared.member_type_transport_scope(namespace);
    let mut catalog = Catalog::default();
    for site in &declarations {
        let owner = site.owner();
        let mut originals = originals.iter().map(|original| original.owner())
            .filter(|original| original.source_names == owner.source_names);
        let saved_owner = originals.next().filter(|_| originals.next().is_none());
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    let direct_formal = |name: &str, context: &OriginalExecutableContext| {
                        if named_executable_context(member).as_ref() != Some(context) {
                            return None;
                        }
                        selected_raw_formal(owner, member, name, saved_owner, member_types.as_ref())
                    };
                    if let Some(call) = observe_raw(owner, expr, &scope, facts, direct_formal) {
                        catalog.raw.push(call);
                    }
                });
            }
        }
        let Some(names) = owner.source_names.as_ref() else { continue; };
        if owner.type_params.is_empty() || owner.extends.is_none() { continue; }
        let count = 1 + owner.implements.len();
        let Some(OriginalHierarchySelectedOwner::Source { canonical, declaration, .. }) =
            prepared.original_selected_superclass_owner(names, count) else { continue; };
        let Some((BoundOwner::Source(parent_name), arguments)) = prepared.original_bound_parent(names, 0, count)
        else { continue; };
        if parent_name != canonical { continue; }
        let Some(parent) = declarations.iter().map(|site| site.owner()).find(|parent| {
            parent.source_names.as_ref().is_some_and(|names| names.original_declaration.as_ref() == Some(&declaration))
        }) else { continue; };
        let mut calls = Vec::new();
        let mut opaque_comparison = false;
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    if operands(expr).is_none() { return; }
                    if let Some(call) = observe(owner, parent, arguments, expr, &scope)
                        && proved_original_binder(prepared, &mut original_hierarchy, &call)
                    {
                        calls.push(call);
                    } else {
                        opaque_comparison = true;
                    }
                });
            }
        }
        // Keep the existing generic contract when a comparison in the same
        // owner still requires its legacy lowering route.
        if !opaque_comparison {
            for member in &owner.members {
                let Member::Method(method) = member else { continue; };
                if let Some(bridge) = observe_parameterized_bridge(
                    owner, method, &calls, prepared, &mut original_hierarchy,
                ) {
                    catalog.bridges.push(bridge);
                }
            }
            catalog.fields.extend(calls);
        }
    }
    catalog
}
