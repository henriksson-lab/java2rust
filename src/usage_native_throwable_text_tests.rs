//! Intrinsic demand belongs to the executing original callback, not creation.
//! Runtime nullable-text/exception parity is verified by separate native probes.
use super::*;

fn prepared(
    source: &str,
) -> (
    std::path::PathBuf,
    Program,
    FactSet,
    crate::resolve::SourceSymbols,
) {
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let root = std::env::temp_dir().join(format!(
        "usage-throwable-text-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("P.java");
    std::fs::write(&path, source).unwrap();
    let original = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA_HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let context = original
        .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let receipt =
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, source)],
            Some(OriginalTypeContextBinding {
                context: &context,
                units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
            }),
        )
        .unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let replay = receipt
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(
        replay.namespace(),
        replay.clone(),
    )
    .unwrap();
    let facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        replay.namespace(),
        crate::diagnostics::DiagnosticBag::new(),
        &symbols,
        &facts,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    (root, resolved.program, facts, symbols)
}

#[test]
fn selected_text_markers_keep_actual_deferred_nullable_void_and_native_lambda_keys() {
    let source = r#"
        import java.util.function.Supplier;
        interface Text { String get(); }
        interface Action { void run(); }
        class Shadow { static class Throwable extends RuntimeException {} }
        class P {
            static Text text(java.lang.Throwable value) { return () -> value.getLocalizedMessage(); }
            static Action action(java.lang.Throwable value) { return () -> { value.getMessage(); }; }
            static Supplier<String> nativeText(java.lang.Throwable value) { return () -> value.getMessage(); }
            static Text narrow(java.lang.Throwable value) {
                return () -> { try { return value.getMessage(); } catch (Exception caught) { return null; } };
            }
            static Text npe(java.lang.Throwable value) {
                return () -> { try { return value.getMessage(); } catch (NullPointerException caught) { return null; } };
            }
            static Text caught(java.lang.Throwable value) {
                return () -> { try { return value.getMessage(); } catch (java.lang.Throwable caught) { return null; } };
            }
            static Text sourceCatch(java.lang.Throwable value) {
                return () -> { try { return value.getMessage(); } catch (Shadow.Throwable caught) { return null; } };
            }
            static Text creatorCatch(java.lang.Throwable value) {
                try { return () -> value.getMessage(); } catch (java.lang.Throwable caught) { return null; }
            }
        }
    "#;
    let (root, program, facts, symbols) = prepared(source);
    let graph = build_call_graph_with_source_callback_symbols(&program, &facts, None, &symbols);
    let lease = graph
        .validate_source_lambda_sites(&program)
        .expect("actual original source frame");
    let owner = program.types.iter().find(|ty| ty.name == "P").unwrap();
    for (name, marked) in [
        ("text", true),
        ("action", true),
        ("nativeText", true),
        ("narrow", true),
        ("npe", true),
        ("caught", false),
        ("sourceCatch", true),
        ("creatorCatch", true),
    ] {
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap();
        let creator = CallableKey::source_method_for_type(owner, method);
        let mut bodies = Vec::new();
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
            if let Expr::Lambda { body, .. } = expr {
                bodies.push(body.clone());
            }
        });
        assert_eq!(bodies.len(), 1, "one actual lambda in {name}");
        // Ask the lease for the actual allocation, never the equal clone above.
        let mut actual_key = None;
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
            if let Expr::Lambda { body, .. } = expr {
                actual_key = lease.source_lambda_callable(body, &creator).cloned();
            }
        });
        let callback = actual_key.expect("original lambda owns an exact graph key");
        assert!(
            matches!(&callback, CallableKey::Lambda { owner, .. } if owner.as_ref() == &creator)
        );
        assert_eq!(
            graph.native_throwable_text_calls().contains(&callback),
            marked,
            "{name}"
        );
        assert!(
            !graph.native_throwable_text_calls().contains(&creator),
            "creating {name} must not execute its deferred callback"
        );
        assert!(!graph.is_eager_source_callback_body(&callback));
        if name == "nativeText" {
            assert!(
                !graph
                    .synthetic_callable_bodies()
                    .any(|(key, _, _)| key == &callback),
                "native returned Supplier has no typed payload; marker must not require one"
            );
        } else {
            assert!(
                graph
                    .synthetic_callable_bodies()
                    .any(|(key, _, _)| key == &callback)
            );
        }
    }
    let raw = crate::parser::parse_java_source(source);
    assert!(
        build_call_graph_with_facts(&raw.program, &facts)
            .native_throwable_text_calls()
            .is_empty(),
        "spelled getter calls without original selected annotations grant no intrinsic marker"
    );
    let mut replaced = facts.clone();
    replaced
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Throwable".into(),
            rust_type_name: "JavaException".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(
        build_call_graph_with_source_callback_symbols(&program, &replaced, None, &symbols)
            .native_throwable_text_calls()
            .is_empty(),
        "even same-Rust backend substitution vetoes selected native text markers"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn callback_root_catch_requires_native_owner_and_rejects_narrow_shadow_and_backend() {
    let facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    let env = TypeEnv::new();
    let caught = |name: &str, env: &TypeEnv, facts: &FactSet| {
        native_throwable_text_callback_is_caught(
            &[crate::parser::parse_hierarchy_type(name)],
            env,
            facts,
        )
    };
    for name in ["Throwable", "java.lang.Throwable"] {
        assert!(caught(name, &env, &facts), "{name}");
    }
    for name in [
        "Exception",
        "java.lang.Exception",
        "RuntimeException",
        "Error",
        "NullPointerException",
        "foreign.Throwable",
        "Shadow.Throwable",
    ] {
        assert!(!caught(name, &env, &facts), "{name}");
    }
    let mut binder = env.clone();
    binder.insert_type_param_declaration("Throwable", None);
    assert!(!caught("Throwable", &binder, &facts));
    let mut source = facts.clone();
    let mut capability = source.type_capability_overrides.first().unwrap().clone();
    capability.type_name = "shadow.Throwable".into();
    capability.provenance = crate::facts::FactProvenance::ParsedSource;
    source.type_capability_overrides.push(capability.clone());
    let mut source_env = env.clone();
    source_env.insert_static_type_alias("Throwable", "shadow.Throwable");
    assert!(!caught("Throwable", &source_env, &source));
    assert!(caught("java.lang.Throwable", &source_env, &source));
    // An unnamed-package SOURCE type also cannot replace a different,
    // fully qualified java.base declaration through external leaf aliases.
    capability.type_name = "Throwable".into();
    source.type_capability_overrides.push(capability.clone());
    assert!(!caught("Throwable", &env, &source));
    assert!(caught("java.lang.Throwable", &env, &source));
    // An exact SOURCE declaration at that owner is a different contract.
    capability.type_name = "java.lang.Throwable".into();
    source.type_capability_overrides.push(capability);
    assert!(!caught("java.lang.Throwable", &env, &source));
    let mut replaced = facts.clone();
    replaced
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Throwable".into(),
            rust_type_name: "JavaException".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(!caught("java.lang.Throwable", &env, &replaced));
}

#[test]
fn selected_nullable_text_results_flow_through_native_callback_signatures_and_storage() {
    let source = r#"
        import java.util.function.Supplier;
        import java.util.function.Function;
        import java.util.function.IntSupplier;
        import java.util.Objects;
        class P {
            Supplier<String> stored;
            String reference;
            static Supplier<String> direct(Throwable value) { return () -> value.getLocalizedMessage(); }
            static Supplier<String> block(Throwable value) { return () -> { return value.getMessage(); }; }
            static Supplier<String> cast(Throwable value) { return () -> (String) value.getMessage(); }
            static Supplier<String> nestedCast(Throwable value) { return () -> (String)(Object) value.getMessage(); }
            static Supplier<String> castConcat(Throwable value) { return () -> (String)("prefix" + value.getMessage()); }
            static Supplier<String> castRequired(Throwable value) { return () -> (String) Objects.requireNonNull(value.getMessage()); }
            static Supplier<String> alias(Throwable value) {
                Supplier<String> original = () -> value.getMessage();
                Supplier<String> forwarded = original;
                return forwarded;
            }
            static Function<Integer,String> function(Throwable value) { return ignored -> value.getMessage(); }
            void assign(Throwable value) { stored = () -> value.getMessage(); }
            Supplier<String> fieldRead() { return stored; }
            Supplier<String> referenceField() { return () -> reference; }
            static Supplier<String> literal() { return () -> "required"; }
            static Supplier<String> concat(Throwable value) { return () -> "prefix" + value.getMessage(); }
            static Supplier<String> required(Throwable value) { return () -> Objects.requireNonNull(value.getMessage()); }
            static IntSupplier primitive() { return () -> 7; }
            static String consume(Throwable value) { return direct(value).get(); }
        }
    "#;
    let (root, program, mut facts, symbols) = prepared(source);
    facts.java_string_identity_representation = true;
    let semantic = crate::semantic_analysis::analyze_program_with_config_and_source_symbols(
        &program,
        &facts,
        &FactSet::default(),
        crate::semantic_analysis_config_from_facts(&facts),
        &symbols,
    );
    let representations = crate::representation::plan_representations(&program, &semantic.facts);
    let signatures = crate::signature::solve_signatures_with_facts(
        &program,
        &representations,
        &semantic.usage,
        &semantic.facts,
    );
    let owner = program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = |name: &str| {
        owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap()
    };
    let check_child = |shape: &crate::slot_shape::RustSlotShape,
                       index: usize,
                       nullable: bool,
                       label: &str| {
        let child =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&shape.java_ty, &[index])
                .expect("actual native callback descriptor child");
        assert_eq!(
            crate::types::nullable_element_type(&child).is_some(),
            nullable,
            "{label}: expected nullable={nullable} at child{index}: {shape:?}"
        );
        assert!(
            matches!(crate::types::without_nullable(&child), JavaType::String)
                || matches!(crate::types::without_nullable(&child), JavaType::Named { name, args }
                if args.is_empty() && matches!(name.as_str(), "String" | "java.lang.String")),
            "{label}: output descriptor must remain String: {child:?}"
        );
    };
    let direct_usage = semantic
        .usage
        .source_method_usage(owner, method("direct"))
        .unwrap();
    assert!(
        direct_usage
            .nullable_collection_storage_flows()
            .iter()
            .any(|(source, target)| source == target
                && matches!(source.root, NativeCollectionStorageRoot::Return)
                && source.path == [0]
                && crate::types::nullable_element_type(&source.ty).is_some()),
        "selected native result must seed the actual callback result child: {:?}",
        direct_usage.nullable_collection_storage_flows()
    );
    for (name, index, nullable) in [
        ("direct", 0, true),
        ("block", 0, true),
        ("cast", 0, true),
        ("nestedCast", 0, true),
        ("castConcat", 0, false),
        ("castRequired", 0, false),
        ("alias", 0, true),
        ("function", 1, true),
        ("fieldRead", 0, true),
        ("referenceField", 0, true),
        ("literal", 0, false),
        ("concat", 0, false),
        ("required", 0, false),
    ] {
        let declaration = method(name);
        let shape = signatures
            .required_method_signature(owner, declaration)
            .return_shape()
            .unwrap();
        assert_eq!(
            shape.nominal_java_type(),
            &declaration.return_type,
            "{name}: physical qualifiers must preserve original nominal Java descriptor"
        );
        check_child(shape, index, nullable, name);
        if name == "function" {
            let input =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&shape.java_ty, &[0])
                    .unwrap();
            assert!(
                crate::types::nullable_element_type(&input).is_none(),
                "result evidence must not widen the independent Function input: {shape:?}"
            );
        }
    }
    let alias = signatures.required_method_signature(owner, method("alias"));
    for name in ["original", "forwarded"] {
        let local = alias
            .locals()
            .iter()
            .find(|local| local.name() == name)
            .unwrap();
        check_child(local.shape(), 0, true, name);
    }
    let field = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "stored" => Some(field),
            _ => None,
        })
        .unwrap();
    let stored = signatures
        .field_shape_for_declared_field(owner, field)
        .unwrap();
    assert_eq!(stored.nominal_java_type(), &field.ty);
    check_child(stored, 0, true, "stored field");
    let direct = signatures.required_method_signature(owner, method("direct"));
    let rendered = crate::emit::emit_type(
        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            direct.return_shape().unwrap(),
            &semantic.facts,
            &representations,
        ),
    );
    assert!(
        rendered.contains("Supplier<Option<JavaString>>"),
        "producer declaration and storage must carry nullable result, not unwrap its callback: {rendered}"
    );
    let consume = method("consume");
    let consumer_signature = signatures.required_method_signature(owner, consume);
    let env =
        crate::expr_shape::shape_env_for_method(owner, consume, consumer_signature, &signatures);
    let Stmt::Return(Some(call)) = &consume.body.as_ref().unwrap().statements[0] else {
        panic!("actual Supplier invocation result");
    };
    let actual = crate::expr_shape::native_functional_call_result_shape(
        call,
        &env,
        crate::expr_shape::ExprShapeContext::new(
            Some(&signatures),
            Some(&representations),
            Some(&semantic.facts),
        ),
    )
    .expect("selected stored Supplier get result shape");
    assert!(
        crate::shape_projection::has_synthetic_outer_optional(&actual),
        "consumer must retain callback result's Java null: {actual:?}"
    );
    assert!(
        crate::shape_projection::has_synthetic_outer_optional(
            consumer_signature.return_shape().unwrap()
        ),
        "forwarding invocation must preserve the same nullable source return ABI"
    );
    let primitive = signatures.required_method_signature(owner, method("primitive"));
    assert_eq!(
        primitive.return_shape().unwrap().nominal_java_type(),
        &method("primitive").return_type
    );
    assert!(
        matches!(crate::types::without_nullable(&primitive.return_shape().unwrap().java_ty),
        JavaType::Named { name, args } if name.ends_with("IntSupplier") && args.is_empty()),
        "primitive result SAM must not gain a reference-result child: {primitive:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn selected_nullable_text_results_flow_into_source_argument_signatures() {
    let source = r#"
        class P {
            static String relay(String value) { return value; }
            static String requiredRelay(String value) { return value; }
            static String forward(Throwable value) { return relay(value.toString()); }
        }
        class Q extends Exception {
            String forward() { return P.requiredRelay(super.toString()); }
        }
    "#;
    let (root, program, mut facts, symbols) = prepared(source);
    facts.java_string_identity_representation = true;
    let semantic = crate::semantic_analysis::analyze_program_with_config_and_source_symbols(
        &program, &facts, &FactSet::default(),
        crate::semantic_analysis_config_from_facts(&facts), &symbols,
    );
    let representations = crate::representation::plan_representations(&program, &semantic.facts);
    let signatures = crate::signature::solve_signatures_with_facts(
        &program, &representations, &semantic.usage, &semantic.facts,
    );
    let owner = program.types.iter().find(|ty| ty.name == "P").unwrap();
    for (name, nullable) in [("relay", true), ("requiredRelay", false)] {
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        }).unwrap();
        let signature = signatures.required_method_signature(owner, method);
        assert_eq!(
            crate::shape_projection::has_synthetic_outer_optional(signature.params()[0].shape()),
            nullable,
            "{name}: selected native result must qualify the receiving SOURCE formal: {signature:?}"
        );
        assert_eq!(
            crate::shape_projection::has_synthetic_outer_optional(signature.return_shape().unwrap()),
            nullable,
            "{name}: forwarding must preserve the same Java null domain"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn owned_initialization_keeps_selected_external_superclass_separate_from_native_readiness() {
    let (root, program, facts, symbols) = prepared(
        "import java.nio.charset.*; abstract class P extends Charset { P(){super(\"custom\",null);} static void run(){} }",
    );
    let graph = build_call_graph_with_source_callback_symbols(&program, &facts, None, &symbols);
    let owner = program.types.iter().find(|ty| ty.name == "P").unwrap();
    let reason = graph.class_initialization_unresolved().get(&owner.name)
        .expect("selected native parent still requires actual initialization admission");
    assert!(reason.contains("unproved native initialization prerequisite java.nio.charset.Charset"), "{reason}");
    assert!(!reason.contains("ChangedHierarchy"), "unchanged owned superclass was selected: {reason}");
    let key = crate::usage::class_initialization_effects::ensure_key(owner);
    assert!(graph.class_initialization_ensures().any(|ensure| ensure == &key));
    std::fs::remove_dir_all(root).unwrap();
}
