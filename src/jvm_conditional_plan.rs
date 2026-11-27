//! Attributed conditional recipes. A physical reference carrier is insufficient
//! to distinguish Java reference selection from numeric unboxing/promotion.
use super::*;
use crate::original_java_authority::{
    ConditionalConditionAdaptation, ConditionalType, OriginalConditionalSiteId,
};

#[derive(Debug, Clone)]
pub(crate) struct ConditionalPlan {
    original: OriginalConditionalSiteId,
    result: JavaType,
}
impl ConditionalPlan {
    pub(crate) fn result_type(&self) -> &JavaType { &self.result }
    pub(crate) fn original_site(&self) -> &OriginalConditionalSiteId { &self.original }
}
#[derive(Debug, Clone)]
pub(crate) struct ScalarConditionalPlan {
    result: PrimitiveType,
    yes: PrimitiveType,
    no: PrimitiveType,
}
impl ScalarConditionalPlan {
    pub(crate) fn result(&self) -> PrimitiveType { self.result }
    pub(crate) fn then_type(&self) -> PrimitiveType { self.yes }
    pub(crate) fn else_type(&self) -> PrimitiveType { self.no }
}
fn frontier(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_conditional_conversion", detail)
}
fn scalar(ty: &ConditionalType) -> Option<PrimitiveType> {
    let ConditionalType::Primitive { descriptor, .. } = ty else { return None; };
    Some(match descriptor.as_str() {
        "Z" => PrimitiveType::Boolean, "I" => PrimitiveType::Int,
        "C" => PrimitiveType::Char, _ => return None,
    })
}
fn loses_enclosing_arguments(graph: &crate::original_java_authority::OriginalJavaTypeSelection) -> bool {
    use crate::original_java_authority::OriginalJavaTypeSelection as Graph;
    fn parameterized_owner(graph: &Graph) -> bool {
        match graph {
            Graph::Declared { enclosing, arguments, .. } => !arguments.is_empty()
                || enclosing.as_deref().is_some_and(parameterized_owner),
            // A non-declared owner cannot be projected by the current graph helper.
            _ => true,
        }
    }
    match graph {
        Graph::Declared { enclosing, arguments, .. } =>
            enclosing.as_deref().is_some_and(parameterized_owner)
                || arguments.iter().any(loses_enclosing_arguments),
        Graph::Array(element) => loses_enclosing_arguments(element),
        Graph::Wildcard { upper, lower } => upper.as_deref().is_some_and(loses_enclosing_arguments)
            || lower.as_deref().is_some_and(loses_enclosing_arguments),
        _ => false,
    }
}
pub(super) fn plan(input: &BodyInput<'_>, expr: &Expr) -> Result<Operation, Frontier> {
    let Expr::Ternary { origin, .. } = expr else {
        return Err(frontier("conditional recipe requires its exact source node"));
    };
    let site = origin.original_site().ok_or_else(|| frontier("conditional lacks its original syntax site"))?;
    let selection = if let Some(queries) = input.queries {
        queries.conditional_selection(input.unit, input.context, site)?
    } else {
        input.environment.conditional_selection(input.unit, input.context, site)?
    };
    let selected = selection
        .ok_or_else(|| frontier("conditional lacks owned javac attribution"))?;
    if selected.frontier().is_some()
        || !matches!(selected.condition_adaptation(), ConditionalConditionAdaptation::BooleanIdentity)
        || !matches!(selected.condition_type(), ConditionalType::Primitive { descriptor, .. } if descriptor == "Z")
        || !selected.condition_assignable_to_boolean()
    {
        return Err(frontier("conditional condition requires a proved primitive boolean; unboxing is not granted"));
    }
    if let (Some(result), Some(yes), Some(no)) =
        (scalar(selected.result_type()), scalar(selected.then_type()), scalar(selected.else_type()))
    {
        let boolean = PrimitiveType::Boolean;
        if (result == boolean) != (yes == boolean && no == boolean)
            || result != boolean && (yes == boolean || no == boolean)
            || result == PrimitiveType::Char && yes != PrimitiveType::Char && no != PrimitiveType::Char
            || result == PrimitiveType::Int && yes == PrimitiveType::Char && no == PrimitiveType::Char
        {
            return Err(frontier("inconsistent attributed scalar conditional families"));
        }
        // A successful original javac conditional with primitive C/I arms and
        // result C proves the conditional-specific constant-narrowing rule.
        // Keep this recipe at the exact conditional; it grants no general cast.
        return Ok(Operation::Conditional(ScalarConditionalPlan { result, yes, no }));
    }
    let ConditionalType::Reference { selected: graph, descriptor } = selected.result_type() else {
        return Err(frontier("numeric conditional boxing/unboxing or unsupported value lane remains unproved"));
    };
    if !selected.then_type().is_reference_or_null()
        || !selected.else_type().is_reference_or_null()
        || !selected.then_assignable_to_result()
        || !selected.else_assignable_to_result()
    {
        return Err(frontier("conditional reference arms lack actual assignment compatibility with the attributed result"));
    }
    if input.provenance.is_none() {
        return Err(frontier("conditional reference storage requires canonical prepared provenance"));
    }
    if loses_enclosing_arguments(graph) {
        return Err(frontier("conditional result needs captured enclosing generic type projection"));
    }
    if method_reference_type::descriptor(input,graph)?!=*descriptor {
        return Err(frontier("conditional erasure differs from the actual original method binder"));
    }
    let result = method_reference_type::project(input,graph)
        .map_err(|reason| frontier(reason.detail()))?;
    if !crate::execution_world::is_java_reference(&result)
        || !matches!(descriptor.as_bytes().first(), Some(b'L' | b'['))
    {
        return Err(frontier("attributed conditional result has no representable logical reference type"));
    }
    Ok(Operation::ReferenceConditional(ConditionalPlan { original: site.clone(), result }))
}

#[cfg(test)]
mod tests {
    use crate::jvm_component::{audit, JvmAuditRequest};
    use crate::source_input::{LoadedSourcePlan, SourceEncoding};
    use std::{path::PathBuf, sync::Arc};
    fn work(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("jvm-{label}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&path).unwrap(); path
    }

#[test]
fn conditional_recipes_keep_attributed_char_results_and_reject_implicit_unboxing() {
    let work = work("conditional-recipes");
    let source = work.join("ConditionalProbe.java");
    std::fs::write(&source, r#"public class ConditionalProbe {
 static final Class<?> DEFAULT_TYPE = String.class;
 public Class<?> type(Class<?> type) { return type != null ? type : DEFAULT_TYPE; }
 public Object choose(boolean flag, Object a, Object b) { return flag ? a : b; }
 public Object numeric(boolean flag, Integer a, Long b) { return flag ? a : b; }
 public String unbox(Boolean flag, String a, String b) { return flag ? a : b; }
 public char chars(boolean flag, char a) { return flag ? a : 1; }
 public char charArg(boolean flag, char a) { return identity(flag ? a : 1); }
 static char identity(char c) { return c; }
}"#).unwrap();
    let paths = vec![source.canonicalize().unwrap()];
    let inputs = Arc::new(LoadedSourcePlan::load_uniform(&paths, SourceEncoding::Utf8).unwrap());
    let request = JvmAuditRequest {
        source_inputs: inputs,
        source_files: paths,
        jdk_home: std::env::var_os("JAVA2RUST_JVM_JDK")
            .or_else(|| std::env::var_os("JAVA_HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        workspace: work.join("audit"),
    };
    let report = audit(&request);
    std::fs::write(work.join("report.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    assert!(report.global_diagnostics.is_empty(), "{report:#?}");
    assert!(report.final_inputs_unchanged);
    assert_eq!(report.status, "complete_with_frontiers", "{report:#?}");
    let method = |name: &str| {
        let needle = format!("raw_name: {name:?}");
        let rows = report.rows.iter().filter(|row| {
            row.original_declaration_identity.as_ref().is_some_and(|id|
                id.contains("method_declaration") && id.contains(&needle))
        }).collect::<Vec<_>>();
        assert_eq!(rows.len(), 1, "{name}: {report:#?}");
        rows[0]
    };
    for name in ["type", "choose", "chars", "charArg", "identity"] {
        assert!(method(name).stages.values().all(|stage| stage.status == "ok"),
            "{name}: {:#?}; artifacts: {}", method(name), work.display());
    }
    for name in ["numeric", "unbox"] {
        let planning = &method(name).stages["planning"];
        assert_eq!(planning.status, "frontier", "{name}: {report:#?}");
        assert!(planning.diagnostics.iter().any(|d| d.code == "jvm_conditional_conversion"),
            "{name}: {report:#?}");
    }
    assert!(!report.whole_cli_accepted);
    assert_eq!(report.rust_compilation, "not_attempted");
    assert_eq!(report.behavioral_parity, "not_attempted");
}

}
