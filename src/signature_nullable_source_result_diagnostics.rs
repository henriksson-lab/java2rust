//! Scoped compiler diagnostics for a nullable SOURCE String result local.
//! No production algorithm is executed and no inference fact is injected.
use super::*;

#[derive(Debug)]
struct LocalFilterObservation {
    binding: BindingId,
    initializer: Option<Expr>,
    before: Vec<SignatureConstraint>,
    after: Vec<SignatureConstraint>,
}
thread_local! {
    static FILTER_OBSERVATIONS: std::cell::RefCell<Option<Vec<LocalFilterObservation>>> = const { std::cell::RefCell::new(None) };
}
pub(super) fn record_local_filter(
    binding: &BindingId,
    name: &str,
    initializer: Option<&Expr>,
    before: &[SignatureConstraint],
    after: &[SignatureConstraint],
) {
    if name != "res" {
        return;
    }
    FILTER_OBSERVATIONS.with(|events| {
        if let Some(events) = events.borrow_mut().as_mut() {
            events.push(LocalFilterObservation {
                binding: binding.clone(),
                initializer: initializer.cloned(),
                before: before.to_vec(),
                after: after.to_vec(),
            });
        }
    });
}
struct FilterCapture;
impl FilterCapture {
    fn begin() -> Self {
        FILTER_OBSERVATIONS.with(|events| assert!(events.replace(Some(Vec::new())).is_none()));
        Self
    }
    fn finish(self) -> Vec<LocalFilterObservation> {
        FILTER_OBSERVATIONS.with(|events| events.borrow_mut().take().unwrap())
    }
}
impl Drop for FilterCapture {
    fn drop(&mut self) {
        FILTER_OBSERVATIONS.with(|events| {
            events.borrow_mut().take();
        });
    }
}

fn prepared(source: &str) -> crate::BatchTranslationContext {
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let root = std::env::temp_dir().join(format!(
        "nullable-source-result-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let file = root.join("P.java");
    std::fs::write(&file, source).unwrap();
    let original = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![file.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let context = original
        .type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let mut facts = FactSet::default();
    facts.java_string_identity_representation = true;
    facts.original_object_equals_context = Some(
        original
            .object_equals_context(&[(file.clone(), &parsed)])
            .unwrap(),
    );
    facts.original_object_hash_context = Some(
        original
            .object_hash_context(&[(file.clone(), &parsed)])
            .unwrap(),
    );
    facts.original_raw_collection_context = Some(
        original
            .raw_collection_context(&[(file.clone(), &parsed)])
            .unwrap(),
    );
    let identities = [(Some(file.as_path()), OriginalTypeUnitRole::Primary)];
    let census =
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, source)],
            Some(OriginalTypeContextBinding {
                context: &context,
                units: &identities,
            }),
        )
        .unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = census
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&parsed.program);
    let external = crate::effective_external_facts_with_stdlib(&facts, None);
    let built = crate::build_batch_translation_context(
        parsed.program,
        Program::default(),
        true,
        &external,
        &emission,
        None,
        std::time::Instant::now(),
        Some(prepared),
    );
    assert!(!built.diagnostics.has_errors(), "{:?}", built.diagnostics);
    std::fs::remove_dir_all(root).unwrap();
    built.context
}
fn source(generic: bool) -> String {
    let methods = if generic {
        r#"
 static <T> T get(java.util.function.Supplier<T> supplier) { return supplier==null?null:supplier.get(); }
 @SuppressWarnings("unchecked") static <T> T run(Option option,java.util.function.Supplier<T> fallback) {
   if(option==null)return get(fallback);
   final java.lang.String res=getOptionValue(option);
   try { if(res==null)return get(fallback); return (T)res; }
   catch(Throwable error){throw new RuntimeException(error);}
 }
"#
    } else {
        r#"
 static java.lang.String get(java.util.function.Supplier<java.lang.String> supplier) { return supplier==null?null:supplier.get(); }
 static java.lang.String run(Option option,java.util.function.Supplier<java.lang.String> fallback) {
   if(option==null)return get(fallback);
   final java.lang.String res=getOptionValue(option);
   try { if(res==null)return get(fallback); return res; }
   catch(Throwable error){throw new RuntimeException(error);}
 }
"#
    };
    format!(
        r#"
class Option {{}}
class P {{
 static java.lang.String[] values;
 static java.lang.String[] getOptionValues(Option option) {{ return option==null?null:values; }}
 static java.lang.String getOptionValue(Option option) {{
   final java.lang.String[] local=getOptionValues(option);
   return local==null?null:local[0];
 }}
 {methods}
}}
"#
    )
}

#[test]
fn original_nullable_source_getter_local_result_diagnostic() {
    for generic in [false, true] {
        let capture = FilterCapture::begin();
        let batch = prepared(&source(generic));
        let observations = capture.finish();
        let program = &batch.support_program;
        let owner = program
            .types
            .iter()
            .find(|owner| owner.name == "P")
            .unwrap();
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
        let getter = method("getOptionValue");
        let caller = method("run");
        let getter_slot = batch
            .signatures
            .required_method_signature(owner, getter)
            .return_shape()
            .unwrap();
        let caller_plan = batch.signatures.required_method_signature(owner, caller);
        let mut declarations = Vec::new();
        crate::semantic_analysis::walk_block_stmts(
            caller.body.as_ref().unwrap(),
            &mut |statement| {
                if let Stmt::VarDecl {
                    name,
                    binding,
                    initializer,
                    ..
                } = statement
                    && name == "res"
                {
                    declarations.push((
                        binding.clone().expect("exact original local BindingId"),
                        initializer.clone(),
                    ));
                }
            },
        );
        assert_eq!(declarations.len(), 1);
        let (binding, initializer) = &declarations[0];
        let local = caller_plan
            .locals()
            .iter()
            .find(|local| local.binding() == binding)
            .unwrap();
        let source_null = source_binding_nullability_constraints_for_declaration(
            caller.body.as_ref().unwrap(),
            "res",
            Some(binding),
            &caller.params,
        );
        eprintln!(
            "NULLABLE_SOURCE_RESULT generic={generic} owner={} getter={} original_getter={:?} getter_slot={getter_slot:#?} getter_rust={:?} caller_original={:?} binding={binding:?} source_null_evidence={source_null:?} local={:#?} local_rust={:?}",
            owner.name,
            getter.name,
            getter
                .original_type_context
                .as_ref()
                .and_then(|index| index.named_declaration_at(getter.span, "method_declaration")),
            crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                getter_slot,
                &batch.semantic.facts,
                &batch.representations
            ),
            caller
                .original_type_context
                .as_ref()
                .and_then(|index| index.named_declaration_at(caller.span, "method_declaration")),
            local.shape(),
            crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                local.shape(),
                &batch.semantic.facts,
                &batch.representations
            )
        );
        let matching = observations
            .iter()
            .filter(|observation| {
                &observation.binding == binding && &observation.initializer == initializer
            })
            .collect::<Vec<_>>();
        assert!(
            !matching.is_empty(),
            "actual production local_plan filter was observed"
        );
        for (iteration, event) in matching.iter().enumerate() {
            eprintln!(
                "NULLABLE_SOURCE_RESULT generic={generic} iteration={iteration} binding={:?} initializer_selected={:?} before={:#?} after={:#?}",
                event.binding,
                event.initializer.as_ref().and_then(|expr| match expr {
                    Expr::Call { resolved, .. } => resolved.as_ref().map(|call| (
                        &call.declaring_type,
                        &call.rust_name,
                        &call.return_type
                    )),
                    _ => None,
                }),
                event.before,
                event.after
            );
        }
        assert!(
            getter_slot.optional_element_type().is_some(),
            "actual nullable getter producer, not a forced local Option"
        );
        eprintln!(
            "NULLABLE_SOURCE_RESULT generic={generic} natural_local_nullable={}",
            local.shape().optional_element_type().is_some()
        );
    }
}

/// The earlier direct-return model does not include the SOURCE SAM argument
/// consumer in CommandLine. Keep these variants in one original compilation so
/// their getter and String identity authority are identical.
fn converter_family_source(caller_name: &str) -> String {
    let mut source = r#"
interface Converter<T, E extends Throwable> {
    T apply(java.lang.String string) throws E;
}
class Identity implements Converter<java.lang.String, RuntimeException> {
    public java.lang.String apply(java.lang.String string) { return string; }
}
class Option {
    private Converter<?, ?> converter = new Identity();
    Converter<?, ?> getConverter() { return converter; }
}
class P {
    static java.lang.String[] values = new java.lang.String[] { null };
    static void storeNullArray() { values = null; }
    static void storeNullChild() { values = new java.lang.String[] { null }; }
    static java.lang.String[] getOptionValues(Option option) {
        return option == null ? null : values;
    }
    static java.lang.String getOptionValue(Option option) {
        final java.lang.String[] values = getOptionValues(option);
        return values == null ? null : values[0];
    }
    static <T> T get(java.util.function.Supplier<T> supplier) {
        return supplier == null ? null : supplier.get();
    }
    /* begin-runConverter */
    @SuppressWarnings("unchecked")
    static <T> T runConverter(Option option, java.util.function.Supplier<T> fallback) {
        if (option == null) return get(fallback);
        final java.lang.String res = getOptionValue(option);
        try {
            if (res == null) return get(fallback);
            return (T) option.getConverter().apply(res);
        } catch (Throwable error) { throw new RuntimeException(error); }
    }
    /* end-runConverter */
    /* begin-runDirect */
    @SuppressWarnings("unchecked")
    static <T> T runDirect(Option option, java.util.function.Supplier<T> fallback) {
        if (option == null) return get(fallback);
        final java.lang.String res = getOptionValue(option);
        try {
            if (res == null) return get(fallback);
            return (T) res;
        } catch (Throwable error) { throw new RuntimeException(error); }
    }
    /* end-runDirect */
    static int consumeString(java.lang.String string) { return string.length(); }
    /* begin-runConsumerString */
    static java.lang.String runConsumerString(Option option, java.util.function.Supplier<java.lang.String> fallback) {
        if (option == null) return get(fallback);
        final java.lang.String res = getOptionValue(option);
        try {
            if (res == null) return get(fallback);
            consumeString(res);
            return res;
        } catch (Throwable error) { throw new RuntimeException(error); }
    }
    /* end-runConsumerString */
    static java.lang.String nonNullFactory() { return new java.lang.String("created"); }
    /* begin-runFactory */
    static int runFactory() {
        final java.lang.String res = nonNullFactory();
        return consumeString(res);
    }
    /* end-runFactory */
}
"#.to_string();
    // BindingIds are local to a method, so do not let another method with the
    // same res initializer contaminate before/after observation matching.
    for name in ["runConverter", "runDirect", "runConsumerString", "runFactory"] {
        if name != caller_name {
            let start_marker = format!("/* begin-{name} */");
            let end_marker = format!("/* end-{name} */");
            let start = source.find(&start_marker).unwrap();
            let end = source.find(&end_marker).unwrap() + end_marker.len();
            source.replace_range(start..end, "");
        }
    }
    source
}

fn observe_converter_family(caller_name: &str, producer_name: &str, producer_nullable: bool) -> bool {
    let capture = FilterCapture::begin();
    let batch = prepared(&converter_family_source(caller_name));
    let observations = capture.finish();
    let owner = batch.support_program.types.iter().find(|owner| owner.name == "P").unwrap();
    let find_method = |name: &str| owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == name => Some(method),
        _ => None,
    }).unwrap();
    let caller = find_method(caller_name);
    let producer = find_method(producer_name);
    let producer_slot = batch.signatures.required_method_signature(owner, producer).return_shape().unwrap();
    assert_eq!(producer_slot.optional_element_type().is_some(), producer_nullable,
        "actual selected producer establishes control: {producer_name} {producer_slot:#?}");
    for ty in &batch.support_program.types {
        for member in &ty.members {
            if let Member::Method(method) = member
                && matches!(method.name.as_str(), "apply" | "getConverter" | "consumeString" | "getOptionValues") {
                let plan = batch.signatures.required_method_signature(ty, method);
                eprintln!("NULLABLE_SOURCE_CONVERTER caller={caller_name} selected_method={:?} params={:#?} return={:#?}",
                    MethodKey::source_method(ty, method), plan.params(), plan.return_shape());
            }
        }
    }
    let caller_plan = batch.signatures.required_method_signature(owner, caller);
    let body = caller.body.as_ref().unwrap();
    let mut declarations = Vec::new();
    let mut selected_calls = Vec::new();
    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
        if let Stmt::VarDecl { name, binding, initializer, .. } = stmt
            && name == "res" {
            declarations.push((binding.clone().expect("current exact local BindingId"), initializer.clone()));
        }
    });
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if let Expr::Call { name, resolved: Some(call), .. } = expr {
            selected_calls.push((name.clone(), call.clone()));
        }
    });
    assert_eq!(declarations.len(), 1, "current method declaration census");
    let (binding, initializer) = &declarations[0];
    let local = caller_plan.locals().iter().find(|local| local.binding() == binding).unwrap();
    let usage = batch.semantic.usage.current_rust_method_usage(&owner.name, &method_rust_name(caller))
        .expect("current method usage");
    let binding_usage = usage.binding_facts_for_id(binding).expect("exact local usage");
    eprintln!("NULLABLE_SOURCE_USAGE caller={caller_name} method={:?} binding={binding:?} uses={:#?} argument_constraints={:#?} return_constraints={:#?} facade_constraints={:#?}",
        MethodKey::source_method(owner, caller), binding_usage.uses(),
        external_argument_binding_constraints(binding_usage, &batch.semantic.facts),
        external_call_return_binding_constraints_with_index(binding_usage, &batch.semantic.facts, None),
        facade_abi_argument_binding_constraints(binding_usage, &batch.semantic.facts));
    let events = observations.iter().filter(|event|
        &event.binding == binding && &event.initializer == initializer).collect::<Vec<_>>();
    assert!(!events.is_empty(), "observed production local_plan for this declaration");
    let local_nullable = local.shape().optional_element_type().is_some();
    eprintln!("NULLABLE_SOURCE_CONVERTER caller={caller_name} caller_key={:?} producer_key={:?} binding={binding:?} original={:?} source_null={:?} producer_slot={producer_slot:#?} local={local:#?} local_rust={:?} selected_calls={selected_calls:#?}",
        MethodKey::source_method(owner, caller), MethodKey::source_method(owner, producer),
        caller.original_type_context.as_ref().and_then(|index| index.named_declaration_at(caller.span, "method_declaration")),
        source_binding_nullability_constraints_for_declaration(body, "res", Some(binding), &caller.params),
        crate::slot_render::rust_type_for_slot_with_facts_and_representations(local.shape(), &batch.semantic.facts, &batch.representations));
    for (iteration, event) in events.iter().enumerate() {
        eprintln!("NULLABLE_SOURCE_CONVERTER caller={caller_name} iteration={iteration} binding={:?} initializer={:#?} before={:#?} after={:#?}", event.binding, event.initializer, event.before, event.after);
    }
    if caller_name == "runConverter" {
        assert!(selected_calls.iter().any(|(name, call)| name == "apply"
            && call.declaring_type.contains("Converter")), "actual selected SOURCE SAM consumer, not only a cast/return");
    }
    if matches!(caller_name, "runConsumerString" | "runFactory") {
        assert!(selected_calls.iter().any(|(name, _)| name == "consumeString"),
            "real String-dereferencing SOURCE method consumer is selected");
    }
    eprintln!("NULLABLE_SOURCE_CONVERTER caller={caller_name} natural_local_nullable={local_nullable}");
    local_nullable
}

#[test]
fn original_nullable_source_converter_argument_result_diagnostic() {
    // Diagnostic outcome is deliberately observed, not manufactured by changing
    // the local type or assumed to reproduce the full production packet.
    assert!(observe_converter_family("runConverter", "getOptionValue", true),
        "a guarded SOURCE converter argument cannot erase nullable initializer storage");
}

#[test]
fn original_nullable_source_guarded_string_consumer_result_diagnostic() {
    assert!(observe_converter_family("runConsumerString", "getOptionValue", true),
        "nullable producer storage must survive guarded use/return");
}

#[test]
fn original_nullable_source_converter_direct_return_control() {
    assert!(observe_converter_family("runDirect", "getOptionValue", true),
        "nullable producer storage must survive guarded use/return");
}

#[test]
fn original_nonnull_source_string_factory_control() {
    assert!(!observe_converter_family("runFactory", "nonNullFactory", false),
        "genuine nonnull initializer must retain its nonnull physical storage");
}

#[test]
fn content_read_without_external_contract_does_not_prove_binding_nonnull() {
    for boundary in [CallArgumentBoundary::Unknown, CallArgumentBoundary::KnownContentRead] {
      for receiver_type in [None, Some(JavaType::Named { name: "Converter".into(), args: vec![] })] {
        let binding = BindingUseFacts::new("text", None, JavaType::String,
            vec![BindingUse::PassedToCall {
                name: "apply".into(),
                receiver_type,
                arg_count: 1, arg_index: 0, boundary,
            }]);
        assert!(!external_argument_binding_constraints(&binding, &FactSet::default()).contains(
            &SignatureConstraint::RequiredStorageNullability(NullabilityState::DefinitelyNonNull)),
            "an unmodeled content-read use is not initializer evidence: {boundary:?}");
      }
    }
}

#[test]
fn source_string_argument_does_not_borrow_builtin_char_at_contract() {
    let binding = BindingUseFacts::new("index", None,
        JavaType::Named { name: "Integer".into(), args: vec![] },
        vec![BindingUse::PassedToCall {
            name: "charAt".into(),
            receiver_type: Some(JavaType::Named { name: "String".into(), args: vec![] }),
            arg_count: 1, arg_index: 0, boundary: CallArgumentBoundary::KnownContentRead,
        }]);
    let nonnull = SignatureConstraint::RequiredStorageNullability(NullabilityState::DefinitelyNonNull);
    assert!(external_argument_binding_constraints(&binding, &FactSet::default()).contains(&nonnull),
        "preserve the admitted native String argument model");
    let parsed = crate::parser::parse_java_source("class String { int charAt(Integer index) { return index == null ? 7 : 8; } }");
    let source = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!source.diagnostics.has_errors(), "{:?}", source.diagnostics);
    assert!(!external_argument_binding_constraints(&binding, &source.facts).contains(&nonnull),
        "SOURCE String accepts null; a familiar spelling grants no native argument model");
}
