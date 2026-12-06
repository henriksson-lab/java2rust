use super::*;
use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};

const SOURCE: &str = r#"
abstract class Base extends java.nio.charset.Charset {
    Base(String name, String[] aliases) {
        super(name, aliases);
        try { } catch (java.lang.RuntimeException ignored) { }
    }
}
class Known extends Base {
    Known(String name) { super(name, null); }
    Known() { this("custom"); }
    public boolean contains(java.nio.charset.Charset other) { return other == this; }
    public java.nio.charset.CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
    public java.nio.charset.CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
}
class ImplicitDescendant extends Known { }
class P {
    static Known run() { return new Known(); }
    static Known forward() { return run(); }
    static ImplicitDescendant implicit() { return new ImplicitDescendant(); }
    static Known runtimeCatch() {
        try { return new Known(); } catch (java.lang.RuntimeException handled) { return null; }
    }
    static Known bothCatch() {
        try { return new Known(); }
        catch (java.lang.NullPointerException | java.nio.charset.IllegalCharsetNameException handled) { return null; }
    }
    static Known npeCatch() {
        try { return new Known(); } catch (java.lang.NullPointerException handled) { return null; }
    }
}
"#;

struct Fixture {
    root: std::path::PathBuf,
    program: Program,
    facts: FactSet,
    representations: crate::representation::RepresentationPlan,
    prepared: PreparedOriginalTypeReplay,
    symbols: crate::resolve::SourceSymbols,
}
impl Drop for Fixture {
    fn drop(&mut self) { std::fs::remove_dir_all(&self.root).unwrap(); }
}
fn owned_fixture(source: &str) -> Fixture {
    let root = std::env::temp_dir().join(format!("charset-constructor-effects-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("P.java");
    std::fs::write(&path, source).unwrap();
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let original = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME").map(std::path::PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap());
    let context = original.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut parsed.program, source)], Some(OriginalTypeContextBinding {
            context: &context, units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
        }),
    ).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = receipt.seal_prepared(&parsed.program, &[&parsed.program], PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(prepared.namespace(), prepared.clone()).unwrap();
    let mut input = FactSet::default();
    input.java_string_identity_representation = true;
    let mut facts = crate::effective_external_facts_with_stdlib(&input, None);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        prepared.namespace(), crate::diagnostics::DiagnosticBag::new(), &symbols, &facts,
    );
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let representations = crate::representation::plan_representations(&resolved.program, &facts);
    Fixture { root, program: resolved.program, facts, representations, prepared, symbols }
}
fn owner<'a>(fixture: &'a Fixture, name: &str) -> &'a TypeDecl {
    fixture.program.types.iter().find(|ty| ty.name == name).unwrap()
}
fn constructor_keys(fixture: &Fixture, name: &str) -> Vec<CallableKey> {
    let ty = owner(fixture, name);
    ty.members.iter().filter_map(|member| match member {
        Member::Constructor(constructor) => Some(CallableKey::source_constructor_for_type(ty, constructor)), _ => None,
    }).collect()
}

#[test]
fn owned_charset_super_validation_is_seeded_outside_constructor_body_catches() {
    let fixture = owned_fixture(SOURCE);
    let seeds = callables(&fixture.program, &fixture.facts, Some(&fixture.representations), Some(&fixture.prepared));
    assert_eq!(seeds, constructor_keys(&fixture, "Base"),
        "only the actual native superclass edge seeds this effect; the empty body catch cannot handle super");
    let graph = crate::usage::build_call_graph_with_source_callback_symbols(
        &fixture.program, &fixture.facts, None, &fixture.symbols,
    );
    let plan = plan_program_fallibility_with_constructor_context(&fixture.program, &graph,
        &fixture.facts, None, Some(&fixture.representations), Some(&fixture.prepared));
    let effect = plan.callable(&seeds[0]).unwrap();
    assert!(effect.returns_result());
    assert!(effect.reasons().contains(&FallibilityReason::NativeCharsetConstructorValidationThrow),
        "an unrelated initialization failure cannot satisfy the constructor-effect regression: {effect:?}");
}

#[test]
fn charset_validation_result_propagates_through_source_super_this_new_and_callers() {
    let fixture = owned_fixture(SOURCE);
    let graph = crate::usage::build_call_graph_with_source_callback_symbols(
        &fixture.program, &fixture.facts, None, &fixture.symbols,
    );
    assert!(graph.edges().iter().any(|edge| edge.kind() == crate::usage::CallGraphEdgeKind::ConstructorDelegationThis));
    assert!(graph.edges().iter().any(|edge| edge.kind() == crate::usage::CallGraphEdgeKind::ConstructorDelegationSuper));
    let descendant = owner(&fixture, "ImplicitDescendant");
    assert!(crate::constructor_targets::admits_implicit(descendant));
    let implicit_key = CallableKey::constructor_identity(descendant.name.clone(), "new");
    let known = owner(&fixture, "Known");
    let known_default = known.members.iter().find_map(|member| match member {
        Member::Constructor(constructor) if constructor.params.is_empty() =>
            Some(CallableKey::source_constructor_for_type(known, constructor)),
        _ => None,
    }).unwrap();
    assert!(graph.nodes().contains(&implicit_key));
    assert!(graph.edges().iter().any(|edge| edge.caller() == &implicit_key
        && edge.callee() == &known_default
        && edge.kind() == crate::usage::CallGraphEdgeKind::ConstructorDelegationSuper),
        "actual implicit default constructor must retain the selected Known superclass dependency");
    let plan = plan_program_fallibility_with_constructor_context(&fixture.program, &graph,
        &fixture.facts, None, Some(&fixture.representations), Some(&fixture.prepared));
    for key in constructor_keys(&fixture, "Known") {
        let effect = plan.callable(&key).unwrap();
        assert!(effect.returns_result() && effect.reasons().contains(&FallibilityReason::PropagatedFromCallee), "{key:?}: {effect:?}");
    }
    let implicit_effect = plan.callable(&implicit_key).unwrap();
    assert!(implicit_effect.returns_result()
        && implicit_effect.reasons().contains(&FallibilityReason::PropagatedFromCallee),
        "implicit descendant must propagate the base validation Result: {implicit_effect:?}");
    let caller = owner(&fixture, "P");
    for member in &caller.members {
        let Member::Method(method) = member else { continue; };
        let key = CallableKey::source_method_for_type(caller, method);
        if method.name == "implicit" {
            assert!(graph.edges().iter().any(|edge| edge.caller() == &key && edge.callee() == &implicit_key),
                "the actual new expression must reach the implicit default constructor");
        }
        assert!(plan.callable(&key).unwrap().returns_result(), "{key:?}");
    }
    // runtimeCatch/bothCatch intentionally retain a conservative Result ABI.
    // Catch execution uses ordinary lowering; this test does not claim exact
    // typed discharge of the two possible unchecked validation exceptions.
}

#[test]
fn charset_validation_seeds_refuse_unowned_changed_source_and_replaced_backends() {
    let fixture = owned_fixture(SOURCE);
    assert!(callables(&fixture.program, &fixture.facts, Some(&fixture.representations), None).is_empty());
    let mut replaced = fixture.facts.clone();
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.nio.charset.Charset".into(), rust_type_name: "ForeignCharset".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(callables(&fixture.program, &replaced, Some(&fixture.representations), Some(&fixture.prepared)).is_empty());
    let mut changed = fixture.program.clone();
    let base = changed.types.iter_mut().find(|ty| ty.name == "Base").unwrap();
    let constructor = base.members.iter_mut().find_map(|member| match member {
        Member::Constructor(constructor) => Some(constructor), _ => None,
    }).unwrap();
    constructor.body.as_mut().unwrap().statements.push(Stmt::Return(None));
    assert!(callables(&changed, &fixture.facts, Some(&fixture.representations), Some(&fixture.prepared)).is_empty());
    let source = owned_fixture("class Charset { Charset(String name, String[] aliases) {} } class Known extends Charset { Known() { super(\"custom\", null); } } class P {}");
    assert!(callables(&source.program, &source.facts, Some(&source.representations), Some(&source.prepared)).is_empty(),
        "a SOURCE constructor of the same leaf name is not native validation");
}
