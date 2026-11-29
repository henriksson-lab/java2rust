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
