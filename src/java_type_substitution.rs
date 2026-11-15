//! Binder-aware specialization of source members, including their bodies.
//! Binding IDs and declaration locations are retained; only type occurrences
//! change. A member/local class's own type parameters shadow enclosing ones.
use crate::java_ir::*;
use std::{borrow::Cow, collections::HashMap};

type Substitutions = HashMap<String, JavaType>;
// Not a legal Java identifier; it can never substitute a user declaration.
const ORIGINAL_SCOPE_BOUNDARY: &str = "\0original-anonymous-scope-boundary";

// A caller may transport binder identity only through these declaration-index
// rename APIs. Ordinary Named specialization never manufactures a binder.
fn binder_rename_context(
    old: String, new_name: String, mut bound: Option<JavaType>,
    values: &crate::types::TypeEnv,
) -> (Substitutions, crate::types::TypeEnv) {
    let substitutions=HashMap::from([(old,JavaType::Named{name:new_name.clone(),args:vec![]})]);
    if let Some(bound)=&mut bound {ty(bound,&substitutions);}
    let mut values=values.clone();
    values.insert_type_param_declaration(new_name,bound);
    (substitutions,values)
}

pub(crate) fn rename_class_parameter(declaration: &mut TypeDecl, index: usize, new_name: String) {
    rename_class_parameter_in_value_scope(
        declaration,
        index,
        new_name,
        &crate::types::TypeEnv::new(),
    );
}

pub(crate) fn rename_class_parameter_in_value_scope(
    declaration: &mut TypeDecl,
    index: usize,
    new_name: String,
    values: &crate::types::TypeEnv,
) {
    let old = std::mem::replace(&mut declaration.type_params[index], new_name.clone());
    let (substitutions, binder_values)=binder_rename_context(old,new_name,
        declaration.type_param_bounds.get(index).cloned().flatten(),values);
    declaration_contents(declaration,&substitutions,&binder_values);
}

pub(crate) fn rename_method_parameter(method: &mut MethodDecl, index: usize, new_name: String) {
    rename_method_parameter_in_value_scope(method, index, new_name, &crate::types::TypeEnv::new());
}

pub(crate) fn rename_method_parameter_in_value_scope(
    method: &mut MethodDecl,
    index: usize,
    new_name: String,
    values: &crate::types::TypeEnv,
) {
    let old = std::mem::replace(&mut method.type_params[index], new_name.clone());
    let (substitutions, binder_values)=binder_rename_context(old,new_name,
        method.type_param_bounds.get(index).cloned().flatten(),values);
    method_types(method,&substitutions,&binder_values);
}

pub(crate) fn rename_constructor_parameter(
    constructor: &mut ConstructorDecl,
    index: usize,
    new_name: String,
) {
    rename_constructor_parameter_in_value_scope(
        constructor,
        index,
        new_name,
        &crate::types::TypeEnv::new(),
    );
}

pub(crate) fn rename_constructor_parameter_in_value_scope(
    constructor: &mut ConstructorDecl,
    index: usize,
    new_name: String,
    values: &crate::types::TypeEnv,
) {
    let old = std::mem::replace(&mut constructor.type_params[index], new_name.clone());
    let (substitutions, binder_values)=binder_rename_context(old,new_name,
        constructor.type_param_bounds.get(index).cloned().flatten(),values);
    constructor_types(constructor,&substitutions,&binder_values);
}

pub(crate) fn specialized_method(method: &MethodDecl, substitutions: &Substitutions) -> MethodDecl {
    let mut result = method.clone();
    let values = &crate::types::TypeEnv::new();
    method_types(&mut result, substitutions, values);
    result
}

pub(crate) fn specialized_locals(
    method: &MethodDecl,
    locals: &[crate::signature::LocalPlan],
    substitutions: &Substitutions,
) -> Vec<crate::signature::LocalPlan> {
    let substitutions = without_shadowed_binders(substitutions, &method.type_params);
    locals
        .iter()
        .cloned()
        .map(|mut local| {
            let java_ty =
                crate::resolve::substitute_method_type_variables(local.java_ty(), &substitutions);
            local.set_java_ty(java_ty);
            ty(&mut local.shape_mut().java_ty, &substitutions);
            local
        })
        .collect()
}

pub(crate) fn without_shadowed_binders<'a>(
    substitutions: &'a Substitutions,
    binders: &[String],
) -> Cow<'a, Substitutions> {
    if binders.is_empty() || !substitutions.keys().any(|name| binders.contains(name)) {
        return Cow::Borrowed(substitutions);
    }
    Cow::Owned(
        substitutions
            .iter()
            .filter(|(name, _)| !binders.contains(name))
            .map(|(name, ty)| (name.clone(), ty.clone()))
            .collect(),
    )
}

// A private key keeps source syntax rebinding separate from type-variable
// substitution. Only the raw-original caller can install it; value names and
// literal inferred types are never visited as TYPE positions by this walker.
// Original nominal TYPE rebinding is distinct from generic substitution. A
// selected base retains its actual arguments/ranks, so malformed generic uses
// cannot acquire a nongeneric native representation by losing their arguments.
const ORIGINAL_NAMED_TYPE: &str = "\0original-named-type:";
const ORIGINAL_NAMED_PENDING: &str = "\0PendingOriginalPlatformType";
const SCAN_ORIGINAL_NAMED_PENDING: &str = "\0scan-pending-original-named-type";
pub(crate) fn unproved_original_named_type() -> JavaType { JavaType::Unknown(ORIGINAL_NAMED_PENDING.into()) }
pub(crate) fn original_named_type_member_is_pending(item: &Member) -> bool {
    let mut probe=item.clone();
    member(&mut probe,&HashMap::from([(SCAN_ORIGINAL_NAMED_PENDING.into(),JavaType::Void)]),&crate::types::TypeEnv::new());
    probe!=*item
}
pub(crate) fn original_named_type_block_is_pending(body: &Block) -> bool {
    let mut probe=body.clone();
    block(&mut probe,&HashMap::from([(SCAN_ORIGINAL_NAMED_PENDING.into(),JavaType::Void)]),&crate::types::TypeEnv::new());
    probe!=*body
}

pub(crate) fn bind_original_named_type_member(item: &mut Member, written: &str, selected: &JavaType) {
    bind_original_named_type_member_in_value_scope(item, written, selected, &crate::types::TypeEnv::new());
}
pub(crate) fn bind_original_named_type_member_in_value_scope(item: &mut Member, written: &str, selected: &JavaType, values: &crate::types::TypeEnv) {
    if !matches!(item, Member::Type(_)) { member(item, &HashMap::from([(format!("{ORIGINAL_NAMED_TYPE}{written}"), selected.clone())]), values); }
}
pub(crate) fn bind_original_named_type_residual(item: &mut Member, written: &str, selected: &JavaType, values: &crate::types::TypeEnv) {
    original_string_member_residual_in_value_scope(item, &HashMap::from([(format!("{ORIGINAL_NAMED_TYPE}{written}"), selected.clone())]), values);
}
pub(crate) fn bind_original_named_type(declared: &mut JavaType, written: &str, selected: &JavaType) {
    ty(declared, &HashMap::from([(format!("{ORIGINAL_NAMED_TYPE}{written}"), selected.clone())]));
}
pub(crate) fn bind_original_named_type_block(body: &mut Block, written: &str, selected: &JavaType) {
    bind_original_named_type_block_in_value_scope(body, written, selected, &crate::types::TypeEnv::new());
}
pub(crate) fn bind_original_named_type_block_in_value_scope(body: &mut Block, written: &str, selected: &JavaType, values: &crate::types::TypeEnv) {
    block(body, &HashMap::from([(format!("{ORIGINAL_NAMED_TYPE}{written}"), selected.clone())]), values);
}

const PARSED_STRING_TYPE: &str = "\0original-parsed-String-type";
const QUALIFIED_STRING_TYPE: &str = "\0original-qualified-String-type";
const TAINT_STRING_TYPES: &str = "\0unproved-original-String-types";

pub(crate) fn bind_original_string_member(member: &mut Member, selected: &JavaType) {
    let substitutions = HashMap::from([(PARSED_STRING_TYPE.into(), selected.clone())]);
    member_types_for_original_string(member, &substitutions);
}

pub(crate) fn bind_original_string_type(declared: &mut JavaType, selected: &JavaType) {
    ty(declared, &HashMap::from([(PARSED_STRING_TYPE.into(), selected.clone())]));
}
pub(crate) fn bind_original_string_block(body: &mut Block, selected: &JavaType) {
    block(body, &HashMap::from([(PARSED_STRING_TYPE.into(), selected.clone())]), &crate::types::TypeEnv::new());
}

pub(crate) fn bind_original_qualified_string_member(item: &mut Member, selected: &JavaType) {
    member_types_for_original_string(item, &HashMap::from([(QUALIFIED_STRING_TYPE.into(), selected.clone())]));
}
pub(crate) fn bind_original_qualified_string_type(declared: &mut JavaType, selected: &JavaType) {
    ty(declared, &HashMap::from([(QUALIFIED_STRING_TYPE.into(), selected.clone())]));
}
pub(crate) fn bind_original_qualified_string_block(body: &mut Block, selected: &JavaType) {
    block(body, &HashMap::from([(QUALIFIED_STRING_TYPE.into(), selected.clone())]), &crate::types::TypeEnv::new());
}

pub(crate) fn taint_unproved_original_string_member(item: &mut Member) {
    member(item,&HashMap::from([(TAINT_STRING_TYPES.into(),JavaType::Void)]),&crate::types::TypeEnv::new());
}

pub(crate) fn taint_unproved_original_string_types(program: &mut Program) {
    let substitutions=HashMap::from([(TAINT_STRING_TYPES.into(),JavaType::Void)]);
    for declaration in &mut program.types {
        declaration_contents(declaration,&substitutions,&crate::types::TypeEnv::new());
    }
}

/// Bind only TYPE positions outside a member's own field/result/formal slots.
/// Exact original declaration receipts are consumed separately; neither an
/// unresolved body scope nor its uniform fallback may change those slots.
pub(crate) fn bind_original_string_residual(member: &mut Member, selected: &JavaType) {
    original_string_member_residual(member, &HashMap::from([(PARSED_STRING_TYPE.into(), selected.clone())]));
}
pub(crate) fn bind_original_qualified_string_residual(member: &mut Member, selected: &JavaType) {
    original_string_member_residual(member, &HashMap::from([(QUALIFIED_STRING_TYPE.into(), selected.clone())]));
}
pub(crate) fn taint_unproved_original_string_residual(member: &mut Member) {
    original_string_member_residual(member, &HashMap::from([(TAINT_STRING_TYPES.into(), JavaType::Void)]));
}
/// An enclosing proof never enters an independently owned anonymous body.
/// Constructor bases/qualifiers/arguments remain in the enclosing scope.
pub(crate) fn bind_original_string_residual_scoped(member: &mut Member, selected: &JavaType, qualified: bool) {
    let key = if qualified { QUALIFIED_STRING_TYPE } else { PARSED_STRING_TYPE };
    original_string_member_residual(member, &HashMap::from([
        (key.into(), selected.clone()), (ORIGINAL_SCOPE_BOUNDARY.into(), JavaType::Void),
    ]));
}
pub(crate) fn taint_unproved_original_string_residual_scoped(member: &mut Member) {
    original_string_member_residual(member, &HashMap::from([
        (TAINT_STRING_TYPES.into(), JavaType::Void), (ORIGINAL_SCOPE_BOUNDARY.into(), JavaType::Void),
    ]));
}

/// Visit construction roots in this lexical member only. Each callback owns
/// its body; walking it again with the enclosing member's context is forbidden.
pub(crate) fn visit_original_anonymous_scope_roots(member: &mut Member, visit: &mut impl FnMut(&mut Expr)) {
    fn expression(value: &mut Expr, visit: &mut impl FnMut(&mut Expr)) {
        if matches!(value, Expr::New { body: Some(_), .. }) { visit(value); }
        match value {
            Expr::FieldAccess(v, _) | Expr::Unary { expr: v, .. } | Expr::Cast { expr: v, .. } | Expr::InstanceOf { expr: v, .. } => expression(v, visit),
            Expr::ArrayAccess(a, b) | Expr::Binary { left: a, right: b, .. } => { expression(a, visit); expression(b, visit); },
            Expr::ArrayCreation { dimensions, initializer, .. } => { for v in dimensions { expression(v, visit); } if let Some(values) = initializer { for v in values { expression(v, visit); } } },
            Expr::ArrayInitializer(values) => for v in values { expression(v, visit); },
            Expr::Ternary { condition, then_expr, else_expr } => { expression(condition, visit); expression(then_expr, visit); expression(else_expr, visit); },
            Expr::Switch { selector, cases } => { expression(selector, visit); for case in cases { for label in &mut case.labels { if let SwitchLabel::Expr(v) = label { expression(v, visit); } } expression(&mut case.value, visit); } },
            Expr::Call { receiver, args, .. } => { if let Some(v) = receiver { expression(v, visit); } for v in args { expression(v, visit); } },
            Expr::New { qualifier, args, .. } => { if let Some(v) = qualifier { expression(v, visit); } for v in args { expression(v, visit); } },
            Expr::Lambda { body, .. } => match body { LambdaBody::Expr(v) => expression(v, visit), LambdaBody::Block(b) => block_roots(b, visit) },
            Expr::MethodReference { receiver, .. } => if let Some(v) = receiver { expression(v, visit); },
            Expr::Literal(_) | Expr::Var(_) | Expr::This | Expr::Super | Expr::ClassLiteral(_) | Expr::Unsupported { .. } | Expr::Raw(_) => {},
        }
    }
    fn statement(value: &mut Stmt, visit: &mut impl FnMut(&mut Expr)) {
        match value {
            Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => if let Some(v) = initializer { expression(v, visit); },
            Stmt::Assign { target, value } => { expression(target, visit); expression(value, visit); },
            Stmt::Expr(v) | Stmt::Throw(v) => expression(v, visit),
            Stmt::If { condition, then_block, else_block } => { expression(condition, visit); block_roots(then_block, visit); if let Some(b) = else_block { block_roots(b, visit); } },
            Stmt::While { condition, body, .. } | Stmt::DoWhile { condition, body, .. } => { expression(condition, visit); block_roots(body, visit); },
            Stmt::For { init, condition, update, body, .. } => { for v in init { statement(v, visit); } if let Some(v) = condition { expression(v, visit); } for v in update { expression(v, visit); } block_roots(body, visit); },
            Stmt::EnhancedFor { iterable, body, .. } => { expression(iterable, visit); block_roots(body, visit); },
            Stmt::Switch { selector, cases } => { expression(selector, visit); for case in cases { for label in &mut case.labels { if let SwitchLabel::Expr(v) = label { expression(v, visit); } } for v in &mut case.statements { statement(v, visit); } } },
            Stmt::Try { resources, body, catches, finally_block } => { for v in resources { statement(v, visit); } block_roots(body, visit); for c in catches { block_roots(&mut c.body, visit); } if let Some(b) = finally_block { block_roots(b, visit); } },
            Stmt::ConstructorInvocation { args, .. } => for v in args { expression(v, visit); },
            Stmt::Block(b) | Stmt::LabeledBlock { body: b, .. } => block_roots(b, visit),
            Stmt::LocalType(_) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {},
        }
    }
    fn block_roots(body: &mut Block, visit: &mut impl FnMut(&mut Expr)) { for v in &mut body.statements { statement(v, visit); } }
    match member {
        Member::Field(f) => if let Some(v) = &mut f.initializer { expression(v, visit); },
        Member::Method(m) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: m, .. }) => if let Some(b) = &mut m.body { block_roots(b, visit); },
        Member::Constructor(c) => if let Some(b) = &mut c.body { block_roots(b, visit); },
        Member::Type(_) | Member::Unsupported { .. } => {},
    }
}
fn original_string_member_residual(item: &mut Member, substitutions: &Substitutions) {
    original_string_member_residual_in_value_scope(item, substitutions, &crate::types::TypeEnv::new());
}
fn original_string_member_residual_in_value_scope(item: &mut Member, substitutions: &Substitutions, outer: &crate::types::TypeEnv) {
    if matches!(item,Member::InstanceInitializer(init)if crate::original_java_authority::initializer_has_exact_raw_type_binding(init)){return;}
    let mut values = outer.clone();
    match item {
        Member::Field(field) => {
            if let Some(value) = &mut field.initializer { expr(value, substitutions, &values); }
        }
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
            if !substitutions.keys().any(|key| key.starts_with(ORIGINAL_NAMED_TYPE)) {
                for bound in method.type_param_bounds.iter_mut().flatten() { ty(bound, substitutions); }
            }
            for bound in &mut method.throws { ty(bound, substitutions); }
            for param in &method.params { insert_value_binding(&mut values, &param.name, &param.source_name, &param.ty); }
            if let Some(body) = &mut method.body { block(body, substitutions, &values); }
        }
        Member::Constructor(ctor) => {
            if !substitutions.keys().any(|key| key.starts_with(ORIGINAL_NAMED_TYPE)) {
                for bound in ctor.type_param_bounds.iter_mut().flatten() { ty(bound, substitutions); }
            }
            for bound in &mut ctor.throws { ty(bound, substitutions); }
            for param in &ctor.params { insert_value_binding(&mut values, &param.name, &param.source_name, &param.ty); }
            if let Some(body) = &mut ctor.body { block(body, substitutions, &values); }
        }
        Member::Type(_) | Member::Unsupported { .. } => {}
    }
}

fn member_types_for_original_string(item: &mut Member, substitutions: &Substitutions) {
    // Each nested declaration has its own independently bound original scope.
    if !matches!(item, Member::Type(_)) {
        member(item, substitutions, &crate::types::TypeEnv::new());
    }
}

fn ty(ty: &mut JavaType, substitutions: &Substitutions) {
    if let Some(replacement)=substitutions.get(SCAN_ORIGINAL_NAMED_PENDING) {
        fn scan(value:&mut JavaType,replacement:&JavaType) {
            match value {
                JavaType::Unknown(name) if name==ORIGINAL_NAMED_PENDING=>*value=replacement.clone(),
                JavaType::Named{args,..}|JavaType::Intersection(args)=>for child in args{scan(child,replacement);},
                JavaType::Array(child)|JavaType::Nullable(child)=>scan(child,replacement),
                JavaType::Wildcard(Some(WildcardBound::Extends(child)|WildcardBound::Super(child)))=>scan(child,replacement),
                _=>{}
            }
        }
        scan(ty,replacement);return;
    }
    if let Some((key, selected)) = substitutions.iter().find(|(key, _)| key.starts_with(ORIGINAL_NAMED_TYPE)) {
        fn named(value: &mut JavaType, written: &str, selected: &JavaType) {
            match value {
                JavaType::Named { name, args } => {
                    if name == written {
                        if let JavaType::Named { name: chosen, args: chosen_args } = selected {
                            if chosen_args.is_empty() { *name = chosen.clone(); }
                            else { *value = selected.clone(); return; }
                        } else { *value = selected.clone(); return; }
                    }
                    for arg in args { named(arg, written, selected); }
                }
                JavaType::Array(child) | JavaType::Nullable(child) => named(child, written, selected),
                JavaType::Intersection(items) => for child in items { named(child, written, selected); },
                JavaType::Wildcard(Some(WildcardBound::Extends(child) | WildcardBound::Super(child))) => named(child, written, selected),
                _ => {}
            }
        }
        named(ty, &key[ORIGINAL_NAMED_TYPE.len()..], selected);
        return;
    }
    if substitutions.contains_key(TAINT_STRING_TYPES) {
        fn taint(ty: &mut JavaType) {
            match ty {
                JavaType::String => *ty = JavaType::Unknown("__PendingOriginalStringType".into()),
                JavaType::Named{name,args} if name == "java.lang.String" && args.is_empty() => *ty = JavaType::Unknown("__PendingOriginalStringType".into()),
                JavaType::Named{args,..} | JavaType::Intersection(args) => for child in args {taint(child);},
                JavaType::Array(child) | JavaType::Nullable(child) => taint(child),
                JavaType::Wildcard(Some(WildcardBound::Extends(child) | WildcardBound::Super(child))) => taint(child),
                _ => {}
            }
        }
        taint(ty); return;
    }
    if let Some(selected) = substitutions.get(QUALIFIED_STRING_TYPE) {
        fn qualified(ty: &mut JavaType, selected: &JavaType) {
            match ty {
                JavaType::Named {name,args} => {
                    if name == "java.lang.String" {
                        if let JavaType::Named{name:selected_name,args:selected_args}=selected {
                            if selected_args.is_empty(){*name=selected_name.clone();}else{*ty=selected.clone();return;}
                        }else{*ty=selected.clone();return;}
                    }
                    for child in args {qualified(child,selected);}
                }
                JavaType::Intersection(args) => for child in args {qualified(child,selected);},
                JavaType::Array(child) | JavaType::Nullable(child) => qualified(child,selected),
                JavaType::Wildcard(Some(WildcardBound::Extends(child) | WildcardBound::Super(child))) => qualified(child,selected),
                _ => {}
            }
        }
        qualified(ty,selected);
        return;
    }
    if let Some(selected) = substitutions.get(PARSED_STRING_TYPE) {
        fn parsed(ty: &mut JavaType, selected: &JavaType) {
            match ty {
                JavaType::String => *ty = selected.clone(),
                JavaType::Named { args, .. } | JavaType::Intersection(args) => {
                    for child in args { parsed(child, selected); }
                }
                JavaType::Array(child) | JavaType::Nullable(child) => parsed(child, selected),
                JavaType::Wildcard(Some(WildcardBound::Extends(child) | WildcardBound::Super(child))) => parsed(child, selected),
                _ => {}
            }
        }
        parsed(ty, selected);
        return;
    }
    *ty = crate::resolve::substitute_method_type_variables(ty, substitutions);
}

pub(crate) fn insert_value_binding(
    values: &mut crate::types::TypeEnv,
    name: &str,
    source_name: &str,
    ty: &JavaType,
) {
    values.insert_local(name, ty.clone());
    values.insert_local(source_name, ty.clone());
}

pub(crate) fn value_scope_for_members(
    members: &[Member],
    outer: &crate::types::TypeEnv,
) -> crate::types::TypeEnv {
    let mut values = outer.clone();
    for item in members {
        if let Member::Field(field) = item {
            values.insert_field(field.name.clone(), field.ty.clone());
        }
    }
    values
}

fn method_types(
    method: &mut MethodDecl,
    substitutions: &Substitutions,
    values: &crate::types::TypeEnv,
) {
    let substitutions = without_shadowed_binders(substitutions, &method.type_params);
    ty(&mut method.return_type, &substitutions);
    for param in &mut method.params {
        ty(&mut param.ty, &substitutions);
    }
    if !substitutions.keys().any(|key| key.starts_with(ORIGINAL_NAMED_TYPE)) {
        for bound in method.type_param_bounds.iter_mut().flatten() { ty(bound, &substitutions); }
    }
    for bound in &mut method.throws { ty(bound, &substitutions); }
    let mut callable_values = values.clone();
    for param in &method.params {
        insert_value_binding(
            &mut callable_values,
            &param.name,
            &param.source_name,
            &param.ty,
        );
    }
    let values = &callable_values;
    if let Some(body) = &mut method.body {
        block(body, &substitutions, values);
    }
}

fn member(member: &mut Member, substitutions: &Substitutions, values: &crate::types::TypeEnv) {
    if matches!(member,Member::InstanceInitializer(init)if crate::original_java_authority::initializer_has_exact_raw_type_binding(init))
        &&substitutions.keys().any(|key|key.starts_with(ORIGINAL_NAMED_TYPE)||matches!(key.as_str(),PARSED_STRING_TYPE|QUALIFIED_STRING_TYPE|TAINT_STRING_TYPES|SCAN_ORIGINAL_NAMED_PENDING)) {return;}
    match member {
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => method_types(method, substitutions, values),
        Member::Field(field) => {
            ty(&mut field.ty, substitutions);
            if let Some(value) = &mut field.initializer {
                expr(value, substitutions, values);
            }
        }
        Member::Constructor(constructor) => constructor_types(constructor, substitutions, values),
        Member::Type(declaration) => declaration_types(declaration, substitutions, values),
        Member::Unsupported { .. } => {}
    }
}

fn constructor_types(
    constructor: &mut ConstructorDecl,
    substitutions: &Substitutions,
    values: &crate::types::TypeEnv,
) {
    let substitutions = without_shadowed_binders(substitutions, &constructor.type_params);
    for param in &mut constructor.params {
        ty(&mut param.ty, &substitutions);
    }
    if !substitutions.keys().any(|key| key.starts_with(ORIGINAL_NAMED_TYPE)) {
        for bound in constructor.type_param_bounds.iter_mut().flatten() { ty(bound, &substitutions); }
    }
    for bound in &mut constructor.throws { ty(bound, &substitutions); }
    let mut callable_values = values.clone();
    for param in &constructor.params {
        insert_value_binding(
            &mut callable_values,
            &param.name,
            &param.source_name,
            &param.ty,
        );
    }
    let values = &callable_values;
    if let Some(body) = &mut constructor.body {
        block(body, &substitutions, values);
    }
}

fn declaration_types(
    declaration: &mut TypeDecl,
    substitutions: &Substitutions,
    values: &crate::types::TypeEnv,
) {
    if substitutions.contains_key(PARSED_STRING_TYPE) || substitutions.contains_key(QUALIFIED_STRING_TYPE) || substitutions.keys().any(|key| key.starts_with(ORIGINAL_NAMED_TYPE)) { return; }
    let mut binders = declaration.type_params.clone();
    binders.push(
        declaration
            .name
            .rsplit('.')
            .next()
            .unwrap_or(&declaration.name)
            .to_string(),
    );
    let substitutions = without_shadowed_binders(substitutions, &binders);
    declaration_contents(declaration, &substitutions, values);
}

fn declaration_contents(
    declaration: &mut TypeDecl,
    substitutions: &Substitutions,
    values: &crate::types::TypeEnv,
) {
    let declaration_values = value_scope_for_members(&declaration.members, values);
    let values = &declaration_values;
    for bound in declaration.type_param_bounds.iter_mut().flatten() {
        ty(bound, &substitutions);
    }
    for name in declaration
        .extends
        .iter_mut()
        .chain(declaration.implements.iter_mut())
    {
        let mut specialized = crate::parser::parse_hierarchy_type(name);
        // At this point a bare header String was positively selected as this
        // binder by original TYPE preparation. Explicit java.lang.String now
        // remains Named and cannot be captured by the compiler alpha rename.
        if let Some(selected) = substitutions.get("String") {
            bind_original_string_type(&mut specialized,selected);
        }
        ty(&mut specialized,&substitutions);
        *name = java_type_text(&specialized);
    }
    for item in &mut declaration.members {
        member(item, &substitutions, values);
    }
    for init in &mut declaration.static_init_blocks {
        block(&mut init.block, &substitutions, values);
    }
}

fn shadow_original_local_type(scope:&mut Cow<'_,Substitutions>,declaration:&TypeDecl) {
    let name=declaration.name.rsplit('.').next().unwrap_or(&declaration.name);
    if scope.contains_key(name){scope.to_mut().remove(name);}
    let affected=scope.keys().filter(|key|key.strip_prefix(ORIGINAL_NAMED_TYPE)
        .is_some_and(|written|written.split('.').next()==Some(name))).cloned().collect::<Vec<_>>();
    for key in affected {scope.to_mut().insert(key,unproved_original_named_type());}
}

fn block(body: &mut Block, substitutions: &Substitutions, values: &crate::types::TypeEnv) {
    let mut scope = Cow::Borrowed(substitutions);
    let mut block_values = values.clone();
    for statement in &mut body.statements {
        if let Stmt::LocalType(declaration) = statement {
            shadow_original_local_type(&mut scope,declaration);
        }
        if let Stmt::VarDecl {
            name,
            source_name,
            ty,
            ..
        } = statement
        {
            insert_value_binding(&mut block_values, name, source_name, ty);
        }
        stmt(statement, &scope, &block_values);
    }
}

fn stmt(statement: &mut Stmt, substitutions: &Substitutions, values: &crate::types::TypeEnv) {
    match statement {
        Stmt::VarDecl {
            ty: declared,
            initializer,
            ..
        } => {
            ty(declared, substitutions);
            if let Some(value) = initializer {
                expr(value, substitutions, values);
            }
        }
        Stmt::Assign { target, value } => {
            expr(target, substitutions, values);
            expr(value, substitutions, values);
        }
        Stmt::Expr(value) | Stmt::Return(Some(value)) | Stmt::Throw(value) => {
            expr(value, substitutions, values)
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            expr(condition, substitutions, values);
            block(then_block, substitutions, values);
            if let Some(body) = else_block {
                block(body, substitutions, values);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            expr(condition, substitutions, values);
            block(body, substitutions, values);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            let mut loop_values = values.clone();
            for statement in init {
                if let Stmt::VarDecl {
                    name,
                    source_name,
                    ty,
                    ..
                } = statement
                {
                    insert_value_binding(&mut loop_values, name, source_name, ty);
                }
                stmt(statement, substitutions, &loop_values);
            }
            if let Some(value) = condition {
                expr(value, substitutions, &loop_values);
            }
            for value in update {
                expr(value, substitutions, &loop_values);
            }
            block(body, substitutions, &loop_values);
        }
        Stmt::EnhancedFor {
            var_type,
            var_name,
            source_var_name,
            iterable,
            body,
            ..
        } => {
            ty(var_type, substitutions);
            expr(iterable, substitutions, values);
            let mut loop_values = values.clone();
            insert_value_binding(&mut loop_values, var_name, source_var_name, var_type);
            block(body, substitutions, &loop_values);
        }
        Stmt::Switch { selector, cases } => {
            expr(selector, substitutions, values);
            let mut case_values = values.clone();
            let mut case_scope=Cow::Borrowed(substitutions);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(value) = label {
                        expr(value, &case_scope, values);
                    }
                }
                for statement in &mut case.statements {
                    if case_scope.keys().any(|key|key.starts_with(ORIGINAL_NAMED_TYPE)) {
                        if let Stmt::LocalType(declaration)=statement {shadow_original_local_type(&mut case_scope,declaration);}
                    }
                    if let Stmt::VarDecl {
                        name,
                        source_name,
                        ty,
                        ..
                    } = statement
                    {
                        insert_value_binding(&mut case_values, name, source_name, ty);
                    }
                    stmt(statement, &case_scope, &case_values);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            let mut resource_values = values.clone();
            for statement in resources {
                if let Stmt::VarDecl {
                    name,
                    source_name,
                    ty,
                    ..
                } = statement
                {
                    insert_value_binding(&mut resource_values, name, source_name, ty);
                }
                stmt(statement, substitutions, &resource_values);
            }
            block(body, substitutions, &resource_values);
            for catch in catches {
                for caught in &mut catch.types {
                    ty(caught, substitutions);
                }
                let mut catch_values = values.clone();
                let caught = catch
                    .types
                    .first()
                    .cloned()
                    .unwrap_or_else(|| JavaType::Unknown(catch.name.clone()));
                insert_value_binding(&mut catch_values, &catch.name, &catch.source_name, &caught);
                block(&mut catch.body, substitutions, &catch_values);
            }
            if let Some(body) = finally_block {
                block(body, substitutions, values);
            }
        }
        Stmt::LocalType(declaration) => declaration_types(declaration, substitutions, values),
        Stmt::ConstructorInvocation { args, resolved, .. } => {
            for value in args {
                expr(value, substitutions, values);
            }
            if let Some(call) = resolved {
                constructor(call, substitutions, values);
            }
        }
        Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => block(body, substitutions, values),
        Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}

fn invocation(receipt:&mut SelectedInvocation, substitutions:&Substitutions, values:&crate::types::TypeEnv){
    let filtered: Substitutions = substitutions.iter().filter(|(name,_)| !receipt.capture.as_ref().is_some_and(|capture| capture.rows.iter().any(|row| row.id==**name))).map(|(n,t)|(n.clone(),t.clone())).collect();
    let substitutions = &filtered;
    if let Some(capture) = &mut receipt.capture {
        for row in &mut capture.rows {
            ty(&mut row.original,substitutions); ty(&mut row.upper,substitutions);
            if let Some(lower) = &mut row.lower { ty(lower,substitutions); }
        }
        for actual in &mut capture.semantic_actuals { ty(actual,substitutions); }
        for (_,value) in &mut capture.semantic_substitutions { ty(value,substitutions); }
    }

    // The declaration/binder identities remain the original frame; only the
    // controlled owner/runtime view is substituted alongside legacy fields.
    for (_,value) in receipt.owner_substitutions.iter_mut().chain(&mut receipt.substitutions).chain(&mut receipt.caller_type_param_bounds){ty(value,substitutions);}
    for (name,value) in substitutions {
        if receipt.declaration.owner_type_params.contains(name)&&!receipt.owner_substitutions.iter().any(|(key,_)|key==name){receipt.owner_substitutions.push((name.clone(),value.clone()));}
    }
    let mut caller_bounds:Vec<(String,JavaType)>=Vec::new();
    for (name,bound) in std::mem::take(&mut receipt.caller_type_param_bounds) {
        let selected=match substitutions.get(&name) {
            None=>Some(name),
            Some(JavaType::Named{name:new,args}) if args.is_empty() && new==&name=>Some(name),
            // Only a declaration-owned rename context can attest a new binder.
            Some(JavaType::Named{name:new,args}) if args.is_empty() && values.is_type_parameter_name(new)=>Some(new.clone()),
            // Concrete specialization retires the old caller binder. Keep the
            // already-certified layout erasure below; it is not re-inferred.
            Some(_)=>None,
        };
        if let Some(name)=selected {
            if let Some((_,prior))=caller_bounds.iter().find(|(n,_)|n==&name) {
                if prior!=&bound {receipt.validation_error=Some("conflicting caller binder rename bounds".into());}
            }else{caller_bounds.push((name,bound));}
        }
    }
    receipt.caller_type_param_bounds=caller_bounds;
    for param in &mut receipt.instantiated_params{ty(&mut param.ty,substitutions);}
    for target in &mut receipt.argument_targets{ty(target,substitutions);}
    for evidence in &mut receipt.argument_coercions{ty(&mut evidence.actual,substitutions);ty(&mut evidence.target,substitutions);}
    if let InvocationLayout::ExpandedVarargs{component_type,erased_component_type,..}=&mut receipt.layout {
        ty(component_type,substitutions);ty(erased_component_type,substitutions);
    }
}

fn constructor(call: &mut ResolvedConstructor, substitutions: &Substitutions, values: &crate::types::TypeEnv) {
    if let Some(receipt)=&mut call.invocation{invocation(receipt,substitutions,values);}
    ty(&mut call.constructed_type, substitutions);
    for param in &mut call.params {
        ty(&mut param.ty, substitutions);
    }
    for coercion in &mut call.arg_coercions {
        ty(&mut coercion.actual, substitutions);
        ty(&mut coercion.target, substitutions);
    }
}

fn expr(value: &mut Expr, substitutions: &Substitutions, values: &crate::types::TypeEnv) {
    match value {
        Expr::FieldAccess(receiver, _) | Expr::Unary { expr: receiver, .. } => {
            expr(receiver, substitutions, values)
        }
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            expr(left, substitutions, values);
            expr(right, substitutions, values);
        }
        Expr::ArrayCreation {
            element_type,
            dimensions,
            initializer,
        } => {
            ty(element_type, substitutions);
            for value in dimensions {
                expr(value, substitutions, values);
            }
            if let Some(elements) = initializer {
                for value in elements {
                    expr(value, substitutions, values);
                }
            }
        }
        Expr::ArrayInitializer(elements) => {
            for value in elements {
                expr(value, substitutions, values);
            }
        }
        Expr::Ternary {
            condition,
            then_expr,
            else_expr,
        } => {
            expr(condition, substitutions, values);
            expr(then_expr, substitutions, values);
            expr(else_expr, substitutions, values);
        }
        Expr::Switch { selector, cases } => {
            expr(selector, substitutions, values);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(value) = label {
                        expr(value, substitutions, values);
                    }
                }
                expr(&mut case.value, substitutions, values);
            }
        }
        Expr::Call {
            receiver,
            type_args,
            args,
            resolved,
            ..
        } => {
            for argument in type_args {
                ty(argument, substitutions);
            }
            if let Some(receiver) = receiver {
                expr(receiver, substitutions, values);
            }
            for value in args {
                expr(value, substitutions, values);
            }
            if let Some(call) = resolved {
                if let Some(receipt)=&mut call.invocation{invocation(receipt,substitutions,values);}
                ty(&mut call.return_type, substitutions);
                for target in &mut call.arg_target_types {
                    ty(target, substitutions);
                }
                for coercion in &mut call.arg_coercions {
                    ty(&mut coercion.actual, substitutions);
                    ty(&mut coercion.target, substitutions);
                }
            }
        }
        Expr::New {
            ty: declared,
            qualifier,
            args,
            body,
            resolved,
            ..
        } => {
            if qualifier.is_some() && substitutions.keys().any(|key|key.starts_with(ORIGINAL_NAMED_TYPE)) {
                // `receiver.new Inner<T>()` selects Inner from the receiver's
                // owner, not the enclosing unit's imports. Keep that base;
                // explicit arguments and value expressions stay outer-scoped.
                if let JavaType::Named{args,..}=declared {for argument in args{ty(argument,substitutions);}}
            } else { ty(declared, substitutions); }
            if let Some(value) = qualifier {
                expr(value, substitutions, values);
            }
            for value in args {
                expr(value, substitutions, values);
            }
            if let Some(body) = body.as_mut().filter(|_| !substitutions.contains_key(ORIGINAL_SCOPE_BOUNDARY)) {
                let anonymous_values = value_scope_for_members(body, values);
                for item in body {
                    member(item, substitutions, &anonymous_values);
                }
            }
            if let Some(call) = resolved {
                constructor(call, substitutions, values);
            }
        }
        Expr::Cast {
            ty: declared,
            expr: value,
        }
        | Expr::InstanceOf {
            ty: declared,
            expr: value,
            ..
        } => {
            ty(declared, substitutions);
            expr(value, substitutions, values);
        }
        Expr::Lambda { params, body } => {
            for param in params.iter_mut() {
                if let Some(declared) = &mut param.ty {
                    ty(declared, substitutions);
                }
            }
            let mut lambda_values = values.clone();
            for param in params.iter() {
                let ty = param
                    .ty
                    .clone()
                    .unwrap_or_else(|| JavaType::Unknown(param.name.clone()));
                insert_value_binding(&mut lambda_values, &param.name, &param.source_name, &ty);
            }
            let values = &lambda_values;
            match body {
                LambdaBody::Expr(value) => expr(value, substitutions, values),
                LambdaBody::Block(body) => block(body, substitutions, values),
            }
        }
        Expr::MethodReference {
            target, receiver, method,
        } => {
            if let Some(receiver) = receiver {
                expr(receiver, substitutions, values);
            }
            // An array constructor-reference target is unambiguously TYPE
            // syntax. Carry the same scoped binder substitution as ArrayCreation;
            // a same-spelled source class must not capture an alpha-renamed T.
            if method == "new" && target.trim_end().ends_with("[]") {
                let mut array = crate::parser::parse_hierarchy_type(target);
                ty(&mut array, substitutions);
                *target = java_type_text(&array);
                return;
            }
            let original_named=substitutions.keys().any(|key|key.starts_with(ORIGINAL_NAMED_TYPE));
            let value_prefix=original_named&&target.split_once('.').is_some_and(|(head,_)|values.method_reference_value_binding(head,true).is_some());
            if (method=="new" && original_named) || (!value_prefix&&values.method_reference_value_binding(target, true).is_none()) {
                if target==ORIGINAL_NAMED_PENDING {
                    if let Some(replacement)=substitutions.get(SCAN_ORIGINAL_NAMED_PENDING) {*target=java_type_text(replacement);return;}
                }
                if let Some(declared) = substitutions.get(target) {
                    *target = java_type_text(declared);
                } else if let Some(declared) = substitutions.get(&format!("{ORIGINAL_NAMED_TYPE}{target}")) {
                    *target = java_type_text(declared);
                }
            }
        }
        Expr::ClassLiteral(declared) => ty(declared, substitutions),
        Expr::Literal(_)
        | Expr::Var(_)
        | Expr::This
        | Expr::Super
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

pub(crate) fn java_type_text(ty: &JavaType) -> String {
    match ty {
        JavaType::Nullable(inner) => format!("Nullable<{}>", java_type_text(inner)),
        JavaType::Void => "void".to_string(),
        JavaType::String => "java.lang.String".to_string(),
        JavaType::Primitive(primitive) => match primitive {
            PrimitiveType::Boolean => "boolean",
            PrimitiveType::Byte => "byte",
            PrimitiveType::Short => "short",
            PrimitiveType::Char => "char",
            PrimitiveType::Int => "int",
            PrimitiveType::Long => "long",
            PrimitiveType::Float => "float",
            PrimitiveType::Double => "double",
        }
        .to_string(),
        JavaType::Named { name, args } if !args.is_empty() => format!(
            "{name}<{}>",
            args.iter()
                .map(java_type_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => name.clone(),
        JavaType::Array(inner) => format!("{}[]", java_type_text(inner)),
        JavaType::Intersection(bounds) => bounds
            .iter()
            .map(java_type_text)
            .collect::<Vec<_>>()
            .join(" & "),
        JavaType::Wildcard(None) => "?".to_string(),
        JavaType::Wildcard(Some(WildcardBound::Extends(inner))) => {
            format!("? extends {}", java_type_text(inner))
        }
        JavaType::Wildcard(Some(WildcardBound::Super(inner))) => {
            format!("? super {}", java_type_text(inner))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_parameter_renaming_respects_callable_binders_and_qualified_types() {
        let mut parsed = crate::parser::parse_java_source(
            "class Owner<Integer> { Integer value; java.lang.Integer literal; <Integer> Integer own(Integer value) { return value; } Integer outer(Integer value) { return value; } }",
        );
        let owner = &mut parsed.program.types[0];
        rename_class_parameter(owner, 0, "Payload".into());
        assert_eq!(owner.type_params, ["Payload"]);
        let Member::Field(value) = &owner.members[0] else {
            panic!()
        };
        assert!(matches!(&value.ty, JavaType::Named { name, .. } if name == "Payload"));
        let Member::Field(literal) = &owner.members[1] else {
            panic!()
        };
        assert!(matches!(&literal.ty, JavaType::Named { name, .. } if name == "java.lang.Integer"));
        let Member::Method(own) = &owner.members[2] else {
            panic!()
        };
        assert_eq!(own.type_params, ["Integer"]);
        assert!(matches!(&own.return_type, JavaType::Named { name, .. } if name == "Integer"));
        let Member::Method(outer) = &owner.members[3] else {
            panic!()
        };
        assert!(matches!(&outer.return_type, JavaType::Named { name, .. } if name == "Payload"));
        assert!(matches!(&outer.params[0].ty, JavaType::Named { name, .. } if name == "Payload"));
    }

    #[test]
    fn binder_filter_borrows_unmodified_maps_and_removes_only_shadowed_entries() {
        let substitutions = HashMap::from([
            ("T".to_string(), JavaType::String),
            ("U".to_string(), JavaType::Primitive(PrimitiveType::Int)),
        ]);
        assert!(matches!(
            without_shadowed_binders(&substitutions, &[]),
            Cow::Borrowed(_)
        ));
        assert!(matches!(
            without_shadowed_binders(&substitutions, &["Other".to_string()]),
            Cow::Borrowed(_)
        ));
        let filtered = without_shadowed_binders(&substitutions, &["T".to_string()]);
        assert!(matches!(filtered, Cow::Owned(_)));
        assert!(!filtered.contains_key("T"));
        assert_eq!(filtered.get("U"), substitutions.get("U"));
        assert_eq!(substitutions.len(), 2);
    }

    #[test]
    fn body_types_specialize_without_renaming_variables_or_shadowed_binders() {
        let parsed = crate::parser::parse_java_source(
            "class Owner<T> { T copy(T value) { T local = value; class Nested<T> { T item; } return local; } <T> T identity(T value) { T local = value; return local; } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let Member::Method(method) = &resolved.program.types[0].members[0] else {
            panic!()
        };
        let substitutions = HashMap::from([("T".to_string(), JavaType::String)]);
        let specialized = specialized_method(method, &substitutions);
        assert_eq!(specialized.return_type, JavaType::String);
        assert_eq!(specialized.params[0].binding, method.params[0].binding);
        let Stmt::VarDecl {
            ty: local,
            initializer,
            binding,
            ..
        } = &specialized.body.as_ref().unwrap().statements[0]
        else {
            panic!()
        };
        assert_eq!(*local, JavaType::String);
        assert!(matches!(initializer, Some(Expr::Var(name)) if name == "value"));
        let Stmt::VarDecl {
            binding: original_binding,
            ..
        } = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!()
        };
        assert_eq!(binding, original_binding);
        assert!(binding.is_some());
        let Stmt::LocalType(nested) = &specialized.body.as_ref().unwrap().statements[1] else {
            panic!()
        };
        let Member::Field(field) = &nested.members[0] else {
            panic!()
        };
        assert!(matches!(&field.ty, JavaType::Named { name, .. } if name == "T"));
        let Member::Method(shadowed) = &resolved.program.types[0].members[1] else {
            panic!()
        };
        assert_eq!(specialized_method(shadowed, &substitutions), *shadowed);
    }
}

#[cfg(test)]
mod original_anonymous_residual_boundary_contracts {
    use super::*;
    #[test]
    fn enclosing_residual_rewrites_arguments_but_never_anonymous_members() {
        let source = "class Boundary { Object make(){ return new Parent((String)null) { String field; String method(String input){ return input; } }; } }";
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let mut item = parsed.program.types[0].members.iter().find(|m| matches!(m, Member::Method(_))).unwrap().clone();
        let original = item.clone();
        let selected = JavaType::Named { name: "java.lang.String".into(), args: vec![] };
        bind_original_string_residual_scoped(&mut item, &selected, false);
        let construction = |item: &Member| {
            let Member::Method(method) = item else { panic!("source method") };
            let Stmt::Return(Some(creation)) = &method.body.as_ref().unwrap().statements[0] else { panic!("construction return") };
            creation.clone()
        };
        let (Expr::New { args, body, .. }, Expr::New { args: original_args, body: original_body, .. }) = (construction(&item), construction(&original)) else { panic!("anonymous source construction") };
        assert_ne!(args, original_args, "constructor arguments stay in enclosing lexical scope");
        assert!(matches!(&args[0], Expr::Cast { ty, .. } if ty == &selected));
        assert_eq!(body, original_body, "no enclosing receipt enters anonymous declaration/body slots");
        let before = construction(&item);
        taint_unproved_original_string_residual_scoped(&mut item);
        let (Expr::New { body: after, .. }, Expr::New { body: before, .. }) = (construction(&item), before) else { unreachable!() };
        assert_eq!(after, before, "enclosing taint cannot destroy independently completed anonymous slots");
    }
}

// Append as a separate probe-local test module in java_type_substitution.rs.
#[cfg(test)]
mod invocation_binder_transport_regression {
    use super::*;

    fn owner() -> TypeDecl {
        let source="class Carrier<T> { static <U> U[] pack(U... xs){return xs;} T[] owner(T value){return pack(value);} <V> V[] member(V value){return pack(value);} <W> Carrier(W value){pack(value);} }";
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let resolved=crate::resolve::resolve_program_with_source_program_and_facts(
            &parsed.program,parsed.diagnostics.clone(),&parsed.program,
            &crate::stdlib::rust_stdlib_signature_facts());
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let mut types=resolved.program.types.into_iter().filter(|t|t.name=="Carrier");
        let owner=types.next().unwrap();assert!(types.next().is_none());owner
    }
    fn method(owner:&TypeDecl,name:&str)->MethodDecl {
        let mut methods=owner.members.iter().filter_map(|m|match m{Member::Method(m)if m.name==name=>Some(m),_=>None});
        let method=methods.next().unwrap();assert!(methods.next().is_none());method.clone()
    }
    fn call(body:&Block)->ResolvedCall {
        let mut calls=Vec::new();
        crate::semantic_analysis::walk_block_exprs(body,&mut |e|if let Expr::Call{resolved:Some(c),..}=e {
            if c.invocation.as_ref().is_some_and(|r|r.declaration.java_name=="pack"){calls.push(c.clone());}
        });
        assert_eq!(calls.len(),1);calls.pop().unwrap()
    }
    fn renamed(call:&ResolvedCall,old:&str,new:&str) {
        assert!(call.invocation_is_consistent());
        let receipt=call.invocation.as_ref().unwrap();
        assert!(!receipt.caller_type_param_bounds.iter().any(|(n,_)|n==old));
        let bounds=receipt.caller_type_param_bounds.iter().filter(|(n,_)|n==new).collect::<Vec<_>>();
        assert_eq!(bounds.len(),1);
        assert!(matches!(&bounds[0].1,JavaType::Named{name,args}if args.is_empty()&&(name=="Object"||name=="java.lang.Object")));
    }
    #[test]
    fn concrete_specialization_does_not_publish_nominal_type_as_caller_binder() {
        let owner=owner();let method=method(&owner,"owner");
        let original=call(method.body.as_ref().unwrap());
        for concrete in ["java.lang.String","Payload"] {
            let specialized=specialized_method(&method,&HashMap::from([("T".into(),JavaType::Named{name:concrete.into(),args:vec![]})]));
            let selected=call(specialized.body.as_ref().unwrap());
            assert!(selected.invocation_is_consistent());
            let receipt=selected.invocation.as_ref().unwrap();
            assert!(!receipt.caller_type_param_bounds.iter().any(|(n,_)|n==concrete),"concrete {concrete} is not a binder");
            assert!(!receipt.caller_type_param_bounds.iter().any(|(n,_)|n=="T"));
            assert_eq!(receipt.declaration,original.invocation.as_ref().unwrap().declaration,"original callee declaration is unchanged");
            let InvocationLayout::ExpandedVarargs{erased_component_type,..}=&receipt.layout else{panic!("real expanded pack")};
            let InvocationLayout::ExpandedVarargs{erased_component_type:original_erased,..}=&original.invocation.as_ref().unwrap().layout else{panic!("original expanded pack")};
            assert_eq!(erased_component_type,original_erased,"Rust specialization cannot reify original Java caller T");
        }
    }
    #[test]
    fn declaration_owned_alpha_renames_transfer_caller_bounds() {
        let mut class=owner();
        rename_class_parameter(&mut class,0,"RenamedOwner".into());
        renamed(&call(method(&class,"owner").body.as_ref().unwrap()),"T","RenamedOwner");

        let owner=owner();let mut member=method(&owner,"member");
        rename_method_parameter(&mut member,0,"RenamedMember".into());
        renamed(&call(member.body.as_ref().unwrap()),"V","RenamedMember");

        let mut constructor=owner.members.iter().find_map(|m|match m{Member::Constructor(c)=>Some(c.clone()),_=>None}).unwrap();
        rename_constructor_parameter(&mut constructor,0,"RenamedConstructor".into());
        renamed(&call(constructor.body.as_ref().unwrap()),"W","RenamedConstructor");
    }
}
