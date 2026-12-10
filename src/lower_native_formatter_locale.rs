//! Select the literal integral formatter with its original Locale overload.
use super::*;
use crate::original_java_authority::{
    InvocationMode, PreparedOriginalMethodSelection, ReceiverRole,
};

const STRING: &str = "java.lang.String";
const LOCALE: &str = "java.util.Locale";
const LOCALE_CARRIER: &str = "java_text_case_runtime::locale::Locale";

pub(super) fn integral_args<'a>(
    expr: &'a Expr,
    ctx: LowerCtx<'a>,
) -> Option<(&'a [Expr], RustExpr)> {
    let Expr::Call { args, .. } = expr else {
        return None;
    };
    let original = selected_format(expr, ctx)?;
    let template_index = match original.declared_erasure_descriptor() {
        "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;" => 0,
        "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;" => 1,
        _ => return None,
    };
    let lowered_args = args.get(template_index..)?;
    let [Expr::Literal(Literal::String(template)), rest @ ..] = lowered_args else {
        return None;
    };
    let descriptors = original.argument_descriptors();
    if descriptors.len() != args.len()
        || descriptors[template_index + 1..]
            .iter()
            .any(|ty| !matches!(ty.as_str(), "B" | "S" | "I" | "J"))
    {
        return None;
    }

    // Only the simple integral directives use this locale kernel. In
    // particular, Object[] varargs need the checked dynamic argument path.
    let mut count = 0;
    let mut has_decimal = false;
    let mut units = template.bytes();
    while let Some(unit) = units.next() {
        if unit == b'%' {
            match units.next()? {
                b'%' => (),
                code @ (b'd' | b'x' | b'X' | b'o') => {
                    has_decimal |= code == b'd';
                    count += 1;
                }
                _ => return None,
            }
        }
    }
    if !has_decimal || count != rest.len() {
        return None;
    }

    let object_array = JavaType::Array(Box::new(crate::parser::parse_type("java.lang.Object")));
    let mut formals = vec![JavaType::String, object_array];
    if template_index == 1 {
        formals.insert(0, crate::parser::parse_type(LOCALE));
    }
    if !crate::native_operation_backend::default_member(
        STRING,
        "format",
        args.len(),
        &formals,
        ctx.facts,
    ) {
        return None;
    }

    let zero_digit = if template_index == 1 {
        if !crate::native_operation_backend::default_owner(LOCALE, ctx.facts) {
            return None;
        }
        let value = explicit_locale(&args[0], ctx)?;
        function_call_projection(
            RustExpr::path(["java_formatter_explicit_zero_digit"]),
            vec![value],
        )
    } else {
        function_call_projection(
            RustExpr::path(["java_formatter_default_zero_digit"]),
            vec![],
        )
    };
    Some((lowered_args, zero_digit))
}

fn selected_format<'a>(
    expr: &'a Expr,
    ctx: LowerCtx<'a>,
) -> Option<&'a PreparedOriginalMethodSelection> {
    let Expr::Call {
        name,
        origin,
        type_args,
        ..
    } = expr
    else {
        return None;
    };
    if name != "format"
        || !type_args.is_empty()
        || ctx.representations.world_plan().is_jvm()
        || !ctx.facts.java_string_identity_representation
    {
        return None;
    }
    let site = origin.original_site()?;
    let prepared = ctx.prepared_original_types?;
    let original = prepared
        .method_selections()?
        .selection_for_call_snapshot(site)
        .ok()
        .flatten()?;
    if original.target_binary_owner() != STRING
        || original.target_module() != "java.base"
        || original.target_origin() != "CLASS"
        || original.java_name() != "format"
        || original.invocation_mode() != InvocationMode::Static
        || original.invocation_result_descriptor() != "Ljava/lang/String;"
        || !original.declared_varargs()
        || !matches!(
            original.receiver_role(),
            ReceiverRole::Type | ReceiverRole::None
        )
        || !original.modifiers().iter().any(|flag| flag == "PUBLIC")
        || !crate::native_operation_backend::default_owner(STRING, ctx.facts)
    {
        return None;
    }
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    if site.executable_context() != &context {
        return None;
    }
    [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .any(|program| {
            prepared
                .constructor_body_scope(program)
                .ok()
                .flatten()
                .and_then(|scope| scope.method_selection(owner, expr).ok().flatten())
                .is_some_and(|selected| selected.original_selection().original_site() == site)
        })
        .then_some(original)
}

fn explicit_locale(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustExpr> {
    match expr {
        Expr::Literal(Literal::Null) => return Some(RustExpr::Var("None".into())),
        Expr::Cast { expr, .. } if matches!(expr.as_ref(), Expr::Literal(Literal::Null)) => {
            return Some(RustExpr::Var("None".into()));
        }
        _ => (),
    }
    let prepared = ctx.prepared_original_types?;
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    let field = [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .find_map(|program| {
            let scope = prepared.constructor_body_scope(program).ok().flatten()?;
            scope
                .field_selection_in_context(owner, &context, expr)
                .ok()
                .flatten()
        })?;
    let field = field.original_selection();
    if field.target_binary_owner() != LOCALE
        || field.target_module() != "java.base"
        || field.target_origin() != "CLASS"
        || field.declared_erasure_descriptor() != "Ljava/util/Locale;"
        || ctx
            .facts
            .external_field_for(LOCALE, field.name())
            .is_some_and(|fact| {
                fact.provenance != crate::facts::FactProvenance::BuiltinExternalModel
            })
        || ctx
            .facts
            .external_field_value_for(LOCALE, field.name())
            .is_some_and(|fact| {
                fact.provenance != crate::facts::FactProvenance::BuiltinExternalModel
            })
        || !field.is_static()
        || !field.is_final()
        || field.is_volatile()
        || !matches!(
            field.receiver_role(),
            crate::original_java_authority::FieldReceiverRole::Type
                | crate::original_java_authority::FieldReceiverRole::Implicit
        )
        || !matches!(
            field.name(),
            "ROOT"
                | "US"
                | "ENGLISH"
                | "FRENCH"
                | "FRANCE"
                | "GERMAN"
                | "GERMANY"
                | "ITALIAN"
                | "ITALY"
                | "JAPANESE"
                | "JAPAN"
                | "KOREAN"
                | "KOREA"
                | "CHINESE"
                | "SIMPLIFIED_CHINESE"
                | "TRADITIONAL_CHINESE"
                | "CHINA"
                | "PRC"
                | "TAIWAN"
                | "UK"
                | "CANADA"
                | "CANADA_FRENCH"
        )
    {
        return None;
    }
    Some(option_some_projection(RustExpr::path([
        LOCALE_CARRIER,
        field.name(),
    ])))
}
