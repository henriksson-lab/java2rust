//! Materialize an authenticated SOURCE catch once after its native guard.
//! The matched completion and Java body variable have distinct physical types.
use super::*;

pub(super) struct Entry {
    pub(super) runtime_name: String,
    pub(super) body_env: ShapeEnv,
    prefix: Vec<RustStmt>,
}

impl Entry {
    /// Apply completion/finally rewrites to the Java body before this prefix.
    /// The recovery is compiler transport, not a Java return/abrupt statement.
    pub(super) fn prefix_body(&self, body: Vec<RustStmt>) -> Vec<RustStmt> {
        let mut prefix = self.prefix.clone();
        prefix.extend(body);
        prefix
    }
}

pub(super) fn prepare(catch: &CatchClause, env: &ShapeEnv, ctx: LowerCtx) -> Entry {
    let mut body_env = env.clone();
    body_env.insert_catch_param_with_access_name_and_binding(
        catch.source_name.clone(),
        catch.name.clone(),
        JavaType::Named {
            name: "JavaException".into(),
            args: vec![],
        },
        catch.binding.clone(),
    );
    let mut native = Entry {
        runtime_name: catch.name.clone(),
        body_env,
        prefix: vec![],
    };
    // CatchClause has no settled multi-catch Java LUB/carrier receipt. The
    // first or last source alternative is not a legitimate joined owner.
    let [target] = catch.types.as_slice() else {
        if catch
            .types
            .iter()
            .any(|ty| source_throwable::authenticated(crate::types::without_nullable(ty), ctx))
        {
            native.prefix.push(RustStmt::Expr(crate::unsupported::compile_error_expr(
                "authenticated SOURCE Throwable multicatch requires a current Java LUB and owning carrier",
            )));
        }
        return native;
    };
    let target = crate::types::without_nullable(target).clone();
    // The matched completion already owns a nonnull native envelope. Keep its
    // Java declaration separate from that physical Rust header: using the
    // internal spelling `JavaException` as a Java type loses reference identity
    // and cannot establish any native-JDK permission.
    if let JavaType::Named { name, args } = &target
        && args.is_empty()
        && !java_type_is_in_scope_type_parameter(&target, ctx)
        && !env.type_env().is_type_parameter_name(name)
        && !env.type_env().local_type_prefix_blocks(name.split('.').next().unwrap_or(name))
        && !crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        && crate::effective_facts::EffectiveFacts::new(ctx.facts).native_throwable_reference_carrier(&target)
    {
        let shape = crate::shape_projection::storage_shape_for_java_type(ctx.representations, target.clone());
        if rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations)
            == RustType::Named("JavaException".into())
        {
            native.body_env.insert_catch_param_shape_with_access_name_java_type_and_binding(
                catch.source_name.clone(), catch.name.clone(), shape, target, catch.binding.clone(),
            );
            return native;
        }
    }
    let Some(shape) = source_throwable::recovery_shape(&target, ctx) else {
        if source_throwable::authenticated(&target, ctx) {
            native.prefix.push(RustStmt::Expr(crate::unsupported::compile_error_expr(
                "authenticated SOURCE Throwable catch requires a complete synchronized original owner and recovery endpoint",
            )));
        }
        return native;
    };
    let runtime_name = native
        .body_env
        .fresh_local_name("__java_caught_original_throwable");
    let Some(recovered) =
        source_throwable::recover(&target, &RustExpr::Var(runtime_name.clone()), ctx)
    else {
        native
            .prefix
            .push(RustStmt::Expr(crate::unsupported::compile_error_expr(
                "authenticated SOURCE Throwable catch lost its current recovery endpoint",
            )));
        return native;
    };
    let recovered = receiver_method_call_projection_exact(
        recovered,
        "expect",
        vec![RustExpr::Literal(
            "\"authenticated SOURCE Throwable owner after catch guard\"".into(),
        )],
    );
    let rust_type =
        rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations);
    let mut body_env = native.body_env;
    body_env.insert_catch_param_shape_with_access_name_java_type_and_binding(
        catch.source_name.clone(),
        catch.name.clone(),
        shape,
        target,
        catch.binding.clone(),
    );
    Entry {
        runtime_name,
        body_env,
        prefix: vec![RustStmt::Let {
            mutable: true,
            name: catch.name.clone(),
            ty: Some(rust_type),
            value: Some(recovered),
        }],
    }
}

#[cfg(test)]
#[path = "lower_source_throwable_catch_tests.rs"]
mod tests;
