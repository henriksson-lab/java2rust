//! Original JDK HashMap superclass storage for directly constructed source classes.
use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    instantiated_native_ancestry::{BinderId, BinderOwner, BoundOwner, BoundType},
    java_ir::{ConstructorDecl, Expr, JavaType, Member, MethodDecl, Modifier, PrimitiveType,
        Program, SourceTypeNames, TypeDecl, TypeKind},
    original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, OriginalCallSiteId,
        OriginalDeclarationId, OriginalExecutableContext, OriginalHierarchySelectedOwner, OriginalJavaTypeSelection,
        OriginalSelectedTypeOrigin, ReceiverRole, source_declaration_sites},
    original_string_type_binding::{MemberTypePosition, PreparedConstructorBodyScope,
        PreparedMemberTypeTransportScope, PreparedOriginalTypeReplay},
    slot_shape::{RustSlotShape, ViewShape},
    types::nullable_java_type,
};

pub(crate) const HASH_MAP: &str = "java.util.HashMap";
pub(crate) const LINKED_HASH_MAP: &str = "java.util.LinkedHashMap";
const LIST: &str = "java.util.List";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    layouts: Vec<Layout>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    names: SourceTypeNames,
    wire: String,
    extends: String,
    parameters: Vec<String>,
    key: JavaType,
    element: JavaType,
    linked_constructor: Option<OriginalDeclarationId>,
    linked_hook: Option<OriginalDeclarationId>,
    stock_virtual_calls: Vec<(OriginalCallSiteId, StockVirtualOperation)>,
    array_list_births: Vec<crate::diagnostics::Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StockVirtualOperation { Get, Put, Size }

impl Layout {
    fn matches(&self, owner: &TypeDecl) -> bool {
        owner.name == self.wire
            && owner.source_names.as_ref() == Some(&self.names)
            && owner.extends.as_ref() == Some(&self.extends)
            && owner.type_params == self.parameters
    }

    pub(crate) fn field_type(&self) -> JavaType {
        let value = if self.is_linked() { self.element.clone() } else { self.list_type() };
        JavaType::Named {
            name: self.parent_name().into(),
            args: vec![nullable_java_type(self.key.clone()), nullable_java_type(value)],
        }
    }

    pub(crate) fn parent_name(&self) -> &'static str {
        if self.is_linked() { LINKED_HASH_MAP } else { HASH_MAP }
    }

    pub(crate) fn is_linked(&self) -> bool { self.linked_constructor.is_some() }

    pub(crate) fn linked_constructor(&self, ctor: &ConstructorDecl) -> Option<&OriginalDeclarationId> {
        let registered = self.linked_constructor.as_ref()?;
        let id = ctor.original_type_context.as_ref()?.named_declaration_at(ctor.span, "constructor_declaration")?;
        (id == registered).then_some(registered)
    }

    pub(crate) fn linked_hook(&self, method: &MethodDecl) -> bool {
        self.linked_hook.as_ref().is_some_and(|registered| {
            method.original_type_context.as_ref().and_then(|index| {
                index.named_declaration_at(method.span, "method_declaration")
            }) == Some(registered)
        })
    }

    pub(crate) fn list_type(&self) -> JavaType {
        JavaType::Named {
            name: LIST.into(),
            args: vec![nullable_java_type(self.element.clone())],
        }
    }

    pub(crate) fn key_binder(&self) -> Option<&str> {
        let JavaType::Named { name, args } = &self.key else { return None; };
        args.is_empty().then_some(name)
    }

    pub(crate) fn stored_reference_binder<'a>(&self, ty: &'a JavaType) -> Option<&'a str> {
        let ty = crate::types::without_nullable(ty);
        if ty != &self.key && ty != &self.element { return None; }
        let JavaType::Named { name, args } = ty else { return None; };
        args.is_empty().then_some(name)
    }

    pub(crate) fn requires_list_element_copy(
        &self,
        method: &crate::java_ir::MethodDecl,
        binder: &str,
    ) -> bool {
        let JavaType::Named { name, args } = &self.element else { return false; };
        if name != binder || !args.is_empty() || method.type_params.iter().any(|name| name == binder) {
            return false;
        }
        let Some(body) = &method.body else { return false; };
        let mut present = false;
        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
            present |= self.array_list_birth(expr);
        });
        present
    }

    pub(crate) fn array_list_birth(&self, expr: &Expr) -> bool {
        let Expr::New { ty: JavaType::Named { args: elements, .. }, args, origin, .. } = expr else { return false; };
        args.is_empty() && elements.as_slice() == std::slice::from_ref(&self.element)
            && crate::call_plan::new_expression_is_plain(expr)
            && origin.source_span().is_some_and(|span| self.array_list_births.contains(&span))
    }

    fn observed_array_list_birth(
        &self,
        owner: &TypeDecl,
        expr: &Expr,
        scope: &PreparedConstructorBodyScope<'_>,
        facts: &FactSet,
    ) -> Option<crate::diagnostics::Span> {
        let Expr::New { ty: JavaType::Named { args: elements, .. }, origin, .. } = expr else { return None; };
        if elements.as_slice() != std::slice::from_ref(&self.element) {
            return None;
        }
        selected_empty_array_list_birth(owner, expr, scope, facts)
            .then(|| origin.source_span()).flatten()
    }

    pub(crate) fn stock_virtual_operation(&self, expression: &Expr) -> Option<StockVirtualOperation> {
        let Expr::Call { receiver: None, name, args, origin, .. } = expression else { return None; };
        let site = origin.original_site()?;
        let mut matches = self.stock_virtual_calls.iter().filter(|(candidate, _)| candidate == site);
        let (_, selected) = matches.next()?;
        if matches.next().is_some() { return None; }
        match (selected, name.as_str(), args.len()) {
            (StockVirtualOperation::Get, "get", 1) | (StockVirtualOperation::Put, "put", 2)
            | (StockVirtualOperation::Size, "size", 0) => Some(*selected),
            _ => None,
        }
    }

    pub(crate) fn map_storage(&self) -> RustSlotShape {
        let mut shape = RustSlotShape::for_storage(self.field_type());
        shape.view = ViewShape::CheckedHashMap;
        if !self.is_linked() {
            shape.nested_collection_views.push((self.list_type(), ViewShape::ListInterface));
        }
        shape
    }
}

pub(crate) fn extend_linked_hook_storage_requirements(
    program: &Program,
    facts: &FactSet,
    requirements: &mut std::collections::BTreeMap<String, crate::storage_strategy::StoragePlacement>,
) {
    for site in source_declaration_sites(program) {
        let owner = site.owner();
        if facts.native_hash_map_parent_layouts.lookup(owner, facts).is_some_and(|layout| layout.linked_hook.is_some()) {
            let placement = crate::storage_strategy::StoragePlacement::new(true, false, false);
            requirements.entry(owner.name.clone()).and_modify(|previous| *previous = previous.join(placement))
                .or_insert(placement);
        }
    }
}

fn linked_eviction_override(
    owner: &TypeDecl,
    key: &JavaType,
    value: &JavaType,
    namespace: &Program,
    scope: &PreparedMemberTypeTransportScope<'_>,
) -> Option<OriginalDeclarationId> {
    let names = owner.source_names.as_ref()?;
    let peers = source_declaration_sites(namespace);
    let mut matching_owner = peers.iter().map(|site| site.owner())
        .filter(|candidate| candidate.source_names.as_ref() == Some(names));
    let declared_owner = matching_owner.next()?;
    if matching_owner.next().is_some() { return None; }
    let binder = |ty: &JavaType| match ty {
        JavaType::Named { name, args } if args.is_empty() && owner.type_params.contains(name) =>
            Some(format!("{}:{name}", names.binary)),
        _ => None,
    };
    let expected_key = binder(key)?;
    let expected_value = binder(value)?;
    let mut matching = owner.members.iter().filter_map(|member| {
        let Member::Method(method) = member else { return None; };
        let [formal] = method.params.as_slice() else { return None; };
        if method.name != "removeEldestEntry" || method.body.is_none() || formal.is_varargs()
            || !method.type_params.is_empty() || method.modifiers.contains(&Modifier::Static)
            || ![Modifier::Public, Modifier::Protected].iter().any(|visibility| method.modifiers.contains(visibility))
            || method.return_type != JavaType::Primitive(PrimitiveType::Boolean)
        {
            return None;
        }
        let context = crate::original_string_type_binding::named_executable_context(member)?;
        let mut declarations = declared_owner.members.iter().filter(|candidate| {
            crate::original_string_type_binding::named_executable_context(candidate).as_ref() == Some(&context)
        });
        let declared = declarations.next()?;
        if declarations.next().is_some() { return None; }
        let Member::Method(declared_method) = declared else { return None; };
        let [declared_formal] = declared_method.params.as_slice() else { return None; };
        let entry = scope.member_declaration_graph(declared_owner, declared, MemberTypePosition::MethodParameter(0), &declared_formal.ty)?;
        let OriginalJavaTypeSelection::Declared { binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
            enclosing: None, arguments } = entry else { return None; };
        if binary_name != "java.util.Map$Entry" || module != "java.base"
            || !matches!(arguments.as_slice(), [OriginalJavaTypeSelection::TypeVariable { identity: key },
                OriginalJavaTypeSelection::TypeVariable { identity: value }] if *key == expected_key && *value == expected_value)
        {
            return None;
        }
        let OriginalExecutableContext::NamedCallable(method) = context else { return None; };
        Some(method)
    });
    let method = matching.next()?;
    matching.next().is_none().then_some(method)
}

fn observed_virtual_call(
    owner: &TypeDecl,
    expression: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
    linked: bool,
) -> Option<(OriginalCallSiteId, StockVirtualOperation)> {
    let Expr::Call { receiver: None, name, args, origin, type_args, .. } = expression else { return None; };
    if !type_args.is_empty() || !crate::native_operation_backend::default_member(HASH_MAP, name, args.len(), &[], facts) {
        return None;
    }
    let (operation, descriptor, result) = match (name.as_str(), args.len(), linked) {
        ("get", 1, false) => (StockVirtualOperation::Get, "(Ljava/lang/Object;)Ljava/lang/Object;", "Ljava/util/List;"),
        ("put", 2, false) => (StockVirtualOperation::Put, "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", "Ljava/util/List;"),
        ("size", 0, true) => (StockVirtualOperation::Size, "()I", "I"),
        _ => return None,
    };
    let selected = scope.method_selection(owner, expression).ok().flatten()?;
    let original = selected.original_selection();
    (original.target_binary_owner() == HASH_MAP && original.target_module() == "java.base"
        && original.target_origin() == "CLASS" && original.invocation_mode() == InvocationMode::Virtual
        && original.receiver_role() == ReceiverRole::None && original.java_name() == name
        && original.declared_erasure_descriptor() == descriptor && !original.declared_varargs()
        && original.invocation_result_descriptor() == result)
        .then(|| (origin.original_site().expect("authenticated original call site").clone(), operation))
}

impl Catalog {
    pub(crate) fn extend_from(&mut self, other: Self) {
        for layout in other.layouts {
            if !self.layouts.contains(&layout) { self.layouts.push(layout); }
        }
    }

    pub(crate) fn lookup(&self, owner: &TypeDecl, facts: &FactSet) -> Option<&Layout> {
        if !base_backend_current(facts) { return None; }
        let mut matches = self.layouts.iter().filter(|layout| layout.matches(owner));
        let layout = matches.next()?;
        (matches.next().is_none() && parents_backend_current(layout.is_linked(), facts)).then_some(layout)
    }
}

fn base_backend_current(facts: &FactSet) -> bool {
    [HASH_MAP, "java.util.AbstractMap", "java.util.Map"].into_iter()
        .all(|owner| crate::native_operation_backend::default_owner(owner, facts))
}

fn parents_backend_current(linked: bool, facts: &FactSet) -> bool {
    if linked {
        crate::native_operation_backend::default_owner(LINKED_HASH_MAP, facts)
            && crate::native_operation_backend::default_member(LINKED_HASH_MAP, "new", 3, &[], facts)
    } else {
        [LIST, "java.util.ArrayList"].into_iter()
            .all(|owner| crate::native_operation_backend::default_owner(owner, facts))
    }
}

fn linked_super_constructor(
    owner: &TypeDecl,
    scope: &PreparedConstructorBodyScope<'_>,
) -> Option<OriginalDeclarationId> {
    if !owner.modifiers.contains(&Modifier::Final) { return None; }
    let mut constructors = owner.members.iter().filter_map(|member| {
        let Member::Constructor(ctor) = member else { return None; };
        Some((member, ctor))
    });
    let (member, ctor) = constructors.next()?;
    if constructors.next().is_some() { return None; }
    let OriginalExecutableContext::NamedCallable(caller) =
        crate::original_string_type_binding::named_executable_context(member)? else { return None; };
    let selected = scope.chain_selection(&caller, ctor, ConstructorEdgeKind::Super).ok().flatten()?;
    let original = selected.original_selection();
    (original.target_binary_owner() == LINKED_HASH_MAP && original.target_module() == "java.base"
        && original.target_origin() == ConstructorTargetOrigin::Class
        && original.declared_erasure_descriptor() == "(IFZ)V").then_some(caller)
}

pub(crate) fn collect(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    world: &WorldPlan,
) -> Catalog {
    if world.is_jvm() || !base_backend_current(facts) { return Catalog::default(); }
    let Some(prepared) = prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else { return Catalog::default(); };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return Catalog::default(); };
    let namespace = prepared.namespace();
    let member_types = prepared.member_type_transport_scope(namespace);
    let declarations = source_declaration_sites(program);
    let layouts = declarations.iter().filter_map(|site| {
        let owner = site.owner();
        if owner.kind != TypeKind::Class || owner.modifiers.contains(&Modifier::Abstract) { return None; }
        let names = owner.source_names.as_ref()?;
        let extends = owner.extends.as_ref()?;
        let count = 1 + owner.implements.len();
        let OriginalHierarchySelectedOwner::Class { canonical, binary, module } =
            prepared.original_selected_superclass_owner(names, count)? else { return None; };
        if canonical != binary || module != "java.base" { return None; }
        let linked = match binary.as_str() {
            HASH_MAP => false,
            LINKED_HASH_MAP => true,
            _ => return None,
        };
        if !parents_backend_current(linked, facts) { return None; }
        let (bound_owner, arguments) = prepared.original_bound_parent(names, 0, count)?;
        if !matches!(bound_owner, BoundOwner::External(name) if name == binary) {
            return None;
        }
        let [key, value] = arguments else { return None; };
        let (element, linked_constructor) = if linked {
            (value, Some(linked_super_constructor(owner, &scope)?))
        } else {
            if owner.members.iter().any(|member| matches!(member, Member::Constructor(_))) {
                return None;
            }
            let BoundType::Named { owner: BoundOwner::External(list_owner), args } = value else { return None; };
            let [element] = args.as_slice() else { return None; };
            if list_owner != LIST { return None; }
            let selected = scope.default_super_selection_for_type(owner).ok().flatten()?;
            if selected.target_binary_owner() != HASH_MAP || selected.target_module() != "java.base"
                || selected.target_origin() != ConstructorTargetOrigin::Class
                || selected.declared_erasure_descriptor() != "()V"
            { return None; }
            (element, None)
        };
        let binder = |ty: &BoundType| {
            let BoundType::Binder(BinderId { owner: BinderOwner::Type(declaration), index }) = ty
            else { return None; };
            (declaration == &names.canonical).then_some(())?;
            Some(JavaType::Named { name: owner.type_params.get(*index)?.clone(), args: Vec::new() })
        };
        // Until descendant layout replay and virtual operations are proven,
        // refuse this direct-source layout when the packet has a child.
        if declarations.iter().any(|candidate| {
            let child = candidate.owner();
            child.extends.is_some() && child.source_names.as_ref().is_some_and(|child_names|
                matches!(prepared.original_selected_superclass_owner(child_names, 1 + child.implements.len()),
                    Some(OriginalHierarchySelectedOwner::Source { declaration, .. })
                        if Some(declaration) == names.original_declaration.as_ref()))
        }) { return None; }
        let key = binder(key)?;
        let element = binder(element)?;
        let linked_hook = if linked {
            member_types.as_ref().and_then(|scope| linked_eviction_override(owner, &key, &element, namespace, scope))
        } else {
            None
        };
        let mut layout = Layout {
            names: names.clone(), wire: owner.name.clone(), extends: extends.clone(),
            parameters: owner.type_params.clone(), key, element,
            linked_constructor, linked_hook,
            stock_virtual_calls: Vec::new(), array_list_births: Vec::new(),
        };
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expression| {
                    if let Some(operation) = observed_virtual_call(owner, expression, &scope, facts, linked) {
                        layout.stock_virtual_calls.push(operation);
                    }
                    if !linked && let Some(birth) = layout.observed_array_list_birth(owner, expression, &scope, facts) {
                        layout.array_list_births.push(birth);
                    }
                });
            }
        }
        Some(layout)
    }).collect();
    Catalog { layouts }
}

/// A direct Java local assignment from a proved checked-map owner. The source
/// binding's type arguments stay nominal. Only the projected map owns these
/// nullable storage children.
pub(crate) struct LocalAlias {
    pub(crate) original: crate::binding_id::BindingId,
    pub(crate) binding: crate::binding_id::BindingId,
    pub(crate) shape: RustSlotShape,
}

fn class_arguments<'a>(
    graph: &'a crate::original_java_authority::OriginalJavaTypeSelection,
    binary: &str,
) -> Option<&'a [crate::original_java_authority::OriginalJavaTypeSelection]> {
    use crate::original_java_authority::{OriginalJavaTypeSelection, OriginalSelectedTypeOrigin};
    let OriginalJavaTypeSelection::Declared {
        binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None, arguments,
    } = graph else { return None; };
    (binary_name == binary && module == "java.base").then_some(arguments)
}

fn projected_alias_shape(
    layout: &Layout,
    donor: &crate::original_java_authority::OriginalJavaTypeSelection,
    target: &crate::original_java_authority::OriginalJavaTypeSelection,
    current: &JavaType,
) -> Option<RustSlotShape> {
    use crate::original_java_authority::{OriginalJavaTypeSelection, OriginalSelectedTypeOrigin};
    let OriginalJavaTypeSelection::Declared {
        binary_name, origin: OriginalSelectedTypeOrigin::Source,
        enclosing: None, arguments,
        ..
    } = donor else { return None; };
    if layout.is_linked() || binary_name != &layout.names.binary {
        return None;
    }
    let JavaType::Named { name, args } = current else { return None; };
    let map = ["java.util.Map", HASH_MAP].into_iter()
        .find_map(|name| class_arguments(target, name))?;
    let [key, list] = map else { return None; };
    let [element] = class_arguments(list, LIST)? else { return None; };
    let JavaType::Named { name: element_binder, args: binder_args } = &layout.element else {
        return None;
    };
    let key_binder = layout.key_binder()?;
    let key_ordinal = layout.parameters.iter().position(|name| name == key_binder)?;
    let element_ordinal = layout.parameters.iter().position(|name| name == element_binder)?;
    if !binder_args.is_empty() || layout.parameters.len() != arguments.len()
        || arguments.get(key_ordinal) != Some(key) || arguments.get(element_ordinal) != Some(element)
    {
        return None;
    }
    let [key, JavaType::Named { name: list_name, args: elements }] = args.as_slice() else {
        return None;
    };
    let [element] = elements.as_slice() else { return None; };
    let list_type = JavaType::Named {
        name: list_name.clone(),
        args: vec![nullable_java_type(element.clone())],
    };
    let mut shape = RustSlotShape::for_storage(JavaType::Named {
        name: name.clone(),
        args: vec![nullable_java_type(key.clone()), nullable_java_type(list_type.clone())],
    });
    shape.retain_nominal_java_type(current);
    shape.view = ViewShape::CheckedHashMap;
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    shape.require_native_allocation_at(&[1], shape.native_allocation);
    shape.nested_collection_views.push((list_type, ViewShape::ListInterface));
    Some(shape)
}

pub(crate) fn local_aliases(
    program: &Program,
    owner: &TypeDecl,
    method: &crate::java_ir::MethodDecl,
    facts: &FactSet,
    prepared: &PreparedOriginalTypeReplay,
    usage: &crate::usage::MethodUsageFacts,
) -> Vec<LocalAlias> {
    use crate::original_java_authority::{OriginalJavaTypeSelection, OriginalSelectedTypeOrigin};
    use std::collections::BTreeMap;
    let Some(body) = &method.body else { return Vec::new(); };
    let Some(types) = prepared.member_type_transport_scope(prepared.namespace()) else {
        return Vec::new();
    };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return Vec::new(); };
    let stable = |binding: &crate::binding_id::BindingId| {
        usage.binding_facts_for_declaration_id(binding)
            .is_some_and(|facts| !facts.uses().contains(&crate::usage::BindingUse::Mutated))
    };
    let declarations = source_declaration_sites(program);
    let mut donors: BTreeMap<&crate::binding_id::BindingId, (&Layout, &OriginalJavaTypeSelection)> =
        BTreeMap::new();
    let mut aliases = Vec::new();
    for statement in &body.statements {
        let crate::java_ir::Stmt::VarDecl {
            ty, binding: Some(binding), initializer: Some(initializer), ..
        } = statement else { continue; };
        if !stable(binding) {
            continue;
        }
        let Some(graph) = types.local_declaration_graph(&scope, owner, method, statement) else {
            continue;
        };
        match initializer {
            Expr::New { args, .. } if args.is_empty() && crate::call_plan::new_expression_is_plain(initializer) => {
                let Some(selection) = scope.new_selection_for_type(owner, initializer).ok().flatten() else {
                    continue;
                };
                let row = selection.original_selection();
                let Some(target) = row.target_source_owner() else { continue; };
                if row.kind() != ConstructorEdgeKind::New
                    || row.target_origin() != ConstructorTargetOrigin::SourceImplicitDefault
                    || row.declared_erasure_descriptor() != "()V"
                    || !matches!(graph, OriginalJavaTypeSelection::Declared {
                        binary_name, origin: OriginalSelectedTypeOrigin::Source, enclosing: None, ..
                    } if binary_name == row.target_binary_owner())
                {
                    continue;
                }
                let Some(target_owner) = declarations.iter().map(|site| site.owner())
                    .find(|ty| ty.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(target))
                else { continue; };
                // This slice publishes stock entries only. An owner that may
                // override one of those entries needs a separate callable proof.
                let overrides_stock_slot = target_owner.members.iter().any(|member| {
                    let Member::Method(method) = member else { return false; };
                    !method.modifiers.contains(&Modifier::Static)
                        && matches!((method.name.as_str(), method.params.len()),
                            ("get" | "remove" | "containsKey", 1)
                            | ("put" | "getOrDefault", 2)
                            | ("size" | "isEmpty" | "keySet" | "entrySet", 0))
                });
                if overrides_stock_slot {
                    continue;
                }
                let Some(layout) = facts.native_hash_map_parent_layouts.lookup(target_owner, facts)
                else { continue; };
                donors.insert(binding, (layout, graph));
            }
            Expr::Var(..) => {
                let mut sources = donors.iter().filter(|(candidate, _)| {
                    usage.binding_facts_for_declaration_id(candidate).is_some_and(|facts| {
                        facts.uses().iter().any(|entry| matches!(entry,
                            crate::usage::BindingUse::AssignedToLocal { local_binding: Some(local), .. }
                                if local == binding))
                    })
                });
                let Some((&original, &(layout, donor))) = sources.next() else { continue; };
                if sources.next().is_some() {
                    continue;
                }
                let Some(shape) = projected_alias_shape(layout, donor, graph, ty) else {
                    continue;
                };
                aliases.push(LocalAlias { original: original.clone(), binding: binding.clone(), shape });
            }
            _ => {}
        }
    }
    aliases
}

/// Both the original superclass body and a typed caller can create the same
/// retained List carrier from the selected empty platform ArrayList birth.
pub(crate) fn selected_empty_array_list_birth(
    owner: &TypeDecl,
    expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> bool {
    matches!(expr, Expr::New { args, .. } if args.is_empty())
        && crate::call_plan::new_expression_is_plain(expr)
        && crate::native_operation_backend::default_owner("java.util.ArrayList", facts)
        && crate::native_operation_backend::default_member("java.util.ArrayList", "new", 0, &[], facts)
        && scope.new_selection_for_type(owner, expr).ok().flatten().is_some_and(|selected| {
            let original = selected.original_selection();
            original.kind() == ConstructorEdgeKind::New
                && original.target_origin() == ConstructorTargetOrigin::Class
                && original.target_binary_owner() == "java.util.ArrayList"
                && original.target_module() == "java.base"
                && original.declared_erasure_descriptor() == "()V"
        })
}

/// Select direct stable List locals whose allocation or nullable map read
/// must use the exact List element carrier of a proved SOURCE map view.
pub(crate) fn local_alias_list_values(
    program: &Program,
    owner: &TypeDecl,
    method: &MethodDecl,
    facts: &FactSet,
    prepared: &PreparedOriginalTypeReplay,
    usage: &crate::usage::MethodUsageFacts,
    admitted_aliases: &[crate::binding_id::BindingId],
) -> Option<Vec<(crate::binding_id::BindingId, bool)>> {
    use crate::java_ir::Stmt;
    use crate::usage::BindingUse;
    use std::collections::{BTreeMap, BTreeSet};

    if admitted_aliases.is_empty() || !crate::native_operation_backend::default_owner(LIST, facts) {
        return None;
    }
    let body = method.body.as_ref()?;
    let member = method.original_type_context.as_ref()?
        .named_declaration_at(method.span, "method_declaration")?;
    let context = OriginalExecutableContext::NamedCallable(member.clone());
    let scope = prepared.constructor_body_scope(program).ok().flatten()?;
    let types = prepared.member_type_transport_scope(prepared.namespace())?;
    let mut name_counts = BTreeMap::new();
    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
        if let Stmt::VarDecl { name, .. } = stmt {
            *name_counts.entry(name.clone()).or_insert(0) += 1;
        }
    });
    let mut aliases = BTreeMap::new();
    let mut lists = BTreeMap::new();
    for stmt in &body.statements {
        let Stmt::VarDecl { name, binding: Some(binding), initializer: Some(initializer), .. } = stmt else {
            continue;
        };
        if name_counts.get(name) != Some(&1) || method.params.iter().any(|param| &param.name == name) {
            continue;
        }
        let Some(graph) = types.local_declaration_graph(&scope, owner, method, stmt) else { continue; };
        if admitted_aliases.contains(binding) {
            let Some([_, list]) = ["java.util.Map", HASH_MAP].into_iter()
                .find_map(|binary| class_arguments(graph, binary)) else { continue; };
            if let Some([element]) = class_arguments(list, LIST) {
                aliases.insert(name.as_str(), (binding, element));
            }
        } else if let Some([element]) = class_arguments(graph, LIST) {
            if usage.binding_facts_for_declaration_id(binding)
                .is_some_and(|facts| !facts.uses().contains(&BindingUse::Mutated))
            {
                lists.insert(name.as_str(), (binding, element, initializer));
            }
        }
    }
    let stock_alias_call = |expr: &Expr| {
        let Expr::Call { receiver: Some(receiver), args, .. } = expr else { return None; };
        let Expr::Var(receiver_name, _) = receiver.as_ref() else { return None; };
        let (binding, element) = *aliases.get(receiver_name.as_str())?;
        let selected = scope.method_selection(owner, expr).ok().flatten()?;
        let row = selected.original_selection();
        let binary = row.target_binary_owner();
        if row.context() != &context || !matches!(binary, "java.util.Map" | HASH_MAP)
            || row.target_module() != "java.base" || row.target_origin() != "CLASS"
            || row.receiver_role() != ReceiverRole::Expression || row.declared_varargs()
            || !matches!(row.invocation_mode(), InvocationMode::Virtual | InvocationMode::Interface)
            || row.argument_descriptors().len() != args.len()
            || !crate::native_operation_backend::default_owner(binary, facts)
            || !crate::native_operation_backend::default_member(binary, row.java_name(), args.len(), &[], facts)
        {
            return None;
        }
        match (row.java_name(), row.declared_erasure_descriptor(), args.len()) {
            ("get" | "remove", "(Ljava/lang/Object;)Ljava/lang/Object;", 1) => Some((binding, element, false)),
            ("put" | "getOrDefault", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", 2) => Some((binding, element, true)),
            _ => None,
        }
    };
    let mut result = BTreeSet::new();
    for &(binding, element, initializer) in lists.values() {
        if stock_alias_call(initializer).is_some_and(|(_, stored, _)| element == stored) {
            result.insert((binding.clone(), true));
        }
    }
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        let Some((alias, stored, true)) = stock_alias_call(expr) else { return; };
        let Expr::Call { name, args, .. } = expr else { return; };
        let [_, Expr::Var(value_name, _)] = args.as_slice() else { return; };
        let Some(&(binding, element, initializer)) = lists.get(value_name.as_str()) else { return; };
        if element != stored || !selected_empty_array_list_birth(owner, initializer, &scope, facts) {
            return;
        }
        let joined = usage.binding_facts_for_declaration_id(alias).is_some_and(|facts| {
            facts.uses().iter().any(|entry| matches!(entry, BindingUse::ReceiverForCall {
                name: method, arg_count: 2, argument_bindings, ..
            } if method == name && argument_bindings.iter().any(|(index, id)| *index == 1 && id == binding)))
        });
        if joined {
            result.insert((binding.clone(), false));
        }
    });
    Some(result.into_iter().collect())
}
