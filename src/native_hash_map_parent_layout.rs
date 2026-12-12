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
const COLLECTION: &str = "java.util.Collection";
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
    value_kind: ValueKind,
    linked_constructor: Option<OriginalDeclarationId>,
    linked_hook: Option<OriginalDeclarationId>,
    stock_virtual_calls: Vec<(OriginalCallSiteId, StockVirtualOperation)>,
    array_list_births: Vec<crate::diagnostics::Span>,
    erased_factories: Vec<(OriginalCallSiteId, ErasedFactory)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ErasedFactory {
    pub(crate) interface: OriginalDeclarationId,
    pub(crate) method: OriginalDeclarationId,
    pub(crate) input: String,
    pub(crate) output: String,
    pub(crate) rust_method: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AbstractCollectionCallback {
    pub(crate) owner: OriginalDeclarationId,
    pub(crate) method: OriginalDeclarationId,
    pub(crate) names: SourceTypeNames,
    pub(crate) type_parameters: Vec<String>,
    pub(crate) input: String,
    pub(crate) output: String,
    pub(crate) rust_method: String,
}

pub(crate) fn abstract_collection_callback(
    program: &Program, owner: &TypeDecl, expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>, facts: &FactSet,
) -> Option<AbstractCollectionCallback> {
    let selected = scope.method_selection(owner, expr).ok().flatten()?;
    let selected = selected.original_selection();
    let class = selected.target_source_owner()?;
    let method = selected.target_source_declaration()?;
    if selected.target_origin() != "SOURCE_DECLARED"
        || selected.invocation_mode() != InvocationMode::Virtual
        || selected.receiver_role() != ReceiverRole::Expression
        || selected.declared_erasure_descriptor() != "(Ljava/lang/Object;)Ljava/lang/Object;"
        || selected.declared_varargs()
    {
        return None;
    }
    let declarations = source_declaration_sites(program);
    let callback = declarations.iter().map(|declaration| declaration.owner())
        .find(|ty| ty.original_declaration.as_ref() == Some(class))?;
    if callback.kind != TypeKind::Class || !callback.modifiers.contains(&Modifier::Abstract)
        || callback.type_params.len() != 2 || !callback.type_param_bounds.iter().all(Option::is_none)
        || callback.extends.is_some() || !callback.implements.is_empty() || !callback.static_init_blocks.is_empty()
    {
        return None;
    }
    let [member @ Member::Method(sam)] = callback.members.as_slice() else { return None; };
    if sam.body.is_some() || !sam.type_params.is_empty()
        || !sam.modifiers.contains(&Modifier::Abstract) || !sam.modifiers.contains(&Modifier::Public)
        || crate::source_callback_erasure::source_method_backend_replaced(&callback.name, sam, facts)
        || crate::original_string_type_binding::named_executable_context(member)
            != Some(OriginalExecutableContext::NamedCallable(method.clone()))
    {
        return None;
    }
    let [formal] = sam.params.as_slice() else { return None; };
    let JavaType::Named { name: input, args: input_args } = &formal.ty else { return None; };
    let JavaType::Named { name: output, args: output_args } = &sam.return_type else { return None; };
    if input == output || !input_args.is_empty() || !output_args.is_empty()
        || !callback.type_params.contains(input) || !callback.type_params.contains(output)
    {
        return None;
    }
    Some(AbstractCollectionCallback {
        owner: class.clone(), method: method.clone(), names: callback.source_names.clone()?,
        type_parameters: callback.type_params.clone(), input: input.clone(), output: output.clone(),
        rust_method: crate::java_signature::source_method_rust_name(sam),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StockVirtualOperation { Get, Put, ContainsKey, Size }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ValueKind { List, Collection, Direct }

impl Layout {
    fn matches(&self, owner: &TypeDecl) -> bool {
        owner.name == self.wire
            && owner.source_names.as_ref() == Some(&self.names)
            && owner.extends.as_ref() == Some(&self.extends)
            && owner.type_params == self.parameters
    }

    pub(crate) fn field_type(&self) -> JavaType {
        let value = self.value_type();
        let key = if self.has_erased_key() {
            JavaType::Named { name: "java.lang.Object".into(), args: vec![] }
        } else {
            self.key.clone()
        };
        JavaType::Named {
            name: self.parent_name().into(),
            args: vec![nullable_java_type(key), nullable_java_type(value)],
        }
    }

    pub(crate) fn parent_name(&self) -> &'static str {
        if self.is_linked() { LINKED_HASH_MAP } else { HASH_MAP }
    }

    pub(crate) fn is_linked(&self) -> bool { self.linked_constructor.is_some() }

    pub(crate) fn has_erased_key(&self) -> bool { !self.is_linked() && self.value_kind == ValueKind::Direct }

    pub(crate) fn has_collection_bucket(&self) -> bool { self.value_kind == ValueKind::Collection }

    pub(crate) fn checked_display_value(&self) -> Option<&str> {
        self.collection_element_binder().or_else(|| self.erased_map_value_binder())
    }

    pub(crate) fn value_type(&self) -> JavaType {
        match self.value_kind {
            ValueKind::List => self.list_type(),
            ValueKind::Collection => JavaType::Named {
                name: COLLECTION.into(),
                args: vec![nullable_java_type(self.element.clone())],
            },
            ValueKind::Direct => self.element.clone(),
        }
    }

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
        if self.has_erased_key() { return None; }
        self.original_key_binder()
    }

    pub(crate) fn original_key_binder(&self) -> Option<&str> {
        let JavaType::Named { name, args } = &self.key else { return None; };
        args.is_empty().then_some(name)
    }

    pub(crate) fn erased_map_value_binder(&self) -> Option<&str> {
        let JavaType::Named { name, args } = &self.element else { return None; };
        (self.has_erased_key() && args.is_empty()).then_some(name)
    }

    fn erased_key_identity(&self) -> Option<String> {
        let JavaType::Named { name, args } = &self.key else { return None; };
        (self.has_erased_key() && args.is_empty()).then(|| format!("{}:{name}", self.names.binary))
    }

    pub(crate) fn erased_key_cast<'a>(
        &self, owner: &TypeDecl, expr: &'a Expr, scope: &PreparedConstructorBodyScope<'_>,
    ) -> Option<&'a Expr> {
        let Expr::Cast { expr: operand, .. } = expr else { return None; };
        let OriginalJavaTypeSelection::TypeVariable { identity } = scope.written_type_operation_target(owner, expr)?
        else { return None; };
        (self.erased_key_identity()?.as_str() == identity).then_some(operand.as_ref())
    }

    pub(crate) fn erased_factory_call(&self, expr: &Expr) -> Option<&ErasedFactory> {
        let Expr::Call { origin, args, .. } = expr else { return None; };
        if args.len() != 1 { return None; }
        let site = origin.original_site()?;
        self.erased_factories.iter().find(|(candidate, _)| candidate == site)
            .map(|(_, factory)| factory)
    }

    pub(crate) fn accepts_erased_factory(&self, interface: &TypeDecl) -> bool {
        let id = interface.original_declaration.as_ref();
        self.erased_factories.iter().any(|(_, factory)| Some(&factory.interface) == id)
    }

    pub(crate) fn collection_element_binder(&self) -> Option<&str> {
        let JavaType::Named { name, args } = &self.element else { return None; };
        (self.has_collection_bucket() && args.is_empty()).then_some(name)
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
        let Expr::Call { name, args, origin, .. } = expression else { return None; };
        let site = origin.original_site()?;
        let mut matches = self.stock_virtual_calls.iter().filter(|(candidate, _)| candidate == site);
        let (_, selected) = matches.next()?;
        if matches.next().is_some() { return None; }
        match (selected, name.as_str(), args.len()) {
            (StockVirtualOperation::Get, "get", 1) | (StockVirtualOperation::Put, "put", 2)
            | (StockVirtualOperation::ContainsKey, "containsKey", 1)
            | (StockVirtualOperation::Size, "size", 0) => Some(*selected),
            _ => None,
        }
    }

    pub(crate) fn map_storage(&self) -> RustSlotShape {
        let mut shape = RustSlotShape::for_storage(self.field_type());
        shape.view = ViewShape::CheckedHashMap;
        if self.value_kind == ValueKind::List {
            shape.nested_collection_views.push((self.list_type(), ViewShape::ListInterface));
        } else if self.has_collection_bucket() {
            shape.nested_collection_views.push((self.value_type(), ViewShape::CollectionInterface));
        } else if self.has_erased_key() {
            shape.erased_reference_storage.require_canonical_at(&[0]);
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
    value_kind: ValueKind,
) -> Option<(OriginalCallSiteId, StockVirtualOperation)> {
    let Expr::Call { receiver, name, args, origin, type_args, .. } = expression else { return None; };
    if !type_args.is_empty() || !crate::native_operation_backend::default_member(HASH_MAP, name, args.len(), &[], facts) {
        return None;
    }
    let (mode, receiver) = match receiver.as_deref() {
        None => (InvocationMode::Virtual, ReceiverRole::None),
        Some(Expr::This) if !linked && value_kind != ValueKind::List =>
            (InvocationMode::Virtual, ReceiverRole::Expression),
        Some(Expr::Super) if !linked && value_kind == ValueKind::Direct && name == "get" =>
            (InvocationMode::Special, ReceiverRole::Super),
        _ => return None,
    };
    let value = match value_kind {
        ValueKind::List => "Ljava/util/List;",
        ValueKind::Collection => "Ljava/util/Collection;",
        ValueKind::Direct => "Ljava/lang/Object;",
    };
    let (operation, descriptor, result) = match (name.as_str(), args.len(), linked) {
        ("get", 1, false) => (StockVirtualOperation::Get, "(Ljava/lang/Object;)Ljava/lang/Object;", value),
        ("put", 2, false) => (StockVirtualOperation::Put, "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", value),
        ("containsKey", 1, false) if value_kind != ValueKind::List =>
            (StockVirtualOperation::ContainsKey, "(Ljava/lang/Object;)Z", "Z"),
        ("size", 0, true) => (StockVirtualOperation::Size, "()I", "I"),
        _ => return None,
    };
    let selected = scope.method_selection(owner, expression).ok().flatten()?;
    let original = selected.original_selection();
    (original.target_binary_owner() == HASH_MAP && original.target_module() == "java.base"
        && original.target_origin() == "CLASS" && original.invocation_mode() == mode
        && original.receiver_role() == receiver && original.java_name() == name
        && original.declared_erasure_descriptor() == descriptor && !original.declared_varargs()
        && original.invocation_result_descriptor() == result)
        .then(|| (origin.original_site().expect("authenticated original call site").clone(), operation))
}

fn checked_hash_map_constructor_chain(owner: &TypeDecl, scope: &PreparedConstructorBodyScope<'_>) -> bool {
    let Some(owner_id) = owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) else {
        return false;
    };
    let mut implicit_stock = false;
    for member in &owner.members {
        let Member::Constructor(ctor) = member else { continue; };
        let Some(OriginalExecutableContext::NamedCallable(caller)) =
            crate::original_string_type_binding::named_executable_context(member) else { return false; };
        let Some(body) = &ctor.body else { return false; };
        let kind = match body.statements.first() {
            Some(crate::java_ir::Stmt::ConstructorInvocation { kind: crate::java_ir::ConstructorInvocationKind::This, .. }) =>
                ConstructorEdgeKind::This,
            Some(crate::java_ir::Stmt::ConstructorInvocation { .. }) => return false,
            _ => ConstructorEdgeKind::ImplicitSuper,
        };
        let Ok(Some(selected)) = scope.chain_selection(&caller, ctor, kind) else { return false; };
        let selected = selected.original_selection();
        if kind == ConstructorEdgeKind::This {
            if selected.target_origin() != ConstructorTargetOrigin::SourceDeclared
                || selected.target_source_owner() != Some(owner_id) || selected.target_source_declaration().is_none()
            {
                return false;
            }
        } else {
            if selected.target_origin() != ConstructorTargetOrigin::Class || selected.target_binary_owner() != HASH_MAP
                || selected.target_module() != "java.base" || selected.declared_erasure_descriptor() != "()V"
            {
                return false;
            }
            implicit_stock = true;
        }
    }
    implicit_stock
}

fn observe_erased_factory(
    layout: &Layout,
    owner: &TypeDecl,
    expression: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    program: &Program,
    facts: &FactSet,
) -> Option<(OriginalCallSiteId, ErasedFactory)> {
    let Expr::Call { receiver: Some(receiver), args, origin, .. } = expression else { return None; };
    let [argument] = args.as_slice() else { return None; };
    layout.erased_key_cast(owner, argument, scope)?;
    let selection = scope.method_selection(owner, expression).ok().flatten()?;
    let selection = selection.original_selection();
    let interface = selection.target_source_owner()?;
    let declaration = selection.target_source_declaration()?;
    if selection.target_origin() != "SOURCE_DECLARED"
        || selection.invocation_mode() != InvocationMode::Interface
        || selection.receiver_role() != ReceiverRole::Expression
        || selection.declared_erasure_descriptor() != "(Ljava/lang/Object;)Ljava/lang/Object;"
        || selection.instantiated_descriptor() != selection.declared_erasure_descriptor()
        || selection.declared_varargs()
    {
        return None;
    }
    let field = scope.field_selection(owner, receiver).ok().flatten()?;
    let field = field.original_selection();
    let OriginalJavaTypeSelection::Declared { binary_name, origin: OriginalSelectedTypeOrigin::Source,
        arguments, .. } = field.declared_type() else { return None; };
    if field.target_source_owner() != layout.names.original_declaration.as_ref()
        || field.is_static() || binary_name != selection.target_binary_owner()
    {
        return None;
    }
    let sites = source_declaration_sites(program);
    let callback = sites.iter().map(|site| site.owner()).find(|owner| {
        owner.original_declaration.as_ref() == Some(interface)
            && owner.kind == TypeKind::Interface
            && owner.type_params.len() == 2
            && owner.type_param_bounds.iter().all(Option::is_none)
            && owner.implements.is_empty() && owner.extends.is_none()
    })?;
    let sam = crate::source_callbacks::declared_single_abstract_method(callback)?;
    let original_sam = sam.original_type_context.as_ref()?.named_declaration_at(sam.span, "method_declaration")?;
    if original_sam != declaration || crate::source_callback_erasure::source_method_backend_replaced(&callback.name, sam, facts) {
        return None;
    }
    let [formal] = sam.params.as_slice() else { return None; };
    let JavaType::Named { name: input, args: input_args } = &formal.ty else { return None; };
    let JavaType::Named { name: output, args: output_args } = &sam.return_type else { return None; };
    let input_ordinal = callback.type_params.iter().position(|name| name == input)?;
    let output_ordinal = callback.type_params.iter().position(|name| name == output)?;
    let value_identity = format!("{}:{}", layout.names.binary, layout.erased_map_value_binder()?);
    if input_ordinal == output_ordinal || !input_args.is_empty() || !output_args.is_empty()
        || arguments.len() != 2
        || arguments[input_ordinal] != (OriginalJavaTypeSelection::TypeVariable { identity: layout.erased_key_identity()? })
        || arguments[output_ordinal] != (OriginalJavaTypeSelection::TypeVariable { identity: value_identity })
    {
        return None;
    }
    Some((origin.original_site()?.clone(), ErasedFactory {
        interface: interface.clone(),
        method: declaration.clone(),
        input: input.clone(),
        output: output.clone(),
        rust_method: crate::java_signature::source_method_rust_name(sam),
    }))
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
        (matches.next().is_none() && parents_backend_current(layout.is_linked(), layout.value_kind, facts))
            .then_some(layout)
    }

    pub(crate) fn erased_factory_interface(&self, owner: &TypeDecl, facts: &FactSet) -> Option<&ErasedFactory> {
        if !base_backend_current(facts) { return None; }
        let id = owner.original_declaration.as_ref()?;
        self.layouts.iter().flat_map(|layout| layout.erased_factories.iter())
            .map(|(_, factory)| factory)
            .find(|factory| &factory.interface == id)
    }
}

fn base_backend_current(facts: &FactSet) -> bool {
    [HASH_MAP, "java.util.AbstractMap", "java.util.Map"].into_iter()
        .all(|owner| crate::native_operation_backend::default_owner(owner, facts))
}

fn parents_backend_current(linked: bool, value_kind: ValueKind, facts: &FactSet) -> bool {
    if linked {
        crate::native_operation_backend::default_owner(LINKED_HASH_MAP, facts)
            && crate::native_operation_backend::default_member(LINKED_HASH_MAP, "new", 3, &[], facts)
    } else {
        let owners: &[_] = match value_kind {
            ValueKind::List => &[LIST, "java.util.ArrayList"],
            ValueKind::Collection => &[COLLECTION, "java.util.LinkedList"],
            ValueKind::Direct => &[],
        };
        owners.iter().all(|owner| crate::native_operation_backend::default_owner(owner, facts))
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
        let (bound_owner, arguments) = prepared.original_bound_parent(names, 0, count)?;
        if !matches!(bound_owner, BoundOwner::External(name) if name == binary) {
            return None;
        }
        let [key, value] = arguments else { return None; };
        let (element, linked_constructor, value_kind) = if linked {
            (value, Some(linked_super_constructor(owner, &scope)?), ValueKind::Direct)
        } else if let BoundType::Named { owner: BoundOwner::External(collection_owner), args } = value {
            let [element] = args.as_slice() else { return None; };
            let value_kind = match collection_owner.as_str() {
                LIST => ValueKind::List,
                COLLECTION => ValueKind::Collection,
                _ => return None,
            };
            if owner.members.iter().any(|member| matches!(member, Member::Constructor(_))) {
                return None;
            }
            let selected = scope.default_super_selection_for_type(owner).ok().flatten()?;
            if selected.target_binary_owner() != HASH_MAP || selected.target_module() != "java.base"
                || selected.target_origin() != ConstructorTargetOrigin::Class
                || selected.declared_erasure_descriptor() != "()V"
            { return None; }
            (element, None, value_kind)
        } else {
            let BoundType::Binder(BinderId { owner: BinderOwner::Type(declaration), index }) = key
            else { return None; };
            if declaration != &names.canonical
                || owner.type_param_bounds.get(*index).is_some_and(Option::is_some)
                || !checked_hash_map_constructor_chain(owner, &scope)
            {
                return None;
            }
            (value, None, ValueKind::Direct)
        };
        if !parents_backend_current(linked, value_kind, facts) { return None; }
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
            value_kind, linked_constructor, linked_hook,
            stock_virtual_calls: Vec::new(), array_list_births: Vec::new(),
            erased_factories: Vec::new(),
        };
        let mut has_explicit_super_get = false;
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expression| {
                    if let Some(operation) = observed_virtual_call(owner, expression, &scope, facts, linked, value_kind) {
                        has_explicit_super_get |= operation.1 == StockVirtualOperation::Get
                            && matches!(expression, Expr::Call { receiver: Some(receiver), .. }
                                if matches!(receiver.as_ref(), Expr::Super));
                        layout.stock_virtual_calls.push(operation);
                    }
                    if !linked && let Some(birth) = layout.observed_array_list_birth(owner, expression, &scope, facts) {
                        layout.array_list_births.push(birth);
                    }
                    if layout.has_erased_key()
                        && let Some(factory) = observe_erased_factory(&layout, owner, expression, &scope, program, facts)
                    {
                        layout.erased_factories.push(factory);
                    }
                });
            }
        }
        (!layout.has_erased_key() || has_explicit_super_get && !layout.erased_factories.is_empty()).then_some(layout)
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
    let [key, collection] = map else { return None; };
    let (collection_class, collection_view) = match layout.value_kind {
        ValueKind::List => (LIST, ViewShape::ListInterface),
        ValueKind::Collection => (COLLECTION, ViewShape::CollectionInterface),
        ValueKind::Direct => return None,
    };
    let [element] = class_arguments(collection, collection_class)? else { return None; };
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
    let [key, JavaType::Named { name: collection_name, args: elements }] = args.as_slice() else {
        return None;
    };
    let [element] = elements.as_slice() else { return None; };
    let collection_type = JavaType::Named {
        name: collection_name.clone(),
        args: vec![nullable_java_type(element.clone())],
    };
    let mut shape = RustSlotShape::for_storage(JavaType::Named {
        name: name.clone(),
        args: vec![nullable_java_type(key.clone()), nullable_java_type(collection_type.clone())],
    });
    shape.retain_nominal_java_type(current);
    shape.view = ViewShape::CheckedHashMap;
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    if collection_view == ViewShape::ListInterface {
        shape.require_native_allocation_at(&[1], shape.native_allocation);
    }
    shape.nested_collection_views.push((collection_type, collection_view));
    Some(shape)
}

/// A checked map created by the method and returned as its original Map
/// interface. The direct original local must be stable and have a single
/// return site, so a different allocation cannot donate its projection.
pub(crate) fn returned_map_alias(
    program: &Program, owner: &TypeDecl, method: &MethodDecl,
    facts: &FactSet, prepared: &PreparedOriginalTypeReplay, usage: &crate::usage::MethodUsageFacts,
) -> Option<(crate::binding_id::BindingId, RustSlotShape)> {
    let body = method.body.as_ref()?;
    let crate::java_ir::Stmt::Return(Some(Expr::Var(returned, _))) = body.statements.last()?
    else { return None; };
    let mut return_count = 0;
    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
        if matches!(stmt, crate::java_ir::Stmt::Return(_)) { return_count += 1; }
    });
    if return_count != 1 { return None; }
    let statement = body.statements.iter().find(|stmt| {
        matches!(stmt, crate::java_ir::Stmt::VarDecl { name, .. } if name == returned)
    })?;
    let crate::java_ir::Stmt::VarDecl { binding: Some(binding), initializer: Some(construction), .. } = statement
    else { return None; };
    let binding_use = usage.binding_facts_for_declaration_id(binding)?;
    if binding_use.uses().contains(&crate::usage::BindingUse::Mutated)
        || !binding_use.uses().contains(&crate::usage::BindingUse::Returned)
        || !matches!(construction, Expr::New { args, .. } if args.is_empty())
        || !crate::call_plan::new_expression_is_plain(construction)
    {
        return None;
    }
    let scope = prepared.constructor_body_scope(program).ok().flatten()?;
    let types = prepared.member_type_transport_scope(prepared.namespace())?;
    let donor = types.local_declaration_graph(&scope, owner, method, statement)?;
    let construction = scope.new_selection_for_type(owner, construction).ok().flatten()?;
    let construction = construction.original_selection();
    if construction.target_origin() != ConstructorTargetOrigin::SourceImplicitDefault
        || construction.declared_erasure_descriptor() != "()V"
    {
        return None;
    }
    let declarations = source_declaration_sites(program);
    let target_owner = declarations.iter().map(|site| site.owner()).find(|target| {
        target.original_declaration.as_ref().is_some_and(|id| Some(id) == construction.target_source_owner())
    })?;
    let layout = facts.native_hash_map_parent_layouts.lookup(target_owner, facts)?;
    if !layout.has_collection_bucket() || target_owner.members.iter().any(|member| {
        matches!(member, Member::Method(method) if !method.modifiers.contains(&Modifier::Static)
            && matches!((method.name.as_str(), method.params.len()),
                ("get" | "remove" | "containsKey", 1) | ("put" | "getOrDefault", 2)
                    | ("size" | "isEmpty" | "keySet" | "entrySet" | "clear", 0)))
    }) {
        return None;
    }
    let member = owner.members.iter().find(|member| matches!(member, Member::Method(current) if current == method))?;
    let target = types.replayed_member_declaration_graph(&scope, owner, member, MemberTypePosition::MethodReturn)?;
    Some((binding.clone(), projected_alias_shape(layout, donor, &target, &method.return_type)?))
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
    selected_empty_list_birth(owner, expr, scope, facts, "java.util.ArrayList")
}

pub(crate) fn selected_empty_list_birth(
    owner: &TypeDecl,
    expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
    list: &str,
) -> bool {
    matches!(expr, Expr::New { args, .. } if args.is_empty())
        && crate::call_plan::new_expression_is_plain(expr)
        && crate::native_operation_backend::default_owner(list, facts)
        && crate::native_operation_backend::default_member(list, "new", 0, &[], facts)
        && scope.new_selection_for_type(owner, expr).ok().flatten().is_some_and(|selected| {
            let original = selected.original_selection();
            original.kind() == ConstructorEdgeKind::New
                && original.target_origin() == ConstructorTargetOrigin::Class
                && original.target_binary_owner() == list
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
