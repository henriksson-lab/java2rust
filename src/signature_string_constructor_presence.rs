//! Nullable formals retained by source constructors or read by a checked
//! original String array range operation before constructor delegation.

use super::*;
use crate::call_plan::{CallExprPlan, CallTargetPlan, NativeJavaStaticMethod};
use crate::original_java_authority::{
    ConstructorEdgeKind, ConstructorTargetOrigin, InvocationMode, OriginalExecutableContext,
    OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, ReceiverRole,
};
use crate::original_string_type_binding::{MemberTypePosition, named_executable_context};

const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";
const STRING: &str = "java.lang.String";
const SUPPLIER: &str = "java.util.function.Supplier";

fn is_bootstrap_type(graph: &OriginalJavaTypeSelection, owner: &str, arity: usize) -> bool {
    matches!(graph, OriginalJavaTypeSelection::Declared {
        binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None, arguments,
    } if binary_name == owner && module == "java.base" && arguments.len() == arity)
}

/// A checked exception message can carry null from an original String formal
/// or from the result of its deferred Supplier. These are independent slots.
pub(super) fn seed_method_exception_messages(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
    constraints: &mut SignatureConstraintState,
) {
    let Some(prepared) = prepared else {
        return;
    };
    let effective = EffectiveFacts::new(facts);
    if !facts.java_string_identity_representation
        || effective.native_jdk_string_owner(&JavaType::String).is_none()
        || !crate::native_operation_backend::default_owner(ILLEGAL_ARGUMENT, facts)
        || !crate::native_operation_backend::default_member(
            ILLEGAL_ARGUMENT,
            "new",
            1,
            &[JavaType::String],
            facts,
        )
    {
        return;
    }
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
        return;
    };
    let namespace = prepared.namespace();
    let Some(types) = prepared.member_type_transport_scope(namespace) else {
        return;
    };
    let originals = crate::original_java_authority::source_declaration_sites(namespace);
    let supplier_backend = crate::native_operation_backend::default_owner(SUPPLIER, facts)
        && crate::native_operation_backend::default_member(SUPPLIER, "get", 0, &[], facts);
    let callbacks = std::cell::OnceCell::new();

    for site in crate::original_java_authority::source_declaration_sites(program) {
        let owner = site.owner();
        let Some(names) = owner.source_names.as_ref() else {
            continue;
        };
        let mut saved_owners = originals
            .iter()
            .map(|site| site.owner())
            .filter(|saved| saved.source_names.as_ref() == Some(names));
        let Some(saved_owner) = saved_owners.next() else {
            continue;
        };
        if saved_owners.next().is_some() {
            continue;
        }
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            if !method.modifiers.contains(&Modifier::Public) {
                continue;
            }
            let (Some(body), Some(index), Some(context)) = (
                method.body.as_ref(),
                method.original_type_context.as_ref(),
                named_executable_context(member),
            ) else {
                continue;
            };
            let Some(saved_member @ Member::Method(saved_method)) = saved_owner
                .members
                .iter()
                .find(|saved| named_executable_context(saved).as_ref() == Some(&context))
            else {
                continue;
            };
            let key = MethodKey::source_method(owner, method);
            crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
                let Stmt::Throw(
                    expr @ Expr::New {
                        qualifier: None,
                        body: None,
                        args,
                        ..
                    },
                ) = stmt
                else {
                    return;
                };
                let [message] = args.as_slice() else {
                    return;
                };
                let Ok(Some(selection)) = scope.new_selection_for_type(owner, expr) else {
                    return;
                };
                let original = selection.original_selection();
                if original.kind() != ConstructorEdgeKind::New
                    || original.context() != &context
                    || original.target_binary_owner() != ILLEGAL_ARGUMENT
                    || original.target_module() != "java.base"
                    || original.target_origin() != ConstructorTargetOrigin::Class
                    || original.target_source_owner().is_some()
                    || original.target_source_declaration().is_some()
                    || original.declared_erasure_descriptor() != "(Ljava/lang/String;)V"
                {
                    return;
                }

                let (read, supplier_result) = match message {
                    Expr::Var(..) => (message, false),
                    Expr::Binary {
                        op: BinaryOp::Add,
                        left,
                        right,
                    } => match (left.as_ref(), right.as_ref()) {
                        (
                            read @ Expr::Var(..),
                            Expr::Literal(Literal::String(_) | Literal::StringUtf16(_)),
                        )
                        | (
                            Expr::Literal(Literal::String(_) | Literal::StringUtf16(_)),
                            read @ Expr::Var(..),
                        ) => (read, false),
                        _ => return,
                    },
                    Expr::Call {
                        receiver: Some(read),
                        args,
                        type_args,
                        ..
                    } if supplier_backend && args.is_empty() && type_args.is_empty() => {
                        let Ok(Some(selection)) = scope.method_selection(owner, message) else {
                            return;
                        };
                        let selected = selection.original_selection();
                        if selected.context() != &context
                            || selected.target_binary_owner() != SUPPLIER
                            || selected.target_module() != "java.base"
                            || selected.target_origin() != "CLASS"
                            || selected.target_source_owner().is_some()
                            || selected.target_source_declaration().is_some()
                            || selected.java_name() != "get"
                            || selected.invocation_mode() != InvocationMode::Interface
                            || selected.receiver_role() != ReceiverRole::Expression
                            || selected.declared_varargs()
                            || selected.declared_erasure_descriptor() != "()Ljava/lang/Object;"
                            || selected.instantiated_descriptor() != "()Ljava/lang/String;"
                            || selected.invocation_result_descriptor() != "Ljava/lang/String;"
                        {
                            return;
                        }
                        (read.as_ref(), true)
                    }
                    _ => return,
                };
                let Expr::Var(name, metadata) = read else {
                    return;
                };
                let Some(read_site) = metadata.field_selection_site() else {
                    return;
                };
                if read_site.executable_context() != &context {
                    return;
                }
                let Some((ordinal, param)) =
                    method.params.iter().enumerate().find(|(ordinal, param)| {
                        !param.is_varargs()
                            && param.name == *name
                            && index
                                .parameter_at(method.span, *ordinal)
                                .is_some_and(|formal| {
                                    formal.declaration().original_name()
                                        == read_site.original_name()
                                })
                    })
                else {
                    return;
                };
                let Some(saved_param) = saved_method.params.get(ordinal) else {
                    return;
                };
                let Some(graph) = types.member_declaration_graph(
                    saved_owner,
                    saved_member,
                    MemberTypePosition::MethodParameter(ordinal),
                    &saved_param.ty,
                ) else {
                    return;
                };
                let requirement = if supplier_result {
                    let OriginalJavaTypeSelection::Declared { arguments, .. } = graph else {
                        return;
                    };
                    if !is_bootstrap_type(graph, SUPPLIER, 1)
                        || !is_bootstrap_type(&arguments[0], STRING, 0)
                        || effective.native_functional_carrier(&param.ty).is_none()
                        || !callbacks.get_or_init(|| {
                            crate::source_callbacks::SourceCallbackPlan::build(program, facts)
                        }).is_inline(owner, method, ordinal)
                    {
                        return;
                    }
                    SignatureConstraint::NullableValueAtPath(vec![0])
                } else {
                    if !is_bootstrap_type(graph, STRING, 0)
                        || effective.native_jdk_string_owner(&param.ty).is_none()
                    {
                        return;
                    }
                    SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull)
                };
                add_method_param_index_constraint(constraints, &key, ordinal, requirement);
            });
        }
    }
}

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
