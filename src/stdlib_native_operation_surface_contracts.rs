use super::*;
use crate::facts::{ExternalCrateConstructorMappingFact, ExternalRustResultFact};

const SOURCE: &str = r#"
import java.util.function.Function;
import java.util.function.UnaryOperator;
import java.util.function.IntUnaryOperator;
class SurfaceActor implements UnaryOperator<int[]> {
 public int[] apply(int[] values) { values[0]++; return values; }
}
class SurfaceProbe {
 static IntUnaryOperator keep(IntUnaryOperator callback) { return callback; }
 static boolean text() { return "ok".equals("ok"); }
 static Function<int[],int[]> unrelated(Function<int[],int[]> function) {
  return function.compose((int[] x)->x).andThen((int[] y)->y);
 }
 static Function<int[],int[]> selected(SurfaceActor actor,Function<int[],int[]> first) {
  return actor.compose(first);
 }
}
"#;

fn prepared(
    source: &str,
) -> (
    Program,
    crate::resolve::SourceSymbols,
    FactSet,
    RepresentationPlan,
) {
    let (program, symbols, facts) = crate::source_native_sam_view::contracts::prepared(source);
    let aliases = symbols.current_prepared_source_aliases(&program).unwrap();
    let representations = crate::representation::plan_representations_with_prepared_source_aliases(
        &program,
        &facts,
        Some(&aliases),
    );
    (program, symbols, facts, representations)
}

fn actor(program: &Program) -> &TypeDecl {
    program
        .types
        .iter()
        .find(|ty| ty.name == "SurfaceActor")
        .unwrap()
}

fn composition(
    facts: &FactSet,
    ty: &TypeDecl,
) -> crate::inherited_members::ExternalInheritedInstanceMethod {
    crate::inherited_members::external_inherited_instance_methods_for_type(ty, facts)
        .into_iter()
        .find(|method| method.method_name() == "compose" && method.arg_count() == 1)
        .expect("actual inherited builtin default")
}

fn support<'a>(
    program: &'a Program,
    symbols: &crate::resolve::SourceSymbols,
    facts: &'a FactSet,
    representations: &'a RepresentationPlan,
) -> ExternalApiFacadeSupport<'a> {
    let selected = crate::source_native_sam_view::Selected::select(
        &JavaType::Named {
            name: "SurfaceActor".into(),
            args: vec![],
        },
        program,
        symbols,
        facts,
        &[],
    )
    .expect("original SOURCE native SAM");
    ExternalApiFacadeSupport {
        native_definition_universe: Some((facts, representations)),
        source_native_composition_views: Some((program, vec![selected])),
        ..ExternalApiFacadeSupport::default()
    }
}

// Emission assertions select the exact owner's inherent implementation.
fn owner_impl<'a>(rust: &'a str, header: &str) -> &'a str {
    let start = rust
        .find(header)
        .unwrap_or_else(|| panic!("missing {header}: {rust}"));
    let remaining = &rust[start..];
    &remaining[..remaining.find("\n}").expect("inherent impl end") + 2]
}

#[test]
fn original_native_defaults_and_callback_definitions_do_not_receive_global_name_stubs() {
    let mut facts = FactSet::default();
    facts.java_string_identity_representation = true;
    let translated = crate::translate_source_with_facts(SOURCE, &facts);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let rust = &translated.rust;
    assert!(
        !rust.contains("UnaryOperator.compose is not modelled"),
        "{rust}"
    );
    assert!(
        !rust.contains("UnaryOperator.andThen is not modelled"),
        "{rust}"
    );
    assert!(
        owner_impl(rust, "impl SurfaceActor {").contains("pub fn apply"),
        "{rust}"
    );
    let probe = owner_impl(rust, "impl SurfaceProbe {");
    assert!(
        probe.contains("pub fn unrelated") && probe.contains("pub fn selected"),
        "{probe}"
    );
    assert!(
        probe.contains("from_shared_fallible_fn"),
        "real selected composition: {probe}"
    );
    for header in ["impl IntUnaryOperator {", "impl<T0> UnaryOperator<T0> {"] {
        assert!(
            !owner_impl(rust, header).contains("pub fn equals"),
            "{rust}"
        );
    }
}

#[test]
fn source_composition_surface_requires_current_original_default_and_backend() {
    let (program, symbols, facts, representations) = prepared(SOURCE);
    let inherited = composition(&facts, actor(&program));
    let selected = support(&program, &symbols, &facts, &representations);
    assert!(selected.source_owns_selected_native_composition_surface(
        &facts,
        &representations,
        actor(&program),
        &inherited
    ));
    let legacy = ExternalApiFacadeSupport {
        native_definition_universe: Some((&facts, &representations)),
        ..Default::default()
    };
    assert!(!legacy.source_owns_selected_native_composition_surface(
        &facts,
        &representations,
        actor(&program),
        &inherited
    ));
    let mut detached = actor(&program).clone();
    detached
        .members
        .iter_mut()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "apply" => Some(method),
            _ => None,
        })
        .unwrap()
        .return_type = JavaType::Void;
    assert!(!selected.source_owns_selected_native_composition_surface(
        &facts,
        &representations,
        &detached,
        &inherited
    ));
    for owner in [
        "SurfaceActor",
        "java.util.function.UnaryOperator",
        "java.util.function.Function",
    ] {
        for provenance in [
            FactProvenance::UserOverride,
            FactProvenance::ExternalLibraryPack,
        ] {
            let mut replaced = facts.clone();
            replaced
                .external_rust_result_facts
                .push(ExternalRustResultFact {
                    receiver_type: Some(owner.into()),
                    method_name: "compose".into(),
                    arg_count: Some(1),
                    returns_result: true,
                    provenance,
                });
            let current = ExternalApiFacadeSupport {
                native_definition_universe: Some((&replaced, &representations)),
                source_native_composition_views: selected.source_native_composition_views.clone(),
                ..Default::default()
            };
            assert!(
                !current.source_owns_selected_native_composition_surface(
                    &replaced,
                    &representations,
                    actor(&program),
                    &inherited
                ),
                "{owner} {provenance:?}"
            );
        }
    }
    // The real override remains in the original declaration inventory. This
    // negative selects facade ownership, not wildcard invocation inference.
    let overridden = SOURCE.replace("public int[] apply(int[] values)",
        "public <V> Function<V,int[]> compose(Function<? super V,? extends int[]> first) { return x -> new int[0]; } public int[] apply(int[] values)")
        .replace("return actor.compose(first);", "return null;");
    let (program, symbols, facts, representations) = prepared(&overridden);
    let selected = support(&program, &symbols, &facts, &representations);
    assert!(
        !selected.source_owns_selected_native_composition_surface(
            &facts,
            &representations,
            actor(&program),
            &composition(&facts, actor(&program))
        ),
        "a real SOURCE override is not a builtin default"
    );
}

#[test]
fn callback_object_surface_suppression_requires_admitted_current_definition_and_operation() {
    let facts = rust_stdlib_signature_facts();
    let representations = RepresentationPlan::default();
    let mut selected = ExternalApiFacadeSupport {
        native_definition_universe: Some((&facts, &representations)),
        ..Default::default()
    };
    let ty = JavaType::Named {
        name: "java.util.function.IntUnaryOperator".into(),
        args: vec![],
    };
    assert!(!selected.native_functional_owns_object_equality_surface("IntUnaryOperator", &facts));
    selected.add_native_functional_definition(&ty);
    assert!(selected.native_functional_owns_object_equality_surface("IntUnaryOperator", &facts));
    let scope = BTreeSet::from(["IntUnaryOperator".into()]);
    assert!(!native_functional_default_object_equality_family(
        &ty,
        &facts,
        &representations,
        &scope,
        &scope
    ));
    assert!(!native_functional_default_object_equality_family(
        &JavaType::Named {
            name: "foreign.IntUnaryOperator".into(),
            args: vec![]
        },
        &facts,
        &representations,
        &BTreeSet::new(),
        &BTreeSet::new()
    ));
    for owner in ["java.util.function.IntUnaryOperator", "java.lang.Object"] {
        for provenance in [
            FactProvenance::UserOverride,
            FactProvenance::ExternalLibraryPack,
        ] {
            let mut replaced = facts.clone();
            replaced
                .external_rust_result_facts
                .push(ExternalRustResultFact {
                    receiver_type: Some(owner.into()),
                    method_name: "equals".into(),
                    arg_count: Some(1),
                    returns_result: true,
                    provenance,
                });
            let current = ExternalApiFacadeSupport {
                native_definition_universe: Some((&replaced, &representations)),
                native_definitions: selected.native_definitions.clone(),
                ..Default::default()
            };
            assert!(
                !current
                    .native_functional_owns_object_equality_surface("IntUnaryOperator", &replaced),
                "{owner} {provenance:?}"
            );
        }
    }
    let mut replaced = facts.clone();
    replaced
        .external_crate_constructor_mapping_facts
        .push(ExternalCrateConstructorMappingFact {
            pack_name: None,
            type_name: "java.util.function.IntUnaryOperator".into(),
            arg_count: 0,
            rust_type_name: Some("IntUnaryOperator".into()),
            rust_name: "new".into(),
            provenance: FactProvenance::ExternalLibraryPack,
        });
    assert!(!native_functional_default_object_equality_family(
        &ty,
        &replaced,
        &representations,
        &BTreeSet::new(),
        &BTreeSet::new()
    ));
    let (program, _, source_facts, source_reps) =
        prepared("class IntUnaryOperator { boolean equals(Object value) { return true; } }");
    assert!(!program.types.is_empty());
    assert!(!native_functional_default_object_equality_family(
        &JavaType::Named {
            name: "IntUnaryOperator".into(),
            args: vec![]
        },
        &source_facts,
        &source_reps,
        &BTreeSet::new(),
        &BTreeSet::new()
    ));
}

#[test]
fn actual_native_callback_equals_is_explicitly_refused_without_stealing_source_override() {
    let source = r#"
import java.util.function.IntUnaryOperator;
class SourceEquals implements IntUnaryOperator {
 static int calls;
 public int applyAsInt(int value) { return value; }
 public boolean equals(Object other) { calls++; return false; }
}
class CallbackEqualsProbe {
 static boolean selfEqual(IntUnaryOperator callback) { return callback.equals(callback); }
 static boolean alias(IntUnaryOperator callback) { IntUnaryOperator alias=callback; return alias.equals(callback); }
 static boolean absent(IntUnaryOperator callback) { return callback.equals(null); }
 static boolean distinct(IntUnaryOperator callback,IntUnaryOperator other) { return callback.equals(other); }
 static boolean hidden() { IntUnaryOperator callback=new SourceEquals(); return callback.equals(callback); }
 // Literal null resolves on the preserved producer; ordinary Object-valued
 // arguments have a separate preexisting formal-conversion gap.
 static boolean direct(SourceEquals callback) { return callback.equals(null); }
 static boolean identity(IntUnaryOperator callback) { return callback==callback; }
}
"#;
    let (program, _, _, _) = prepared(source);
    let direct = program
        .types
        .iter()
        .find(|owner| owner.name == "CallbackEqualsProbe")
        .unwrap()
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "direct" => Some(method),
            _ => None,
        })
        .unwrap();
    let Stmt::Return(Some(Expr::Call {
        resolved: Some(call),
        ..
    })) = &direct.body.as_ref().unwrap().statements[0]
    else {
        panic!("resolved original SOURCE equals")
    };
    assert_eq!(call.declaring_type, "SourceEquals");
    assert_eq!(call.arg_target_types.len(), 1);
    // Raw lexical binding may keep Object unresolved without a classpath
    // declaration lease. This control proves the exact SOURCE callee/body,
    // not a native virtual-Object capability; native views still refuse below.
    let source_equals = program
        .types
        .iter()
        .find(|owner| owner.name == "SourceEquals")
        .unwrap()
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "equals" => Some(method),
            _ => None,
        })
        .unwrap();
    let original = source_equals
        .original_type_context
        .as_ref()
        .unwrap()
        .named_declaration_at(source_equals.span, "method_declaration")
        .unwrap();
    assert_eq!(original.original_name(), "equals");
    assert_eq!(call.return_type, source_equals.return_type);
    assert_eq!(call.arg_target_types.len(), source_equals.params.len());
    assert_eq!(
        call.rust_name,
        crate::java_signature::source_method_rust_name(source_equals)
    );
    let translated = crate::translate_source(source);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let owner = owner_impl(&translated.rust, "impl CallbackEqualsProbe {");
    let method = |name: &str| {
        let start = owner.find(&format!("pub fn {name}(")).unwrap();
        let rest = &owner[start..];
        &rest[..rest.find("\n    pub fn ").unwrap_or(rest.len())]
    };
    for name in ["self_equal", "alias", "absent", "distinct", "hidden"] {
        let body = method(name);
        assert!(
            body.contains("compile_error!") && body.contains("original virtual dispatch metadata"),
            "{name}: {body}"
        );
        assert!(
            !body.contains(".equals("),
            "no missing-method fallback: {body}"
        );
    }
    assert!(
        !method("direct").contains("original virtual dispatch metadata"),
        "{owner}"
    );
    assert!(
        !method("direct").contains("compile_error!") && method("direct").contains("equals"),
        "{owner}"
    );
    assert!(
        !method("identity").contains("original virtual dispatch metadata"),
        "{owner}"
    );
    assert!(!owner_impl(&translated.rust, "impl IntUnaryOperator {").contains("pub fn equals"));
}
