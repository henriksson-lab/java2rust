//! Original constructor evidence for a privately owned checked TreeMap field.
use crate::execution_world::WorldPlan;
use crate::facts::FactSet;
use crate::java_ir::{
    BinaryOp, ConstructorDecl, ConstructorInvocationKind, Expr, FieldDecl, JavaType, Member,
    MethodDecl, Modifier, Program, SourceTypeNames, Stmt, TypeDecl, TypeKind,
};
use crate::original_java_authority::{
    ConstructorEdgeKind, ConstructorTargetOrigin, FieldReceiverRole, InvocationMode,
    OriginalDeclarationId, OriginalExecutableContext, OriginalJavaTypeSelection as Selection,
    OriginalSelectedTypeOrigin, ReceiverRole, exact_expr_image, source_declaration_sites,
};
use crate::original_string_type_binding::{
    MemberTypePosition, PreparedConstructorBodyScope, PreparedMemberTypeTransportScope,
    PreparedOriginalTypeReplay, named_executable_context,
};

const MAP: &str = "java.util.NavigableMap";
const TREE: &str = "java.util.TreeMap";
const COMPARATOR: &str = "java.util.Comparator";
const SORTED_MAP: &str = "java.util.SortedMap";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Catalog {
    layouts: Vec<Layout>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    owner: SourceTypeNames,
    wire: String,
    field: OriginalDeclarationId,
    declared: JavaType,
    key: JavaType,
    value: JavaType,
    mutable_value_owner: Option<SourceTypeNames>,
    births: Vec<BirthSite>,
    calls: Vec<CallSite>,
    comparator_formals: Vec<(OriginalDeclarationId, usize)>,
    comparator_getters: Vec<OriginalDeclarationId>,
    view_getters: Vec<(OriginalDeclarationId, Operation)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Birth {
    Empty,
    Comparator,
    SortedCopy,
}

#[derive(Clone, Debug)]
struct BirthSite {
    expression: Expr,
    birth: Birth,
}

impl PartialEq for BirthSite {
    fn eq(&self, other: &Self) -> bool {
        self.birth == other.birth && exact_expr_image(&self.expression, &other.expression)
    }
}

// All admitted expressions are plain TreeMap allocations with no operand, a
// formal reference, or a field access through that reference.
impl Eq for BirthSite {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Get,
    Put,
    Remove,
    ContainsKey,
    Size,
    IsEmpty,
    Comparator,
    KeySet,
    Values,
}

impl Operation {
    pub(crate) fn view_child(self) -> Option<(usize, &'static str)> {
        match self {
            Self::KeySet => Some((0, "java.util.Set")),
            Self::Values => Some((1, "java.util.Collection")),
            _ => None,
        }
    }

    fn select(name: &str, descriptor: &str, arity: usize) -> Option<Self> {
        match (name, descriptor, arity) {
            ("get", "(Ljava/lang/Object;)Ljava/lang/Object;", 1) => Some(Self::Get),
            ("put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", 2) => {
                Some(Self::Put)
            }
            ("remove", "(Ljava/lang/Object;)Ljava/lang/Object;", 1) => Some(Self::Remove),
            ("containsKey", "(Ljava/lang/Object;)Z", 1) => Some(Self::ContainsKey),
            ("keySet", "()Ljava/util/Set;", 0) => Some(Self::KeySet),
            ("values", "()Ljava/util/Collection;", 0) => Some(Self::Values),
            ("size", "()I", 0) => Some(Self::Size),
            ("isEmpty", "()Z", 0) => Some(Self::IsEmpty),
            ("comparator", "()Ljava/util/Comparator;", 0) => Some(Self::Comparator),
            _ => None,
        }
    }

    fn member(self) -> (&'static str, usize) {
        match self {
            Self::Get => ("get", 1),
            Self::Put => ("put", 2),
            Self::Remove => ("remove", 1),
            Self::ContainsKey => ("containsKey", 1),
            Self::KeySet => ("keySet", 0),
            Self::Values => ("values", 0),
            Self::Size => ("size", 0),
            Self::IsEmpty => ("isEmpty", 0),
            Self::Comparator => ("comparator", 0),
        }
    }
}

#[derive(Clone, Debug)]
struct CallSite {
    expression: Expr,
    operation: Operation,
    declaring_class: String,
}

impl PartialEq for CallSite {
    fn eq(&self, other: &Self) -> bool {
        self.operation == other.operation
            && self.declaring_class == other.declaring_class
            && exact_expr_image(&self.expression, &other.expression)
    }
}

impl Eq for CallSite {}

impl Layout {
    fn matches_owner(&self, owner: &TypeDecl) -> bool {
        owner.name == self.wire
            && owner.source_names.as_ref() == Some(&self.owner)
            && owner.kind == TypeKind::Class
            && owner.modifiers.contains(&Modifier::Final)
    }

    fn matches_field(&self, field: &FieldDecl) -> bool {
        private_final_field(field)
            && self.declared == field.ty
            && field
                .original_type_use
                .as_ref()
                .is_some_and(|origin| origin.declaration() == &self.field)
    }

    pub(crate) fn key_type(&self) -> &JavaType {
        &self.key
    }

    pub(crate) fn value_type(&self) -> &JavaType {
        &self.value
    }

    pub(crate) fn comparator_formal(&self, ctor: &ConstructorDecl) -> Option<usize> {
        let declaration = ctor
            .original_type_context
            .as_ref()?
            .named_declaration_at(ctor.span, "constructor_declaration")?;
        self.comparator_formals
            .iter()
            .find_map(|(id, position)| (id == declaration).then_some(*position))
    }

    pub(crate) fn view_getter(&self, method: &MethodDecl) -> Option<Operation> {
        let id = method.original_type_context.as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        let [Stmt::Return(Some(expression))] = method.body.as_ref()?.statements.as_slice() else {
            return None;
        };
        let operation = self.view_getters.iter().find_map(|(known, operation)| {
            (id == known).then_some(*operation)
        })?;
        self.calls.iter().any(|call| call.operation == operation
            && exact_expr_image(&call.expression, expression)).then_some(operation)
    }

    pub(crate) fn comparator_getter(&self, method: &MethodDecl) -> bool {
        method
            .original_type_context
            .as_ref()
            .and_then(|syntax| syntax.named_declaration_at(method.span, "method_declaration"))
            .is_some_and(|id| self.comparator_getters.contains(id))
    }
}

impl Catalog {
    pub(crate) fn extend_value_storage_requirements(
        &self,
        program: &Program,
        requirements: &mut std::collections::BTreeMap<
            String,
            crate::storage_strategy::StoragePlacement,
        >,
    ) {
        for site in source_declaration_sites(program) {
            let owner = site.owner();
            if owner.source_names.as_ref().is_some_and(|names| {
                self.layouts
                    .iter()
                    .any(|layout| layout.mutable_value_owner.as_ref() == Some(names))
            }) {
                let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
                requirements
                    .entry(owner.name.clone())
                    .and_modify(|previous| *previous = previous.join(placement))
                    .or_insert(placement);
            }
        }
    }

    pub(crate) fn retains_key_formal(&self, owner: &TypeDecl, ty: &JavaType) -> bool {
        self.layouts
            .iter()
            .any(|layout| layout.matches_owner(owner) && layout.key_type() == ty)
    }

    pub(crate) fn collect(
        program: &Program,
        prepared: Option<&PreparedOriginalTypeReplay>,
        facts: &FactSet,
        world: &WorldPlan,
    ) -> Self {
        if world.is_jvm() || !backend_current(facts) {
            return Self::default();
        }
        let Some(prepared) =
            prepared.filter(|value| value.matches_current_declaration_census(program))
        else {
            return Self::default();
        };
        let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
            return Self::default();
        };
        let namespace = prepared.namespace();
        let Some(types) = prepared.member_type_transport_scope(namespace) else {
            return Self::default();
        };
        let originals = source_declaration_sites(namespace);
        let mut layouts = Vec::new();
        for site in source_declaration_sites(program) {
            let owner = site.owner();
            if owner.kind != TypeKind::Class || !owner.modifiers.contains(&Modifier::Final) {
                continue;
            }
            let Some(names) = &owner.source_names else {
                continue;
            };
            let mut matching = originals
                .iter()
                .map(|site| site.owner())
                .filter(|candidate| candidate.source_names.as_ref() == Some(names));
            let Some(original) = matching.next() else {
                continue;
            };
            if matching.next().is_some() {
                continue;
            }
            for member in &owner.members {
                let Member::Field(field) = member else {
                    continue;
                };
                if let Some(layout) = collect_field(owner, original, field, &scope, &types, facts) {
                    layouts.push(layout);
                }
            }
        }
        Self { layouts }
    }

    pub(crate) fn extend_from(&mut self, other: Self) {
        for layout in other.layouts {
            if !self.layouts.contains(&layout) {
                self.layouts.push(layout);
            }
        }
    }

    pub(crate) fn field(
        &self,
        owner: &TypeDecl,
        field: &FieldDecl,
        facts: &FactSet,
    ) -> Option<&Layout> {
        if !backend_current(facts) || !owner.members.iter().any(|member| {
            matches!(member, Member::Field(candidate) if std::ptr::eq(candidate, field))
        }) {
            return None;
        }
        let mut matches = self
            .layouts
            .iter()
            .filter(|layout| layout.matches_owner(owner) && layout.matches_field(field));
        let layout = matches.next()?;
        matches.next().is_none().then_some(layout)
    }

    pub(crate) fn birth(
        &self,
        owner: &TypeDecl,
        expression: &Expr,
        facts: &FactSet,
    ) -> Option<Birth> {
        if !backend_current(facts) {
            return None;
        }
        let mut matches = self
            .layouts
            .iter()
            .filter(|layout| {
                layout.matches_owner(owner) && owner.members.iter().any(|member| {
                matches!(member, Member::Field(field) if layout.matches_field(field))
            })
            })
            .flat_map(|layout| &layout.births)
            .filter(|site| exact_expr_image(&site.expression, expression));
        let site = matches.next()?;
        (matches.next().is_none() && birth_backend_current(site.birth, facts)).then_some(site.birth)
    }

    pub(crate) fn selected_view(
        &self,
        current_owner: &str,
        expression: &Expr,
        facts: &FactSet,
    ) -> Option<Operation> {
        if !backend_current(facts) {
            return None;
        }
        let mut candidates = self.layouts.iter()
            .filter(|layout| layout.wire == current_owner)
            .flat_map(|layout| &layout.calls)
            .filter(|site| site.operation.view_child().is_some()
                && exact_expr_image(&site.expression, expression));
        let call = candidates.next()?;
        let (name, arity) = call.operation.member();
        (candidates.next().is_none() && crate::native_operation_backend::default_member(
            &call.declaring_class, name, arity, &[], facts,
        )).then_some(call.operation)
    }

    pub(crate) fn stock_call(
        &self,
        owner: &TypeDecl,
        expression: &Expr,
        facts: &FactSet,
    ) -> Option<Operation> {
        self.call_layout(owner, expression, facts).map(|(_, operation)| operation)
    }

    fn call_layout(
        &self, owner: &TypeDecl, expression: &Expr, facts: &FactSet,
    ) -> Option<(&Layout, Operation)> {
        if !backend_current(facts) {
            return None;
        }
        let mut matches = self
            .layouts
            .iter()
            .filter(|layout| {
                layout.matches_owner(owner) && owner.members.iter().any(|member| {
                matches!(member, Member::Field(field) if layout.matches_field(field))
            })
            })
            .flat_map(|layout| layout.calls.iter().map(move |site| (layout, site)))
            .filter(|(_, site)| exact_expr_image(&site.expression, expression));
        let (layout, site) = matches.next()?;
        let (name, arity) = site.operation.member();
        (matches.next().is_none()
            && crate::native_operation_backend::default_member(
                &site.declaring_class,
                name,
                arity,
                &[],
                facts,
            ))
        .then_some((layout, site.operation))
    }

    pub(crate) fn method_copies_key(
        &self, owner: &TypeDecl, method: &MethodDecl, binder: &str, facts: &FactSet,
    ) -> bool {
        let Some(body) = &method.body else { return false; };
        let mut copies = false;
        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
            copies |= self.call_layout(owner, expr, facts).is_some_and(|(layout, operation)| {
                key_is_binder(layout, binder)
                    && matches!(operation, Operation::Get | Operation::Put | Operation::Remove | Operation::ContainsKey)
            });
        });
        copies
    }

    pub(crate) fn constructor_copies_key(
        &self, owner: &TypeDecl, ctor: &ConstructorDecl, binder: &str, facts: &FactSet,
    ) -> bool {
        let Some(body) = &ctor.body else { return false; };
        if !birth_backend_current(Birth::SortedCopy, facts) {
            return false;
        }
        let mut copies = false;
        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
            copies |= self.layouts.iter().any(|layout| layout.matches_owner(owner)
                && key_is_binder(layout, binder) && layout.births.iter().any(|site| {
                    site.birth == Birth::SortedCopy && exact_expr_image(&site.expression, expr)
                }));
        });
        copies
    }
}

fn key_is_binder(layout: &Layout, binder: &str) -> bool {
    matches!(layout.key_type(), JavaType::Named { name, args }
        if name == binder && args.is_empty() && layout.owner.original_declaration.is_some())
}

fn private_final_field(field: &FieldDecl) -> bool {
    field.modifiers.contains(&Modifier::Private)
        && field.modifiers.contains(&Modifier::Final)
        && !field.modifiers.contains(&Modifier::Static)
        && field.initializer.is_none()
}

fn backend_current(facts: &FactSet) -> bool {
    [
        MAP,
        TREE,
        COMPARATOR,
        SORTED_MAP,
        "java.lang.String",
        "java.lang.Comparable",
    ]
    .into_iter()
    .all(|owner| crate::native_operation_backend::default_owner(owner, facts))
}

fn birth_backend_current(birth: Birth, facts: &FactSet) -> bool {
    let argument = match birth {
        Birth::Empty => None,
        Birth::Comparator => Some(COMPARATOR),
        Birth::SortedCopy => Some(SORTED_MAP),
    };
    let types = argument
        .into_iter()
        .map(|name| JavaType::Named {
            name: name.into(),
            args: Vec::new(),
        })
        .collect::<Vec<_>>();
    crate::native_operation_backend::default_member(TREE, "new", types.len(), &types, facts)
}

fn stock_arguments<'a>(graph: &'a Selection, owner: &str) -> Option<&'a [Selection]> {
    let Selection::Declared {
        binary_name,
        module,
        origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None,
        arguments,
    } = graph
    else {
        return None;
    };
    (binary_name == owner && module == "java.base").then_some(arguments.as_slice())
}

fn source_arguments<'a>(graph: &'a Selection, owner: &SourceTypeNames) -> Option<&'a [Selection]> {
    let Selection::Declared {
        binary_name,
        origin: OriginalSelectedTypeOrigin::Source,
        arguments,
        ..
    } = graph
    else {
        return None;
    };
    (binary_name == &owner.binary).then_some(arguments.as_slice())
}

fn collect_field(
    owner: &TypeDecl,
    original: &TypeDecl,
    field: &FieldDecl,
    scope: &PreparedConstructorBodyScope<'_>,
    types: &PreparedMemberTypeTransportScope<'_>,
    facts: &FactSet,
) -> Option<Layout> {
    if !private_final_field(field) || !scope.contains_current_type(owner) {
        return None;
    }
    let names = owner.source_names.as_ref()?;
    let owner_id = names.original_declaration.as_ref()?;
    let field_id = field.original_type_use.as_ref()?.declaration();
    if !field_id.is_direct_field_of(owner_id) {
        return None;
    }
    let mut fields = original.members.iter().filter_map(|member| {
        let Member::Field(candidate) = member else {
            return None;
        };
        (candidate.original_type_use.as_ref()?.declaration() == field_id)
            .then_some((member, candidate))
    });
    let (member, original_field) = fields.next()?;
    if fields.next().is_some() || !private_final_field(original_field) {
        return None;
    }
    let graph = types.member_declaration_graph(
        original,
        member,
        MemberTypePosition::Field,
        &original_field.ty,
    )?;
    let [key, value] = stock_arguments(graph, MAP)? else {
        return None;
    };
    let JavaType::Named { name, args } = &field.ty else {
        return None;
    };
    let JavaType::Named {
        name: original_name,
        args: original_args,
    } = &original_field.ty
    else {
        return None;
    };
    if ![name, original_name]
        .into_iter()
        .all(|name| matches!(name.as_str(), MAP | "NavigableMap"))
    {
        return None;
    }
    let [key_type, value_type] = args.as_slice() else {
        return None;
    };
    let [original_key, original_value] = original_args.as_slice() else {
        return None;
    };
    let stock_string = |graph| stock_arguments(graph, "java.lang.String") == Some(&[]);
    let mutable_value_owner = if stock_string(key) && stock_string(value) {
        if original_args != args {
            return None;
        }
        None
    } else {
        let JavaType::Named { name: binder, args } = key_type else {
            return None;
        };
        if original_key != key_type
            || !args.is_empty()
            || !owner.type_params.contains(binder)
            || !matches!(key, Selection::TypeVariable { identity } if *identity == format!("{}:{binder}", names.binary))
        {
            return None;
        }
        let JavaType::Named {
            name: value_name,
            args: value_args,
        } = value_type
        else {
            return None;
        };
        let JavaType::Named {
            name: original_value_name,
            args: original_value_args,
        } = original_value
        else {
            return None;
        };
        if value_args.as_slice() != std::slice::from_ref(key_type)
            || original_value_args != value_args
        {
            return None;
        }
        let mut children = original.members.iter().filter_map(|member| {
            let Member::Type(nested) = member else {
                return None;
            };
            let child = nested.source_names.as_ref()?;
            let simple = child.binary.rsplit_once('$')?.1;
            let qualified = format!("{}.{simple}", owner.name);
            let short_qualified = format!("{}.{simple}", names.binary.rsplit('.').next()?);
            let approved_names = [
                nested.name.as_str(),
                child.canonical.as_str(),
                child.binary.as_str(),
                simple,
                &qualified,
                &short_qualified,
            ];
            (nested.kind == TypeKind::Class
                && nested.modifiers.contains(&Modifier::Static)
                && nested.type_params.len() == 1
                && child
                    .original_declaration
                    .as_ref()?
                    .is_direct_type_child_of(owner_id)
                && approved_names.contains(&value_name.as_str())
                && approved_names.contains(&original_value_name.as_str())
                && source_arguments(value, child) == Some(std::slice::from_ref(key)))
            .then_some((nested, child))
        });
        let (nested, child) = children.next()?;
        if children.next().is_some() {
            return None;
        }
        nested.members.iter().any(|member| matches!(member, Member::Field(field)
            if !field.modifiers.contains(&Modifier::Static) && !field.modifiers.contains(&Modifier::Final)))
            .then(|| child.clone())
    };

    let proof = ConstructorProof {
        owner,
        original,
        field: field_id,
        graph,
        key,
        scope,
        types,
        facts,
    };
    let (births, comparator_formals) = proof.all_births()?;
    let (calls, comparator_getters, view_getters) = proof.calls();
    Some(Layout {
        owner: names.clone(),
        wire: owner.name.clone(),
        field: field_id.clone(),
        declared: field.ty.clone(),
        key: key_type.clone(),
        value: value_type.clone(),
        mutable_value_owner,
        births,
        calls,
        comparator_formals,
        comparator_getters,
        view_getters,
    })
}

struct ConstructorProof<'a, 'scope, 'types> {
    owner: &'a TypeDecl,
    original: &'a TypeDecl,
    field: &'a OriginalDeclarationId,
    graph: &'a Selection,
    key: &'a Selection,
    scope: &'a PreparedConstructorBodyScope<'scope>,
    types: &'a PreparedMemberTypeTransportScope<'types>,
    facts: &'a FactSet,
}

impl ConstructorProof<'_, '_, '_> {
    fn all_births(&self) -> Option<(Vec<BirthSite>, Vec<(OriginalDeclarationId, usize)>)> {
        let mut births = Vec::new();
        let mut terminal = Vec::new();
        let mut delegations = Vec::new();
        let mut comparator_formals = Vec::new();
        let owner_id = self
            .owner
            .source_names
            .as_ref()?
            .original_declaration
            .as_ref()?;
        for member in &self.owner.members {
            let Member::Constructor(ctor) = member else {
                continue;
            };
            let context = named_executable_context(member)?;
            let OriginalExecutableContext::NamedCallable(caller) = &context else {
                return None;
            };
            let body = ctor.body.as_ref()?;
            if let Some(Stmt::ConstructorInvocation {
                kind: ConstructorInvocationKind::This,
                args,
                ..
            }) = body.statements.first()
            {
                let selection = self
                    .scope
                    .chain_selection(caller, ctor, ConstructorEdgeKind::This)
                    .ok()
                    .flatten()?;
                let original = selection.original_selection();
                if original.kind() != ConstructorEdgeKind::This
                    || original.target_source_owner() != Some(owner_id)
                    || original.target_origin() != ConstructorTargetOrigin::SourceDeclared
                {
                    return None;
                }
                delegations.push((
                    caller.clone(),
                    original.target_source_declaration()?.clone(),
                    args.iter()
                        .map(|operand| self.comparator_formal(&context, ctor, operand))
                        .collect::<Vec<_>>(),
                ));
                continue;
            }
            let mut assignments = body
                .statements
                .iter()
                .filter_map(assignment)
                .filter(|(left, _)| self.field_use(&context, left, true));
            let (_, expression) = assignments.next()?;
            if assignments.next().is_some() {
                return None;
            }
            let (birth, comparator_formal) = self.birth(&context, ctor, expression)?;
            if let Some(position) = comparator_formal {
                comparator_formals.push((caller.clone(), position));
            }
            terminal.push(caller.clone());
            births.push(BirthSite {
                expression: expression.clone(),
                birth,
            });
        }
        if births.is_empty() {
            return None;
        }
        for (_, target, _) in &delegations {
            let mut current = target;
            let mut remaining = delegations.len();
            while !terminal.contains(current) {
                remaining = remaining.checked_sub(1)?;
                let mut next = delegations
                    .iter()
                    .filter(|(caller, _, _)| caller == current);
                let target = &next.next()?.1;
                if next.next().is_some() {
                    return None;
                }
                current = target;
            }
        }
        for _ in 0..delegations.len() {
            let before = comparator_formals.len();
            for (caller, target, arguments) in &delegations {
                if comparator_formals.iter().any(|(id, _)| id == caller) {
                    continue;
                }
                if let Some(position) = comparator_formals
                    .iter()
                    .find_map(|(id, position)| (id == target).then_some(*position))
                    .and_then(|position| arguments.get(position).copied().flatten())
                {
                    comparator_formals.push((caller.clone(), position));
                }
            }
            if before == comparator_formals.len() {
                break;
            }
        }
        Some((births, comparator_formals))
    }

    fn calls(&self) -> (Vec<CallSite>, Vec<OriginalDeclarationId>, Vec<(OriginalDeclarationId, Operation)>) {
        let mut calls = Vec::new();
        let mut getters = Vec::new();
        let mut view_getters = Vec::new();
        for member in &self.owner.members {
            let body = match member {
                Member::Method(method) => method.body.as_ref(),
                Member::Constructor(ctor) => ctor.body.as_ref(),
                _ => None,
            };
            let Some(body) = body else { continue };
            let Some(context) = named_executable_context(member) else {
                continue;
            };
            crate::semantic_analysis::walk_block_exprs(body, &mut |expression| {
                if let Some(call) = self.stock_call(&context, expression) {
                    calls.push(call);
                }
            });
            if let (Member::Method(method), [Stmt::Return(Some(expression))]) =
                (member, body.statements.as_slice())
                && let Some(call) = calls.iter().find(|call| exact_expr_image(&call.expression, expression))
            {
                if call.operation == Operation::Comparator
                    && self.matches_comparator_return(&context, method)
                {
                    if let OriginalExecutableContext::NamedCallable(id) = context {
                        getters.push(id);
                    }
                } else if let Some((index, collection)) = call.operation.view_child()
                    && self.matches_view_return(&context, method, index, collection)
                    && let OriginalExecutableContext::NamedCallable(id) = context
                {
                    view_getters.push((id, call.operation));
                }
            }
        }
        (calls, getters, view_getters)
    }

    fn stock_call(
        &self,
        context: &OriginalExecutableContext,
        expression: &Expr,
    ) -> Option<CallSite> {
        let Expr::Call {
            receiver: Some(receiver),
            args,
            type_args,
            ..
        } = expression
        else {
            return None;
        };
        if !type_args.is_empty() || !self.field_use(context, receiver, true) {
            return None;
        }
        let selection = self
            .scope
            .method_selection(self.owner, expression)
            .ok()
            .flatten()?;
        let original = selection.original_selection();
        let class = original.target_binary_owner();
        if original.context() != context
            || original.target_module() != "java.base"
            || original.target_origin() != "CLASS"
            || original.target_source_owner().is_some()
            || original.target_source_declaration().is_some()
            || original.receiver_role() != ReceiverRole::Expression
            || original.invocation_mode() != InvocationMode::Interface
            || !matches!(class, MAP | SORTED_MAP | "java.util.Map")
            || original.declared_varargs()
        {
            return None;
        }
        let operation = Operation::select(
            original.java_name(),
            original.declared_erasure_descriptor(),
            args.len(),
        )?;
        let (name, arity) = operation.member();
        if !crate::native_operation_backend::default_owner(class, self.facts)
            || !crate::native_operation_backend::default_member(class, name, arity, &[], self.facts)
        {
            return None;
        }
        Some(CallSite {
            expression: expression.clone(),
            operation,
            declaring_class: class.into(),
        })
    }

    fn matches_view_return(
        &self,
        context: &OriginalExecutableContext,
        method: &MethodDecl,
        index: usize,
        collection: &str,
    ) -> bool {
        if method.modifiers.contains(&Modifier::Static) || !method.type_params.is_empty() {
            return false;
        }
        let mut matching = self.original.members.iter()
            .filter(|member| named_executable_context(member).as_ref() == Some(context));
        let Some(member @ Member::Method(original)) = matching.next() else {
            return false;
        };
        let Some(field_children) = stock_arguments(self.graph, MAP) else {
            return false;
        };
        let Some(child) = field_children.get(index) else {
            return false;
        };
        matching.next().is_none()
            && matches!((&method.return_type, &original.return_type),
                (JavaType::Named { name, args }, JavaType::Named { name: original, args: original_args })
                if [name, original].into_iter().all(|name| name == collection
                    || collection.rsplit('.').next() == Some(name.as_str()))
                    && args.len() == 1 && original_args.len() == 1)
            && self.types.member_declaration_graph(
                self.original, member, MemberTypePosition::MethodReturn, &original.return_type,
            ).and_then(|graph| stock_arguments(graph, collection))
                == Some(std::slice::from_ref(child))
    }

    fn matches_comparator_return(
        &self,
        context: &OriginalExecutableContext,
        method: &MethodDecl,
    ) -> bool {
        let mut matching = self
            .original
            .members
            .iter()
            .filter(|member| named_executable_context(member).as_ref() == Some(context));
        let Some(member @ Member::Method(original)) = matching.next() else {
            return false;
        };
        matching.next().is_none()
            && original.return_type == method.return_type
            && self
                .types
                .member_declaration_graph(
                    self.original,
                    member,
                    MemberTypePosition::MethodReturn,
                    &original.return_type,
                )
                .is_some_and(|graph| self.comparator_type(graph))
    }

    fn field_use(
        &self,
        context: &OriginalExecutableContext,
        expression: &Expr,
        implicit_this: bool,
    ) -> bool {
        let role = match expression {
            Expr::Var(_, _) if implicit_this => FieldReceiverRole::Implicit,
            Expr::FieldAccess(receiver, _, _)
                if matches!(receiver.as_ref(), Expr::This) == implicit_this =>
            {
                FieldReceiverRole::Value
            }
            _ => return false,
        };
        let Some(selection) = self
            .scope
            .field_selection_in_context(self.owner, context, expression)
            .ok()
            .flatten()
        else {
            return false;
        };
        let original = selection.original_selection();
        self.owner.source_names.as_ref().is_some_and(|names| {
            original.target_binary_owner() == names.binary
                && original.target_source_owner() == names.original_declaration.as_ref()
                && original.target_source_declaration() == Some(self.field)
                && original.target_origin() == "SOURCE_DECLARED"
                && original.receiver_role() == role
                && !original.is_static()
                && original.is_final()
                && original.can_view_as_declared_storage()
                && original.declared_type() == self.graph
                && original.use_type() == self.graph
        })
    }

    fn birth(
        &self,
        context: &OriginalExecutableContext,
        ctor: &ConstructorDecl,
        expression: &Expr,
    ) -> Option<(Birth, Option<usize>)> {
        let Expr::New {
            qualifier: None,
            body: None,
            args,
            ..
        } = expression
        else {
            return None;
        };
        if !crate::call_plan::new_expression_is_plain(expression) {
            return None;
        }
        let selection = self
            .scope
            .new_selection(context, expression)
            .ok()
            .flatten()?;
        let original = selection.original_selection();
        if original.context() != context
            || original.kind() != ConstructorEdgeKind::New
            || original.target_origin() != ConstructorTargetOrigin::Class
            || original.target_module() != "java.base"
            || original.target_binary_owner() != TREE
            || original.target_source_owner().is_some()
            || original.target_source_declaration().is_some()
        {
            return None;
        }
        let (birth, comparator_formal) = match (
            original.declared_erasure_descriptor(),
            args.as_slice(),
        ) {
            ("()V", []) => (Birth::Empty, None),
            ("(Ljava/util/Comparator;)V", [argument]) => (
                Birth::Comparator,
                Some(self.comparator_formal(context, ctor, argument)?),
            ),
            ("(Ljava/util/SortedMap;)V", [argument @ Expr::FieldAccess(receiver, _, _)]) => {
                if !self.field_use(context, argument, false) {
                    return None;
                }
                let (_, graph) = self.formal_graph(context, ctor, receiver)?;
                let args = source_arguments(graph, self.owner.source_names.as_ref()?)?;
                if args.len() != self.owner.type_params.len() || !args.iter().zip(&self.owner.type_params)
                    .all(|(argument, binder)| matches!(argument, Selection::TypeVariable { identity }
                        if self.owner.source_names.as_ref().is_some_and(|names| *identity == format!("{}:{binder}", names.binary))))
                {
                    return None;
                }
                (Birth::SortedCopy, None)
            }
            _ => return None,
        };
        birth_backend_current(birth, self.facts).then_some((birth, comparator_formal))
    }

    fn comparator_formal(
        &self,
        context: &OriginalExecutableContext,
        ctor: &ConstructorDecl,
        expression: &Expr,
    ) -> Option<usize> {
        let (index, graph) = self.formal_graph(context, ctor, expression)?;
        self.comparator_type(graph).then_some(index)
    }

    fn comparator_type(&self, graph: &Selection) -> bool {
        let Some([element]) = stock_arguments(graph, COMPARATOR) else {
            return false;
        };
        element == self.key
            || matches!(element, Selection::Wildcard { upper: None, lower: Some(lower) } if lower.as_ref() == self.key)
    }

    fn formal_graph(
        &self,
        context: &OriginalExecutableContext,
        ctor: &ConstructorDecl,
        expression: &Expr,
    ) -> Option<(usize, &Selection)> {
        let Expr::Var(_, origin) = expression else {
            return None;
        };
        let use_site = origin.field_selection_site()?;
        if use_site.executable_context() != context {
            return None;
        }
        let mut formals = ctor.params.iter().enumerate().filter(|(_, param)| {
            !param.is_varargs() && param.source_name == use_site.original_name()
        });
        let (index, _) = formals.next()?;
        if formals.next().is_some() {
            return None;
        }
        let mut matching = self
            .original
            .members
            .iter()
            .filter(|member| named_executable_context(member).as_ref() == Some(context));
        let member = matching.next()?;
        let Member::Constructor(original) = member else {
            return None;
        };
        if matching.next().is_some()
            || original.params.get(index)?.source_name != use_site.original_name()
        {
            return None;
        }
        let graph = self.types.member_declaration_graph(
            self.original,
            member,
            MemberTypePosition::ConstructorParameter(index),
            &original.params[index].ty,
        )?;
        Some((index, graph))
    }
}

fn assignment(statement: &Stmt) -> Option<(&Expr, &Expr)> {
    match statement {
        Stmt::Assign { target, value } => Some((target, value)),
        Stmt::Expr(Expr::Binary {
            op: BinaryOp::Assign,
            left,
            right,
        }) => Some((left.as_ref(), right.as_ref())),
        _ => None,
    }
}
