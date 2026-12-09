//! Selected named-source construction that publishes a parent view before the
//! most-derived initialization phase. This is not the assignment-only flattened
//! state-base certificate, and does not rewrite direct escape facts.
use crate::facts::FactSet;
use crate::java_ir::{
    Block, ConstructorInvocationKind, Expr, FieldDecl, JavaType, Literal, Member, Modifier, Program, Stmt, TypeDecl,
    TypeKind,
};
use crate::storage_strategy::StoragePlacement;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug)]
struct Snapshot(Arc<TypeDecl>);
impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.as_ref() == other.0.as_ref()
    }
}
impl Eq for Snapshot {}

#[derive(Clone, Debug)]
struct AnonymousBirth(Arc<Expr>);
impl PartialEq for AnonymousBirth {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.as_ref() == other.0.as_ref()
    }
}
impl Eq for AnonymousBirth {}
fn anonymous_births(program: &Program) -> Vec<AnonymousBirth> {
    let mut found = Vec::new();
    crate::semantic_analysis::walk_program_exprs(program, &mut |e| {
        if matches!(e, Expr::New { body: Some(_), .. }) {
            found.push(AnonymousBirth(Arc::new(e.clone())));
        }
    });
    found
}
fn superclass_census(program: &Program) -> BTreeMap<String, Option<String>> {
    types(program)
        .into_iter()
        .map(|t| (t.name.clone(), t.extends.clone()))
        .collect()
}
// Field creators currently propagate immediate call effects, but the global
// intrinsic scanners do not yet seed field-expression division, array checks,
// casts, dereference or unboxing. Admit only this proved primitive expression
// subset; unsupported expressions need a real field-scope effect receipt.
fn expression_supported(expr: &Expr) -> bool {
    use crate::java_ir::{BinaryOp, CallKind, Literal};
    match expr {
        Expr::Literal(value) => matches!(
            value,
            Literal::Bool(_)
                | Literal::Int(_)
                | Literal::Long(_)
                | Literal::Float(_)
                | Literal::Double(_)
                | Literal::Char(_)
                | Literal::CharUtf16(_)
        ),
        Expr::Binary { op, left, right } => {
            !matches!(
                op,
                BinaryOp::Div | BinaryOp::Rem | BinaryOp::Assign | BinaryOp::CompoundAssign(_)
            ) && expression_supported(left)
                && expression_supported(right)
        }
        Expr::Unary { expr, .. } => expression_supported(expr),
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            expression_supported(condition)
                && expression_supported(then_expr)
                && expression_supported(else_expr)
        }
        Expr::Call {
            receiver,
            args,
            resolved: Some(selected),
            ..
        } => {
            matches!(selected.return_type, JavaType::Primitive(_))
                && selected.arg_target_types.len() == args.len()
                && selected
                    .arg_target_types
                    .iter()
                    .all(|ty| matches!(ty, JavaType::Primitive(_)))
                && args.iter().all(expression_supported)
                && if selected.kind == CallKind::Static {
                    receiver
                        .as_deref()
                        .is_none_or(|expr| matches!(expr, Expr::Var(_, _) | Expr::This))
                } else {
                    receiver
                        .as_deref()
                        .is_none_or(|expr| matches!(expr, Expr::This))
                }
        }
        _ => false,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct NativeOperationWitness {
    receiver: Arc<Expr>, receiver_ty: JavaType,
    method: crate::call_plan::NativeCollectionMethod,
    actual: crate::slot_shape::RustSlotShape,
}
impl Eq for NativeOperationWitness {}
impl NativeOperationWitness {
    fn valid_for(&self, facts: &FactSet, representations: &crate::representation::RepresentationPlan) -> bool {
        let target = crate::call_plan::CallTargetPlan::NativeCollectionMethod {
            receiver: &self.receiver, receiver_ty: Some(self.receiver_ty.clone()), method: self.method,
        };
        crate::call_plan::construction_native_operation_result_abi(&target, &self.actual, facts, representations) == Some(crate::facts::ResultAbi::Plain)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConstructionHeaderReceipt {
    pub(crate) owner: String,
    pub(crate) parents: Vec<String>,
    pub(crate) canonical: bool,
    snapshots: Vec<Snapshot>,
    superclass_census: BTreeMap<String, Option<String>>,
    anonymous_births: Vec<AnonymousBirth>,
    native_operations: Vec<NativeOperationWitness>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConstructionHeaderPlan {
    pub(crate) receipts: BTreeMap<String, ConstructionHeaderReceipt>,
    pending_native: BTreeMap<String, ConstructionHeaderReceipt>,
    pub(crate) roots: BTreeSet<String>,
    pub(crate) requirements: BTreeMap<String, StoragePlacement>,
}
fn types(program: &Program) -> Vec<&TypeDecl> {
    fn collect<'a>(ty: &'a TypeDecl, into: &mut Vec<&'a TypeDecl>) {
        into.push(ty);
        for m in &ty.members {
            if let Member::Type(t) = m {
                collect(t, into);
            }
        }
    }
    let mut result = Vec::new();
    for ty in &program.types {
        collect(ty, &mut result);
    }
    result
}
fn declaration<'a>(all: &[&'a TypeDecl], name: &str) -> Option<&'a TypeDecl> {
    let mut found = all.iter().copied().filter(|t| t.name == name);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}
fn body_supported(body: &Block) -> bool {
    let mut admitted = true;
    crate::semantic_analysis::walk_block_stmts(body, &mut |s| {
        if matches!(s, Stmt::Unsupported(_) | Stmt::LocalType(_)) {
            admitted = false;
        }
    });
    crate::semantic_analysis::walk_block_exprs(body, &mut |e| {
        if matches!(
            e,
            Expr::Lambda { .. }
                | Expr::MethodReference { .. }
                | Expr::New { body: Some(_), .. }
                | Expr::Call { resolved: None, .. }
        ) {
            admitted = false;
        }
    });
    admitted
}
fn sole_zeroarg_constructor(ty: &TypeDecl) -> Option<Option<&crate::java_ir::ConstructorDecl>> {
    let c = ty
        .members
        .iter()
        .filter_map(|m| {
            if let Member::Constructor(c) = m {
                Some(c)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    match c.as_slice() {
        [] => Some(None),
        [c] if c.params.is_empty() && c.type_params.is_empty() => Some(Some(*c)),
        _ => None,
    }
}
/// Provisional native support is a layout recipe only. Completion repeats this
/// query using actual solved initializer local slots before publishing a receipt.
fn initializer_operations_supported(
    program: &Program, owner: &TypeDecl, init: &crate::java_ir::InstanceInitializerDecl,
    facts: &FactSet, symbols: &crate::resolve::SourceSymbols,
    physical: Option<(&crate::representation::RepresentationPlan, &crate::signature::SignaturePlan)>,
    witnesses: &mut Vec<NativeOperationWitness>,
) -> bool {
    use crate::call_plan::CallTargetPlan;
    use crate::facts::ResultAbi;
    use crate::types::TypeEnv;
    let Some(mut env) = symbols.construction_initializer_type_env(owner, init, program) else { return false; };
    let mut bindings = BTreeMap::<String, crate::binding_id::BindingId>::new();
    let mut expression = |expr: &Expr, env: &TypeEnv, bindings: &BTreeMap<String, crate::binding_id::BindingId>| {
        let mut valid = true;
        crate::semantic_analysis::walk_expr(expr, &mut |node| {
            match node {
                Expr::Lambda { .. } | Expr::MethodReference { .. } | Expr::New { body: Some(_), .. } => { valid = false; }
                Expr::Call { receiver, name, args, resolved: None, .. } => {
                    let target = crate::call_plan::plan_call_target_with_external_index_and_args(
                        receiver.as_deref(), name, args, None, facts, &facts.external_lookup_index(), env,
                    );
                    // This bounded completion lane uses the actual shared
                    // collection consumer contract. Other native/facade and
                    // unresolved SOURCE operations are not admitted here.
                    let CallTargetPlan::NativeCollectionMethod { receiver, receiver_ty: Some(receiver_ty), method } = &target else { valid = false; return; };
                    if let Some((representations, signatures)) = physical {
                        let Expr::Var(name, _) = receiver else { valid = false; return; };
                        let Some(binding) = bindings.get(name) else { valid = false; return; };
                        let Some(signature) = signatures.method_signature(owner, init.analysis_frame()) else { valid = false; return; };
                        let Some(actual) = signatures.local_shape_by_binding(signature.locals(), binding) else { valid = false; return; };
                        if crate::call_plan::construction_native_operation_result_abi(&target, actual, facts, representations) != Some(ResultAbi::Plain) {
                            valid = false;
                        } else {
                            witnesses.push(NativeOperationWitness { receiver: Arc::new((**receiver).clone()), receiver_ty: receiver_ty.clone(), method: *method, actual: actual.clone() });
                        }
                    }
                }
                _ => {}
            }
        });
        valid
    };
    fn block(
        body: &Block, env: &mut TypeEnv,
        bindings: &mut BTreeMap<String, crate::binding_id::BindingId>,
        expression: &mut impl FnMut(&Expr, &TypeEnv, &BTreeMap<String, crate::binding_id::BindingId>) -> bool,
    ) -> bool {
        for statement in &body.statements {
            let accepted = match statement {
                Stmt::VarDecl { initializer, .. } => initializer.as_ref().is_none_or(|e| expression(e, env, bindings)),
                Stmt::Assign { target, value } => expression(target, env, bindings) && expression(value, env, bindings),
                Stmt::Expr(e) | Stmt::Throw(e) => expression(e, env, bindings),
                Stmt::Return(e) => e.as_ref().is_none_or(|e| expression(e, env, bindings)),
                Stmt::Block(nested) | Stmt::LabeledBlock { body: nested, .. } => block(nested, &mut env.clone(), &mut bindings.clone(), expression),
                Stmt::If { condition, then_block, else_block } => expression(condition, env, bindings)
                    && block(then_block, &mut env.clone(), &mut bindings.clone(), expression)
                    && else_block.as_ref().is_none_or(|body| block(body, &mut env.clone(), &mut bindings.clone(), expression)),
                Stmt::While { condition, body, .. } => expression(condition, env, bindings)
                    && block(body, &mut env.clone(), &mut bindings.clone(), expression),
                Stmt::Break(_) | Stmt::Continue(_) => true,
                // No body is omitted. Further control forms need their exact
                // lexical/effect environment integrated before admission.
                _ => false,
            };
            if !accepted { return false; }
            env.learn_stmt(statement);
            if let Stmt::VarDecl { name, source_name, binding, .. } = statement {
                bindings.remove(name); bindings.remove(source_name);
                if let Some(binding) = binding {
                    bindings.insert(name.clone(), binding.clone());
                    bindings.insert(source_name.clone(), binding.clone());
                }
            }
        }
        true
    }
    block(init.body(), &mut env, &mut bindings, &mut expression)
}

fn reference_field(field: &FieldDecl) -> bool {
    !field.modifiers.contains(&Modifier::Static)
        && crate::execution_world::is_java_reference(&field.ty)
}

fn absent_or_null_initializer(field: &FieldDecl) -> bool {
    field.initializer.as_ref().is_none_or(|expr| matches!(expr, Expr::Literal(Literal::Null)))
}

/// This shape can demand early storage while the solver runs. It cannot
/// certify a constructor, or allow the initializer to execute before replay.
fn provisional_throwable_initializer(field: &FieldDecl, facts: &FactSet) -> bool {
    let Some(Expr::New {
        ty, qualifier: None, body: None, args, infer_type_arguments: false, ..
    }) = &field.initializer else {
        return false;
    };
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    effective.native_throwable_reference_carrier(&field.ty)
        && effective.native_throwable_reference_carrier(ty)
        && matches!(args.as_slice(), [] | [Expr::Literal(Literal::String(_) | Literal::StringUtf16(_))])
}

fn selected_reference_field_initializer_supported(
    field: &FieldDecl,
    owner: &TypeDecl,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    prepared: Option<&crate::original_string_type_binding::PreparedConstructorBodyScope<'_>>,
) -> bool {
    if absent_or_null_initializer(field) {
        return true;
    }
    use crate::native_throwable_constructor_operation::{self, ConstructorStateRole, NativeThrowableConstructorStateSelection};
    use crate::original_java_authority::OriginalExecutableContext;
    let Some((scope, expr)) = prepared.zip(field.initializer.as_ref()) else {
        return false;
    };
    let Ok(Some(selected)) = scope.new_selection_for_type(owner, expr) else {
        return false;
    };
    let owned_field = matches!(
        selected.original_selection().context(),
        OriginalExecutableContext::FieldInitializer { field: selected_field, .. }
            if field.original_type_use.as_ref().map(|origin| origin.declaration()) == Some(selected_field)
    );
    owned_field && provisional_throwable_initializer(field, facts)
        && matches!(
            native_throwable_constructor_operation::select(&selected, facts, representations.world_plan()),
            NativeThrowableConstructorStateSelection::Operation(operation)
                if matches!(operation.role(), ConstructorStateRole::DefaultOpenCause | ConstructorStateRole::MessageOpenCause)
        )
}

fn nullable_preparation_type(
    shape: &crate::slot_shape::RustSlotShape,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
) -> Option<crate::rust_ir::RustType> {
    if shape.ownership != crate::slot_shape::OwnershipShape::Owned
        || !matches!(shape.java_ty, JavaType::Nullable(_))
    {
        return None;
    }
    let rust = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        shape, facts, representations,
    );
    matches!(rust, crate::rust_ir::RustType::Option(_)).then_some(rust)
}

fn completed_reference_field_storage(
    owner: &TypeDecl,
    program: &Program,
    facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
    prepared: Option<&crate::original_string_type_binding::PreparedConstructorBodyScope<'_>>,
) -> bool {
    for member in &owner.members {
        let Member::Field(field) = member else { continue; };
        if !reference_field(field) {
            continue;
        }
        let Some(shape) = signatures.field_shape_for_declared_field(owner, field) else {
            return false;
        };
        let Some(rust) = nullable_preparation_type(shape, facts, representations) else {
            return false;
        };
        if !selected_reference_field_initializer_supported(field, owner, facts, representations, prepared)
            || !absent_or_null_initializer(field)
                && rust != crate::rust_ir::RustType::Option(Box::new(
                    crate::rust_ir::RustType::Named("JavaException".into()),
                ))
        {
            return false;
        }
    }
    // A flattened child's emitted field is a distinct physical solver slot,
    // even when inferred from the same inherited Java field declaration.
    let declarations = types(program);
    crate::inherited_members::inherited_instance_fields_for_type(owner, program)
        .iter()
        .filter(|field| reference_field(field.field()))
        .all(|inherited| {
            let Some(declaring) = declaration(&declarations, inherited.declaring_type()) else {
                return false;
            };
            let declared = signatures.field_shape_for_declared_field(declaring, inherited.field())
                .and_then(|shape| nullable_preparation_type(shape, facts, representations));
            let copied = signatures.exact_emitted_field_shape(&owner.name, inherited.rust_name())
                .and_then(|shape| nullable_preparation_type(shape, facts, representations));
            declared.is_some() && copied == declared
        })
}

fn source_admitted(ty: &TypeDecl, facts: &FactSet, program: &Program, symbols: &crate::resolve::SourceSymbols) -> bool {
    if ty.kind != TypeKind::Class
        || !ty.type_params.is_empty()
        || ty.compiler_anonymous_origin.is_some()
        || ty.modifiers.contains(&Modifier::Abstract)
        || facts.captures.outer_this_type_for_type(&ty.name).is_some()
        || ty
            .source_names
            .as_ref()
            .is_none_or(|n| n.original_declaration.is_none())
    {
        return false;
    }
    let Some(ctor) = sole_zeroarg_constructor(ty) else {
        return false;
    };
    if let Some(c) = ctor {
        let Some(body) = &c.body else {
            return false;
        };
        if !body_supported(body) {
            return false;
        }
        if body.statements.iter().any(|s|matches!(s,Stmt::ConstructorInvocation{kind,args,..}if *kind!=ConstructorInvocationKind::Super||!args.is_empty())){return false;}
    }
    ty.members.iter().all(|m| match m {
        Member::Field(f) => {
            f.modifiers.contains(&Modifier::Static)
                || (matches!(f.ty, JavaType::Primitive(_))
                    && f.initializer.as_ref().is_none_or(expression_supported))
                || (reference_field(f)
                    && (absent_or_null_initializer(f) || provisional_throwable_initializer(f, facts)))
        }
        Member::InstanceInitializer(i) => body_supported(i.body()) || initializer_operations_supported(program, ty, i, facts, symbols, None, &mut Vec::new()),
        Member::Unsupported { .. } => false,
        // Method bodies retain their ordinary callable emission and effect
        // checks. Only the constructor and member initialization above run
        // in a replayed frame. A native call in a sibling's ordinary method
        // cannot dispose of this construction proof.
        Member::Method(m) => m.type_params.is_empty() && m.body.is_some(),
        _ => true,
    })
}

/// Only the exact current prepared-source lease may issue an owning family.
/// This first contract admits noarg named nongeneric source chains with Java
/// defaults. Reference fields stay provisional through the signature solve.
pub(crate) fn plan(
    program: &Program,
    facts: &FactSet,
    aliases: &BTreeMap<String, Option<String>>,
) -> ConstructionHeaderPlan {
    let all = types(program);
    let symbols = crate::resolve::source_symbols_from_program(program);
    let owner = |name: &str| -> Option<&TypeDecl> {
        let key = aliases.get(name)?.as_deref()?;
        declaration(&all, key)
    };
    let parent = |ty: &TypeDecl| -> Option<&TypeDecl> {
        let JavaType::Named { name, args } =
            crate::parser::parse_hierarchy_type(ty.extends.as_deref()?)
        else {
            return None;
        };
        if !args.is_empty() {
            return None;
        }
        owner(&name)
    };
    let anonymous = anonymous_births(program);
    let topology = superclass_census(program);
    let mut result = ConstructionHeaderPlan::default();
    for child in &all {
        if child.extends.is_none() {
            continue;
        }
        let mut chain = vec![*child];
        let mut cursor = *child;
        let mut seen = BTreeSet::new();
        let mut complete = true;
        while cursor.extends.is_some() {
            if !seen.insert(cursor.name.clone()) {
                complete = false;
                break;
            }
            let Some(next) = parent(cursor) else {
                complete = false;
                break;
            };
            chain.push(next);
            cursor = next;
        }
        if !complete
            || chain.iter().any(|t| {
                owner(&t.name).is_none_or(|owned| !std::ptr::eq(owned, *t))
                    || !source_admitted(t, facts, program, &symbols)
            })
        {
            continue;
        }
        let canonical = chain
            .iter()
            .any(|t| facts.constructor_self_escapes_for(&t.name));
        let has_phase = chain.iter().skip(1).any(|t| crate::class_initialization::requires_initialization(t) || t.members.iter().any(|m| match m {
            Member::InstanceInitializer(_) => true,
            Member::Field(f) => !f.modifiers.contains(&Modifier::Static) && f.initializer.is_some(),
            Member::Constructor(c) => c.body.as_ref().is_some_and(|b| b.statements.iter().any(|s| !matches!(s, Stmt::ConstructorInvocation { kind:ConstructorInvocationKind::Super, args, .. } if args.is_empty()))),
            _ => false,
        }));
        if !canonical && !has_phase {
            continue;
        }
        let published = chain
            .iter()
            .skip(1)
            .map(|p| p.name.clone())
            .collect::<Vec<_>>();
        if chain.windows(2).any(|edge| {
            let Some(Some(ctor)) = sole_zeroarg_constructor(edge[0]) else {
                return false;
            };
            let Some(Stmt::ConstructorInvocation {
                resolved: Some(selected),
                ..
            }) = ctor.body.as_ref().and_then(|b| b.statements.first())
            else {
                return false;
            };
            owner(&selected.declaring_type).is_none_or(|t| t.name != edge[1].name)
                || !selected.params.is_empty()
                || selected.rust_name.rsplit("::").next() != Some("new")
        }) {
            continue;
        }
        let mut operations_supported = true;
        // Field creators currently have source-call effect edges, not every
        // native intrinsic seed. Certify the actual current source body that
        // owns each selected field call; a native signature is not a receipt.
        for member_owner in &chain {
            for member in &member_owner.members {
                let Member::Field(field) = member else {
                    continue;
                };
                if field.modifiers.contains(&Modifier::Static) {
                    continue;
                }
                if let Some(expr) = &field.initializer {
                    crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut |expr| {
                        let Expr::Call {
                            resolved: Some(selected),
                            args,
                            ..
                        } = expr
                        else {
                            return;
                        };
                        let Some(declaring) = owner(&selected.declaring_type) else {
                            operations_supported = false;
                            return;
                        };
                        let matches = declaring
                            .members
                            .iter()
                            .filter_map(|member| match member {
                                Member::Method(method)
                                    if crate::java_signature::source_method_rust_name(method)
                                        == selected.rust_name
                                        && method.type_params.is_empty()
                                        && method.body.is_some()
                                        && method.params.len() == args.len()
                                        && method
                                            .params
                                            .iter()
                                            .map(|p| &p.ty)
                                            .eq(selected.arg_target_types.iter())
                                        && method.modifiers.contains(&Modifier::Static)
                                            == (selected.kind
                                                == crate::java_ir::CallKind::Static) =>
                                {
                                    Some(method)
                                }
                                _ => None,
                            })
                            .count();
                        if matches != 1 {
                            operations_supported = false;
                        }
                    });
                }
            }
        }
        for ancestor in chain.iter().skip(1) {
            let mut inspect = |expr: &Expr| {
                let Expr::Call {
                    receiver,
                    args,
                    resolved: Some(selected),
                    ..
                } = expr
                else {
                    return;
                };
                if receiver
                    .as_deref()
                    .is_some_and(|r| matches!(r, Expr::Super))
                {
                    operations_supported = false;
                    return;
                }
                if selected.kind != crate::java_ir::CallKind::Instance
                    || receiver
                        .as_deref()
                        .is_some_and(|r| !matches!(r, Expr::This))
                {
                    return;
                }
                let Some(declaring) = owner(&selected.declaring_type) else {
                    operations_supported = false;
                    return;
                };
                let matches = declaring
                    .members
                    .iter()
                    .filter_map(|m| {
                        if let Member::Method(method) = m {
                            Some(method)
                        } else {
                            None
                        }
                    })
                    .filter(|m| {
                        crate::java_signature::source_method_rust_name(m) == selected.rust_name
                            && m.params.len() == args.len()
                    })
                    .collect::<Vec<_>>();
                let [method] = matches.as_slice() else {
                    operations_supported = false;
                    return;
                };
                if method.modifiers.contains(&Modifier::Static)
                    || method.modifiers.contains(&Modifier::Final)
                {
                    operations_supported = false;
                    return;
                }
                // A private instance call uses its lexical ancestor's body
                // on the most-derived slots. It must not enter virtual dispatch.
                if method.modifiers.contains(&Modifier::Private)
                    && (!std::ptr::eq(declaring, *ancestor)
                        || method.body.is_none()
                        || !method.params.iter().map(|p| &p.ty)
                            .eq(selected.arg_target_types.iter()))
                {
                    operations_supported = false;
                }
            };
            for member in &ancestor.members {
                match member {
                    Member::Constructor(c) => {
                        if let Some(body) = &c.body {
                            crate::semantic_analysis::walk_block_exprs(body, &mut inspect);
                        }
                    }
                    Member::InstanceInitializer(i) => {
                        crate::semantic_analysis::walk_block_exprs(i.body(), &mut inspect)
                    }
                    Member::Field(f) if !f.modifiers.contains(&Modifier::Static) => {
                        if let Some(e) = &f.initializer {
                            crate::semantic_analysis::walk_expr_outside_lambdas(e, &mut inspect);
                        }
                    }
                    _ => {}
                }
            }
        }
        if !operations_supported {
            continue;
        }
        // An inline anonymous variant cannot disappear from the closed family.
        if anonymous.iter().any(|birth| {
            let Expr::New { ty, .. } = birth.0.as_ref() else {
                return false;
            };
            let JavaType::Named { name, .. } = ty else {
                return false;
            };
            let Some(mut current) = owner(name) else {
                return false;
            };
            let mut seen = BTreeSet::new();
            while seen.insert(current.name.clone()) {
                if published.contains(&current.name) {
                    return true;
                }
                let Some(next) = parent(current) else {
                    break;
                };
                current = next;
            }
            false
        }) {
            continue;
        }
        // Every original descendant is a runtime variant obligation. Do not
        // hide a generic/unadmitted subtype merely because it cannot issue a
        // construction receipt itself.
        let mut family = if canonical { Vec::new() } else { chain.clone() };
        for candidate in all.iter().filter(|_| canonical) {
            let mut cur = *candidate;
            let mut visited = BTreeSet::new();
            while visited.insert(cur.name.clone()) {
                if published.contains(&cur.name) {
                    family.push(*candidate);
                    break;
                }
                let Some(p) = parent(cur) else {
                    break;
                };
                cur = p;
            }
        }
        if family
            .iter()
            .any(|t| !source_admitted(t, facts, program, &symbols) || owner(&t.name).is_none())
        {
            continue;
        }
        let sync = family
            .iter()
            .any(|t| facts.storage_placement_for(&t.name).sync());
        let requirement = |t: &TypeDecl| {
            let mut cur = t;
            let mut visited = BTreeSet::new();
            let mut mutable = false;
            while visited.insert(cur.name.clone()) {
                mutable |= cur.members.iter().any(
                    |m| matches!(m,Member::Field(f)if !f.modifiers.contains(&Modifier::Static)),
                );
                let Some(next) = parent(cur) else {
                    break;
                };
                cur = next;
            }
            StoragePlacement::new(true, mutable, sync)
        };
        // Existing implemented facts are authoritative in legacy slot render.
        // A conflicting weaker tier needs its separate domain-join migration;
        // do not publish a receipt that renders two different header types.
        if canonical
            && family.iter().any(|t| {
                let p = facts.storage_placement_for(&t.name);
                p.shared() && p.join(requirement(t)) != p
            })
        {
            continue;
        }
        let mut fields = BTreeSet::new();
        if chain.iter().any(|t|t.members.iter().any(|m|matches!(m,Member::Field(f)if !f.modifiers.contains(&Modifier::Static)&&!fields.insert(f.name.clone())))){continue;}
        if canonical {
            for t in &family {
                result.requirements.insert(t.name.clone(), requirement(t));
            }
            result.roots.extend(published.iter().cloned());
        }
        let receipt = ConstructionHeaderReceipt {
            owner: child.name.clone(),
            canonical,
            superclass_census: topology.clone(),
            anonymous_births: anonymous.clone(),
            native_operations: Vec::new(),
            parents: chain.iter().skip(1).map(|p| p.name.clone()).collect(),
            snapshots: family
                .iter()
                .map(|t| Snapshot(Arc::new((**t).clone())))
                .collect(),
        };
        let native_pending = family.iter().any(|ty| ty.members.iter().any(|member| match member {
            Member::InstanceInitializer(init) => !body_supported(init.body()),
            Member::Field(field) => reference_field(field),
            _ => false,
        }));
        if native_pending { result.pending_native.insert(child.name.clone(), receipt); }
        else { result.receipts.insert(child.name.clone(), receipt); }
    }
    result
}

impl ConstructionHeaderPlan {
    /// This demand owns no replay permission. It requests Java's preparation
    /// value before the finalized field ABI and initializer are certified.
    pub(crate) fn needs_nullable_reference_storage(&self, owner: &TypeDecl, field: &FieldDecl) -> bool {
        reference_field(field)
            && owner.members.iter().any(|member| matches!(member, Member::Field(actual) if actual == field))
            && self.pending_native.values().chain(self.receipts.values()).any(|receipt|
                receipt.snapshots.iter().any(|snapshot| snapshot.0.as_ref() == owner))
    }

    pub(crate) fn complete_native_operations(
        &mut self, program: &Program, facts: &FactSet,
        representations: &crate::representation::RepresentationPlan,
        signatures: &crate::signature::SignaturePlan,
        prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    ) -> Vec<String> {
        let constructor_scope = prepared
            .and_then(|prepared| prepared.constructor_body_scope(program).ok().flatten());
        let symbols = crate::resolve::source_symbols_from_program(program);
        let all = types(program);
        let pending = std::mem::take(&mut self.pending_native);
        let mut refused = Vec::new();
        for (owner, mut receipt) in pending {
            let mut witnesses = Vec::new();
            let accepted = receipt.matches_current(program)
                && receipt.owners().all(|wire| representations.current_source_owner_in_program(wire, facts, program).is_some())
                && receipt.owners().all(|wire| declaration(&all, wire).is_some_and(|ty| {
                    completed_reference_field_storage(
                        ty, program, facts, representations, signatures, constructor_scope.as_ref(),
                    ) && ty.members.iter().all(|member| match member {
                        Member::InstanceInitializer(init) if !body_supported(init.body()) => initializer_operations_supported(program, ty, init, facts, &symbols, Some((representations, signatures)), &mut witnesses),
                        _ => true,
                    })
                }));
            if accepted { receipt.native_operations = witnesses; self.receipts.insert(owner, receipt); }
            else { refused.push(owner); }
        }
        refused
    }
}

impl ConstructionHeaderReceipt {
    pub(crate) fn native_operations_valid(&self, facts: &FactSet, representations: &crate::representation::RepresentationPlan) -> bool {
        self.native_operations.iter().all(|operation| operation.valid_for(facts, representations))
    }
    pub(crate) fn matches_owner(&self, ty: &TypeDecl) -> bool {
        self.snapshots
            .iter()
            .any(|s| s.0.name == self.owner && s.0.as_ref() == ty)
    }
    pub(crate) fn owners(&self) -> impl Iterator<Item = &str> {
        self.snapshots.iter().map(|s| s.0.name.as_str())
    }
    pub(crate) fn matches_current(&self, program: &Program) -> bool {
        if superclass_census(program) != self.superclass_census
            || anonymous_births(program) != self.anonymous_births
        {
            return false;
        }
        let all = types(program);
        self.snapshots
            .iter()
            .all(|old| declaration(&all, &old.0.name).is_some_and(|now| now == old.0.as_ref()))
    }
}

#[cfg(test)]
#[path = "construction_header_tests.rs"]
mod tests;
