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
    order_binders: Vec<CheckedTreeOrderBinder>,
}

/// The stock raw Comparable bound of a checked tree key or its checked
/// nested value binder uses Java ordering, rather than a Rust Ord contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckedTreeOrderBinder {
    names: SourceTypeNames,
    ordinal: usize,
    binder: String,
}

impl CheckedTreeOrderBinder {
    pub(crate) fn matches(&self, owner: &TypeDecl, binder: &str) -> bool {
        owner.source_names.as_ref() == Some(&self.names)
            && self.binder == binder
            && owner.type_params.get(self.ordinal).is_some_and(|name| name == binder)
            && owner.type_param_bounds.get(self.ordinal).and_then(Option::as_ref)
                .is_some_and(raw_comparable_bound)
    }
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
    snapshot_removal: Option<SnapshotRemoval>,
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

#[derive(Clone, Debug)]
struct SnapshotRemoval {
    snapshot: Expr,
    removal: Expr,
}

impl PartialEq for SnapshotRemoval {
    fn eq(&self, other: &Self) -> bool {
        exact_expr_image(&self.snapshot, &other.snapshot)
            && exact_expr_image(&self.removal, &other.removal)
    }
}
impl Eq for SnapshotRemoval {}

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
    DescendingKeySet,
    Values,
    FirstEntry,
    LastEntry,
}

impl Operation {
    pub(crate) fn view_child(self) -> Option<(usize, &'static str)> {
        match self {
            Self::KeySet => Some((0, "java.util.Set")),
            Self::DescendingKeySet => Some((0, "java.util.NavigableSet")),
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
            ("descendingKeySet", "()Ljava/util/NavigableSet;", 0) => Some(Self::DescendingKeySet),
            ("values", "()Ljava/util/Collection;", 0) => Some(Self::Values),
            ("firstEntry", "()Ljava/util/Map$Entry;", 0) => Some(Self::FirstEntry),
            ("lastEntry", "()Ljava/util/Map$Entry;", 0) => Some(Self::LastEntry),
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
            Self::DescendingKeySet => ("descendingKeySet", 0),
            Self::Values => ("values", 0),
            Self::FirstEntry => ("firstEntry", 0),
            Self::LastEntry => ("lastEntry", 0),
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

pub(crate) struct ValuesFindFirst<'a> {
    pub(crate) view: &'a Expr,
    pub(crate) predicate: &'a Expr,
}

impl Catalog {
    /// A sequential inline pipeline over this owner's original values getter.
    /// The stock Java methods below grant the fused native endpoint, not the
    /// shape or the spelling of an arbitrary Collection or Stream expression.
    pub(crate) fn values_find_first<'a>(
        &self,
        owner: &TypeDecl,
        expr: &'a Expr,
        scope: &PreparedConstructorBodyScope<'_>,
        facts: &FactSet,
    ) -> Option<ValuesFindFirst<'a>> {
        let Expr::Call { receiver: Some(filter), args, type_args, .. } = expr else { return None; };
        if !args.is_empty() || !type_args.is_empty() || !backend_current(facts) { return None; }
        let Expr::Call { receiver: Some(stream), args, type_args, .. } = filter.as_ref() else { return None; };
        let [predicate @ Expr::Lambda { params, .. }] = args.as_slice() else { return None; };
        if params.len() != 1 || !type_args.is_empty() { return None; }
        let Expr::Call { receiver: Some(view), args, type_args, .. } = stream.as_ref() else { return None; };
        if !args.is_empty() || !type_args.is_empty() { return None; }
        let Expr::Call { receiver: None, args, type_args, .. } = view.as_ref() else { return None; };
        if !args.is_empty() || !type_args.is_empty() { return None; }
        let owner_id = owner.source_names.as_ref()?.original_declaration.as_ref()?;
        let view_call = scope.method_selection(owner, view).ok().flatten()?;
        let view_call = view_call.original_selection();
        let getter = view_call.target_source_declaration()?;
        if view_call.target_source_owner() != Some(owner_id)
            || view_call.receiver_role() != ReceiverRole::None
            || view_call.invocation_mode() != InvocationMode::Virtual
            || view_call.declared_erasure_descriptor() != "()Ljava/util/Collection;"
        { return None; }
        let mut layouts = self.layouts.iter().filter(|layout| layout.matches_owner(owner)
            && owner.members.iter().any(|member| matches!(member, Member::Field(field)
                if layout.matches_field(field)))
            && owner.members.iter().any(|member| matches!(member, Member::Method(method)
                if named_executable_context(member) == Some(OriginalExecutableContext::NamedCallable(getter.clone()))
                    && layout.view_getter(method) == Some(Operation::Values))));
        layouts.next()?;
        if layouts.next().is_some() { return None; }

        let methods = [
            (stream.as_ref(), "java.util.Collection", "stream", "()Ljava/util/stream/Stream;", 0),
            (filter.as_ref(), "java.util.stream.Stream", "filter", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;", 1),
            (expr, "java.util.stream.Stream", "findFirst", "()Ljava/util/Optional;", 0),
        ];
        for (call, binary, name, descriptor, arity) in methods {
            let selected = scope.method_selection(owner, call).ok().flatten()?;
            let original = selected.original_selection();
            if original.context() != view_call.context() || original.target_binary_owner() != binary
                || original.target_module() != "java.base" || original.target_origin() != "CLASS"
                || original.target_source_owner().is_some() || original.target_source_declaration().is_some()
                || original.receiver_role() != ReceiverRole::Expression
                || original.invocation_mode() != InvocationMode::Interface
                || original.java_name() != name || original.declared_erasure_descriptor() != descriptor
                || original.declared_varargs() || original.argument_descriptors().len() != arity
                || !crate::native_operation_backend::default_owner(binary, facts)
                || !crate::native_operation_backend::default_member(binary, name, arity, &[], facts)
            { return None; }
        }
        Some(ValuesFindFirst { view, predicate })
    }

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
        let order_binders = collect_order_binders(&layouts, program, prepared, &scope, &types);
        Self { layouts, order_binders }
    }

    pub(crate) fn order_binders(&self) -> &[CheckedTreeOrderBinder] {
        &self.order_binders
    }

    pub(crate) fn extend_from(&mut self, other: Self) {
        for layout in other.layouts {
            if !self.layouts.contains(&layout) {
                self.layouts.push(layout);
            }
        }
        for binder in other.order_binders {
            if !self.order_binders.contains(&binder) {
                self.order_binders.push(binder);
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

    /// The original Object.toString on the current owner's proved checked
    /// map field may run user key or value callbacks even with no Java throws.
    pub(crate) fn object_to_string_site(
        &self,
        owner: &TypeDecl,
        expr: &Expr,
        scope: &PreparedConstructorBodyScope<'_>,
        facts: &FactSet,
    ) -> bool {
        self.object_to_string_field(owner, expr, scope, facts).is_some()
    }

    fn object_to_string_field<'a>(
        &'a self,
        owner: &'a TypeDecl,
        expr: &Expr,
        scope: &PreparedConstructorBodyScope<'_>,
        facts: &FactSet,
    ) -> Option<(&'a FieldDecl, &'a Layout)> {
        let Expr::Call { receiver: Some(receiver), args, type_args, .. } = expr else {
            return None;
        };
        if !args.is_empty() || !type_args.is_empty() {
            return None;
        }
        let call = scope.method_selection(owner, expr).ok().flatten()?;
        let call = call.original_selection();
        if call.target_binary_owner() != "java.lang.Object"
            || call.target_module() != "java.base" || call.target_origin() != "CLASS"
            || call.java_name() != "toString" || call.receiver_role() != ReceiverRole::Expression
            || call.invocation_mode() != InvocationMode::Virtual || call.declared_varargs()
            || call.declared_erasure_descriptor() != "()Ljava/lang/String;"
            || call.instantiated_descriptor() != call.declared_erasure_descriptor()
            || call.invocation_result_descriptor() != "Ljava/lang/String;"
            || !crate::native_operation_backend::default_member("java.lang.Object", "toString", 0, &[], facts)
        {
            return None;
        }
        let selected = scope
            .field_selection_in_context(owner, call.context(), receiver)
            .ok().flatten()?;
        let selected = selected.original_selection();
        let receiver_role = match receiver.as_ref() {
            Expr::Var(..) => FieldReceiverRole::Implicit,
            Expr::FieldAccess(base, _, _) if matches!(base.as_ref(), Expr::This) => FieldReceiverRole::Value,
            _ => return None,
        };
        let names = owner.source_names.as_ref()?;
        if selected.target_origin() != "SOURCE_DECLARED"
            || selected.caller_binary_owner() != names.binary
            || selected.target_source_owner() != names.original_declaration.as_ref()
            || selected.receiver_role() != receiver_role || selected.is_static()
            || !selected.can_view_as_declared_storage()
        {
            return None;
        }
        let declaration = selected.target_source_declaration()?;
        owner.members.iter().find_map(|member| {
            let Member::Field(field) = member else { return None; };
            if field.original_type_use.as_ref()?.declaration() != declaration {
                return None;
            }
            Some((field, self.field(owner, field, facts)?))
        })
    }

    pub(crate) fn has_erased_display_sources(&self) -> bool {
        self.layouts.iter().any(|layout| layout.mutable_value_owner.is_some())
    }

    pub(crate) fn has_key_set_getters(&self) -> bool {
        self.layouts.iter().any(|layout| layout.view_getters.iter().any(|(_, operation)|
            matches!(operation, Operation::KeySet | Operation::DescendingKeySet)))
    }

    pub(crate) fn key_set_getter<'a>(
        &self,
        owner: &'a TypeDecl,
        declaration: &OriginalDeclarationId,
        facts: &FactSet,
    ) -> Option<&'a MethodDecl> {
        if !backend_current(facts) {
            return None;
        }
        let context = OriginalExecutableContext::NamedCallable(declaration.clone());
        let mut methods = owner.members.iter().filter_map(|member| {
            let Member::Method(method) = member else { return None; };
            (named_executable_context(member).as_ref() == Some(&context)).then_some(method)
        });
        let getter = methods.next()?;
        if methods.next().is_some() {
            return None;
        }
        let [Stmt::Return(Some(produced))] = getter.body.as_ref()?.statements.as_slice() else {
            return None;
        };
        let operation = self.stock_call(owner, produced, facts)?;
        if !matches!(operation, Operation::KeySet | Operation::DescendingKeySet) {
            return None;
        }
        let mut layouts = self.layouts.iter().filter(|layout|
            layout.matches_owner(owner) && owner.members.iter().any(|member|
                matches!(member, Member::Field(field) if layout.matches_field(field)))
                && layout.view_getter(getter) == Some(operation)
        );
        layouts.next()?;
        layouts.next().is_none().then_some(getter)
    }

    /// The display bound can only be discharged for the exact mutable
    /// SOURCE value layout, not merely for a Java collection spelling.
    pub(crate) fn erased_display_source<'a>(
        &'a self,
        owner: &'a TypeDecl,
        expr: &Expr,
        scope: &PreparedConstructorBodyScope<'_>,
        facts: &FactSet,
    ) -> Option<(&'a FieldDecl, &'a SourceTypeNames)> {
        let (field, layout) = self.object_to_string_field(owner, expr, scope, facts)?;
        Some((field, layout.mutable_value_owner.as_ref()?))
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

    pub(crate) fn key_snapshot(&self, owner: &TypeDecl, expr: &Expr, facts: &FactSet) -> bool {
        backend_current(facts)
            && crate::native_operation_backend::default_owner("java.util.Set", facts)
            && crate::native_operation_backend::default_member("java.util.Set", "toArray", 0, &[], facts)
            && self.layouts.iter().filter(|layout| layout.matches_owner(owner)
                && owner.members.iter().any(|member| matches!(member, Member::Field(field)
                    if layout.matches_field(field)))
                && layout.snapshot_removal.as_ref().is_some_and(|flow|
                    exact_expr_image(&flow.snapshot, expr))).count() == 1
    }

    pub(crate) fn removes_snapshot_key(&self, owner: &TypeDecl, expr: &Expr, facts: &FactSet) -> bool {
        self.call_layout(owner, expr, facts).is_some_and(|(layout, op)|
            op == Operation::Remove && layout.snapshot_removal.as_ref().is_some_and(|flow|
                exact_expr_image(&flow.removal, expr)))
    }

    /// The public endpoint returns an entry snapshot or null. Its selected
    /// Map.Entry.getValue invocation is separate from the snapshot itself.
    pub(crate) fn endpoint_value_call<'a>(
        &self,
        owner: &TypeDecl,
        expr: &'a Expr,
        selection: &crate::original_java_authority::PreparedOriginalMethodSelection,
        facts: &FactSet,
    ) -> Option<(&'a Expr, Operation)> {
        let Expr::Call { receiver: Some(entry), args, type_args, .. } = expr else { return None; };
        let Expr::Call { receiver: Some(map), .. } = entry.as_ref() else { return None; };
        if !args.is_empty() || !type_args.is_empty()
            || selection.target_binary_owner() != "java.util.Map$Entry"
            || selection.target_module() != "java.base" || selection.target_origin() != "CLASS"
            || selection.invocation_mode() != InvocationMode::Interface
            || selection.receiver_role() != ReceiverRole::Expression
            || selection.java_name() != "getValue" || selection.declared_varargs()
            || !selection.argument_descriptors().is_empty()
            || selection.declared_erasure_descriptor() != "()Ljava/lang/Object;"
            || !crate::native_operation_backend::default_member("java.util.Map.Entry", "getValue", 0, &[], facts)
        {
            return None;
        }
        let operation = self.stock_call(owner, entry, facts)?;
        matches!(operation, Operation::FirstEntry | Operation::LastEntry).then_some((map.as_ref(), operation))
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
                    && matches!(operation, Operation::Get | Operation::Put | Operation::Remove
                        | Operation::ContainsKey | Operation::KeySet | Operation::DescendingKeySet
                        | Operation::Values | Operation::FirstEntry | Operation::LastEntry)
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

fn raw_comparable_bound(bound: &JavaType) -> bool {
    matches!(bound, JavaType::Named { name, args }
        if matches!(name.as_str(), "Comparable" | "java.lang.Comparable") && args.is_empty())
}

fn collect_order_binders(
    layouts: &[Layout],
    program: &Program,
    prepared: &PreparedOriginalTypeReplay,
    scope: &PreparedConstructorBodyScope<'_>,
    types: &PreparedMemberTypeTransportScope<'_>,
) -> Vec<CheckedTreeOrderBinder> {
    use crate::instantiated_native_ancestry::{BoundHierarchy, BoundOwner, BoundType};
    if !layouts.iter().any(|layout| layout.mutable_value_owner.is_some()) {
        return Vec::new();
    }
    let Some(owner_scope) = prepared.hierarchy_owner_scope() else { return Vec::new(); };
    let units: Vec<_> = prepared.units().iter().collect();
    let (original_hierarchy, _) = BoundHierarchy::bind_original_units_partial_with_owner_scope(&units, Some(&owner_scope));
    let mut result = Vec::new();
    let declarations = source_declaration_sites(program);
    let originals = source_declaration_sites(prepared.namespace());
    let mut erasures = Vec::new();
    for site in &declarations {
        let owner = site.owner();
        crate::semantic_analysis::walk_type_exprs(owner, &mut |expr| {
            if !matches!(expr, Expr::Call { .. }) { return; }
            let Some(selected) = scope.method_selection(owner, expr).ok().flatten() else { return; };
            let row = selected.original_selection();
            if row.target_origin() != "SOURCE_DECLARED" || row.declared_varargs() { return; }
            let Some(id) = row.target_source_declaration() else { return; };
            let Some((params, result)) = row.declared_erasure_descriptor().split_once(')') else { return; };
            let first_raw_comparable = params.starts_with("(Ljava/lang/Comparable;");
            let returns_raw_comparable = result == "Ljava/lang/Comparable;";
            if first_raw_comparable || returns_raw_comparable {
                erasures.push((id.clone(), first_raw_comparable, returns_raw_comparable));
            }
        });
    }
    for layout in layouts {
        let Some(nested_value) = layout.mutable_value_owner.as_ref() else { continue; };
        let JavaType::Named { name: key, args } = layout.key_type() else { continue; };
        if !args.is_empty() { continue; }
        for names in [&layout.owner, nested_value] {
            let Some(owner) = declarations.iter().map(|site| site.owner())
                .find(|ty| ty.source_names.as_ref() == Some(names)) else { continue; };
            let Some(original) = originals.iter().map(|site| site.owner())
                .find(|ty| ty.source_names.as_ref() == Some(names)) else { continue; };
            let ordinal = if names == &layout.owner {
                let Some(ordinal) = owner.type_params.iter().position(|name| name == key) else { continue; };
                ordinal
            } else {
                if owner.type_params.len() != 1 { continue; }
                0
            };
            let Some(binder) = owner.type_params.get(ordinal) else { continue; };
            let Some(bound) = original.type_param_bounds.get(ordinal).and_then(Option::as_ref) else { continue; };
            let Some(unit) = units.iter().copied().find(|unit| source_declaration_sites(unit).iter()
                .any(|site| site.owner().source_names.as_ref() == Some(names))) else { continue; };
            if original.type_params.get(ordinal) != Some(binder) || !raw_comparable_bound(bound)
                || uses_legacy_generic_order(owner, binder, layout, scope)
                || !matches!(original_hierarchy.bind_original_type(unit, &names.canonical, bound),
                    Ok(BoundType::Named { owner: BoundOwner::External(name), args })
                    if matches!(name.as_str(), "Comparable" | COMPARABLE_RAW_BOUND) && args.is_empty())
            { continue; }
            let binder_graph = |member, position, ty| {
                matches!(types.member_declaration_graph(original, member, position, ty),
                    Some(Selection::TypeVariable { identity }) if *identity == format!("{}:{binder}", names.binary))
            };
            if !original.members.iter().any(|member| {
                let Member::Method(method) = member else { return false; };
                let Some(OriginalExecutableContext::NamedCallable(id)) = named_executable_context(member) else { return false; };
                let Some((_, first, returns)) = erasures.iter().find(|(target, _, _)| target == &id) else { return false; };
                (*first && method.params.first().is_some_and(|param| {
                    binder_graph(member, MemberTypePosition::MethodParameter(0), &param.ty)
                })) || (*returns && binder_graph(member, MemberTypePosition::MethodReturn, &method.return_type))
            }) { continue; }
            let receipt = CheckedTreeOrderBinder { names: names.clone(), ordinal, binder: binder.clone() };
            if !result.contains(&receipt) { result.push(receipt); }
        }
    }
    result
}

const COMPARABLE_RAW_BOUND: &str = "java.lang.Comparable";

fn uses_legacy_generic_order(owner: &TypeDecl, binder: &str, layout: &Layout, scope: &PreparedConstructorBodyScope<'_>) -> bool {
    for member in &owner.members {
        let (body, params) = match member {
            Member::Method(method) => (method.body.as_ref(), method.params.as_slice()),
            Member::Constructor(ctor) => (ctor.body.as_ref(), ctor.params.as_slice()),
            _ => continue,
        };
        let Some(body) = body else { continue; };
        let env = crate::item_assembly::source_callable_type_env(owner, params);
        let mut uses_order = false;
        crate::semantic_analysis::walk_block_exprs_with_types(body, &env, &mut |expr, env| {
            match expr {
                Expr::New { ty: JavaType::Named { name, args }, .. }
                    if matches!(name.rsplit('.').next(), Some("TreeMap" | "TreeSet" | "PriorityQueue")) => {
                    let checked_tree_birth = layout.matches_owner(owner)
                        && layout.births.iter().any(|birth| exact_expr_image(&birth.expression, expr));
                    uses_order |= !checked_tree_birth && (args.is_empty() || args.iter().any(|arg|
                        crate::item_assembly::java_type_contains_type_param(arg, binder)));
                }
                Expr::Call { name, .. } if matches!(name.as_str(), "compareTo" | "compare_to") => {
                    uses_order = true;
                }
                Expr::MethodReference { method, .. } if matches!(method.as_str(), "compareTo" | "compare_to"
                    | "sort" | "binarySearch" | "binary_search" | "min" | "max") => {
                    uses_order = true;
                }
                Expr::Call { name, args, receiver, .. } if matches!(name.as_str(), "sort" | "binarySearch" | "binary_search"
                    | "min" | "max" | "naturalOrder" | "natural_order" | "reverseOrder" | "reverse_order") => {
                    let Some(selected) = scope.method_selection(owner, expr).ok().flatten() else {
                        uses_order = true;
                        return;
                    };
                    let row = selected.original_selection();
                    let owner = row.target_binary_owner();
                    if row.target_module() == "java.base" && matches!(owner, "java.lang.Math" | "java.lang.StrictMath") {
                        return;
                    }
                    let static_platform = row.target_module() == "java.base"
                        && matches!(owner, "java.util.Collections" | "java.util.Arrays");
                    uses_order |= args.iter().chain(receiver.iter().map(Box::as_ref).filter(|_| !static_platform)).any(|value| {
                        let java = crate::types::infer_expr_type(value, env);
                        matches!(java, JavaType::Unknown(_))
                            || crate::item_assembly::java_type_contains_type_param(&java, binder)
                    });
                }
                _ => {}
            }
        });
        if uses_order { return true; }
    }
    false
}

fn key_is_binder(layout: &Layout, binder: &str) -> bool {
    matches!(layout.key_type(), JavaType::Named { name, args }
        if name == binder && args.is_empty() && layout.owner.original_declaration.is_some())
}

/// The bootstrap Set.equals method whose checked key-view lowering uses
/// the original tree comparator instead of the Rust hash-key trait.
pub(crate) fn selects_checked_set_equals(
    call: &crate::original_java_authority::PreparedOriginalMethodSelection,
    facts: &FactSet,
) -> bool {
    call.target_binary_owner() == "java.util.Set"
        && call.target_module() == "java.base"
        && call.target_origin() == "CLASS"
        && call.target_source_owner().is_none()
        && call.target_source_declaration().is_none()
        && call.java_name() == "equals"
        && call.invocation_mode() == InvocationMode::Interface
        && call.receiver_role() == ReceiverRole::Expression
        && !call.declared_varargs()
        && call.declared_erasure_descriptor() == "(Ljava/lang/Object;)Z"
        && call.instantiated_descriptor() == "(Ljava/lang/Object;)Z"
        && call.invocation_result_descriptor() == "Z"
        && crate::native_operation_backend::default_member("java.util.Set", "equals", 1, &[], facts)
}

pub(crate) fn checked_key_set_slots_match(
    left: &crate::slot_shape::RustSlotShape,
    right: &crate::slot_shape::RustSlotShape,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
) -> bool {
    let Some(left_key) = checked_key_set_child(left, facts, representations) else { return false; };
    let Some(right_key) = checked_key_set_child(right, facts, representations) else { return false; };
    left_key.nominal_java_type() == right_key.nominal_java_type()
        && crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &left_key, facts, representations,
        ) == crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &right_key, facts, representations,
        )
}

fn checked_key_set_child(
    parent: &crate::slot_shape::RustSlotShape,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
) -> Option<crate::slot_shape::RustSlotShape> {
    use crate::slot_shape::{OwnershipShape, ViewShape};
    if parent.view != ViewShape::CheckedTreeCollection || parent.native_allocation.sync() {
        return None;
    }
    let JavaType::Named { name, args } = crate::types::without_nullable(parent.nominal_java_type()) else {
        return None;
    };
    let [key] = args.as_slice() else { return None; };
    if !matches!(name.as_str(), "java.util.Set" | "Set" | "java.util.NavigableSet" | "NavigableSet") {
        return None;
    }
    let mut child = crate::shape_projection::native_collection_stored_child_shape(
        parent, 0, facts, representations,
    )?;
    child.optional_element_type()?;
    child.retain_nominal_java_type(key);
    child.ownership = OwnershipShape::Owned;
    Some(child)
}

/// The generic SOURCE codec consumes the exact nullable stored child.
pub(crate) fn tree_source_value_codec_slot(
    map: &crate::slot_shape::RustSlotShape,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
) -> Option<crate::slot_shape::RustSlotShape> {
    use crate::slot_shape::{OwnershipShape, ViewShape};
    if map.view != ViewShape::CheckedTreeMap {
        return None;
    }
    let mut value = crate::shape_projection::native_collection_stored_child_shape(
        map, 1, facts, representations,
    )?;
    value.ownership = OwnershipShape::Owned;
    matches!(value.optional_element_type(), Some(JavaType::Named { args, .. }) if !args.is_empty())
        .then_some(value)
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
    let snapshot_removal = proof.snapshot_removal(&view_getters);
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
        snapshot_removal,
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

    /// Follow a closed private Object-parameter helper fed by the unchanged
    /// fresh array from this field's selected key view on the same receiver.
    fn snapshot_removal(&self, getters: &[(OriginalDeclarationId, Operation)]) -> Option<SnapshotRemoval> {
        let owner_names = self.owner.source_names.as_ref()?;
        let owner_id = owner_names.original_declaration.as_ref()?;
        if owner_names.binary.contains('$') {
            return None;
        }
        let object = |ty: &JavaType| matches!(ty, JavaType::Named { name, args }
            if matches!(name.as_str(), "Object" | "java.lang.Object") && args.is_empty());
        let variable = |expr: &Expr, expected: &str| matches!(expr, Expr::Var(name, _) if name == expected);
        let mut flows = Vec::new();
        for member in &self.owner.members {
            let Member::Method(method) = member else { continue; };
            if method.modifiers.contains(&Modifier::Static) { continue; }
            let Some(context) = named_executable_context(member) else { continue; };
            let Some(body) = &method.body else { continue; };
            for pair in body.statements.windows(2) {
                let [Stmt::VarDecl { is_final: true, ty: JavaType::Array(element), name: keys,
                        initializer: Some(snapshot), .. },
                    Stmt::EnhancedFor { var_type, var_name, iterable, body: loop_body, .. }] = pair else { continue; };
                if !object(element) || !object(var_type) || !variable(iterable, keys) { continue; }
                let [Stmt::If { condition: Expr::Unary { op: crate::java_ir::UnaryOp::Not, expr: condition },
                    then_block, else_block: None }] = loop_body.statements.as_slice() else { continue; };
                // The only use before the removal must be a read of the loop
                // value, with no route to reassign it or obtain the array.
                let Expr::Call { receiver: Some(contains_on), name, args, .. } = condition.as_ref() else { continue; };
                if name != "contains" || !matches!(contains_on.as_ref(), Expr::Var(name, _) if name != keys && name != var_name)
                    || !matches!(args.as_slice(), [value] if variable(value, var_name)) { continue; }
                let [Stmt::Expr(removal_call @ Expr::Call { receiver: None, name: removal_name,
                    args: remove_args, .. })] = then_block.statements.as_slice() else { continue; };
                if !matches!(remove_args.as_slice(), [arg] if variable(arg, var_name)) { continue; }
                let Expr::Call { receiver: Some(view), args, .. } = snapshot else { continue; };
                if !args.is_empty() || !matches!(view.as_ref(), Expr::Call { receiver: None, args, .. } if args.is_empty()) {
                    continue;
                }
                let mut array_reads = 0;
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    if variable(expr, keys) { array_reads += 1; }
                });
                if array_reads != 1 { continue; }
                let select = |expr| self.scope.method_selection(self.owner, expr).ok().flatten()
                    .map(|selected| selected.original_selection());
                let (Some(array_call), Some(view_call), Some(wrapper_call)) =
                    (select(snapshot), select(view), select(removal_call)) else { continue; };
                if array_call.context() != &context || array_call.target_binary_owner() != "java.util.Set"
                    || array_call.target_module() != "java.base" || array_call.target_origin() != "CLASS"
                    || array_call.receiver_role() != ReceiverRole::Expression
                    || array_call.invocation_mode() != InvocationMode::Interface
                    || array_call.java_name() != "toArray" || array_call.declared_varargs()
                    || array_call.declared_erasure_descriptor() != "()[Ljava/lang/Object;"
                    || !array_call.argument_descriptors().is_empty()
                    || view_call.context() != &context || view_call.target_source_owner() != Some(owner_id)
                    || view_call.receiver_role() != ReceiverRole::None
                    || view_call.invocation_mode() != InvocationMode::Virtual
                    || !getters.iter().any(|(getter, operation)| *operation == Operation::KeySet
                        && view_call.target_source_declaration() == Some(getter))
                    || wrapper_call.context() != &context || wrapper_call.target_source_owner() != Some(owner_id)
                    || wrapper_call.receiver_role() != ReceiverRole::None
                    || wrapper_call.invocation_mode() != InvocationMode::Special
                { continue; }
                let Some(wrapper_id) = wrapper_call.target_source_declaration() else { continue; };
                let wrapper_context = OriginalExecutableContext::NamedCallable(wrapper_id.clone());
                let Some(Member::Method(wrapper)) = self.owner.members.iter().find(|member|
                    named_executable_context(member).as_ref() == Some(&wrapper_context)) else { continue; };
                let [parameter] = wrapper.params.as_slice() else { continue; };
                if !object(&parameter.ty) || !wrapper.modifiers.contains(&Modifier::Private)
                    || wrapper.modifiers.contains(&Modifier::Static) || !wrapper.type_params.is_empty()
                { continue; }
                let Some(wrapper_body) = &wrapper.body else { continue; };
                let [Stmt::Return(Some(removal @ Expr::Call { args, .. }))] = wrapper_body.statements.as_slice()
                    else { continue; };
                if !matches!(args.as_slice(), [arg] if variable(arg, &parameter.name))
                    || !self.stock_call(&wrapper_context, removal).is_some_and(|call| call.operation == Operation::Remove)
                { continue; }
                let Some(original_member @ Member::Method(original_wrapper)) = self.original.members.iter()
                    .find(|member| named_executable_context(member).as_ref() == Some(&wrapper_context)) else { continue; };
                let Some(formal) = self.types.member_declaration_graph(self.original, original_member,
                    MemberTypePosition::MethodParameter(0), &original_wrapper.params.first()?.ty) else { continue; };
                if stock_arguments(formal, "java.lang.Object") != Some(&[]) { continue; }
                // A same-name secondary call or method reference in this Java
                // nest is outside this proof. Private excludes other callers
                // in the closed original source program.
                let mut extra_calls = false;
                crate::semantic_analysis::walk_type_exprs(self.owner, &mut |expr| {
                    extra_calls |= match expr {
                        Expr::Call { name, args, .. } if name == removal_name && args.len() == 1 => {
                            !exact_expr_image(expr, removal_call) && !exact_expr_image(expr, removal)
                        }
                        Expr::MethodReference { method, .. } => method == removal_name,
                        _ => false,
                    };
                });
                if !extra_calls {
                    flows.push(SnapshotRemoval { snapshot: snapshot.clone(), removal: removal.clone() });
                }
            }
        }
        (flows.len() == 1).then(|| flows.remove(0))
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
