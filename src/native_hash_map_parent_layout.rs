//! Original JDK HashMap superclass storage for directly constructed source classes.
use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    instantiated_native_ancestry::{BinderId, BinderOwner, BoundOwner, BoundType},
    java_ir::{Expr, JavaType, Member, Modifier, Program, SourceTypeNames, TypeDecl, TypeKind},
    original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, OriginalCallSiteId,
        OriginalHierarchySelectedOwner, ReceiverRole, source_declaration_sites},
    original_string_type_binding::{PreparedConstructorBodyScope, PreparedOriginalTypeReplay},
    slot_shape::{RustSlotShape, ViewShape},
    types::nullable_java_type,
};

pub(crate) const HASH_MAP: &str = "java.util.HashMap";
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
    stock_virtual_calls: Vec<(OriginalCallSiteId, StockVirtualOperation)>,
    array_list_births: Vec<crate::diagnostics::Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StockVirtualOperation { Get, Put }

impl Layout {
    fn matches(&self, owner: &TypeDecl) -> bool {
        owner.name == self.wire
            && owner.source_names.as_ref() == Some(&self.names)
            && owner.extends.as_ref() == Some(&self.extends)
            && owner.type_params == self.parameters
    }

    pub(crate) fn field_type(&self) -> JavaType {
        JavaType::Named {
            name: HASH_MAP.into(),
            args: vec![nullable_java_type(self.key.clone()), nullable_java_type(self.list_type())],
        }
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
        let Expr::New { ty: JavaType::Named { args: elements, .. }, args, origin, .. } = expr else { return None; };
        if !args.is_empty() || elements.as_slice() != std::slice::from_ref(&self.element)
            || !crate::call_plan::new_expression_is_plain(expr)
            || !crate::native_operation_backend::default_member("java.util.ArrayList", "new", 0, &[], facts)
        {
            return None;
        }
        let proved = scope.new_selection_for_type(owner, expr).ok().flatten().is_some_and(|selected| {
            let original = selected.original_selection();
            original.kind() == ConstructorEdgeKind::New
                && original.target_origin() == ConstructorTargetOrigin::Class
                && original.target_binary_owner() == "java.util.ArrayList"
                && original.target_module() == "java.base"
                && original.declared_erasure_descriptor() == "()V"
        });
        proved.then(|| origin.source_span()).flatten()
    }

    pub(crate) fn stock_virtual_operation(&self, expression: &Expr) -> Option<StockVirtualOperation> {
        let Expr::Call { receiver: None, name, args, origin, .. } = expression else { return None; };
        let site = origin.original_site()?;
        let mut matches = self.stock_virtual_calls.iter().filter(|(candidate, _)| candidate == site);
        let (_, selected) = matches.next()?;
        if matches.next().is_some() { return None; }
        match (selected, name.as_str(), args.len()) {
            (StockVirtualOperation::Get, "get", 1) | (StockVirtualOperation::Put, "put", 2) => Some(*selected),
            _ => None,
        }
    }

    pub(crate) fn map_storage(&self) -> RustSlotShape {
        let mut shape = RustSlotShape::for_storage(self.field_type());
        shape.view = ViewShape::CheckedHashMap;
        shape.nested_collection_views.push((self.list_type(), ViewShape::ListInterface));
        shape
    }
}

fn observed_virtual_call(
    owner: &TypeDecl,
    expression: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> Option<(OriginalCallSiteId, StockVirtualOperation)> {
    let Expr::Call { receiver: None, name, args, origin, type_args, .. } = expression else { return None; };
    if !type_args.is_empty() || !crate::native_operation_backend::default_member(HASH_MAP, name, args.len(), &[], facts) {
        return None;
    }
    let (operation, descriptor) = match (name.as_str(), args.len()) {
        ("get", 1) => (StockVirtualOperation::Get, "(Ljava/lang/Object;)Ljava/lang/Object;"),
        ("put", 2) => (StockVirtualOperation::Put, "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;"),
        _ => return None,
    };
    let selected = scope.method_selection(owner, expression).ok().flatten()?;
    let original = selected.original_selection();
    (original.target_binary_owner() == HASH_MAP && original.target_module() == "java.base"
        && original.target_origin() == "CLASS" && original.invocation_mode() == InvocationMode::Virtual
        && original.receiver_role() == ReceiverRole::None && original.java_name() == name
        && original.declared_erasure_descriptor() == descriptor && !original.declared_varargs()
        && original.invocation_result_descriptor() == "Ljava/util/List;")
        .then(|| (origin.original_site().expect("authenticated original call site").clone(), operation))
}

impl Catalog {
    pub(crate) fn extend_from(&mut self, other: Self) {
        for layout in other.layouts {
            if !self.layouts.contains(&layout) { self.layouts.push(layout); }
        }
    }

    pub(crate) fn lookup(&self, owner: &TypeDecl, facts: &FactSet) -> Option<&Layout> {
        if !backend_current(facts) { return None; }
        let mut matches = self.layouts.iter().filter(|layout| layout.matches(owner));
        let layout = matches.next()?;
        matches.next().is_none().then_some(layout)
    }
}

fn backend_current(facts: &FactSet) -> bool {
    [HASH_MAP, "java.util.AbstractMap", "java.util.Map", LIST, "java.util.ArrayList"].into_iter()
        .all(|owner| crate::native_operation_backend::default_owner(owner, facts))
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
    let declarations = source_declaration_sites(program);
    let layouts = declarations.iter().filter_map(|site| {
        let owner = site.owner();
        if owner.kind != TypeKind::Class || owner.modifiers.contains(&Modifier::Abstract)
            || owner.members.iter().any(|member| matches!(member, Member::Constructor(_)))
        { return None; }
        let names = owner.source_names.as_ref()?;
        let extends = owner.extends.as_ref()?;
        let count = 1 + owner.implements.len();
        if !matches!(prepared.original_selected_superclass_owner(names, count),
            Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module })
                if canonical == HASH_MAP && binary == HASH_MAP && module == "java.base")
        { return None; }
        let (bound_owner, arguments) = prepared.original_bound_parent(names, 0, count)?;
        if !matches!(bound_owner, BoundOwner::External(name) if name == HASH_MAP) {
            return None;
        }
        let [key, BoundType::Named { owner: BoundOwner::External(list_owner), args }] = arguments
        else { return None; };
        let [element] = args.as_slice() else { return None; };
        if list_owner != LIST { return None; }
        let binder = |ty: &BoundType| {
            let BoundType::Binder(BinderId { owner: BinderOwner::Type(declaration), index }) = ty
            else { return None; };
            (declaration == &names.canonical).then_some(())?;
            Some(JavaType::Named { name: owner.type_params.get(*index)?.clone(), args: Vec::new() })
        };
        let selected = scope.default_super_selection_for_type(owner).ok().flatten()?;
        if selected.target_binary_owner() != HASH_MAP || selected.target_module() != "java.base"
            || selected.target_origin() != ConstructorTargetOrigin::Class
            || selected.declared_erasure_descriptor() != "()V"
        { return None; }
        // Until descendant layout replay and virtual operations are proven,
        // refuse this direct-source layout when the packet has a child.
        if declarations.iter().any(|candidate| {
            let child = candidate.owner();
            child.extends.is_some() && child.source_names.as_ref().is_some_and(|child_names|
                matches!(prepared.original_selected_superclass_owner(child_names, 1 + child.implements.len()),
                    Some(OriginalHierarchySelectedOwner::Source { declaration, .. })
                        if Some(declaration) == names.original_declaration.as_ref()))
        }) { return None; }
        let mut layout = Layout {
            names: names.clone(), wire: owner.name.clone(), extends: extends.clone(),
            parameters: owner.type_params.clone(), key: binder(key)?, element: binder(element)?,
            stock_virtual_calls: Vec::new(), array_list_births: Vec::new(),
        };
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expression| {
                    if let Some(operation) = observed_virtual_call(owner, expression, &scope, facts) {
                        layout.stock_virtual_calls.push(operation);
                    }
                    if let Some(birth) = layout.observed_array_list_birth(owner, expression, &scope, facts) {
                        layout.array_list_births.push(birth);
                    }
                });
            }
        }
        Some(layout)
    }).collect();
    Catalog { layouts }
}
