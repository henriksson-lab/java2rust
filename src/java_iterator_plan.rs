//! Shared eligibility for lowering a source Iterator view and certifying
//! that its mutations reach the original receiver.
use std::collections::HashMap;

use crate::effective_facts::EffectiveFacts;
use crate::facts::FactSet;
use crate::inherited_members::{
    InheritedInstanceMethodRef, inherited_instance_method_refs_for_type,
    source_ancestor_type_arguments,
};
use crate::java_ir::{Expr, JavaType, Literal, Member, MethodDecl, Modifier, PrimitiveType, Program, Stmt, TypeDecl};
use crate::java_signature::JavaCallableKey;
use crate::original_java_authority::{
    FieldConstantValue, FieldReceiverRole, InvocationMode, OriginalDeclarationId,
    OriginalExecutableContext, OriginalHierarchySelectedOwner, ReceiverRole,
};
use crate::original_string_type_binding::PreparedConstructorBodyScope;
use crate::representation::RepresentationPlan;
use crate::rust_ir::RustType;
use crate::signature::SignaturePlan;
use crate::slot_render::rust_type_for_slot_with_facts_and_representations;
use crate::slot_shape::{OwnershipShape, RustSlotShape};
use crate::storage_strategy::StoragePlacement;

pub(crate) const ITERATOR_OWNER: &str = "java.util.Iterator";
pub(crate) const CONSUMER_OWNER: &str = "java.util.function.Consumer";

/// A source iterator factory whose successful return is its original receiver.
/// This admits an item storage contract, not an executable receiver projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSelfIterator {
    owner: OriginalDeclarationId,
    method: OriginalDeclarationId,
}

impl SourceSelfIterator {
    pub(crate) fn matches(&self, owner: &TypeDecl, method: &MethodDecl) -> bool {
        owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref())
            == Some(&self.owner)
            && self_iterator_method_id(method) == Some(&self.method)
    }
}

fn self_iterator_method_id(method: &MethodDecl) -> Option<&OriginalDeclarationId> {
    method.original_type_context.as_ref()?.named_declaration_at(method.span, "method_declaration")
}

fn returns_only_self(method: &MethodDecl) -> bool {
    let Some(body) = &method.body else { return false; };
    let mut found = false;
    let mut other = false;
    crate::semantic_analysis::walk_block_stmts(body, &mut |statement| match statement {
        Stmt::Return(Some(Expr::This)) => found = true,
        Stmt::Return(_) => other = true,
        _ => {},
    });
    found && !other
}

pub(crate) fn authenticated_source_self_iterators(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
) -> Vec<SourceSelfIterator> {
    use crate::instantiated_native_ancestry::{BinderOwner, BoundOwner, BoundType};
    use crate::java_ir::TypeKind;
    use crate::original_java_authority::{OriginalJavaTypeSelection, OriginalSelectedTypeOrigin};
    use crate::original_string_type_binding::MemberTypePosition;

    if !crate::native_operation_backend::default_owner(ITERATOR_OWNER, facts)
        || !["hasNext", "next", "remove"].into_iter().all(|member|
            crate::native_operation_backend::default_member(ITERATOR_OWNER, member, 0, &[], facts))
    {
        return Vec::new();
    }
    let Some(prepared) = prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else { return Vec::new(); };
    let namespace = prepared.namespace();
    let Some(types) = prepared.member_type_transport_scope(namespace) else { return Vec::new(); };
    let originals = crate::original_java_authority::source_declaration_sites(namespace);
    let effective = EffectiveFacts::new(facts);
    let mut result = Vec::new();
    for site in crate::original_java_authority::source_declaration_sites(program) {
        let owner = site.owner();
        if owner.kind != TypeKind::Class || owner.type_params.is_empty() {
            continue;
        }
        let Some(names) = &owner.source_names else { continue; };
        let Some(owner_id) = &names.original_declaration else { continue; };
        let mut saved = originals.iter().map(|site| site.owner())
            .filter(|saved| saved.source_names.as_ref() == Some(names));
        let Some(saved_owner) = saved.next() else { continue; };
        if saved.next().is_some() {
            continue;
        }
        let offset = usize::from(owner.extends.is_some());
        let parent_count = offset + owner.implements.len();
        let mut binders = owner.implements.iter().enumerate().filter_map(|(index, parent)| {
            let (BoundOwner::External(parent_owner), [BoundType::Binder(binder)]) =
                prepared.original_bound_parent(names, offset + index, parent_count)?
            else { return None; };
            if parent_owner != ITERATOR_OWNER || binder.owner != BinderOwner::Type(names.canonical.clone()) {
                return None;
            }
            let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(parent)
            else { return None; };
            let [JavaType::Named { name: argument, args: argument_args }] = args.as_slice()
            else { return None; };
            (matches!(name.as_str(), "Iterator" | ITERATOR_OWNER) && argument_args.is_empty()
                && owner.type_params.get(binder.index) == Some(argument)).then_some(binder.index)
        });
        let Some(index) = binders.next() else { continue; };
        if binders.next().is_some() {
            continue;
        }
        let binder = &owner.type_params[index];
        let Some(original_binder) = saved_owner.type_params.get(index) else { continue; };
        let original_binder = format!("{}:{original_binder}", names.binary);
        for member in &owner.members {
            let Member::Method(method) = member else { continue; };
            if method.name != "iterator" || !method.params.is_empty() || !method.type_params.is_empty()
                || !method.modifiers.contains(&Modifier::Public) || method.modifiers.contains(&Modifier::Static)
                || !returns_only_self(method)
            {
                continue;
            }
            let JavaType::Named { name, args } = &method.return_type else { continue; };
            if !matches!(name.as_str(), "Iterator" | ITERATOR_OWNER)
                || !matches!(args.as_slice(), [JavaType::Named { name, args }] if name == binder && args.is_empty())
                || effective.native_cursor_element_type(&method.return_type).is_none()
            {
                continue;
            }
            let Some(method_id) = self_iterator_method_id(method) else { continue; };
            let Some(saved_member) = saved_owner.members.iter().find(|saved| {
                matches!(saved, Member::Method(saved_method) if self_iterator_method_id(saved_method) == Some(method_id))
            }) else { continue; };
            let Member::Method(saved_method) = saved_member else { continue; };
            if !returns_only_self(saved_method) || !matches!(
                types.member_declaration_graph(saved_owner, saved_member, MemberTypePosition::MethodReturn,
                    &saved_method.return_type),
                Some(OriginalJavaTypeSelection::Declared { binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
                    enclosing: None, arguments }) if binary_name == ITERATOR_OWNER && module == "java.base"
                    && matches!(arguments.as_slice(), [OriginalJavaTypeSelection::TypeVariable { identity }] if identity == &original_binder)
            ) {
                continue;
            }
            result.push(SourceSelfIterator { owner: owner_id.clone(), method: method_id.clone() });
        }
    }
    result
}

/// Original formal backing an input-only Consumer projection.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IteratorBulkConsumerWitness(crate::original_java_authority::OriginalTypeUseId);

impl IteratorBulkConsumerWitness {
    pub(crate) fn for_method(method: &MethodDecl) -> Option<Self> {
        Some(Self(method.original_type_context.as_ref()?.parameter_at(method.span, 0)?.clone()))
    }

    pub(crate) fn permits_origin(&self, current: &crate::original_java_authority::OriginalTypeUseId) -> bool {
        &self.0 == current
    }
}

pub(crate) fn bulk_consumer_input(
    parent: &RustSlotShape, facts: &FactSet, representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    let ty = crate::types::without_nullable(&parent.java_ty);
    EffectiveFacts::new(facts).native_functional_carrier(ty)?;
    let JavaType::Named { name, args } = ty else { return None; };
    let [input] = args.as_slice() else { return None; };
    if !matches!(name.as_str(), CONSUMER_OWNER | "Consumer") { return None; }
    let input = crate::types::generic_input_type(input);
    let mut slot = crate::shape_projection::storage_shape_for_java_type(representations, input);
    crate::shape_projection::inherit_native_functional_value_domain(
        &mut slot, parent, crate::stdlib::FunctionalTypeSource::TypeArgument(0));
    Some(crate::shape_projection::native_collection_storage_value_shape(slot, facts, representations))
}

pub(crate) fn authenticated_bulk_call(
    owner: &TypeDecl,
    expression: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> bool {
    let Expr::Call { receiver: Some(_), name, args, type_args, .. } = expression else { return false; };
    if name != "forEachRemaining" || args.len() != 1 || !type_args.is_empty()
        || !crate::native_operation_backend::default_owner(ITERATOR_OWNER, facts)
        || !crate::native_operation_backend::default_member(ITERATOR_OWNER, name, 1, &[], facts)
        || !crate::native_operation_backend::default_owner(CONSUMER_OWNER, facts)
        || !crate::native_operation_backend::default_member(CONSUMER_OWNER, "accept", 1, &[], facts)
    { return false; }
    scope.method_selection(owner, expression).ok().flatten().is_some_and(|selected| {
        let original = selected.original_selection();
        original.target_binary_owner() == ITERATOR_OWNER
            && original.target_module() == "java.base" && original.target_origin() == "CLASS"
            && original.invocation_mode() == InvocationMode::Interface
            && original.receiver_role() == ReceiverRole::Expression
            && original.java_name() == name && !original.declared_varargs()
            && original.declared_erasure_descriptor() == "(Ljava/util/function/Consumer;)V"
    })
}

pub(crate) fn nullable_action_type(item: JavaType) -> JavaType {
    crate::types::nullable_java_type(JavaType::Named {
        name: CONSUMER_OWNER.into(),
        args: vec![crate::types::nullable_java_type(item)],
    })
}

pub(crate) fn is_bulk_override(method: &MethodDecl, facts: &FactSet) -> bool {
    let [param] = method.params.as_slice() else { return false; };
    method.name == "forEachRemaining"
        && method.return_type == JavaType::Void && method.type_params.is_empty()
        && method.modifiers.contains(&Modifier::Public) && !method.modifiers.contains(&Modifier::Static)
        && !param.is_varargs() && method.body.is_some()
        && matches!(crate::types::without_nullable(&param.ty), JavaType::Named { name, args }
            if matches!(name.as_str(), CONSUMER_OWNER | "Consumer")
                && matches!(args.as_slice(), [JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(_)))]))
        && EffectiveFacts::new(facts).native_functional_carrier(&param.ty).is_some()
}

/// One direct, attributed Iterator edge whose item is a binder of the
/// SOURCE interface. The original owner and ordinal, rather than a leaf
/// name or the Rust generic spelling, authorize the nullable item contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceInterfaceCursor {
    pub(crate) owner: String,
    pub(crate) binder: String,
    pub(crate) defaults: Vec<CursorDefault>,
    original_owner: OriginalDeclarationId,
}

impl SourceInterfaceCursor {
    pub(crate) fn matches(&self, ty: &TypeDecl) -> bool {
        ty.name == self.owner && ty.type_params.contains(&self.binder)
            && ty.source_names.as_ref().and_then(|names| names.original_declaration.as_ref())
                == Some(&self.original_owner)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CursorDefault {
    pub(crate) method: JavaCallableKey,
    pub(crate) completion: JavaCallableKey,
    pub(crate) body: CursorDefaultBody,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CursorDefaultBody {
    DrainList,
    Stream { characteristics: i32 },
}

pub(crate) fn authenticated_source_interface_cursors(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
) -> Vec<SourceInterfaceCursor> {
    use crate::java_ir::TypeKind;
    const ITERATOR: &str = "java.util.Iterator";
    let interfaces = crate::original_java_authority::source_declaration_sites(program)
        .into_iter()
        .map(|site| site.owner())
        .filter(|ty| ty.kind == TypeKind::Interface && !ty.type_params.is_empty())
        .filter(|ty| ty.extends.iter().chain(&ty.implements).any(|parent| {
            matches!(crate::parser::parse_hierarchy_type(parent),
                JavaType::Named { name, args }
                if matches!(name.as_str(), "Iterator" | ITERATOR) && args.len() == 1)
        }))
        .collect::<Vec<_>>();
    if interfaces.is_empty()
        || !crate::native_operation_backend::default_owner(ITERATOR, facts)
        || !["hasNext", "next", "remove"].iter().all(|member| {
            crate::native_operation_backend::default_member(ITERATOR, member, 0, &[], facts)
        })
    {
        return Vec::new();
    }
    let Some(prepared) = prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else { return Vec::new(); };
    if prepared.validate_owned_hierarchy_environment().is_err() {
        return Vec::new();
    }
    let Ok(Some(bodies)) = prepared.constructor_body_scope(program) else { return Vec::new(); };
    interfaces.into_iter().filter_map(|ty| {
        let names = ty.source_names.as_ref()?;
        let parent_count = ty.extends.iter().chain(&ty.implements).count();
        let mut cursor_items = ty.extends.iter().chain(&ty.implements).enumerate()
            .filter_map(|(ordinal, actual)| {
                let (selected, index) =
                    prepared.original_interface_parent_and_binder(names, parent_count, ordinal)?;
                if !matches!(selected, OriginalHierarchySelectedOwner::Class { canonical, binary, module }
                    if canonical == ITERATOR && binary == ITERATOR && module == "java.base")
                {
                    return None;
                }
                let binder = ty.type_params.get(index)?;
                let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(actual)
                else { return None; };
                if !matches!(name.as_str(), "Iterator" | ITERATOR)
                    || !matches!(args.as_slice(), [JavaType::Named { name, args }]
                        if name == binder && args.is_empty())
                {
                    return None;
                }
                Some(binder.clone())
            });
        let binder = cursor_items.next()?;
        if cursor_items.next().is_some() {
            return None;
        }
        let defaults = ty.members.iter().filter_map(|member| {
            let Member::Method(method) = member else { return None; };
            plan_cursor_default(ty, member, method, &binder, &bodies, facts)
        }).collect::<Vec<_>>();
        if defaults.is_empty() {
            return None;
        }
        Some(SourceInterfaceCursor {
            owner: ty.name.clone(),
            binder,
            defaults,
            original_owner: names.original_declaration.clone()?,
        })
    }).collect()
}

fn plan_cursor_default(
    owner: &TypeDecl,
    member: &Member,
    method: &MethodDecl,
    binder: &str,
    proof: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> Option<CursorDefault> {
    if method.modifiers.contains(&Modifier::Static)
        || !method.params.is_empty() || !method.type_params.is_empty()
    {
        return None;
    }
    let JavaType::Named { name, args } = &method.return_type else { return None; };
    if !matches!(args.as_slice(), [JavaType::Named { name, args }] if name == binder && args.is_empty()) {
        return None;
    }
    let context = crate::original_string_type_binding::named_executable_context(member)?;
    let selection = DefaultBodySelection { owner, proof, context: &context, facts };
    let statements = method.body.as_ref()?.statements.as_slice();
    let (completion, body) = match name.as_str() {
        "List" | "java.util.List" => (selection.list_drain(statements)?, CursorDefaultBody::DrainList),
        "Stream" | "java.util.stream.Stream" => {
            let (completion, characteristics) = selection.stream(statements)?;
            (completion, CursorDefaultBody::Stream { characteristics })
        }
        _ => return None,
    };
    Some(CursorDefault {
        method: JavaCallableKey::source_method_for_type(owner, method),
        completion: JavaCallableKey::source_method_for_type(owner, completion),
        body,
    })
}

struct DefaultBodySelection<'a, 'proof> {
    owner: &'a TypeDecl,
    proof: &'a PreparedConstructorBodyScope<'proof>,
    context: &'a OriginalExecutableContext,
    facts: &'a FactSet,
}

impl<'a> DefaultBodySelection<'a, '_> {
    fn jdk_call(&self, expr: &Expr, owner: &str, name: &str, descriptor: &str, mode: InvocationMode) -> bool {
        let Expr::Call { args, .. } = expr else { return false; };
        let Ok(Some(attribution)) = self.proof.method_selection(self.owner, expr) else { return false; };
        let original = attribution.original_selection();
        original.context() == self.context
            && original.target_binary_owner() == owner
            && original.target_module() == "java.base" && original.target_origin() == "CLASS"
            && original.java_name() == name && original.declared_erasure_descriptor() == descriptor
            && original.invocation_mode() == mode && !original.declared_varargs()
            && (mode != InvocationMode::Static
                || matches!(original.receiver_role(), ReceiverRole::None | ReceiverRole::Type))
            && original.argument_descriptors().len() == args.len()
            && crate::native_operation_backend::default_owner(owner, self.facts)
            && crate::native_operation_backend::default_member(owner, name, args.len(), &[], self.facts)
    }

    fn completion(&self, name: &str) -> Option<&'a MethodDecl> {
        let mut methods = self.owner.members.iter().filter_map(|member| match member {
            Member::Method(method) if method.name == name && method.return_type == JavaType::Void
                && method.params.is_empty() && method.type_params.is_empty()
                && !method.modifiers.contains(&Modifier::Static)
                && !method.modifiers.contains(&Modifier::Private) => Some(method),
            _ => None,
        });
        let method = methods.next()?;
        methods.next().is_none().then_some(method)
    }

    fn list_drain(&self, stmts: &[Stmt]) -> Option<&'a MethodDecl> {
        let [
            Stmt::VarDecl { name: list, initializer: Some(birth), .. },
            Stmt::While { condition, body, label: None },
            Stmt::Expr(complete @ Expr::Call { receiver: close_receiver, name: close, args: close_args, .. }),
            Stmt::Return(Some(Expr::Var(result, _))),
        ] = stmts else { return None; };
        let [Stmt::Expr(add @ Expr::Call { receiver: Some(receiver), args: values, .. })] =
            body.statements.as_slice() else { return None; };
        let [next] = values.as_slice() else { return None; };
        let Expr::Call { receiver: next_receiver, .. } = next else { return None; };
        let Expr::Call { receiver: condition_receiver, .. } = condition else { return None; };
        if result != list || !matches!(receiver.as_ref(), Expr::Var(name, _) if name == list)
            || !current_receiver(condition_receiver.as_deref())
            || !current_receiver(next_receiver.as_deref()) || !current_receiver(close_receiver.as_deref())
            || !close_args.is_empty()
            || !self.jdk_call(condition, "java.util.Iterator", "hasNext", "()Z", InvocationMode::Interface)
            || !self.jdk_call(next, "java.util.Iterator", "next", "()Ljava/lang/Object;", InvocationMode::Interface)
            || !self.jdk_call(add, "java.util.List", "add", "(Ljava/lang/Object;)Z", InvocationMode::Interface)
        {
            return None;
        }
        let birth = self.proof.new_selection(self.context, birth).ok()??;
        let birth = birth.original_selection();
        if birth.target_binary_owner() != "java.util.ArrayList" || birth.target_module() != "java.base"
            || birth.declared_erasure_descriptor() != "()V"
            || !crate::native_operation_backend::default_owner("java.util.ArrayList", self.facts)
        {
            return None;
        }
        let method = self.completion(close)?;
        let selected = self.proof.method_selection(self.owner, complete).ok()??;
        let selected = selected.original_selection();
        let id = method.original_type_context.as_ref()?.named_declaration_at(method.span, "method_declaration")?;
        (selected.context() == self.context && selected.target_source_declaration() == Some(id)
            && selected.declared_erasure_descriptor() == "()V").then_some(method)
    }

    fn stream(&self, stmts: &[Stmt]) -> Option<(&'a MethodDecl, i32)> {
        let [
            Stmt::VarDecl { name: local, initializer: Some(split @ Expr::Call { args: split_args, .. }), .. },
            Stmt::Return(Some(close @ Expr::Call { receiver: Some(factory), args: callbacks, .. })),
        ] = stmts else { return None; };
        let [iterator, flags] = split_args.as_slice() else { return None; };
        let [Expr::MethodReference { target, method, receiver, .. }] = callbacks.as_slice() else { return None; };
        let Expr::Call { args: stream_args, .. } = factory.as_ref() else { return None; };
        let [Expr::Var(source, _), Expr::Literal(Literal::Bool(false))] = stream_args.as_slice()
        else { return None; };
        if source != local || !current_receiver(Some(iterator))
            || !matches!(target.as_str(), "this" | "self") || !current_receiver(receiver.as_deref())
            || !self.jdk_call(split, "java.util.Spliterators", "spliteratorUnknownSize",
                "(Ljava/util/Iterator;I)Ljava/util/Spliterator;", InvocationMode::Static)
            || !self.jdk_call(factory, "java.util.stream.StreamSupport", "stream",
                "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;", InvocationMode::Static)
            || !self.jdk_call(close, "java.util.stream.BaseStream", "onClose",
                "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;", InvocationMode::Interface)
        {
            return None;
        }
        let characteristics = match flags {
            Expr::Literal(Literal::Int(value)) => *value,
            _ => {
                let field = self.proof.field_selection_in_context(self.owner, self.context, flags).ok()??;
                let field = field.original_selection();
                if field.target_binary_owner() != "java.util.Spliterator" || field.target_module() != "java.base"
                    || field.target_origin() != "CLASS" || !field.is_static() || !field.is_final()
                    || !matches!(field.receiver_role(), FieldReceiverRole::Implicit | FieldReceiverRole::Type)
                    || field.declared_erasure_descriptor() != "I"
                    || !crate::native_operation_backend::default_owner("java.util.Spliterator", self.facts)
                {
                    return None;
                }
                let FieldConstantValue::Int(value) = field.constant_value()? else { return None; };
                *value
            }
        };
        Some((self.completion(method)?, characteristics))
    }
}

fn current_receiver(expr: Option<&Expr>) -> bool {
    matches!(expr, None | Some(Expr::This))
        || matches!(expr, Some(Expr::Var(name, _)) if name == "this")
}

pub(crate) struct SourceIteratorPlan<'a> {
    pub(crate) placement: StoragePlacement,
    pub(crate) has_next: InheritedInstanceMethodRef<'a>,
    pub(crate) next: InheritedInstanceMethodRef<'a>,
    pub(crate) remove: Option<InheritedInstanceMethodRef<'a>>,
    bulk: Option<(InheritedInstanceMethodRef<'a>, String, bool)>,
    next_wraps_some: bool,
}

pub(crate) fn source_interface_view<'a>(
    receiver: &'a TypeDecl,
    item: JavaType,
    program: &'a Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> Option<(SourceIteratorPlan<'a>, RustSlotShape)> {
    let target = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.Iterator".into(),
        args: vec![crate::types::nullable_java_type(item)],
    });
    let receiver_type = JavaType::Named {
        name: receiver.name.clone(),
        args: receiver.type_params.iter().map(|name| JavaType::Named {
            name: name.clone(),
            args: Vec::new(),
        }).collect(),
    };
    let plan = source_view(
        receiver, &receiver_type, &target, program, facts, representations, signatures,
    )?;
    Some((plan, target))
}

/// The private view includes inherited JDK Iterator slots. Include the
/// selected SOURCE methods' capabilities even though those slots do not
/// appear as ordinary abstract methods of the emitted SOURCE interface.
pub(crate) fn owning_view_class_capabilities(
    receiver: &TypeDecl,
    plan: &SourceIteratorPlan<'_>,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> HashMap<String, Vec<&'static str>> {
    let mut result = HashMap::<String, Vec<&'static str>>::new();
    if receiver.type_params.is_empty() {
        return result;
    }
    let cache = crate::item_assembly::CloneRequirementCache::with_storage_context(
        facts, representations, signatures, program,
    );
    for operation in [&plan.has_next, &plan.next].into_iter()
        .chain(plan.remove.as_ref()).chain(plan.bulk.as_ref().map(|(operation, _, _)| operation))
    {
        let declaration_owner = operation.declaring_ty();
        let local = declaration_owner.name == receiver.name;
        let bindings = (!local).then(|| source_ancestor_type_arguments(
            program, receiver, declaration_owner,
        )).flatten();
        for (binder, capabilities) in crate::item_assembly::source_method_class_type_param_capabilities_with_cache(
            declaration_owner, operation.method(), Some(representations), &[program], &cache,
        ) {
            let current = if local {
                binder.as_str()
            } else if let Some(JavaType::Named { name, args }) =
                bindings.as_ref().and_then(|bindings| bindings.get(&binder))
                && args.is_empty()
            {
                name.as_str()
            } else {
                continue;
            };
            if !receiver.type_params.iter().any(|name| name == current) {
                continue;
            }
            let required = result.entry(current.to_owned()).or_default();
            for capability in capabilities {
                if !required.contains(&capability) {
                    required.push(capability);
                }
            }
        }
    }
    result
}

pub(crate) fn source_view<'a>(
    receiver: &'a TypeDecl,
    receiver_type: &JavaType,
    target: &RustSlotShape,
    program: &'a Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> Option<SourceIteratorPlan<'a>> {
    if representations.world_plan().is_jvm() || target.ownership != OwnershipShape::Owned {
        return None;
    }
    let JavaType::Named { name, .. } = &target.java_ty else {
        return None;
    };
    if !matches!(
        crate::stdlib::canonical_external_receiver_type_key(name).as_str(),
        "Iterator" | "java.util.Iterator"
    ) || EffectiveFacts::new(facts)
        .native_cursor_element_type(&target.java_ty)
        .is_none()
    {
        return None;
    }
    let physical =
        |shape: &RustSlotShape| rust_type_for_slot_with_facts_and_representations(shape, facts, representations);
    if !matches!(physical(target), RustType::Generic { base, .. }
        if base.rsplit("::").next() == Some("JavaIterator"))
    {
        return None;
    }
    let placement = representations.storage_placement_for(&receiver.name);
    if !placement.shared() || !placement.is_implemented() {
        return None;
    }

    let inherited = inherited_instance_method_refs_for_type(receiver, program);
    let select = |name| select_operation(receiver, &inherited, name);
    let has_next = select("hasNext")?;
    let next = select("next")?;
    let remove = select("remove");
    if has_next.method().return_type != JavaType::Primitive(PrimitiveType::Boolean)
        || remove
            .as_ref()
            .is_some_and(|operation| operation.method().return_type != JavaType::Void)
    {
        return None;
    }
    let JavaType::Named { args, .. } = receiver_type else { return None; };
    if args.len() != receiver.type_params.len() {
        return None;
    }
    let receiver_arguments = receiver.type_params.iter().cloned()
        .zip(args.iter().cloned()).collect::<std::collections::HashMap<_, _>>();
    let substitutions = |declaring: &TypeDecl| {
        if std::ptr::eq(declaring, receiver) {
            Some(receiver_arguments.clone())
        } else {
            Some(source_ancestor_type_arguments(program, receiver, declaring)?
                .into_iter().map(|(binder, argument)| {
                    (binder, crate::resolve::substitute_method_type_variables(&argument, &receiver_arguments))
                }).collect())
        }
    };
    let bindings = substitutions(next.declaring_ty())?;
    let signature = signatures.method_signature(next.declaring_ty(), next.method())?;
    let signature = crate::shape_projection::specialize_source_method_signature(
        signature, next.method(), &bindings, representations,
    );
    // Keep the null shell and physical reference representation of the
    // specialized Java result when publishing it through the owning cursor.
    let item = crate::shape_projection::native_collection_stored_child_shape(
        target, 0, facts, representations,
    )?;
    let result = signature.return_shape()?;
    let next_wraps_some = if physical(result) == physical(&item) {
        false
    } else {
        let JavaType::Nullable(element) = &item.java_ty else { return None; };
        let mut present = item.clone();
        present.java_ty = element.as_ref().clone();
        let effective = EffectiveFacts::new(facts);
        let same_original_box = effective.native_boxed_number_primitive(&result.java_ty)
            .is_some_and(|primitive| effective.native_boxed_number_primitive(&present.java_ty) == Some(primitive));
        let same_original_string = crate::native_jdk_string::slot_owner(result, &effective).is_some()
            && crate::native_jdk_string::slot_owner(&present, &effective).is_some();
        if (result.java_ty != present.java_ty && !same_original_box && !same_original_string)
            || physical(result) != physical(&present)
        {
            return None;
        }
        true
    };
    let bulk = match select_instance_operation(receiver, &inherited, |method| is_bulk_override(method, facts)) {
        Some(operation) => {
            let signature = signatures.method_signature(operation.declaring_ty(), operation.method())?;
            let signature = crate::shape_projection::specialize_source_method_signature(
                signature, operation.method(), &substitutions(operation.declaring_ty())?, representations,
            );
            let [action] = signature.params() else { return None; };
            let expected = physical(&RustSlotShape::for_storage(nullable_action_type(item.java_ty.clone())));
            if physical(action.shape()) != expected { return None; }
            let RustType::Option(action_type) = expected else { return None; };
            Some((operation, crate::emit::emit_type(&action_type), item.optional_element_type().is_some()))
        }
        None => None,
    };
    Some(SourceIteratorPlan {
        placement,
        has_next,
        next,
        remove,
        bulk,
        next_wraps_some,
    })
}

pub(crate) fn render_owning_view(
    plan: &SourceIteratorPlan<'_>,
    owner: &str,
    owning_source: &str,
    original_binary: Option<&str>,
    returns_result: impl Fn(&InheritedInstanceMethodRef<'_>) -> bool,
) -> String {
    let call = |binding: &str, operation: &InheritedInstanceMethodRef<'_>, wraps_some: bool| {
        let name = operation.rust_name();
        let call = if plan.placement.interior_mutable() {
            format!("{owner}::{name}_with_outer(std::clone::Clone::clone(&{binding}))")
        } else {
            format!("{binding}.{name}()")
        };
        match (returns_result(operation), wraps_some) {
            (true, false) => call,
            (false, false) => format!("Ok({call})"),
            (true, true) => format!("{call}.map(Some)"),
            (false, true) => format!("Ok(Some({call}))"),
        }
    };
    let has_next = call("__java_has_source", &plan.has_next, false);
    let next = call("__java_next_source", &plan.next, plan.next_wraps_some);
    let remove = plan.remove.as_ref().map_or_else(
        || "Err(JavaException::new(\"UnsupportedOperationException\", \"Java Iterator.remove is not supported\".to_string()))".to_string(),
        |operation| call("__java_remove_source", operation, false),
    );
    let constructor = format!(
        "JavaIterator::new_live(move || {has_next}, move || {next}, move || {remove})",
    );
    let constructor = if let Some((operation, action_type, optional_item)) = &plan.bulk {
        let name = operation.rust_name();
        let invocation = if plan.placement.interior_mutable() {
            format!("{owner}::{name}_with_outer(std::clone::Clone::clone(&__java_bulk_source), action)")
        } else {
            format!("__java_bulk_source.{name}(action)")
        };
        let body = if returns_result(operation) { invocation } else { format!("Ok({invocation})") };
        let accept = if *optional_item {
            "action.accept_result(item)"
        } else {
            "match item { Some(item) => action.accept_result(item), None => action.accept_null_result() }"
        };
        format!("{{ let __java_bulk_source = std::clone::Clone::clone(&__java_remove_source); \
            {constructor}.with_bulk(move |action| {{ \
                let action = action.map(|action| {{ \
                    let identity = action.identity(); \
                    let original = action.original_reference(); \
                    if let Ok(original) = original.downcast::<{action_type}>() {{ return *original; }} \
                    let original = action.clone(); \
                    <{action_type}>::from_shared_fallible_fn(move |item| {accept}) \
                        .with_java_reference_identity(identity)
                        .with_java_original_reference(move || original.original_reference()) \
                }}); \
                {body} \
            }}) }}")
    } else {
        constructor
    };
    let pointer = if plan.placement.sync() { "std::sync::Arc" } else { "std::rc::Rc" };
    let identity = format!("let __java_source_identity = {pointer}::as_ptr(&__java_source).cast(); ");
    let (birth, constructed) = original_binary.map_or_else(
        || (identity.clone(), format!(
            "JavaIterator::with_retained_source_identity({constructor}, __java_source_identity)"
        )),
        |binary| {
            (format!(
                "{identity}let __java_iterator_original = JavaIteratorOriginalReference::from_source(\
                 std::clone::Clone::clone(&__java_source), __java_source_identity, {binary:?}); "
            ), format!("JavaIterator::with_original_reference({constructor}, __java_iterator_original)"))
        },
    );
    format!(
        "{{ let __java_source = {owning_source}; \
            {birth}\
            let __java_has_source = std::clone::Clone::clone(&__java_source); \
            let __java_next_source = std::clone::Clone::clone(&__java_source); \
            let __java_remove_source = __java_source; \
            {constructed} }}"
    )
}

fn select_operation<'a>(
    receiver: &'a TypeDecl,
    inherited: &[InheritedInstanceMethodRef<'a>],
    name: &str,
) -> Option<InheritedInstanceMethodRef<'a>> {
    select_instance_operation(receiver, inherited, |method| {
        method.name == name
            && method.params.is_empty()
            && !method.modifiers.contains(&Modifier::Static)
    })
}

fn select_instance_operation<'a>(
    receiver: &'a TypeDecl,
    inherited: &[InheritedInstanceMethodRef<'a>],
    same_slot: impl Fn(&MethodDecl) -> bool,
) -> Option<InheritedInstanceMethodRef<'a>> {
    let mut declared = receiver.members.iter().filter_map(|member| match member {
        Member::Method(method) if same_slot(method) => Some(method),
        _ => None,
    });
    let selected = if let Some(method) = declared.next() {
        if declared.next().is_some() {
            return None;
        }
        InheritedInstanceMethodRef::new(
            &receiver.name,
            receiver,
            method,
            crate::java_signature::source_method_rust_name(method),
        )
    } else {
        let mut candidates = inherited
            .iter()
            .filter(|operation| same_slot(operation.method()));
        let operation = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        operation.clone()
    };
    (selected.method().modifiers.contains(&Modifier::Public) && selected.method().body.is_some())
        .then_some(selected)
}
