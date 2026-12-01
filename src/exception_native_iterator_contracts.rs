use super::*;

const SOURCE: &str = r#"
import java.util.Iterator;
import java.util.function.Supplier;
import java.util.stream.Stream;
class Pending {
 static boolean pending(Iterator<String> cursor){return cursor.hasNext();}
 static boolean relay(Iterator<String> cursor){return pending(cursor);}
 static Iterator<String> acquire(Stream<String> source){return source.iterator();}
 static boolean caught(Supplier<String> source,IllegalStateException failure){
  Iterator<String> cursor=acquire(Stream.generate(source));
  try {return relay(cursor);}
  catch(IllegalStateException actual){return actual==failure;}
 }
 static boolean actualSupplierFailure(){
  IllegalStateException failure=new IllegalStateException("supplier");
  int[] calls={0};
  Supplier<String> source=()->{calls[0]++;throw failure;};
  boolean caught=caught(source,failure);
  if(calls[0]!=1)throw new AssertionError();
  return caught;
 }
}
"#;

#[test]
fn checked_native_iterator_effect_reaches_source_helpers_and_catch_dispatch() {
    let (program, facts, reps, _, _, signatures) =
        crate::lower::publication_test_planning_context_with_signatures(
            vec![("Pending.java", SOURCE)],
            "Pending",
            "pending",
        );
    let graph = crate::usage::build_call_graph_with_facts(program, facts);
    let plan = plan_program_fallibility_with_cast_context(
        program,
        &graph,
        facts,
        Some(signatures),
        Some(reps),
    );
    let owner = program
        .types
        .iter()
        .find(|ty| ty.name == "Pending")
        .unwrap();
    for name in ["pending", "acquire"] {
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap();
        let effect = plan
            .callable(&CallableKey::source_method_for_type(owner, method))
            .unwrap();
        assert!(
            effect.returns_result()
                && effect
                    .reasons()
                    .contains(&FallibilityReason::IteratorProtocolThrow),
            "{name}: checked native effect must not depend on an incidental nullable receiver: {effect:?}"
        );
    }
    let relay = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "relay" => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(plan.returns_result(&CallableKey::source_method_for_type(owner, relay)));
    let text = crate::lower::publication_test_lower_owner(
        vec![("Pending.java", SOURCE)],
        "Pending",
        "pending",
        "Pending",
    );
    // This helper emits the SOURCE owner only, so runtime helpers cannot
    // accidentally satisfy a common method-name assertion.
    let pending = text
        .split("pub fn pending(")
        .nth(1)
        .expect("SOURCE pending method")
        .split("pub fn relay(")
        .next()
        .unwrap();
    assert!(
        pending.contains("Result<bool, JavaException>") && pending.contains("has_next_result()?"),
        "{pending}"
    );
    let relay = text
        .split("pub fn relay(")
        .nth(1)
        .unwrap()
        .split("pub fn acquire(")
        .next()
        .unwrap();
    assert!(
        relay.contains("Result<bool, JavaException>")
            && relay.contains("Pending::pending(")
            && relay.contains("?"),
        "{relay}"
    );
    let acquire = text
        .split("pub fn acquire(")
        .nth(1)
        .unwrap()
        .split("pub fn caught(")
        .next()
        .unwrap();
    assert!(
        acquire.contains("iterator_result()?") && acquire.contains("JavaException"),
        "{acquire}"
    );
    let caught = text
        .split("pub fn caught(")
        .nth(1)
        .unwrap()
        .split("pub fn actual_supplier_failure(")
        .next()
        .unwrap();
    assert!(
        caught.contains("Pending::relay(")
            && caught.contains("IllegalStateException")
            && caught.contains("java_reference_equals"),
        "{caught}"
    );
    // Inspect the selected SOURCE call path. The separately generated
    // Display adapter has its own formatting exception policy.
    for body in [pending, relay, acquire, caught] {
        assert!(
            !body.contains(".has_next()")
                && !body.contains("uncaught Java exception")
                && !body.contains("compile_error!"),
            "SOURCE supplier failure must reach catch, not a panic wrapper: {body}"
        );
    }
}

fn effect(source: &str, ty: JavaType, supplied: &FactSet) -> bool {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let external = crate::effective_external_facts_with_stdlib(supplied, None);
    let symbols = crate::resolve::source_symbols_from_program(&parsed.program);
    let resolved = crate::resolve::resolve_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &external,
    );
    let owner = resolved.program.types.last().unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "probe" => Some(method),
            _ => None,
        })
        .unwrap();
    let mut env = crate::expr_shape::ShapeEnv::new();
    for (index, name) in method.type_params.iter().enumerate() {
        env.insert_type_param_declaration(
            name.clone(),
            method.type_param_bounds.get(index).cloned().flatten(),
        );
    }
    env.insert_local("cursor", ty);
    let signatures = crate::signature::SignaturePlan::default();
    // Resolution publishes SOURCE facts, not the external input catalogue.
    // Use the same combined model as the production analysis/lowering path.
    let mut facts = external;
    facts.extend_from(resolved.facts.clone());
    assert!(supplied.external_rust_result_facts.iter().all(|row|
        facts.external_rust_result_facts.contains(row)));
    let ctx =
        crate::expr_shape::ExprShapeContext::new(Some(&signatures), None, Some(&facts));
    block_has_unhandled_checked_native_iterator(
        method.body.as_ref().unwrap(),
        &env,
        ctx,
        &[],
        &signatures,
    )
}

#[test]
fn checked_native_iterator_effect_uses_selected_standard_owner_backend_and_handlers() {
    let standard = "import java.util.Iterator; class P {static boolean probe(Iterator<String> cursor){return cursor.hasNext();}}";
    let ty = crate::parser::parse_hierarchy_type("java.util.Iterator<String>");
    assert!(effect(standard, ty.clone(), &FactSet::default()));
    assert!(!effect(
        "class Iterator {boolean hasNext(){return false;}} class P {static boolean probe(Iterator cursor){return cursor.hasNext();}}",
        crate::parser::parse_hierarchy_type("Iterator"),
        &FactSet::default()
    ));
    assert!(!effect(
        "class P {static boolean probe(foreign.Iterator cursor){return cursor.hasNext();}}",
        crate::parser::parse_hierarchy_type("foreign.Iterator"),
        &FactSet::default()
    ));
    assert!(!effect(
        "class P {static <Iterator extends java.util.Iterator<String>> boolean probe(Iterator cursor){return cursor.hasNext();}}",
        crate::parser::parse_hierarchy_type("Iterator"),
        &FactSet::default()
    ));
    let caught = "import java.util.Iterator; class P {static boolean probe(Iterator<String> cursor){try{return cursor.hasNext();}catch(Throwable handled){return false;}}}";
    assert!(!effect(caught, ty.clone(), &FactSet::default()));
    for provenance in [
        crate::facts::FactProvenance::UserOverride,
        crate::facts::FactProvenance::ExternalLibraryPack,
    ] {
        let mut facts = FactSet::default();
        facts
            .external_rust_result_facts
            .push(crate::facts::ExternalRustResultFact {
                receiver_type: Some("java.util.Iterator".into()),
                method_name: "hasNext".into(),
                arg_count: Some(0),
                returns_result: false,
                provenance,
            });
        assert!(
            !effect(standard, ty.clone(), &facts),
            "selected backend replacement: {provenance:?}"
        );
    }
}
