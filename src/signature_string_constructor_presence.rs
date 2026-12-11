//! Nullable formals retained by source constructors or read by a checked
//! original String array range operation before constructor delegation.

use super::*;
use crate::call_plan::{CallExprPlan, CallTargetPlan, NativeJavaStaticMethod};
use crate::original_java_authority::{
    OriginalExecutableContext, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin,
};
use crate::original_string_type_binding::named_executable_context;

pub(super) fn seed(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
    constraints: &mut SignatureConstraintState,
) {
    let Some(scope) =
        prepared.and_then(|prepared| prepared.constructor_body_scope(program).ok().flatten())
    else {
        return;
    };
    for owner in program.types.iter().flat_map(signature_constant_owner_tree) {
        for member in &owner.members {
            let Member::Constructor(ctor) = member else {
                continue;
            };
            let (Some(body), Some(index), Some(context)) = (
                ctor.body.as_ref(),
                ctor.original_type_context.as_ref(),
                named_executable_context(member),
            ) else {
                continue;
            };
            let key = ConstructorKey::source_constructor(owner, ctor);
            let nullable =
                SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull);

            let (super_args, statements) = match body.statements.as_slice() {
                [
                    Stmt::ConstructorInvocation {
                        kind: crate::java_ir::ConstructorInvocationKind::Super,
                        args,
                        ..
                    },
                    statements @ ..,
                ] => (args.as_slice(), statements),
                statements => (&[][..], statements),
            };
            if ctor
                .params
                .iter()
                .any(|param| crate::types::without_nullable(&param.ty) == &JavaType::String)
                && let Some(stores) = statements.iter().map(|statement| {
                    let (target, value) = retained_supplier_presence::assignment(statement)?;
                    if !matches!(value, Expr::Var(..) | Expr::Literal(_)) {
                        return None;
                    }
                    let (field, declared) = retained_supplier_presence::original_instance_field(
                        owner, &scope, &context, target,
                    )?;
                    Some((field, declared, value))
                }).collect::<Option<Vec<_>>>()
            {
                for (field, declared, value) in stores {
                    let OriginalJavaTypeSelection::Declared {
                        binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
                        enclosing: None, arguments,
                    } = declared else { continue; };
                    if binary_name != "java.lang.String" || module != "java.base" || !arguments.is_empty() {
                        continue;
                    }
                    let Some(param) = original_formal(ctor, &context, value) else { continue; };
                    if crate::types::without_nullable(&field.ty)
                        != crate::types::without_nullable(&param.ty)
                        || super_args.iter().any(|arg| {
                            let mut reads = false;
                            crate::semantic_analysis::walk_expr_outside_lambdas(arg, &mut |expr| {
                                reads |= original_formal(ctor, &context, expr)
                                    .is_some_and(|read| read.name == param.name);
                            });
                            reads
                        })
                    {
                        continue;
                    }
                    add_constructor_param_constraint(constraints, &key, &param.name, nullable.clone());
                }
            }

            let Some(Stmt::ConstructorInvocation { args, .. }) = body.statements.first() else {
                continue;
            };
            if !ctor.params.iter().any(|param| is_char_array(&param.ty)) {
                continue;
            }
            let mut types = signature_type_param_env_for_constructor(owner, ctor);
            if let Some(imports) = owner
                .original_declaration
                .as_ref()
                .and_then(|owner| index.written_imports_for(owner))
            {
                for import in imports
                    .iter()
                    .filter(|import| !import.is_static && !import.is_wildcard)
                {
                    if let Some(name) = import.path.rsplit('.').next() {
                        types.insert_static_type_alias(name, &import.path);
                    }
                }
            }
            for param in &ctor.params {
                types.insert_local(&param.name, param.ty.clone());
            }
            for field in owner.members.iter().filter_map(|member| match member {
                Member::Field(field) => Some(field),
                _ => None,
            }) {
                types.insert_field(&field.name, field.ty.clone());
            }
            for arg in args {
                crate::semantic_analysis::walk_expr_outside_lambdas(arg, &mut |node| {
                    let Expr::Call {
                        receiver,
                        name,
                        args,
                        resolved,
                        ..
                    } = node
                    else {
                        return;
                    };
                    let [argument, _, _] = args.as_slice() else {
                        return;
                    };
                    if !matches!(name.as_str(), "valueOf" | "value_of") {
                        return;
                    }
                    let Some(param) = original_formal(ctor, &context, argument) else {
                        return;
                    };
                    if !is_char_array(&param.ty) {
                        return;
                    }
                    if matches!(
                        crate::call_plan::plan_call_expr(
                            receiver.as_deref(),
                            name,
                            args,
                            resolved.as_ref(),
                            facts,
                            &types,
                        ),
                        CallExprPlan::Target(CallTargetPlan::NativeJavaStatic {
                            method: NativeJavaStaticMethod::StringValueOfCharRange,
                        })
                    ) {
                        add_constructor_param_constraint(
                            constraints,
                            &key,
                            &param.name,
                            nullable.clone(),
                        );
                    }
                });
            }
        }
    }
}

fn is_char_array(ty: &JavaType) -> bool {
    matches!(crate::types::without_nullable(ty),
        JavaType::Array(element) if element.as_ref() == &JavaType::Primitive(PrimitiveType::Char))
}

fn original_formal<'a>(
    ctor: &'a ConstructorDecl,
    context: &OriginalExecutableContext,
    expr: &Expr,
) -> Option<&'a Param> {
    let Expr::Var(_, metadata) = expr else {
        return None;
    };
    let receiver = metadata.field_selection_site()?;
    if receiver.executable_context() != context {
        return None;
    }
    let index = ctor.original_type_context.as_ref()?;
    ctor.params.iter().enumerate().find_map(|(ordinal, param)| {
        let formal = index.parameter_at(ctor.span, ordinal)?;
        (!param.is_varargs() && receiver.original_name() == formal.declaration().original_name())
            .then_some(param)
    })
}
