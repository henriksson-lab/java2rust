//! Refuse executable class loading until a Native deployment contract exists.
//! Metadata/Class literals do not supply initializer or constructor code.
use crate::{
    facts::FactSet,
    java_ir::{CallKind, Expr, JavaType},
    types::TypeEnv,
};

pub(crate) const CODE: &str = "native_class_loading_requires_executable_registry";
pub(crate) const REASON: &str = "native java.lang.Class.forName requires an explicitly declared executable class registry and shared class initialization; lookup of compiled classes is implementable but not supplied by metadata tokens; arbitrary untranslated Java classes added after translation are unsupported because their executable code is absent; no JVM fallback is permitted";

fn selected_owner(name: &str, env: &TypeEnv, facts: &FactSet) -> bool {
    crate::native_class_header::selected_in_env(
        &JavaType::Named {
            name: name.into(),
            args: vec![],
        },
        env,
        facts,
    )
    .is_some()
}

fn type_qualifier(name: &str, env: &TypeEnv, facts: &FactSet) -> bool {
    if !matches!(name, "Class" | "java.lang.Class") {
        return false;
    }
    let prefix = name.split('.').next().unwrap();
    // Exact Java value names shadow type names; normalization must not invent
    // a value binding for a different capitalization.
    if env.method_reference_value_binding(name, true).is_some()
        || env.method_reference_value_binding(prefix, true).is_some()
    {
        return false;
    }
    selected_owner(name, env, facts)
}

pub(crate) fn requires_executable_registry(
    expr: &Expr,
    env: &TypeEnv,
    facts: &FactSet,
    selected_type_owner: Option<&str>,
    selected_static_import: bool,
) -> bool {
    if !matches!(expr, Expr::Call { name, .. } if name == "forName")
        && !matches!(expr, Expr::MethodReference { method, .. } if method == "forName")
    {
        return false;
    }
    if let Some(owner) = selected_type_owner {
        // Original lexical TYPE selection outranks a short-name summary from
        // the lightweight method resolver. Neither grants execution authority.
        return match owner {
            "java.lang.Class" => crate::native_class_header::owner(
                &JavaType::Named {
                    name: owner.into(),
                    args: vec![],
                },
                &crate::effective_facts::EffectiveFacts::new(facts),
            )
            .is_some(),
            "Class" => type_qualifier(owner, env, facts),
            _ => false,
        };
    }
    if selected_static_import {
        return crate::native_class_header::owner(
            &JavaType::Named {
                name: "java.lang.Class".into(),
                args: vec![],
            },
            &crate::effective_facts::EffectiveFacts::new(facts),
        )
        .is_some();
    }
    match expr {
        Expr::Call {
            name,
            receiver,
            resolved,
            ..
        } if name == "forName" => {
            if let Some(call) = resolved {
                // A resolved SOURCE/lookalike call must never be rejected just
                // because its written receiver happens to spell `Class`.
                if !call.invocation_is_consistent()
                    || call.kind != CallKind::Static
                    || !matches!(call.declaring_type.as_str(), "Class" | "java.lang.Class")
                    || !(if call.declaring_type == "java.lang.Class" {
                        crate::native_class_header::owner(
                            &JavaType::Named {
                                name: call.declaring_type.clone(),
                                args: vec![],
                            },
                            &crate::effective_facts::EffectiveFacts::new(facts),
                        )
                        .is_some()
                    } else {
                        selected_owner(&call.declaring_type, env, facts)
                    })
                {
                    return false;
                }
                // Static imports and static calls via value receivers are
                // covered by the resolved builtin owner as well.
                return true;
            }
            match receiver.as_deref() {
                Some(Expr::Var(owner, _)) => type_qualifier(owner, env, facts),
                Some(owner) => crate::stdlib::qualified_static_owner_java_name(owner)
                    .is_some_and(|owner| type_qualifier(&owner, env, facts)),
                None => false, // No selected owner: a bare name is not authority.
            }
        }
        Expr::MethodReference { target, method, .. } if method == "forName" => {
            type_qualifier(target, env, facts)
        }
        _ => false,
    }
}
