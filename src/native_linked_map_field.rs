//! A private final linked map with a confined anonymous eviction override.

use crate::facts::FactSet;
use crate::java_ir::*;
use crate::original_java_authority::{
    FieldReceiverRole, InvocationMode, OriginalExecutableContext,
    OriginalJavaTypeSelection as Selection, OriginalSelectedTypeOrigin, PreparedOriginalMethodSelection,
    ReceiverRole, exact_expr_image, source_declaration_sites,
};
use crate::original_string_type_binding::{
    MemberTypePosition, PreparedConstructorBodyScope, PreparedOriginalTypeReplay, named_executable_context,
};

const LINKED: &str = "java.util.LinkedHashMap";
const ENTRY: &str = "java.util.Map$Entry";

pub(crate) struct Plan<'a> {
    pub(crate) field: &'a FieldDecl,
    pub(crate) constructor: &'a ConstructorDecl,
    pub(crate) creation: &'a Expr,
    pub(crate) limit: &'a FieldDecl,
    pub(crate) callback: &'a FieldDecl,
    pub(crate) callback_owner: &'a TypeDecl,
    pub(crate) callback_method: &'a MethodDecl,
    pub(crate) comparison: BinaryOp,
}

pub(crate) fn assignment(stmt: &Stmt) -> Option<(&Expr, &Expr)> {
    match stmt {
        Stmt::Assign { target, value } => Some((target, value)),
        Stmt::Expr(Expr::Binary { op: BinaryOp::Assign, left, right }) => Some((left, right)),
        _ => None,
    }
}

fn private_final(field: &FieldDecl) -> bool {
    field.modifiers.contains(&Modifier::Private)
        && field.modifiers.contains(&Modifier::Final)
        && !field.modifiers.contains(&Modifier::Static)
}

pub(crate) fn candidate(owner: &TypeDecl) -> bool {
    owner.kind == TypeKind::Class && owner.extends.is_none()
        && owner.members.iter().any(|member| matches!(member, Member::Field(field)
            if private_final(field) && field.initializer.is_none()
                && matches!(&field.ty, JavaType::Named { name, args }
                    if matches!(name.as_str(), "LinkedHashMap" | LINKED) && args.len() == 2)))
}

fn current_field_place(expression: &Expr) -> bool {
    matches!(expression, Expr::Var(_, _))
        || matches!(expression, Expr::FieldAccess(receiver, _, _) if matches!(receiver.as_ref(), Expr::This))
}

pub(crate) fn binder<'a>(owner: &TypeDecl, ty: &'a JavaType) -> Option<&'a str> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return None; };
    (args.is_empty() && owner.type_params.contains(name)).then_some(name)
}

fn stock_selected(
    call: &PreparedOriginalMethodSelection, binary: &str, name: &str, descriptor: &str,
    mode: InvocationMode, receiver: ReceiverRole, facts: &FactSet,
) -> bool {
    call.target_binary_owner() == binary && call.target_module() == "java.base"
        && call.target_origin() == "CLASS" && call.target_source_owner().is_none()
        && call.java_name() == name && call.declared_erasure_descriptor() == descriptor
        && call.invocation_mode() == mode && call.receiver_role() == receiver && !call.declared_varargs()
        && crate::native_operation_backend::default_owner(binary, facts)
        && crate::native_operation_backend::default_member(binary, name, call.argument_descriptors().len(), &[], facts)
}

pub(crate) fn selects_field(
    owner: &TypeDecl, field: &FieldDecl, expression: &Expr, scope: &PreparedConstructorBodyScope<'_>,
) -> bool {
    let Some(declaration) = field.original_type_use.as_ref().map(|origin| origin.declaration()) else { return false; };
    scope.field_selection(owner, expression).ok().flatten().is_some_and(|selected| {
        let field = selected.original_selection();
        field.target_source_declaration() == Some(declaration)
            && matches!(field.receiver_role(), FieldReceiverRole::Implicit | FieldReceiverRole::Value)
    })
}

pub(crate) fn select<'a>(
    owner: &'a TypeDecl, prepared: &'a PreparedOriginalTypeReplay,
    scope: &PreparedConstructorBodyScope<'_>, facts: &FactSet,
) -> Option<Plan<'a>> {
    if !candidate(owner) || !scope.contains_current_type(owner) {
        return None;
    }
    let names = owner.source_names.as_ref()?;
    let owner_id = names.original_declaration.as_ref()?;
    let fields = owner.members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(field),
        _ => None,
    }).collect::<Vec<_>>();
    let mut constructors = owner.members.iter().filter_map(|member| match member {
        Member::Constructor(ctor) => Some((member, ctor)),
        _ => None,
    });
    let (constructor_member, constructor) = constructors.next()?;
    if constructors.next().is_some() { return None; }
    let context = named_executable_context(constructor_member)?;
    let init = constructor.body.as_ref()?;
    let mut births = init.statements.iter().enumerate().filter_map(|(index, statement)| {
        let (target, creation) = assignment(statement)?;
        let Expr::New { qualifier: None, body: Some(_), args, .. } = creation else { return None; };
        if args.len() != 3 || !current_field_place(target) {
            return None;
        }
        let field = fields.iter().copied().find(|field| {
            private_final(field) && field.initializer.is_none() && selects_field(owner, field, target, scope)
        })?;
        let JavaType::Named { name, args } = &field.ty else { return None; };
        let [key, value] = args.as_slice() else { return None; };
        if !matches!(name.as_str(), "LinkedHashMap" | LINKED) { return None; }
        Some((index, field, creation, binder(owner, key)?, binder(owner, value)?))
    });
    let (index, field, creation, key, value) = births.next()?;
    if births.next().is_some() { return None; }
    let anonymous_context = facts.original_anonymous_class_context.as_ref()?;
    let anonymous = anonymous_context.class_for_new(creation)?;
    if scope.anonymous_allocation_descriptor(owner, &context, creation, anonymous).ok().flatten()? != "(IFZ)V"
        || !anonymous.matches_linked_map_binders(&names.binary, key, value)
        || !crate::native_operation_backend::default_owner(LINKED, facts)
        || !crate::native_operation_backend::default_member(LINKED, "new", 3, &[], facts)
    {
        return None;
    }

    let namespace = prepared.namespace();
    let member_types = prepared.member_type_transport_scope(namespace)?;
    let original_owners = source_declaration_sites(namespace);
    let mut originals = original_owners.iter().map(|site| site.owner()).filter(|candidate| {
        candidate.source_names.as_ref() == Some(names)
    });
    let original = originals.next()?;
    if originals.next().is_some() { return None; }
    let declaration = field.original_type_use.as_ref()?.declaration();
    let original_field = original.members.iter().find(|member| matches!(member, Member::Field(f)
        if f.original_type_use.as_ref().is_some_and(|origin| origin.declaration() == declaration)))?;
    let Member::Field(original_slot) = original_field else { return None; };
    let expected_key = Selection::TypeVariable { identity: format!("{}:{key}", names.binary) };
    let expected_value = Selection::TypeVariable { identity: format!("{}:{value}", names.binary) };
    let Selection::Declared { binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None, arguments } = member_types.member_declaration_graph(
        original, original_field, MemberTypePosition::Field, &original_slot.ty,
    )? else { return None; };
    let expected = [expected_key, expected_value];
    if binary_name != LINKED || module != "java.base" || arguments.as_slice() != expected {
        return None;
    }

    let Expr::New { body: Some(members), .. } = creation else { return None; };
    let [Member::Method(hook)] = members.as_slice() else { return None; };
    let [entry] = hook.params.as_slice() else { return None; };
    let hook_id = hook.original_type_context.as_ref()?.named_declaration_at(hook.span, "method_declaration")?;
    if !anonymous.original().has_direct_method(hook_id) || hook_id.original_name() != "removeEldestEntry"
        || !hook.type_params.is_empty() || entry.is_varargs() || hook.modifiers.contains(&Modifier::Static)
        || ![Modifier::Public, Modifier::Protected].iter().any(|m| hook.modifiers.contains(m))
        || hook.return_type != JavaType::Primitive(PrimitiveType::Boolean)
    {
        return None;
    }
    let formal_type = anonymous_context.direct_method_parameter(anonymous, hook, 0)?;
    if !matches!(formal_type.selected(), Selection::Declared {
        binary_name, module, origin: OriginalSelectedTypeOrigin::Class, enclosing: None, arguments,
    } if binary_name == ENTRY && module == "java.base" && arguments.as_slice() == expected) {
        return None;
    }
    let [Stmt::If { condition, then_block, else_block: Some(other) }] = hook.body.as_ref()?.statements.as_slice() else { return None; };
    let [Stmt::Expr(callback_call), Stmt::Return(Some(Expr::Literal(Literal::Bool(true))))] = then_block.statements.as_slice() else { return None; };
    let [Stmt::Return(Some(Expr::Literal(Literal::Bool(false))))] = other.statements.as_slice() else { return None; };
    let Expr::Binary { op, left: size, right: limit_expression } = condition else { return None; };
    if !matches!(op, BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge | BinaryOp::Eq | BinaryOp::Ne) {
        return None;
    }
    let hook_context = OriginalExecutableContext::NamedCallable(hook_id.clone());
    let method_at = |expression: &Expr| {
        let Expr::Call { origin, .. } = expression else { return None; };
        let site = origin.original_site()?;
        if site.executable_context() != &hook_context { return None; }
        let call = prepared.method_selections()?.selection_for_call_snapshot(site).ok().flatten()?;
        (call.caller_binary_owner() == anonymous.binary_owner()).then_some(call)
    };
    if !stock_selected(method_at(size)?, "java.util.HashMap", "size", "()I", InvocationMode::Virtual,
        ReceiverRole::None, facts)
    {
        return None;
    }
    let Expr::Call { receiver: Some(callback_expression), args, .. } = callback_call else { return None; };
    let [get_key, get_value] = args.as_slice() else { return None; };
    for (getter, name) in [(get_key, "getKey"), (get_value, "getValue")] {
        let Expr::Call { receiver: Some(receiver), args, .. } = getter else { return None; };
        if !args.is_empty() || !matches!(receiver.as_ref(), Expr::Var(name, _) if name == &entry.name || name == &entry.source_name)
            || !stock_selected(method_at(getter)?, ENTRY, name, "()Ljava/lang/Object;",
                InvocationMode::Interface, ReceiverRole::Expression, facts)
        {
            return None;
        }
    }

    // Only copy reads whose final assignment has already completed when this
    // constructor reaches the birth. The anonymous object cannot escape from
    // any operand or act as a substitute for its enclosing object.
    let captured = |expression: &Expr| {
        let lexical_receiver = match expression {
            Expr::Var(_, _) => FieldReceiverRole::Implicit,
            Expr::FieldAccess(receiver, _, _) if matches!(receiver.as_ref(),
                Expr::FieldAccess(qualifier, name, _) if name == "this"
                    && matches!(qualifier.as_ref(), Expr::Var(name, _)
                        if name == names.canonical.rsplit('.').next().unwrap_or(&names.canonical))) => FieldReceiverRole::Value,
            _ => return None,
        };
        let origin = expression.value_origin()?.field_selection_site()?;
        if origin.executable_context() != &hook_context { return None; }
        let use_site = prepared.field_selections()?.selection_for_field_snapshot(origin).ok().flatten()?;
        let declaration = use_site.target_source_declaration()?;
        if use_site.caller_binary_owner() != anonymous.binary_owner()
            || use_site.target_source_owner() != Some(owner_id)
            || use_site.receiver_role() != lexical_receiver
        {
            return None;
        }
        let field = fields.iter().copied().find(|field| private_final(field)
            && field.original_type_use.as_ref().is_some_and(|origin| origin.declaration() == declaration))?;
        let initialized = init.statements[..index].iter().filter_map(assignment).any(|(target, _)| {
            current_field_place(target) && selects_field(owner, field, target, scope)
        });
        initialized.then_some(field)
    };
    let limit = captured(limit_expression)?;
    if limit.ty != JavaType::Primitive(PrimitiveType::Int) { return None; }
    let callback = captured(callback_expression)?;
    let method = method_at(callback_call)?;
    if method.invocation_mode() != InvocationMode::Interface || method.receiver_role() != ReceiverRole::Expression
        || method.declared_erasure_descriptor() != "(Ljava/lang/Object;Ljava/lang/Object;)V"
        || method.target_origin() != "SOURCE_DECLARED"
    {
        return None;
    }
    let callback_id = method.target_source_owner()?;
    let callback_owner = original_owners.iter().map(|site| site.owner()).find(|owner| {
        owner.kind == TypeKind::Interface && owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(callback_id)
    })?;
    let callback_method_id = method.target_source_declaration()?;
    let callback_method = callback_owner.members.iter().find_map(|member| match member {
        Member::Method(method) if named_executable_context(member).as_ref()
            == Some(&OriginalExecutableContext::NamedCallable(callback_method_id.clone())) => Some(method),
        _ => None,
    })?;
    let [callback_key, callback_value] = callback_method.params.as_slice() else { return None; };
    if callback_method.body.is_some() || !callback_method.type_params.is_empty()
        || binder(callback_owner, &callback_key.ty)? != callback_owner.type_params.first()?
        || binder(callback_owner, &callback_value.ty)? != callback_owner.type_params.get(1)?
    {
        return None;
    }
    let callback_declaration = callback.original_type_use.as_ref()?.declaration();
    let callback_slot = original.members.iter().find(|member| matches!(member, Member::Field(f)
        if f.original_type_use.as_ref().is_some_and(|origin| origin.declaration() == callback_declaration)))?;
    let Member::Field(callback_slot_decl) = callback_slot else { return None; };
    let callback_names = callback_owner.source_names.as_ref()?;
    if !matches!(member_types.member_declaration_graph(
        original, callback_slot, MemberTypePosition::Field, &callback_slot_decl.ty,
    )?, Selection::Declared {
        binary_name, origin: OriginalSelectedTypeOrigin::Source, enclosing: None, arguments, ..
    } if binary_name == &callback_names.binary && arguments.as_slice() == expected
        && callback_owner.type_params.len() == arguments.len()) {
        return None;
    }
    Some(Plan { field, constructor, creation, limit, callback, callback_owner, callback_method, comparison: *op })
}

impl Plan<'_> {
    pub(crate) fn birth(&self, expression: &Expr) -> bool {
        exact_expr_image(self.creation, expression)
    }

    pub(crate) fn callback_methods(&self) -> impl Iterator<Item = &MethodDecl> {
        let [key, value] = self.callback_method.params.as_slice() else { unreachable!() };
        self.callback_owner.members.iter().filter_map(move |member| {
            let Member::Method(method) = member else { return None; };
            if std::ptr::eq(method, self.callback_method)
                || (method.body.is_none() && method.type_params.is_empty()
                    && !method.modifiers.contains(&Modifier::Static)
                    && method.params.len() == 1 && method.params[0].ty == key.ty
                    && method.return_type == value.ty)
            {
                Some(method)
            } else {
                None
            }
        })
    }

    pub(crate) fn map_children(&self) -> &[JavaType] {
        let JavaType::Named { args, .. } = &self.field.ty else { unreachable!() };
        args
    }
}
