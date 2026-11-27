//! Genuine functional body frames. No synthetic Java callable is constructed.
use super::*;
use crate::original_java_authority::{FunctionalBodyKind, OriginalFunctionalSiteId};

#[derive(Debug)]
pub(super) struct LambdaBodyScope {
    site: OriginalFunctionalSiteId,
    parameters: Vec<BodyParameterView>,
    result: JavaType,
}
impl LambdaBodyScope {
    pub(super) fn parameters(&self) -> &[BodyParameterView] {
        &self.parameters
    }
    pub(super) fn result_type(&self) -> &JavaType {
        &self.result
    }
    pub(super) fn matches_current(&self, lambda: &Expr) -> bool {
        matches!(lambda,Expr::Lambda {origin,..} if origin.original_site()==Some(&self.site))
    }
}
fn fail(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_lambda_body", detail)
}
/// Syntax frontier only; this returns the original borrowed operand, never a
/// functional authority token. `plan` still requires the opaque owned receipt.
fn expression_body(lambda: &Expr) -> Result<&Expr, Frontier> {
    let Expr::Lambda {
        body: LambdaBody::Expr(value),
        ..
    } = lambda
    else {
        return Err(fail("first lambda-body tier requires an expression body"));
    };
    if !matches!(value.as_ref(), Expr::Call { .. }) {
        return Err(fail("first void expression lambda requires a call body"));
    }
    let mut writes = false;
    crate::semantic_analysis::walk_expr_outside_lambdas(value, &mut |expr| {
        if matches!(expr,Expr::Binary {op,..} if op.is_assignment())
            || matches!(
                expr,
                Expr::Unary {
                    op: UnaryOp::PreInc | UnaryOp::PostInc | UnaryOp::PreDec | UnaryOp::PostDec,
                    ..
                }
            )
        {
            writes = true;
        }
    });
    if writes {
        return Err(fail(
            "first lambda frame has no parameter/local mutation contract",
        ));
    }
    Ok(value)
}
pub(super) fn plan(input: &BodyInput<'_>) -> Result<Option<LambdaBodyScope>, Frontier> {
    let BodyFragment::LambdaBody { lambda } = input.fragment else {
        return Ok(None);
    };
    if input.provenance.is_none() {
        return Err(fail("lambda bodies require canonical prepared provenance"));
    }
    let _value = expression_body(lambda)?;
    let Expr::Lambda { origin, params, .. } = lambda else {
        unreachable!()
    };
    let site = origin
        .original_site()
        .ok_or_else(|| fail("lambda has no genuine functional site"))?;
    // First activation tier is an actual static FIELD initializer. This proves
    // its lexical receiver and pointer membership independently of SAM instance
    // transport. Other enclosing shapes remain explicit frontiers.
    let OriginalExecutableContext::FieldInitializer {
        field: original,
        span,
    } = input.context
    else {
        return Err(fail(
            "first static lambda body requires its real field context",
        ));
    };
    let mut fields = input
        .owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field)
                if field
                    .initializer
                    .as_ref()
                    .is_some_and(|value| std::ptr::eq(value, lambda)) =>
            {
                Some(field)
            }
            _ => None,
        });
    let field = fields
        .next()
        .ok_or_else(|| fail("lambda is not the actual owner field initializer"))?;
    if fields.next().is_some()
        || !field.modifiers.contains(&Modifier::Static)
        || field.original_type_use.as_ref().map(|ty| ty.declaration()) != Some(original)
        || *span != site.source_span()
    {
        return Err(fail("lambda differs from its exact static field origin"));
    }
    let selected = if let Some(queries) = input.queries {
        queries.functional_selection(input.unit, input.context, site)?
    } else {
        input
            .environment
            .functional_selection(input.unit, input.context, site)?
    }
    .ok_or_else(|| fail("missing owned functional selection"))?;
    if selected.source() != input.unit
        || selected.result_graph()
            != &crate::original_java_authority::OriginalJavaTypeSelection::Void
        || selected.original_site() != site
        || selected.context() != input.context
        || selected.caller_binary_owner()
            != input
                .owner
                .source_names
                .as_ref()
                .ok_or_else(|| fail("missing lexical owner"))?
                .binary
        || !selected.is_supported_static_body()
        || selected.lexical_this()
        || !selected.captures().is_empty()
        || selected.body_kind() != FunctionalBodyKind::Expression
        || selected.result_descriptor() != "V"
    {
        return Err(fail(
            "lambda needs a noncapturing static void-expression recipe",
        ));
    }
    let grounded = classfile::method_descriptor(selected.grounded_descriptor())?;
    if grounded.result() != &ValueType::Void
        || grounded.parameters().len() != params.len()
        || selected.parameters().len() != params.len()
    {
        return Err(fail(
            "ground SAM and actual lambda parameter inventories differ",
        ));
    }
    let mut parameters = vec![];
    let mut bindings = BTreeSet::new();
    for (index, (current, original)) in params.iter().zip(selected.parameters()).enumerate() {
        let binding = current
            .binding
            .as_ref()
            .ok_or_else(|| fail("lambda parameter has no canonical binding"))?;
        if original.index() != index
            || original.name() != current.source_name
            || !bindings.insert(binding.clone())
            || grounded.parameters()[index].descriptor() != original.descriptor()
        {
            return Err(fail("lambda parameter identity/ground descriptor mismatch"));
        }
        let ty = field_ops::graph_type(original.selected_type(), input.census)?;
        if !compatible_java(&grounded.parameters()[index], &ty)
            || current
                .ty
                .as_ref()
                .is_some_and(|current| !same_java_family(current, &ty))
        {
            return Err(fail(
                "lambda parameter changed genuine primitive/reference family",
            ));
        }
        parameters.push(BodyParameterView {
            name: current.name.clone(),
            source_name: current.source_name.clone(),
            binding: Some(binding.clone()),
            ty,
        });
    }
    Ok(Some(LambdaBodyScope {
        site: site.clone(),
        parameters,
        result: JavaType::Void,
    }))
}

#[cfg(test)]
mod contracts {
    use super::*;
    #[test]
    fn void_expression_frame_borrows_actual_call_and_refuses_mutating_suffixes() {
        let lambda = crate::parser::parse_expr("o -> sink(o)");
        let Expr::Lambda {
            body: LambdaBody::Expr(value),
            ..
        } = &lambda
        else {
            panic!()
        };
        assert!(std::ptr::eq(
            expression_body(&lambda).unwrap(),
            value.as_ref()
        ));
        for text in [
            "o -> sink(o++)",
            "o -> sink(o += 1)",
            "o -> sink(values[0]++)",
        ] {
            let current = crate::parser::parse_expr(text);
            assert!(
                expression_body(&current)
                    .unwrap_err()
                    .detail()
                    .contains("mutation"),
                "{text}"
            );
        }
    }
    #[test]
    fn block_and_value_bodies_do_not_enter_void_call_tier() {
        for text in ["o -> 1", "o -> { sink(o); }"] {
            assert!(
                expression_body(&crate::parser::parse_expr(text)).is_err(),
                "{text}"
            );
        }
    }
}
