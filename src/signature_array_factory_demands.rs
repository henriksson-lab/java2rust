//! Storage requirements of an outer-only allocation. These constraints are
//! not callable/type/header permission: semantic selection still fails closed.
use super::*;

fn outer_only(expr: &Expr) -> bool {
    match expr {
        Expr::MethodReference {
            target,
            method,
            receiver: None,
         ..} if method == "new" => {
            matches!(crate::parser::parse_hierarchy_type(target),JavaType::Array(row) if matches!(*row,JavaType::Array(_)))
        }
        Expr::ArrayCreation {
            element_type: JavaType::Array(_),
            dimensions,
            initializer: None,
        } => dimensions.len() == 1,
        Expr::Cast { expr, .. } => outer_only(expr),
        Expr::Lambda {
            body: LambdaBody::Expr(expr),
            ..
        } => outer_only(expr),
        Expr::Lambda {
            body: LambdaBody::Block(body),
            ..
        } => body
            .statements
            .iter()
            .any(|s| matches!(s,Stmt::Return(Some(expr)) if outer_only(expr))),
        _ => false,
    }
}
fn rows(ty: &JavaType) -> bool {
    matches!(crate::types::without_nullable(ty),JavaType::Array(row) if matches!(crate::types::without_nullable(row),JavaType::Array(_)))
}
fn paths(
    ty: &JavaType,
    expr: &Expr,
    facts: &FactSet,
    symbols: &crate::resolve::SourceSymbols,
    pending: &mut Vec<ResolvedCall>,
) -> Vec<Vec<usize>> {
    if !outer_only(expr) {
        return vec![];
    }
    if rows(ty) {
        return vec![vec![0]];
    }
    let JavaType::Named { args, .. } = crate::types::without_nullable(ty) else {
        return vec![];
    };
    if let Some(call) = symbols.source_functional_interface_call(ty) {
        if !rows(&call.return_type) {
            return vec![];
        }
        if let Some(index) = args.iter().position(|arg| arg == &call.return_type) {
            return vec![vec![index, 0]];
        }
        pending.push(call);
        return vec![];
    }
    let effective = EffectiveFacts::new(facts);
    let Some(sam) = effective.native_functional_carrier(ty) else {
        return vec![];
    };
    let Some(result) = sam.return_type(args) else {
        return vec![];
    };
    if !rows(&result) {
        return vec![];
    }
    let Some((argument, projection)) = sam.returns().and_then(|r| r.type_argument_projection())
    else {
        return vec![];
    };
    if !projection.is_empty() {
        return vec![];
    }
    vec![vec![argument, 0]]
}
fn locals(
    body: &Block,
    sets: &mut [LocalConstraintSet],
    facts: &FactSet,
    symbols: &crate::resolve::SourceSymbols,
    pending: &mut Vec<ResolvedCall>,
) {
    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
        if let Stmt::VarDecl {
            ty,
            initializer: Some(value),
            binding: Some(binding),
            ..
        } = stmt
            && let Some(set) = sets.iter_mut().find(|set| &set.binding == binding)
        {
            for path in paths(ty, value, facts, symbols, pending) {
                push_unique_signature_constraints(
                    &mut set.constraints,
                    &[nullable_storage_requirement(ty, path)],
                );
            }
        }
    });
}
pub(super) fn seed(program: &Program, facts: &FactSet, state: &mut SignatureConstraintState) {
    let symbols = crate::resolve::source_symbols_from_program(program);
    let mut pending = Vec::new();
    fn walk(
        ty: &TypeDecl,
        facts: &FactSet,
        state: &mut SignatureConstraintState,
        symbols: &crate::resolve::SourceSymbols,
        pending: &mut Vec<ResolvedCall>,
    ) {
        for member in &ty.members {
            match member {
                Member::Field(field) => {
                    if let (Some(value), Some(set)) = (
                        &field.initializer,
                        state.fields.get_mut(&FieldKey::source_field(ty, field)),
                    ) {
                        for path in paths(&field.ty, value, facts, symbols, pending) {
                            push_unique_signature_constraints(
                                set,
                                &[nullable_storage_requirement(&field.ty, path)],
                            );
                        }
                    }
                }
                Member::Method(method)
                | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl {
                    frame: method,
                    ..
                }) => {
                    if let (Some(body), Some(set)) = (
                        &method.body,
                        state.methods.get_mut(&MethodKey::source_method(ty, method)),
                    ) {
                        locals(body, &mut set.locals, facts, symbols, pending);
                        crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
                            if let Stmt::Return(Some(expr)) = stmt {
                                for path in
                                    paths(&method.return_type, expr, facts, symbols, pending)
                                {
                                    push_unique_signature_constraints(
                                        &mut set.return_constraints,
                                        &[nullable_storage_requirement(&method.return_type, path)],
                                    );
                                }
                            }
                        });
                    }
                }
                Member::Constructor(ctor) => {
                    if let (Some(body), Some(set)) = (
                        &ctor.body,
                        state
                            .constructors
                            .get_mut(&ConstructorKey::source_constructor(ty, ctor)),
                    ) {
                        locals(body, &mut set.locals, facts, symbols, pending);
                    }
                }
                Member::Type(child) => walk(child, facts, state, symbols, pending),
                _ => {}
            }
        }
    }
    for ty in &program.types {
        walk(ty, facts, state, &symbols, &mut pending);
    }
    for call in pending {
        if let Some(key) = method_key_for_resolved_call(state, &call)
            && let Some(set) = state.methods.get_mut(&key)
        {
            push_unique_signature_constraints(
                &mut set.return_constraints,
                &[SignatureConstraint::NullableSequenceElement],
            );
        }
    }
}
