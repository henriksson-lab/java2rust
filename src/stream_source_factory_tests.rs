use super::*;
use crate::java_ir::Member;

fn body_after_open(text: &str, open: usize) -> &str {
    let mut depth = 1;
    for (offset, ch) in text[open + 1..].char_indices() {
        match ch { '{' => depth += 1, '}' => depth -= 1, _ => {} }
        if depth == 0 { return &text[open + 1..open + 1 + offset]; }
    }
    panic!("unclosed emitted block")
}

fn owner_method<'a>(rust: &'a str, owner: &str, method: &str) -> &'a str {
    let marker = format!("impl {owner} {{");
    let mut found = vec![];
    for (start, _) in rust.match_indices(&marker) {
        let open = start + marker.len() - 1;
        let implementation = body_after_open(rust, open);
        let marker = format!("fn {method}");
        for (at, _) in implementation.match_indices(&marker) {
            let tail = &implementation[at + marker.len()..];
            if !tail.starts_with('(') && !tail.starts_with('<') { continue; }
            let open = at + marker.len() + tail.find('{').expect("method body");
            found.push(body_after_open(implementation, open));
        }
    }
    assert_eq!(found.len(), 1, "exact emitted owner/method {owner}::{method}");
    found[0]
}

#[test]
fn authentic_source_getter_result_is_native_stream_source_without_erasing_calls() {
    let translation = crate::translate_source(r#"
import java.util.Collection;
import java.util.Comparator;
class SinceEntry {
    private final String since;
    static int calls;
    SinceEntry(String value) { since = value; }
    String getSince() { calls++; return since; }
}
class SinceHolder {
    private final Collection<SinceEntry> entries;
    static int calls;
    SinceHolder(Collection<SinceEntry> values) { entries = values; }
    Collection<SinceEntry> getOptions() { calls++; return entries; }
}
class SourceGetterExtremaProbe {
    static int run(SinceHolder holder) {
        int minLen = 5;
        return holder.getOptions().stream()
            .map(o -> o.getSince() == null ? minLen : o.getSince().length())
            .max(Integer::compareTo).orElse(minLen);
    }
}
"#);
    let run = owner_method(&translation.rust, "SourceGetterExtremaProbe", "run");
    assert!(run.contains("java_stream_extremum_by_result"), "{run}");
    assert!(!run.contains(".max(Integer::compare_to)"), "{run}");
    assert!(!run.contains("compile_error!"), "{run}");
    assert_eq!(run.matches("get_options").count(), 1, "the SOURCE factory executes once: {run}");
    assert_eq!(run.matches("get_since").count(), 2, "preserve both original Java getter occurrences: {run}");
    assert!(run.contains("unwrap_or"), "genuine Optional fallback consumer: {run}");
    let getter = owner_method(&translation.rust, "SinceHolder", "get_options");
    assert!(getter.contains("calls") && getter.contains("entries"), "SOURCE body retained: {getter}");
}

#[test]
fn source_controlled_terminal_has_no_native_extremum_plan() {
    let parsed = crate::parser::parse_java_source(r#"
import java.util.Comparator;
import java.util.Optional;
class ShadowTerminal {
    int calls;
    Optional<Integer> max(Comparator<Integer> comparator) { calls++; return Optional.of(17); }
    Optional<Integer> run(Comparator<Integer> comparator) { return this.max(comparator); }
}
"#);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let owner = resolved.program.types.iter().find(|ty| ty.name == "ShadowTerminal").unwrap();
    let run = owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "run" => Some(method), _ => None,
    }).unwrap();
    let Stmt::Return(Some(expression)) = &run.body.as_ref().unwrap().statements[0] else { panic!("actual SOURCE return"); };
    let mut env = TypeEnv::new(); env.set_this_type(JavaType::Named { name: owner.name.clone(), args: vec![] });
    assert!(stream_call_is_source_implementation(expression, &env, &resolved.facts));
    assert!(build_stream_plan(expression, &env, &resolved.facts).is_none());
}

#[test]
fn source_collection_root_cut_stops_before_getter_but_not_before_source_operation() {
    let parsed = crate::parser::parse_java_source(r#"
import java.util.Collection;
import java.util.stream.Stream;
class FactoryCut {
    Collection<String> values() { return null; }
    Stream<String> map(java.util.function.Function<String,String> callback) { return null; }
    Stream<String> stream() { return null; }
    java.util.Optional<Integer> run() { return values().stream().map(s -> s.length()).max(Integer::compareTo); }
}
"#);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let owner = resolved.program.types.iter().find(|ty| ty.name == "FactoryCut").unwrap();
    let method = owner.members.iter().find_map(|member| match member { Member::Method(method) if method.name == "run" => Some(method), _ => None }).unwrap();
    let Stmt::Return(Some(terminal)) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual return"); };
    let Expr::Call { receiver: Some(chain), .. } = terminal else { panic!("max"); };
    let mut env = TypeEnv::new(); env.set_this_type(JavaType::Named { name: owner.name.clone(), args: vec![] });
    let cut = receiver_source_spec(chain).unwrap();
    assert!(!stream_chain_has_source_operation(chain, cut.expr, &env, &resolved.facts));
    assert!(stream_call_is_source_implementation(cut.expr, &env, &resolved.facts), "root remains SOURCE-owned");
    let plan = build_stream_plan(terminal, &env, &resolved.facts).expect("native stream over actual SOURCE collection");
    assert!(std::ptr::eq(plan.source().expr(), cut.expr));
    assert_eq!(plan.actual().java_ty(), Some(&JavaType::Named {
        name: "java.util.Optional".into(), args: vec![JavaType::Primitive(PrimitiveType::Int)],
    }), "the SOURCE item's numeric ternary maps to a scalar payload");
}

#[test]
fn source_named_stream_operations_are_opaque_native_result_roots() {
    let parsed = crate::parser::parse_java_source(r#"
import java.util.stream.Stream;
import java.util.function.Function;
import java.util.Optional;
class SourceStreams {
    static int calls;
    static Stream<Integer> stream() { calls++; return null; }
    static Stream<Integer> map(Function<Integer,Integer> mapper) { calls++; return null; }
}
class SourceStreamCaller {
    Optional<Integer> streamResult() { return SourceStreams.stream().max(Integer::compareTo); }
    Optional<Integer> mapResult() { return SourceStreams.map(x -> x).max(Integer::compareTo); }
}
"#);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let owner = resolved.program.types.iter().find(|ty| ty.name == "SourceStreamCaller").unwrap();
    let mut checked = 0;
    for method in owner.members.iter().filter_map(|member| match member { Member::Method(method) => Some(method), _ => None }) {
        let Some(body) = &method.body else { continue; };
        let Some(Stmt::Return(Some(terminal))) = body.statements.first() else { continue; };
        let Expr::Call { receiver: Some(root), .. } = terminal else { panic!("native terminal"); };
        let plan = build_stream_plan(terminal, &TypeEnv::new(), &resolved.facts).expect("actual SOURCE factory returns a native stream");
        assert!(std::ptr::eq(plan.source().expr(), root.as_ref()), "the full SOURCE method call must execute");
        assert!(plan.ops().is_empty(), "SOURCE map/stream body must not be synthesized as native operations");
        assert!(stream_call_is_source_implementation(root, &TypeEnv::new(), &resolved.facts));
        checked += 1;
    }
    assert_eq!(checked, 2, "both actual SOURCE producer methods are exercised");
}

#[test]
fn native_arrays_factory_source_cuts_follow_exact_argument_for_full_and_ranged_forms() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let mut env = TypeEnv::new();
    env.insert_local("values", JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))));
    for source in ["Arrays.stream(new int[]{1,2}).max()", "Arrays.stream(new double[]{1.0,2.0}).min()", "Arrays.stream(values,0,1).max()"] {
        let expression = crate::parser::parse_expr(source);
        let plan = build_stream_plan(&expression, &env, &facts).expect("selected native Arrays source argument");
        let Expr::Call { receiver: Some(factory), .. } = &expression else { panic!("terminal"); };
        let Expr::Call { args, .. } = factory.as_ref() else { panic!("factory"); };
        assert!(std::ptr::eq(plan.source().expr(), &args[0]), "{source}");
        assert!(!stream_chain_has_source_operation(factory, &args[0], &env, &facts), "{source}");
        assert_eq!(plan.source().range().is_some(), args.len() == 3);
    }
}

#[test]
fn produced_receiver_fallback_retains_scalar_physical_and_boxed_nominal_child() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let mut env = TypeEnv::new(); env.insert_local("values", JavaType::Array(Box::new(JavaType::String)));
    let expression = crate::parser::parse_expr("Arrays.stream(values).map(text -> text.length()).max(Integer::compareTo)");
    let plan = build_stream_plan(&expression, &env, &facts).unwrap();
    assert!(!plan.ops().is_empty());
    let receiver = plan.comparator_extremum_receiver().unwrap();
    let Expr::Call { receiver: Some(original_receiver), .. } = &expression else { panic!("terminal"); };
    assert!(std::ptr::eq(receiver, original_receiver.as_ref()));
    // This is the producer publication seam: a native mapper can produce i32
    // while the Java descriptor still says Stream<Integer>.
    let mut child = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
    child.retain_nominal_java_type(&JavaType::Named { name: "java.lang.Integer".into(), args: vec![] });
    let produced = crate::shape_projection::native_cursor_shape_with_element("java.util.stream.Stream", child);
    let unfused = plan.with_produced_comparator_source(&produced, &env, &facts, &crate::representation::RepresentationPlan::default()).unwrap();
    assert!(std::ptr::eq(unfused.source().expr(), receiver));
    assert!(unfused.ops().is_empty());
    assert_eq!(unfused.source_element().shape().java_ty, JavaType::Primitive(PrimitiveType::Int));
    assert_eq!(unfused.source_element().shape().nominal_java_type(), &JavaType::Named { name: "java.lang.Integer".into(), args: vec![] });
    assert_eq!(unfused.actual().java_ty(), Some(&JavaType::Named { name: "java.util.Optional".into(), args: vec![JavaType::Primitive(PrimitiveType::Int)] }));
}

#[test]
fn produced_receiver_fallback_preserves_retained_child_header_domain() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let mut env = TypeEnv::new(); env.insert_local("stream", crate::parser::parse_hierarchy_type("java.util.stream.Stream<byte[]>"));
    let expression = crate::parser::parse_expr("stream.max(compare)");
    let plan = build_stream_plan(&expression, &env, &facts).unwrap();
    let mut child = RustSlotShape::for_storage(JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte))));
    child.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    let produced = crate::shape_projection::native_cursor_shape_with_element("java.util.stream.Stream", child.clone());
    let unfused = plan.with_produced_comparator_source(&produced, &env, &facts, &crate::representation::RepresentationPlan::default()).unwrap();
    assert_eq!(unfused.source_element().shape().native_allocation, child.native_allocation);
    assert_eq!(unfused.source_element().shape().java_ty, child.java_ty);
}

#[test]
fn produced_receiver_fallback_does_not_grant_unknown_source_or_provider_carrier() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let mut env = TypeEnv::new(); env.insert_local("values", crate::parser::parse_hierarchy_type("java.util.stream.Stream<Integer>"));
    let expression = crate::parser::parse_expr("values.max(Integer::compareTo)");
    let plan = build_stream_plan(&expression, &env, &facts).unwrap();
    let representations = crate::representation::RepresentationPlan::default();
    for ty in [crate::parser::parse_hierarchy_type("foreign.Stream<Integer>"), JavaType::Unknown("unproved".into()), crate::parser::parse_hierarchy_type("java.util.List<Integer>")] {
        assert!(plan.with_produced_comparator_source(&RustSlotShape::for_storage(ty), &env, &facts, &representations).is_none());
    }
    let produced = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.util.stream.Stream<Integer>"));
    let mut provider = facts.clone();
    provider.hierarchy_overrides.push(crate::facts::HierarchyOverride { type_name: "java.util.stream.Stream".into(), strategy: crate::facts::HierarchyStrategy::ErasedObject, provenance: crate::facts::FactProvenance::UserOverride });
    assert!(plan.with_produced_comparator_source(&produced, &env, &provider, &representations).is_none());
    let source = crate::parser::parse_java_source("class Stream<T> {} ");
    let source = crate::resolve::resolve_program(&source.program, source.diagnostics);
    assert!(plan.with_produced_comparator_source(&produced, &env, &source.facts, &representations).is_none());
}
