mod source_native_sam_view;
pub mod execution_world;
mod jvm_class_metadata;
mod jvm_cast_helpers;
mod jvm_source_members;
#[cfg(test)]
mod jvm_reference_create_tests;
mod jvm_definition_plan;
mod jvm_binding_emit;
mod jvm_callback_emit;
mod jvm_callback_selection;
mod jvm_assignment_boundary;
mod jvm_operation_plan;
mod native_url_constructor;
mod native_coder_value_provider;
mod native_checksum_plan;
mod native_charset_coder_provider;
mod jvm_existing_receiver;
mod jvm_constructor_actions;
mod jvm_source_scaffold;
#[cfg(test)]
mod call_origin_contract_tests;
pub mod jvm_component;
mod jvm_functional_helpers;
mod jvm_callback_audit;
#[cfg(test)]
mod jvm_callback_audit_tests;
#[cfg(test)]
mod jvm_component_callback_tests;
#[cfg(test)]
mod jvm_result_use_component_tests;
#[cfg(test)]
mod jvm_class_literal_component_tests;
#[cfg(test)]
mod jvm_type_operation_component_tests;
#[cfg(test)]
mod jvm_live_iteration_tests;
#[cfg(test)]
mod jvm_generic_adaptation_tests;
#[cfg(test)]
mod jvm_constructor_argument_tests;
#[cfg(test)]
mod jvm_invocation_consumer_tests;
#[cfg(test)]
#[path = "batch_world_context_tests.rs"]
mod batch_world_context_contracts;
#[cfg(test)]
mod jvm_cli_callback_tests;
mod native_character_original_provider;
mod native_file_input_stream_original_provider;
mod native_print_writer_original_provider;
mod native_path_original_provider;
mod native_stream_reference_plan;
mod native_collection_stream_birth;
mod java_character_reference_plan;
mod reference_aggregate_join;
mod primitive_conditional_type;
mod external_original_reference_provider;
mod external_original_reference_runtime;
mod native_class_header;
mod native_class_loading;
mod source_class_views;
mod source_throwable_authority;
mod runtime_support;
mod source_array_query;
mod abstract_declaration;
mod access_lowering;
mod aliasing;
mod array_default_obligations;
mod array_lowering;
mod array_plan;
pub mod binding_id;
pub mod call_lowering;
pub mod call_plan;
mod canonical_transport_optimizer;
mod generic_allocation_schedule;
mod plan_contracts;
pub mod representation_cost;
mod representation_solver;
mod scoped_type_parameters;
mod original_binder_body_scopes;
mod original_string_type_binding;
mod native_jdk_string;
mod native_operation_backend;
mod native_monitor_call;
mod native_hash_map_parent_layout;
mod native_array_list_parent_layout;
mod native_gzip_base;
mod native_collection_identity_local;
mod native_checked_tree_map_field;
mod native_generic_field_object;
mod native_generic_field_comparable;
mod native_output_stream_call;
mod native_filter_stream;
mod native_map_object_query;
mod native_checked_hash_map_field;
mod native_linked_map_field;
mod native_checked_map_key_tree;
mod native_reference_array_sort;
mod native_collections_add_all;
mod native_throwable_constructor_operation;
mod native_charset_constructor_effect;
mod native_charset_base_layout;
mod native_throwable_text_operation;
mod java_charset_assets;
mod java_text_case_assets;
mod java_date_assets;
mod java_net_url_assets;
mod native_executable_classes;
pub(crate) mod native_reflection_provider;
mod native_process_clock;
mod native_system_property;
mod java_charset_emission;
pub mod runtime_assets;

/// Producer-owned runtime snippets needed by package assemblers as well as
/// individual translation units. Assemblers must not maintain forked bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeSupport {
    FloatingPointDisplay,
    LosslessJavaText,
    CheckedIterator,
    CheckedEnumeration,
    CheckedProperties,
    NativeStringListEquals,
    JavaPathArgument,
    NativeFile,
    NativeFileReference,
    NativePath,
    NativePrintWriterCore,
    NativeGzipOutput,
    NativeProcess,
    NativeUrl,
    NativeReflection,
    NativeDateEnvironment,
    NativeDate,
    ClassInitialization,
}

impl RuntimeSupport {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "floating-point-display" => Some(Self::FloatingPointDisplay),
            "lossless-java-text" => Some(Self::LosslessJavaText),
            "checked-iterator" => Some(Self::CheckedIterator),
            "checked-enumeration" => Some(Self::CheckedEnumeration),
            "checked-properties" => Some(Self::CheckedProperties),
            "native-string-list-equals" => Some(Self::NativeStringListEquals),
            "java-path-argument" => Some(Self::JavaPathArgument),
            "native-file" => Some(Self::NativeFile),
            "native-file-reference" => Some(Self::NativeFileReference),
            "native-path" => Some(Self::NativePath),
            "native-print-writer-core" => Some(Self::NativePrintWriterCore),
            "native-gzip-output" => Some(Self::NativeGzipOutput),
            "native-url" => Some(Self::NativeUrl),
            "native-reflection" => Some(Self::NativeReflection),
            "native-process" => Some(Self::NativeProcess),
            "native-date-environment" => Some(Self::NativeDateEnvironment),
            "native-date" => Some(Self::NativeDate),
            "class-initialization" => Some(Self::ClassInitialization),
            _ => None,
        }
    }

    pub fn emit_rust(self) -> String {
        let item = match self {
            Self::FloatingPointDisplay => stdlib::java_floating_point_display_support_item(),
            Self::LosslessJavaText => stdlib::java_utf16_string_support_item(),
            Self::CheckedIterator => stdlib::java_iterator_runtime_support_item(),
            Self::CheckedEnumeration => stdlib::java_enumeration_runtime_support_item(),
            Self::CheckedProperties => stdlib::java_properties_runtime_support_item(),
            Self::NativeStringListEquals => stdlib::java_native_string_list_equals_support_item(),
            Self::JavaPathArgument => rust_ir::RustItem::Raw(include_str!("java_path_arg.rs").replace("__JAVA_FILE_STRING__", "JavaFilePathString")),
            Self::NativeFile => stdlib::java_file_runtime_support_item(false),
            Self::NativeFileReference => stdlib::java_file_runtime_support_item(true),
            Self::NativePath => stdlib::java_nio_path_runtime_support_item(),
            Self::NativePrintWriterCore => rust_ir::RustItem::Raw(format!(
                "mod java_print_writer_core {{\n{}\n}}", include_str!("java_print_writer_core.rs"))),
            Self::NativeGzipOutput => rust_ir::RustItem::Raw(include_str!("java_gzip_output_stream.rs").into()),
            Self::NativeUrl => stdlib::java_native_url_runtime_support_item(),
            Self::NativeReflection => stdlib::java_native_reflection_support_item(),
            Self::NativeProcess => stdlib::java_process_runtime_support_item(),
            Self::NativeDate => stdlib::java_date_runtime_support_item(),
            Self::ClassInitialization => rust_ir::RustItem::Raw(include_str!("java_class_initialization_state.rs").into()),
            Self::NativeDateEnvironment => rust_ir::RustItem::Raw(format!(
                "// java2rust-runtime-bundle: java-text-case\n// java2rust-runtime-bundle: java-date\nmod java_date_environment {{\n{}\n}}",
                include_str!("java_date_environment.rs"))),
        };
        emit::emit_file(&rust_ir::RustFile { items: vec![item] })
    }
}

mod callable_analysis;
mod class_initialization;
pub mod coercion;
pub mod constructor_plan;
mod control_flow_lowering;
mod control_completion_plan;
mod control_completion_lowering;
mod conversion_lowering;
pub mod conversion_plan;
pub mod dependency_mode;
pub mod diagnostics;
pub mod effective_facts;
pub mod emit;
pub mod exception_lowering;
pub mod exception_plan;
pub mod expr_render;
pub mod expr_shape;
pub mod external_facts;
pub mod external_packs;
mod fact_saturation;
pub mod facts;
mod fallibility_invariant;
mod graph;
mod inherited_members;
mod inner_class_capture;
mod item_assembly;
mod java_append_plan;
mod native_properties_plan;
mod native_properties_storage;
mod java_sequence_plan;
mod java_iterator_plan;
mod synchronized_cursor_factory;
mod instantiated_native_ancestry;
mod java_spliterator_plan;
mod java_source_stream_factory;
mod java_consumer_write;
mod java_spliterator_shape;
mod native_spliterator_call;
mod java_spliterator_item_projection;
mod flattened_state_base;
mod construction_header;
mod constructor_targets;
mod java_number_plan;
mod java_float_parse;
mod java_reference_array_plan;
// Staged lossless payload; activated only with a coherent String/char consumer
// migration. Until then the existing emitted representation is unchanged.
mod java_hash_plan;
pub mod java_ir;
mod java_literal;
mod java_naming;
mod java_signature;
#[allow(dead_code)]
mod java_string_identity;
#[cfg(test)]
mod java_string_identity_tests;
#[allow(dead_code)]
mod java_text;
#[cfg(test)]
mod java_text_tests;
#[cfg(test)]
mod java_character_identifier_tests;
#[allow(dead_code)]
mod java_utf16_string {
    use crate::java_string_identity::JavaStringIdentity;
    use crate::java_text::{
        JavaCodeUnit, JavaStringSearchNeedle, JavaTextBounds, JavaTextView, JavaUtf16,
    };
    include!("java_utf16_string.rs");
}
mod hierarchy_products;
mod java_type_substitution;
mod javalibs;
mod lattice;
mod literal_lowering;
mod liveness;
pub mod loop_lowering;
mod loop_plan;
pub mod lower;
pub mod lowering_diagnostics;
pub mod member_access_plan;
mod method_reference_lowering;
mod method_reference_plan;
mod method_reference_shape;
mod null_diagnostic;
mod nullability_plan;
pub mod object_model;
pub mod operator_lowering;
mod outer_field_capture;
pub mod output_markers;
pub mod parser;
pub mod source_input;
pub mod representation;
mod native_primitive_array_policy;
mod representation_lowering;
pub mod resolve;
pub mod resolver_benchmark;
pub mod rewrite;
mod runtime_class;
mod runtime_class_origin;
mod native_byte_buffer_class_evidence;
mod native_byte_buffer_factory;
mod native_charset_class_metadata;
mod native_charset_original_provider;
mod native_charset_builtin_producer;
mod native_byte_buffer_original_provider;
mod native_primitive_array_cast_plan;
mod source_origin_membership;
pub mod rust_ir;
pub mod semantic_analysis;
pub mod shape_projection;
pub mod signature;
pub mod slot_policy;
pub mod slot_render;
pub mod slot_shape;
pub mod original_java_authority;
pub mod anonymous_lifting;
pub mod erased_reference_storage;
mod source_callbacks;
mod source_producer_ingress;
mod source_callback_erasure;
mod source_constant_values;
mod source_constant_plan;
mod source_emission;
mod source_generic_allocations;
mod source_interface_refs;
mod source_interface_projection;
mod completed_source_publication;
mod source_interface_erasure;
mod statement_render;
pub mod stdlib;
pub mod storage_strategy;
pub mod stream;
pub mod stream_lowering;
pub mod stream_shape;
mod string_concat;
mod string_concat_plan;
mod string_concat_render;
pub mod switch_lowering;
pub mod switch_plan;
pub mod types;
pub mod unsupported;
pub mod usage;

use diagnostics::DiagnosticBag;
use facts::FactSet;
use java_ir::{
    Block, Expr, JavaType, LambdaBody, Member, Program, Stmt, SwitchLabel, TypeDecl, WildcardBound,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Instant;

pub struct Translation {
    pub rust: String,
    pub diagnostics: DiagnosticBag,
}

impl Translation {
    pub fn runtime_bundles(&self) -> impl Iterator<Item = runtime_assets::RuntimeBundle> + '_ {
        runtime_assets::RuntimeBundle::required_by_rust(&self.rust)
    }
}

#[derive(Debug, Clone)]
pub struct BatchSource {
    path: String,
    source: String,
}

impl BatchSource {
    pub fn new(path: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            source: source.into(),
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn source(&self) -> &str {
        &self.source
    }
}

#[derive(Debug, Clone)]
pub struct BatchTranslation {
    path: String,
    rust: String,
    diagnostics: DiagnosticBag,
}

impl BatchTranslation {
    pub fn new(path: impl Into<String>, rust: String, diagnostics: DiagnosticBag) -> Self {
        Self {
            path: path.into(),
            rust,
            diagnostics,
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn rust(&self) -> &str {
        &self.rust
    }

    pub fn runtime_bundles(&self) -> impl Iterator<Item = runtime_assets::RuntimeBundle> + '_ {
        runtime_assets::RuntimeBundle::required_by_rust(&self.rust)
    }

    pub fn diagnostics(&self) -> &DiagnosticBag {
        &self.diagnostics
    }
}

pub type BatchTranslationEventSink = dyn Fn(BatchTranslationEvent) + Send + Sync;
pub type BatchTranslationCompletionSink = dyn Fn(usize, &BatchTranslation) + Send + Sync;

#[derive(Clone)]
pub struct BatchTranslationOptions {
    emission_jobs: usize,
    event_sink: Option<Arc<BatchTranslationEventSink>>,
    completion_sink: Option<Arc<BatchTranslationCompletionSink>>,
    emission_paths: Option<BTreeSet<String>>,
    diagnostic_output_paths: Option<BTreeSet<String>>,
}

impl fmt::Debug for BatchTranslationOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchTranslationOptions")
            .field("emission_jobs", &self.emission_jobs)
            .field(
                "event_sink",
                &self.event_sink.as_ref().map(|_| "<event-sink>"),
            )
            .field(
                "completion_sink",
                &self.completion_sink.as_ref().map(|_| "<completion-sink>"),
            )
            .field("emission_paths", &self.emission_paths)
            .field("diagnostic_output_paths", &self.diagnostic_output_paths)
            .finish()
    }
}

impl Default for BatchTranslationOptions {
    fn default() -> Self {
        Self {
            emission_jobs: 1,
            event_sink: None,
            completion_sink: None,
            emission_paths: None,
            diagnostic_output_paths: None,
        }
    }
}

impl BatchTranslationOptions {
    pub fn new(emission_jobs: usize, event_sink: Option<Arc<BatchTranslationEventSink>>) -> Self {
        Self {
            emission_jobs,
            event_sink,
            completion_sink: None,
            emission_paths: None,
            diagnostic_output_paths: None,
        }
    }

    /// Observe each completed translation before its `emit_end` event. This
    /// lets long-running batch clients durably checkpoint independent results
    /// instead of retaining the entire batch only in memory until the slowest
    /// worker finishes.
    pub fn with_completion_sink(
        mut self,
        completion_sink: Arc<BatchTranslationCompletionSink>,
    ) -> Self {
        self.completion_sink = Some(completion_sink);
        self
    }

    /// Restrict lowering/emission while retaining every primary in global
    /// parsing, resolution, representation, and signature analysis.
    pub fn with_emission_paths(mut self, emission_paths: impl IntoIterator<Item = String>) -> Self {
        self.emission_paths = Some(emission_paths.into_iter().collect());
        self
    }

    /// Diagnose selected bodies after preparing the complete deployment.
    /// These outputs cannot establish delivery of the declared deployment.
    /// Combining this selector with emission_paths is rejected before parsing.
    pub fn with_diagnostic_output_paths(mut self, paths: impl IntoIterator<Item = String>) -> Self {
        self.diagnostic_output_paths = Some(paths.into_iter().collect());
        self
    }

    pub fn diagnostic_output_paths(&self) -> Option<&BTreeSet<String>> {
        self.diagnostic_output_paths.as_ref()
    }

    fn validate_output_selection(&self, sources: &[BatchSource]) -> Result<(), String> {
        let Some(paths) = &self.diagnostic_output_paths else { return Ok(()); };
        if self.emission_paths.is_some() {
            return Err("diagnostic output paths cannot be combined with deployment emission paths".into());
        }
        if paths.is_empty() { return Err("diagnostic output selection is empty".into()); }
        if let Some(path) = paths.iter().find(|path| !sources.iter().any(|source| source.path() == path.as_str())) {
            return Err(format!("diagnostic output is not an analyzed primary: {path}"));
        }
        Ok(())
    }

    fn output_scope(&self, sources: &[BatchSource]) -> BatchOutputScope {
        let analyzed_primary_paths = sources.iter().map(|source| source.path().to_owned()).collect::<Vec<_>>();
        let declared_primary_paths = analyzed_primary_paths.iter().filter(|path|self.emission_paths.as_ref().is_none_or(|paths|paths.contains(*path))).cloned().collect::<Vec<_>>();
        let requested_output_paths = declared_primary_paths.iter().filter(|path|self.diagnostic_output_paths.as_ref().is_none_or(|paths|paths.contains(*path))).cloned().collect();
        BatchOutputScope { diagnostic_only:self.diagnostic_output_paths.is_some(), analyzed_primary_paths, declared_primary_paths, requested_output_paths }
    }

    fn lowers_primary(&self, path: &str) -> bool {
        self.emission_paths.as_ref().is_none_or(|paths|paths.contains(path))
            && self.diagnostic_output_paths.as_ref().is_none_or(|paths|paths.contains(path))
    }

    pub fn emission_jobs(&self) -> usize {
        self.emission_jobs
    }

    pub fn event_sink(&self) -> Option<&BatchTranslationEventSink> {
        self.event_sink.as_deref()
    }

    pub fn completion_sink(&self) -> Option<&BatchTranslationCompletionSink> {
        self.completion_sink.as_deref()
    }

    pub fn emission_paths(&self) -> Option<&BTreeSet<String>> {
        self.emission_paths.as_ref()
    }
}

#[derive(Debug, Clone, Default)]
pub struct BatchTranslationTimings {
    primary_parse_ms: u128,
    context_parse_ms: u128,
    summary_parse_ms: u128,
    global_analysis_ms: u128,
    global_resolve_ms: u128,
    global_semantic_ms: u128,
    global_representation_ms: u128,
    global_signature_ms: u128,
    emission_ms: u128,
}

impl BatchTranslationTimings {
    pub fn primary_parse_ms(&self) -> u128 {
        self.primary_parse_ms
    }

    pub fn context_parse_ms(&self) -> u128 {
        self.context_parse_ms
    }

    pub fn summary_parse_ms(&self) -> u128 {
        self.summary_parse_ms
    }

    pub fn global_analysis_ms(&self) -> u128 {
        self.global_analysis_ms
    }

    pub fn global_resolve_ms(&self) -> u128 {
        self.global_resolve_ms
    }

    pub fn global_semantic_ms(&self) -> u128 {
        self.global_semantic_ms
    }

    pub fn global_representation_ms(&self) -> u128 {
        self.global_representation_ms
    }

    pub fn global_signature_ms(&self) -> u128 {
        self.global_signature_ms
    }

    pub fn emission_ms(&self) -> u128 {
        self.emission_ms
    }
}

#[derive(Debug, Clone, Default)]
pub struct BatchAnalysisProfile {
    primary_files: usize,
    context_files: usize,
    summary_files: usize,
    program_types: usize,
    program_methods: usize,
    program_constructors: usize,
    program_fields: usize,
    external_fact_count: usize,
    pub signature: signature::SignatureSolverProfile,
}

impl BatchAnalysisProfile {
    pub fn primary_files(&self) -> usize {
        self.primary_files
    }

    pub fn context_files(&self) -> usize {
        self.context_files
    }

    pub fn summary_files(&self) -> usize {
        self.summary_files
    }

    pub fn program_types(&self) -> usize {
        self.program_types
    }

    pub fn program_methods(&self) -> usize {
        self.program_methods
    }

    pub fn program_constructors(&self) -> usize {
        self.program_constructors
    }

    pub fn program_fields(&self) -> usize {
        self.program_fields
    }

    pub fn external_fact_count(&self) -> usize {
        self.external_fact_count
    }
}

#[derive(Debug, Clone)]
pub struct BatchTranslationEvent {
    phase: &'static str,
    index: usize,
    path: String,
    elapsed_ms: u128,
    status: &'static str,
}

impl BatchTranslationEvent {
    pub fn new(
        phase: &'static str,
        index: usize,
        path: impl Into<String>,
        elapsed_ms: u128,
        status: &'static str,
    ) -> Self {
        Self {
            phase,
            index,
            path: path.into(),
            elapsed_ms,
            status,
        }
    }

    pub fn phase(&self) -> &'static str {
        self.phase
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn elapsed_ms(&self) -> u128 {
        self.elapsed_ms
    }

    pub fn status(&self) -> &'static str {
        self.status
    }
}

/// Output scope is carried even on preparation errors. Diagnostic output
/// does not deliver all definitions in its declared deployment inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchOutputScope {
    diagnostic_only: bool,
    analyzed_primary_paths: Vec<String>,
    declared_primary_paths: Vec<String>,
    requested_output_paths: Vec<String>,
}
impl BatchOutputScope {
    pub fn diagnostic_only(&self) -> bool { self.diagnostic_only }
    pub fn analyzed_primary_paths(&self) -> &[String] { &self.analyzed_primary_paths }
    pub fn declared_primary_paths(&self) -> &[String] { &self.declared_primary_paths }
    pub fn requested_output_paths(&self) -> &[String] { &self.requested_output_paths }
}

#[derive(Debug, Clone)]
pub struct BatchTranslationReport {
    output_scope: BatchOutputScope,
    output_selection_error: Option<String>,
    translations: Vec<BatchTranslation>,
    timings: BatchTranslationTimings,
    analysis_profile: BatchAnalysisProfile,
    events: Vec<BatchTranslationEvent>,
}

impl BatchTranslationReport {
    pub fn output_scope(&self) -> &BatchOutputScope { &self.output_scope }
    pub fn output_selection_error(&self) -> Option<&str> { self.output_selection_error.as_deref() }

    pub fn translations(&self) -> &[BatchTranslation] {
        &self.translations
    }

    pub fn timings(&self) -> &BatchTranslationTimings {
        &self.timings
    }

    pub fn analysis_profile(&self) -> &BatchAnalysisProfile {
        &self.analysis_profile
    }

    pub fn events(&self) -> &[BatchTranslationEvent] {
        &self.events
    }
}

/// A caller-owned association of one verified original TYPE universe with
/// the complete raw translation-unit census. Unit identities are supplied in
/// primary, context, summary binding order; the authority validates them before
/// any rebinding. This grants no source-emission or native Rust ABI permission.
#[derive(Clone, Copy)]
pub struct OriginalTypeSelectionBinding<'a> {
    pub context: &'a original_java_authority::VerifiedOriginalTypeSelectionContext,
    pub units: &'a [(Option<&'a std::path::Path>, original_java_authority::OriginalTypeUnitRole)],
}

fn original_type_context_binding<'a>(
    binding: Option<OriginalTypeSelectionBinding<'a>>,
) -> Option<original_string_type_binding::OriginalTypeContextBinding<'a>> {
    binding.map(|binding| original_string_type_binding::OriginalTypeContextBinding {
        context: binding.context,
        units: binding.units,
    })
}

// Unit roles describe the actual entry route, not caller-selected privileges.
// BatchSource already supplies every primary file identity. Its typed route
// therefore requires matching explicit paths; pathless association is reserved
// for source/context APIs and lanes which genuinely have no file identity.
fn validate_original_type_route(
    binding: Option<OriginalTypeSelectionBinding<'_>>,
    primary_count: usize,
    context_count: usize,
    summary_count: usize,
    batch_primary: Option<&[BatchSource]>,
    facts: &FactSet,
) -> Result<(), String> {
    let Some(binding) = binding else { return Ok(()); };
    if binding.units.len() != primary_count + context_count + summary_count {
        return Err("original TYPE route input count mismatch".into());
    }
    for (index, (_, role)) in binding.units.iter().enumerate() {
        let expected = if index < primary_count {
            original_java_authority::OriginalTypeUnitRole::Primary
        } else if index < primary_count + context_count {
            original_java_authority::OriginalTypeUnitRole::Context
        } else {
            original_java_authority::OriginalTypeUnitRole::Summary
        };
        if *role != expected { return Err("original TYPE role does not match translation entry route".into()); }
    }
    if let Some(primary) = batch_primary {
        for (source, (path, _)) in primary.iter().zip(binding.units) {
            let path = path.ok_or_else(|| "original TYPE batch primary requires its explicit source path".to_string())?;
            let canonical = path.canonicalize().map_err(|error| error.to_string())?;
            let actual = std::path::Path::new(source.path()).canonicalize().map_err(|error| error.to_string())?;
            if canonical != actual { return Err("original TYPE explicit batch primary path mismatch".into()); }
        }
    }
    binding.context.validate_companion_contexts(facts)
}

pub fn translate_source(source: &str) -> Translation {
    translate_source_with_facts(source, &FactSet::default())
}

pub fn translate_source_with_facts(source: &str, external_facts: &FactSet) -> Translation {
    translate_source_with_facts_and_optional_original_type_context(source, external_facts, None)
}

pub fn translate_source_with_facts_and_original_type_context(
    source: &str,
    external_facts: &FactSet,
    binding: OriginalTypeSelectionBinding<'_>,
) -> Translation {
    translate_source_with_facts_and_optional_original_type_context(source, external_facts, Some(binding))
}

fn translate_source_with_facts_and_optional_original_type_context(
    source: &str,
    external_facts: &FactSet,
    original_type_binding: Option<OriginalTypeSelectionBinding<'_>>,
) -> Translation {
    if let Err(reason) = validate_original_type_route(original_type_binding, 1, 0, 0, None, external_facts) {
        let mut diagnostics = DiagnosticBag::new();
        diagnostics.error("original_java_authority_mismatch", reason);
        return Translation { rust: String::new(), diagnostics };
    }
    if let Some(context)=&external_facts.original_raw_collection_context
        && let Err(reason)=context.validate_original_sources(&[source]) {
        let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);
        return Translation{rust:String::new(),diagnostics};
    }
    if let Some(context)=&external_facts.original_anonymous_class_context
        && let Err(reason)=context.validate_companion_contexts(external_facts).and_then(|_|context.validate_original_sources(&[source])) {
        let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);
        return Translation{rust:String::new(),diagnostics};
    }
    if let Some(context)=&external_facts.original_object_equals_context
        && let Err(reason)=context.validate_original_sources(&[source]) {
        let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);
        return Translation{rust:String::new(),diagnostics};
    }
    if let Some(context)=&external_facts.original_object_hash_context
        && let Err(reason)=context.validate_companion_contexts(external_facts).and_then(|_|context.validate_original_sources(&[source])) {
        let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);
        return Translation{rust:String::new(),diagnostics};
    }
    let mut parsed = parser::parse_java_source(source);
    let type_census = match original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut parsed.program, source)], original_type_context_binding(original_type_binding)) {
        Ok(receipt) => receipt,
        Err(binding_pending) => {
            for reason in binding_pending { parsed.diagnostics.error("original_string_type_binding_pending",reason); }
            return Translation{rust:String::new(),diagnostics:parsed.diagnostics};
        }
    };
    if let Err(reason) = anonymous_lifting::lift_stateless_anonymous_units(
        &mut [(&mut parsed.program, source, original_java_authority::OriginalTypeUnitRole::Primary)],
        &type_census, external_facts.original_anonymous_class_context.as_ref(),
    ) {
        parsed.diagnostics.error("original_anonymous_preparation_mismatch", reason);
        return Translation { rust: String::new(), diagnostics: parsed.diagnostics };
    }
    for reason in prepare_program_after_parse(&mut parsed.program, source){parsed.diagnostics.error("original_binder_body_scope_pending",reason);}
    qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared_types = match type_census.seal_prepared(&parsed.program, &[&parsed.program], original_string_type_binding::PreparedNamespaceMerge::PrimaryInput) {
        Ok(prepared) => prepared,
        Err(reason) => { parsed.diagnostics.error("original_string_type_preparation_mismatch",reason); return Translation{rust:String::new(),diagnostics:parsed.diagnostics}; }
    };
    let mut effective_external_facts = effective_external_facts_with_stdlib(external_facts, None);
    let translation = translate_parsed_source_with_context(
        parsed,
        None,
        None,
        None,
        None,
        None,
        false,
        &effective_external_facts,
        prepared_types,
    );
    // Reference equality is discovered while lowering because it depends on
    // solved slot shapes.  Re-run the whole unit with one carrier, rather than
    // patching only that expression and mixing `String` with `JavaString` at
    // method and collection boundaries.
    if !effective_external_facts.java_string_identity_representation
        && translation
            .rust
            .contains("unsupported Java String reference identity comparison requires string identity representation")
    {
        effective_external_facts.java_string_identity_representation = true;
        let mut parsed = parser::parse_java_source(source);
    let type_census = match original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut parsed.program, source)], original_type_context_binding(original_type_binding)) {
        Ok(receipt) => receipt,
        Err(binding_pending) => {
            for reason in binding_pending { parsed.diagnostics.error("original_string_type_binding_pending",reason); }
            return Translation{rust:String::new(),diagnostics:parsed.diagnostics};
        }
    };
        if let Err(reason) = anonymous_lifting::lift_stateless_anonymous_units(
        &mut [(&mut parsed.program, source, original_java_authority::OriginalTypeUnitRole::Primary)],
        &type_census, external_facts.original_anonymous_class_context.as_ref(),
    ) {
        parsed.diagnostics.error("original_anonymous_preparation_mismatch", reason);
        return Translation { rust: String::new(), diagnostics: parsed.diagnostics };
    }
        for reason in prepare_program_after_parse(&mut parsed.program, source){parsed.diagnostics.error("original_binder_body_scope_pending",reason);}
        qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let prepared_types = match type_census.seal_prepared(&parsed.program, &[&parsed.program], original_string_type_binding::PreparedNamespaceMerge::PrimaryInput) {
            Ok(prepared) => prepared,
            Err(reason) => { parsed.diagnostics.error("original_string_type_preparation_mismatch",reason); return Translation{rust:String::new(),diagnostics:parsed.diagnostics}; }
        };
        return translate_parsed_source_with_context(
            parsed,
            None,
            None,
            None,
            None,
            None,
            false,
            &effective_external_facts,
            prepared_types,
        );
    }
    translation
}

pub fn translate_source_with_context_sources(
    source: &str,
    context_sources: &[String],
    external_facts: &FactSet,
) -> Translation {
    translate_source_with_context_sources_and_summary_sources(
        source,
        context_sources,
        &[],
        false,
        external_facts,
    )
}

pub fn translate_source_with_context_summary_sources(
    source: &str,
    summary_sources: &[String],
    external_facts: &FactSet,
) -> Translation {
    translate_source_with_context_sources_and_summary_sources(
        source,
        &[],
        summary_sources,
        false,
        external_facts,
    )
}

pub fn translate_source_with_context_sources_and_summary_sources(
    source: &str,
    context_sources: &[String],
    summary_sources: &[String],
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
) -> Translation {
    translate_source_with_context_sources_and_summary_sources_and_optional_original_type_context(
        source, context_sources, summary_sources, context_sources_are_emitted, external_facts, None,
    )
}

pub fn translate_source_with_context_sources_and_summary_sources_and_original_type_context(
    source: &str,
    context_sources: &[String],
    summary_sources: &[String],
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    binding: OriginalTypeSelectionBinding<'_>,
) -> Translation {
    translate_source_with_context_sources_and_summary_sources_and_optional_original_type_context(
        source, context_sources, summary_sources, context_sources_are_emitted, external_facts, Some(binding),
    )
}

fn translate_source_with_context_sources_and_summary_sources_and_optional_original_type_context(
    source: &str,
    context_sources: &[String],
    summary_sources: &[String],
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    original_type_binding: Option<OriginalTypeSelectionBinding<'_>>,
) -> Translation {
    if let Err(reason) = validate_original_type_route(original_type_binding, 1, context_sources.len(), summary_sources.len(), None, external_facts) {
        let mut diagnostics = DiagnosticBag::new();
        diagnostics.error("original_java_authority_mismatch", reason);
        return Translation { rust: String::new(), diagnostics };
    }
    if let Some(context)=&external_facts.original_raw_collection_context {
        let sources=std::iter::once(source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_original_sources(&sources){let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);return Translation{rust:String::new(),diagnostics};}
    }
    if let Some(context)=&external_facts.original_anonymous_class_context {
        let sources=std::iter::once(source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_companion_contexts(external_facts).and_then(|_|context.validate_original_sources(&sources)){let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);return Translation{rust:String::new(),diagnostics};}
    }
    if let Some(context)=&external_facts.original_object_equals_context {
        let sources=std::iter::once(source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_original_sources(&sources){let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);return Translation{rust:String::new(),diagnostics};}
    }
    if let Some(context)=&external_facts.original_object_hash_context {
        let sources=std::iter::once(source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_companion_contexts(external_facts).and_then(|_|context.validate_original_sources(&sources)){let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason);return Translation{rust:String::new(),diagnostics};}
    }
    let mut parsed = parser::parse_java_source(source);
    let mut summary_program = Program::default();
    let mut summary_facts = FactSet::default();
    let mut context_diagnostics = DiagnosticBag::new();
    let mut parsed_context = Vec::with_capacity(context_sources.len());
    for context_source in context_sources {
        let mut context_parsed = parser::parse_java_source(context_source);
        context_diagnostics.extend(context_parsed.diagnostics.clone());
        parsed_context.push(context_parsed);
    }
    // All source declarations must be known before a binder receives an
    // identity: an unrelated class in another file can have the same spelling.
    let mut parsed_summaries = summary_sources
        .iter()
        .map(|source| parser::parse_java_source(source))
        .collect::<Vec<_>>();
    let type_census = {
        let mut units = vec![(&mut parsed.program, source)];
        units.extend(parsed_context.iter_mut().zip(context_sources).map(|(unit, text)| (&mut unit.program, text.as_str())));
        units.extend(parsed_summaries.iter_mut().zip(summary_sources).map(|(unit, text)| (&mut unit.program, text.as_str())));
        match original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut units, original_type_context_binding(original_type_binding)) {
            Ok(receipt) => receipt,
            Err(pending) => {
                for reason in pending {context_diagnostics.error("original_string_type_binding_pending",reason);}
                context_diagnostics.extend(parsed.diagnostics);
                return Translation{rust:String::new(),diagnostics:context_diagnostics};
            }
        }
    };
    let anonymous_preparation = {
        use original_java_authority::OriginalTypeUnitRole as Role;
        let mut units = vec![(&mut parsed.program, source, Role::Primary)];
        units.extend(parsed_context.iter_mut().zip(context_sources).map(|(unit, text)| (&mut unit.program, text.as_str(), Role::Context)));
        units.extend(parsed_summaries.iter_mut().zip(summary_sources).map(|(unit, text)| (&mut unit.program, text.as_str(), Role::Summary)));
        anonymous_lifting::lift_stateless_anonymous_units(&mut units, &type_census, external_facts.original_anonymous_class_context.as_ref())
    };
    if let Err(reason) = anonymous_preparation {
        context_diagnostics.error("original_anonymous_preparation_mismatch", reason);
        context_diagnostics.extend(parsed.diagnostics);
        return Translation { rust: String::new(), diagnostics: context_diagnostics };
    }
    let binder_scopes={let mut units=vec![&parsed.program];units.extend(parsed_context.iter().map(|p|&p.program));units.extend(parsed_summaries.iter().map(|p|&p.program));scoped_type_parameters::original_scopes_for_programs(&units)};
    let mut binder_names=BTreeSet::new();if let Ok(scopes)=&binder_scopes{scopes.reserve_identifiers(&mut binder_names);}
    for reason in prepare_program_after_parse_with_scopes(&mut parsed.program,source,&binder_scopes,&mut binder_names){context_diagnostics.error("original_binder_body_scope_pending",reason);}
    for (unit,text) in parsed_context.iter_mut().zip(context_sources){for reason in prepare_program_after_parse_with_scopes(&mut unit.program,text,&binder_scopes,&mut binder_names){context_diagnostics.error("original_binder_body_scope_pending",reason);}}
    let original_spliterator_ancestry;
    {
        let mut programs = Vec::with_capacity(1 + parsed_context.len());
        programs.push(&mut parsed.program);
        for context_parsed in &mut parsed_context {
            programs.push(&mut context_parsed.program);
        }
        qualify_duplicate_program_type_names(&mut programs);
        for summary in &mut parsed_summaries {
            programs.push(&mut summary.program);
        }
        let binder_catalog = scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
        for program in &mut programs {
            for reason in binder_catalog.normalize(program){context_diagnostics.error("original_binder_body_scope_pending",reason);}
        }
        resolve::normalize_native_optional_units(&mut programs);
        let units = programs.iter().map(|program| &**program).collect::<Vec<_>>();
        use original_java_authority::OriginalTypeUnitRole as Role;
        let source_rows=std::iter::once((source,Role::Primary))
            .chain(context_sources.iter().map(|s|(s.as_str(),Role::Context)))
            .chain(summary_sources.iter().map(|s|(s.as_str(),Role::Summary))).collect::<Vec<_>>();
        let owner_inputs=units.iter().zip(&source_rows).map(|(p,(source,role))|(*p,*source,*role)).collect::<Vec<_>>();
        let owner_scope=type_census.hierarchy_owner_scope(&owner_inputs);
        original_spliterator_ancestry = java_spliterator_plan::collect_original_units_with_owner_scope(&units,owner_scope.as_ref());
    }
    let source_emission_context=single_source_emission_plan(&parsed.program,&parsed_context,context_sources_are_emitted);
    let mut source_program = parsed.program.clone();
    for context_parsed in &parsed_context {
        merge_program_context(&mut source_program, context_parsed.program.clone());
        summary_facts.extend_from(summary_field_nullability_facts_from_program(
            &context_parsed.program,
            external_facts,
        ));
        summary_facts.extend_from(typed_source_method_nullability_facts_from_program(
            &context_parsed.program,
            &summary_facts,
        ));
    }
    // Pooled across files, because a constant may be defined in terms of one
    // owned by another class in another file. Type names are qualified with
    // each file's own package here; the merged program no longer knows them.
    let mut summary_constant_declarations = Vec::new();
    let mut prepared_summary_inputs = Vec::new();
    for summary_parsed in parsed_summaries {
        context_diagnostics.extend(summary_parsed.diagnostics);
        summary_facts.extend_from(resolve::declaration_facts_from_program(
            &summary_parsed.program,
        ));
        summary_facts.extend_from(summary_field_nullability_facts_from_program(
            &summary_parsed.program,
            external_facts,
        ));
        summary_facts.extend_from(typed_source_method_nullability_facts_from_program(
            &summary_parsed.program,
            &summary_facts,
        ));
        summary_constant_declarations.extend(resolve::static_final_constant_declarations(
            &summary_parsed.program,
        ));
        let mut summary_declarations = declaration_only_program(summary_parsed.program);
        resolve::assign_rust_names_to_context_program(&mut summary_declarations);
        prepared_summary_inputs.push(summary_declarations.clone());
        merge_program_context(&mut summary_program, summary_declarations.clone());
        merge_program_context(&mut source_program, summary_declarations);
    }
    summary_facts.extend_from(resolve::constant_value_facts_from_declarations(
        &summary_constant_declarations,
    ));
    let prepared_types = {
        let inputs = std::iter::once(&parsed.program).chain(parsed_context.iter().map(|unit| &unit.program)).chain(prepared_summary_inputs.iter()).collect::<Vec<_>>();
        match type_census.seal_prepared(&source_program, &inputs, original_string_type_binding::PreparedNamespaceMerge::PrimaryInput) {
            Ok(prepared) => prepared,
            Err(reason) => { context_diagnostics.error("original_string_type_preparation_mismatch",reason); return Translation{rust:String::new(),diagnostics:context_diagnostics}; }
        }
    };
    let source_program_context =
        (!context_sources.is_empty() || !summary_sources.is_empty()).then_some(source_program);
    let support_program_context = source_program_context.clone();
    let summary_program_context = (!summary_sources.is_empty()).then_some(summary_program);
    let mut effective_external_facts =
        effective_external_facts_with_stdlib(external_facts, Some(summary_facts));
    // This producer owns the entire current source context. An external
    // FactSet from an older translation cannot certify a reused source name.
    effective_external_facts.source_spliterator_ancestry = original_spliterator_ancestry;
    let mut translation = translate_parsed_source_with_context(
        parsed,
        source_program_context.clone(),
        source_program_context,
        support_program_context,
        summary_program_context,
        Some(source_emission_context),
        context_sources_are_emitted,
        &effective_external_facts,
        prepared_types,
    );
    translation.diagnostics.extend(context_diagnostics);
    if !external_facts.java_string_identity_representation
        && translation
            .rust
            .contains("unsupported Java String reference identity comparison requires string identity representation")
    {
        let mut identity_facts = external_facts.clone();
        identity_facts.java_string_identity_representation = true;
        return translate_source_with_context_sources_and_summary_sources_and_optional_original_type_context(
            source,
            context_sources,
            summary_sources,
            context_sources_are_emitted,
            &identity_facts,
            original_type_binding,
        );
    }
    translation
}

pub fn translate_batch_sources_with_context_sources_and_summary_sources(
    primary_sources: &[BatchSource],
    context_sources: &[String],
    summary_sources: &[String],
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
) -> Vec<BatchTranslation> {
    translate_batch_sources_with_context_sources_summary_sources_and_options(
        primary_sources,
        context_sources,
        summary_sources,
        context_sources_are_emitted,
        external_facts,
        &BatchTranslationOptions::default(),
    )
    .translations
}

pub fn translate_batch_sources_with_context_sources_summary_sources_and_options(
    primary_sources: &[BatchSource],
    context_sources: &[String],
    summary_sources: &[String],
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    options: &BatchTranslationOptions,
) -> BatchTranslationReport {
    translate_batch_sources_with_context_sources_summary_sources_options_and_optional_original_type_context(
        primary_sources, context_sources, summary_sources, context_sources_are_emitted, external_facts, options, None,
    )
}

pub fn translate_batch_sources_with_context_sources_summary_sources_and_options_and_original_type_context(
    primary_sources: &[BatchSource],
    context_sources: &[String],
    summary_sources: &[String],
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    options: &BatchTranslationOptions,
    binding: OriginalTypeSelectionBinding<'_>,
) -> BatchTranslationReport {
    translate_batch_sources_with_context_sources_summary_sources_options_and_optional_original_type_context(
        primary_sources, context_sources, summary_sources, context_sources_are_emitted, external_facts, options, Some(binding),
    )
}

fn translate_batch_sources_with_context_sources_summary_sources_options_and_optional_original_type_context(
    primary_sources: &[BatchSource],
    context_sources: &[String],
    summary_sources: &[String],
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    options: &BatchTranslationOptions,
    original_type_binding: Option<OriginalTypeSelectionBinding<'_>>,
) -> BatchTranslationReport {
    let output_scope = options.output_scope(primary_sources);
    if let Err(reason) = options.validate_output_selection(primary_sources) {
        let translations = primary_sources.iter().map(|source| {
            let mut diagnostics=DiagnosticBag::new();
            diagnostics.error("invalid_diagnostic_output_selection",reason.clone());
            BatchTranslation::new(source.path().to_owned(),String::new(),diagnostics)
        }).collect();
        return BatchTranslationReport { output_scope, output_selection_error:Some(reason), translations, timings:Default::default(), analysis_profile:Default::default(), events:Vec::new() };
    }

    if let Err(reason) = validate_original_type_route(original_type_binding, primary_sources.len(), context_sources.len(), summary_sources.len(), Some(primary_sources), external_facts) {
        let translations = primary_sources.iter().map(|source| {
            let mut diagnostics = DiagnosticBag::new();
            diagnostics.error("original_java_authority_mismatch", reason.clone());
            BatchTranslation::new(source.path().to_owned(), String::new(), diagnostics)
        }).collect();
        return BatchTranslationReport { output_scope: output_scope.clone(), output_selection_error:None, translations, timings: Default::default(), analysis_profile: Default::default(), events: Vec::new() };
    }
    if let Some(context)=&external_facts.original_raw_collection_context {
        let sources=primary_sources.iter().map(BatchSource::source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_original_sources(&sources){
            let translations=primary_sources.iter().map(|source|{let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason.clone());BatchTranslation::new(source.path().to_owned(),String::new(),diagnostics)}).collect();
            return BatchTranslationReport{ output_scope: output_scope.clone(), output_selection_error:None,translations,timings:Default::default(),analysis_profile:Default::default(),events:Vec::new()};
        }
    }
    if let Some(context)=&external_facts.original_anonymous_class_context {
        let sources=primary_sources.iter().map(BatchSource::source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_companion_contexts(external_facts).and_then(|_|context.validate_original_sources(&sources)){
            let translations=primary_sources.iter().map(|source|{let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason.clone());BatchTranslation::new(source.path().to_owned(),String::new(),diagnostics)}).collect();
            return BatchTranslationReport{ output_scope: output_scope.clone(), output_selection_error:None,translations,timings:Default::default(),analysis_profile:Default::default(),events:Vec::new()};
        }
    }
    if let Some(context)=&external_facts.original_object_equals_context {
        let sources=primary_sources.iter().map(BatchSource::source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_original_sources(&sources){
            let translations=primary_sources.iter().map(|source|{let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason.clone());BatchTranslation::new(source.path().to_owned(),String::new(),diagnostics)}).collect();
            return BatchTranslationReport{ output_scope: output_scope.clone(), output_selection_error:None,translations,timings:Default::default(),analysis_profile:Default::default(),events:Vec::new()};
        }
    }
    if let Some(context)=&external_facts.original_object_hash_context {
        let sources=primary_sources.iter().map(BatchSource::source).chain(context_sources.iter().map(String::as_str)).chain(summary_sources.iter().map(String::as_str)).collect::<Vec<_>>();
        if let Err(reason)=context.validate_companion_contexts(external_facts).and_then(|_|context.validate_original_sources(&sources)){
            let translations=primary_sources.iter().map(|source|{let mut diagnostics=DiagnosticBag::new();diagnostics.error("original_java_authority_mismatch",reason.clone());BatchTranslation::new(source.path().to_owned(),String::new(),diagnostics)}).collect();
            return BatchTranslationReport{ output_scope: output_scope.clone(), output_selection_error:None,translations,timings:Default::default(),analysis_profile:Default::default(),events:Vec::new()};
        }
    }
    let batch_start = Instant::now();
    let event_sink = options.event_sink();
    let mut timings = BatchTranslationTimings::default();
    let mut parsed_primary = Vec::with_capacity(primary_sources.len());
    let mut parsed_context = Vec::with_capacity(context_sources.len());
    let mut source_program = Program::default();
    let mut context_diagnostics = DiagnosticBag::new();

    emit_batch_phase_progress(
        event_sink,
        "batch_primary_parse",
        "running",
        batch_start.elapsed().as_millis(),
        &format!("{} primary files", primary_sources.len()),
    );
    let primary_parse_start = Instant::now();
    for source in primary_sources {
        let mut parsed = parser::parse_java_source(source.source());
        // A *primary* file's parse diagnostics belong to that file, and already
        // reach it through `parsed.diagnostics` in
        // `translate_parsed_source_with_batch_context`. Adding them to the
        // batch-wide bag as well gave every file in the batch every other file's
        // parse errors -- so one unparseable file marked all its clean siblings
        // `errors`, and was itself counted twice. The bag is for *context* and
        // summary sources, which really are shared; that is the invariant the
        // single-file path above keeps. See claude_audits/0055.
        parsed_primary.push((source.path().to_string(), parsed));
    }
    timings.primary_parse_ms = primary_parse_start.elapsed().as_millis();
    emit_batch_phase_progress(
        event_sink,
        "batch_primary_parse",
        "ok",
        timings.primary_parse_ms,
        &format!("{} primary files", primary_sources.len()),
    );

    let mut summary_program = Program::default();
    let mut summary_facts = FactSet::default();
    emit_batch_phase_progress(
        event_sink,
        "batch_context_parse",
        "running",
        batch_start.elapsed().as_millis(),
        &format!("{} context files", context_sources.len()),
    );
    let context_parse_start = Instant::now();
    for context_source in context_sources {
        let mut context_parsed = parser::parse_java_source(context_source);
        context_diagnostics.extend(context_parsed.diagnostics.clone());
        parsed_context.push(context_parsed);
    }
    // All source declarations must be known before a binder receives an
    // identity: an unrelated class in another file can have the same spelling.
    let mut parsed_summaries = summary_sources
        .iter()
        .map(|source| parser::parse_java_source(source))
        .collect::<Vec<_>>();
    let original_type_binding_start = Instant::now();
    emit_batch_phase_progress(
        event_sink, "batch_original_type_bind", "running",
        batch_start.elapsed().as_millis(), "validate and bind original TYPE census",
    );
    let type_census = {
        let mut units = parsed_primary.iter_mut().zip(primary_sources).map(|((_, unit), source)| (&mut unit.program, source.source())).collect::<Vec<_>>();
        units.extend(parsed_context.iter_mut().zip(context_sources).map(|(unit, text)| (&mut unit.program, text.as_str())));
        units.extend(parsed_summaries.iter_mut().zip(summary_sources).map(|(unit, text)| (&mut unit.program, text.as_str())));
        match original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut units, original_type_context_binding(original_type_binding)) {
            Ok(receipt) => receipt,
            Err(pending) => {
                emit_batch_phase_progress(
                    event_sink, "batch_original_type_bind", "error",
                    original_type_binding_start.elapsed().as_millis(),
                    &format!("{} pending original TYPE bindings", pending.len()),
                );
                for reason in pending {context_diagnostics.error("original_string_type_binding_pending",reason);}
                let translations=parsed_primary.into_iter().map(|(path,parsed)|{
                    let mut diagnostics=parsed.diagnostics;diagnostics.extend(context_diagnostics.clone());
                    BatchTranslation::new(path,String::new(),diagnostics)
                }).collect();
                return BatchTranslationReport{ output_scope: output_scope.clone(), output_selection_error:None,translations,timings,analysis_profile:Default::default(),events:Vec::new()};
            }
        }
    };
    emit_batch_phase_progress(
        event_sink, "batch_original_type_bind", "ok",
        original_type_binding_start.elapsed().as_millis(), "original TYPE census bound",
    );
    let anonymous_preparation_start = Instant::now();
    emit_batch_phase_progress(
        event_sink, "batch_anonymous_preparation", "running",
        batch_start.elapsed().as_millis(), "prepare original anonymous declarations",
    );
    let anonymous_preparation = {
        use original_java_authority::OriginalTypeUnitRole as Role;
        let mut units = parsed_primary.iter_mut().zip(primary_sources).map(|((_, unit), source)| (&mut unit.program, source.source(), Role::Primary)).collect::<Vec<_>>();
        units.extend(parsed_context.iter_mut().zip(context_sources).map(|(unit, text)| (&mut unit.program, text.as_str(), Role::Context)));
        units.extend(parsed_summaries.iter_mut().zip(summary_sources).map(|(unit, text)| (&mut unit.program, text.as_str(), Role::Summary)));
        anonymous_lifting::lift_stateless_anonymous_units(&mut units, &type_census, external_facts.original_anonymous_class_context.as_ref())
    };
    if let Err(reason) = anonymous_preparation {
        emit_batch_phase_progress(
            event_sink, "batch_anonymous_preparation", "error",
            anonymous_preparation_start.elapsed().as_millis(), &reason,
        );
        context_diagnostics.error("original_anonymous_preparation_mismatch", reason);
        let translations = parsed_primary.into_iter().map(|(path, parsed)| {
            let mut diagnostics = parsed.diagnostics; diagnostics.extend(context_diagnostics.clone());
            BatchTranslation::new(path, String::new(), diagnostics)
        }).collect();
        return BatchTranslationReport { output_scope: output_scope.clone(), output_selection_error:None, translations, timings, analysis_profile: Default::default(), events: Vec::new() };
    }
    emit_batch_phase_progress(
        event_sink, "batch_anonymous_preparation", "ok",
        anonymous_preparation_start.elapsed().as_millis(), "original anonymous declarations prepared",
    );
    let context_preparation_start = Instant::now();
    emit_batch_phase_progress(
        event_sink, "batch_context_prepare", "running",
        batch_start.elapsed().as_millis(), "normalize binders and assemble source context",
    );
    let binder_scopes={let mut units=parsed_primary.iter().map(|(_,p)|&p.program).collect::<Vec<_>>();units.extend(parsed_context.iter().map(|p|&p.program));units.extend(parsed_summaries.iter().map(|p|&p.program));scoped_type_parameters::original_scopes_for_programs(&units)};
    let mut binder_names=BTreeSet::new();if let Ok(scopes)=&binder_scopes{scopes.reserve_identifiers(&mut binder_names);}
    for ((_,unit),source) in parsed_primary.iter_mut().zip(primary_sources){for reason in prepare_program_after_parse_with_scopes(&mut unit.program,source.source(),&binder_scopes,&mut binder_names){context_diagnostics.error("original_binder_body_scope_pending",reason);}}
    for (unit,text) in parsed_context.iter_mut().zip(context_sources){for reason in prepare_program_after_parse_with_scopes(&mut unit.program,text,&binder_scopes,&mut binder_names){context_diagnostics.error("original_binder_body_scope_pending",reason);}}
    let original_spliterator_ancestry;
    {
        let mut programs = Vec::with_capacity(parsed_primary.len() + parsed_context.len());
        for (_, parsed) in &mut parsed_primary {
            programs.push(&mut parsed.program);
        }
        for parsed in &mut parsed_context {
            programs.push(&mut parsed.program);
        }
        qualify_duplicate_program_type_names(&mut programs);
        for summary in &mut parsed_summaries {
            programs.push(&mut summary.program);
        }
        let binder_catalog = scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
        for program in &mut programs {
            for reason in binder_catalog.normalize(program){context_diagnostics.error("original_binder_body_scope_pending",reason);}
        }
        resolve::normalize_native_optional_units(&mut programs);
        let units = programs.iter().map(|program| &**program).collect::<Vec<_>>();
        use original_java_authority::OriginalTypeUnitRole as Role;
        let source_rows=primary_sources.iter().map(|s|(s.source(),Role::Primary))
            .chain(context_sources.iter().map(|s|(s.as_str(),Role::Context)))
            .chain(summary_sources.iter().map(|s|(s.as_str(),Role::Summary))).collect::<Vec<_>>();
        let owner_inputs=units.iter().zip(&source_rows).map(|(p,(source,role))|(*p,*source,*role)).collect::<Vec<_>>();
        let owner_scope=type_census.hierarchy_owner_scope(&owner_inputs);
        original_spliterator_ancestry = java_spliterator_plan::collect_original_units_with_owner_scope(&units,owner_scope.as_ref());
    }
    for (_, parsed) in &parsed_primary {
        merge_program_context(&mut source_program, parsed.program.clone());
    }
    for parsed in &parsed_context {
        merge_program_context(&mut source_program, parsed.program.clone());
        summary_facts.extend_from(summary_field_nullability_facts_from_program(
            &parsed.program,
            external_facts,
        ));
        summary_facts.extend_from(typed_source_method_nullability_facts_from_program(
            &parsed.program,
            &summary_facts,
        ));
    }
    emit_batch_phase_progress(
        event_sink, "batch_context_prepare", "ok",
        context_preparation_start.elapsed().as_millis(), "source context assembled",
    );
    timings.context_parse_ms = context_parse_start.elapsed().as_millis();
    emit_batch_phase_progress(
        event_sink,
        "batch_context_parse",
        "ok",
        timings.context_parse_ms,
        &format!("{} context files", context_sources.len()),
    );
    emit_batch_phase_progress(
        event_sink,
        "batch_summary_parse",
        "running",
        batch_start.elapsed().as_millis(),
        &format!("{} summary files", summary_sources.len()),
    );
    let summary_parse_start = Instant::now();
    // Pooled across files, because a constant may be defined in terms of one
    // owned by another class in another file. Type names are qualified with
    // each file's own package here; the merged program no longer knows them.
    let mut summary_constant_declarations = Vec::new();
    let mut prepared_summary_inputs = Vec::new();
    for summary_parsed in parsed_summaries {
        context_diagnostics.extend(summary_parsed.diagnostics);
        summary_facts.extend_from(resolve::declaration_facts_from_program(
            &summary_parsed.program,
        ));
        summary_facts.extend_from(summary_field_nullability_facts_from_program(
            &summary_parsed.program,
            external_facts,
        ));
        summary_facts.extend_from(typed_source_method_nullability_facts_from_program(
            &summary_parsed.program,
            &summary_facts,
        ));
        summary_constant_declarations.extend(resolve::static_final_constant_declarations(
            &summary_parsed.program,
        ));
        let mut summary_declarations = declaration_only_program(summary_parsed.program);
        resolve::assign_rust_names_to_context_program(&mut summary_declarations);
        prepared_summary_inputs.push(summary_declarations.clone());
        merge_program_context(&mut summary_program, summary_declarations.clone());
        merge_program_context(&mut source_program, summary_declarations);
    }
    summary_facts.extend_from(resolve::constant_value_facts_from_declarations(
        &summary_constant_declarations,
    ));
    timings.summary_parse_ms = summary_parse_start.elapsed().as_millis();
    emit_batch_phase_progress(
        event_sink,
        "batch_summary_parse",
        "ok",
        timings.summary_parse_ms,
        &format!("{} summary files", summary_sources.len()),
    );

    let mut effective_external_facts =
        effective_external_facts_with_stdlib(external_facts, Some(summary_facts));
    // This producer owns the entire current source context. An external
    // FactSet from an older translation cannot certify a reused source name.
    effective_external_facts.source_spliterator_ancestry = original_spliterator_ancestry;
    emit_batch_phase_progress(
        event_sink,
        "batch_global_analysis",
        "running",
        batch_start.elapsed().as_millis(),
        "resolver/semantic/representation/signature",
    );
    let global_analysis_start = Instant::now();
    let source_emission = batch_source_emission_plan(
        &parsed_primary, &parsed_context, context_sources_are_emitted, options,
    );
    let prepared_types_result = {
        let inputs = parsed_primary.iter().map(|(_,unit)| &unit.program).chain(parsed_context.iter().map(|unit| &unit.program)).chain(prepared_summary_inputs.iter()).collect::<Vec<_>>();
        type_census.seal_prepared(&source_program, &inputs, original_string_type_binding::PreparedNamespaceMerge::Empty)
    };
    let prepared_types = match prepared_types_result {
        Ok(prepared) => prepared,
        Err(reason) => {
            context_diagnostics.error("original_string_type_preparation_mismatch",reason);
            let translations = parsed_primary.into_iter().map(|(path,parsed)| {
                let mut diagnostics=parsed.diagnostics;diagnostics.extend(context_diagnostics.clone());
                BatchTranslation::new(path,String::new(),diagnostics)
            }).collect();
            return BatchTranslationReport{ output_scope: output_scope.clone(), output_selection_error:None,translations,timings,analysis_profile:Default::default(),events:Vec::new()};
        }
    };
    let mut context_build = build_batch_translation_context(
        source_program,
        summary_program,
        context_sources_are_emitted,
        &effective_external_facts,
        &source_emission,
        event_sink,
        batch_start,
        Some(prepared_types),
    );
    context_diagnostics.extend(context_build.diagnostics.clone());
    timings.global_analysis_ms = global_analysis_start.elapsed().as_millis();
    timings.global_resolve_ms = context_build.timings.global_resolve_ms;
    timings.global_semantic_ms = context_build.timings.global_semantic_ms;
    timings.global_representation_ms = context_build.timings.global_representation_ms;
    timings.global_signature_ms = context_build.timings.global_signature_ms;
    emit_batch_phase_progress(
        event_sink,
        "batch_global_analysis",
        "ok",
        timings.global_analysis_ms,
        "resolver/semantic/representation/signature",
    );

    emit_batch_phase_progress(
        event_sink,
        "batch_emission",
        "running",
        batch_start.elapsed().as_millis(),
        &format!("jobs={}", options.emission_jobs().max(1)),
    );
    let emission_start = Instant::now();
    let parsed_primary = parsed_primary
        .into_iter()
        .enumerate()
        .filter_map(|(index, (path, parsed))| {
            options.lowers_primary(&path).then_some((index, path, parsed))
        })
        .collect::<Vec<_>>();
    let emitted_primary_count = parsed_primary.len();
    let (translations, events) = emit_batch_translations(
        parsed_primary,
        &context_build.context,
        &context_diagnostics,
        options.emission_jobs().max(1),
        options.event_sink(),
        options.completion_sink(),
    );
    timings.emission_ms = emission_start.elapsed().as_millis();
    emit_batch_phase_progress(
        event_sink,
        "batch_emission",
        "ok",
        timings.emission_ms,
        &format!(
            "jobs={}, files={emitted_primary_count}",
            options.emission_jobs().max(1)
        ),
    );
    let mut analysis_profile = context_build.analysis_profile;
    analysis_profile.primary_files = primary_sources.len();
    analysis_profile.context_files = context_sources.len();
    analysis_profile.summary_files = summary_sources.len();
    BatchTranslationReport { output_scope: output_scope.clone(), output_selection_error:None,
        translations,
        timings,
        analysis_profile,
        events,
    }
}

fn effective_external_facts_with_stdlib(
    external_facts: &FactSet,
    summary_facts: Option<FactSet>,
) -> FactSet {
    let mut effective = stdlib::rust_stdlib_signature_facts();
    effective.extend_from(external_facts.clone());
    if effective.native_process_launch_profile.is_some() || effective.original_raw_collection_context.as_ref().is_some_and(|context|!context.declarations().is_empty()){
        effective.java_string_identity_representation=true;
    }

    if let Some(summary_facts) = summary_facts {
        effective.extend_from(summary_facts);
    }
    crate::native_url_original_provider::install_profile_abis(&mut effective);
    crate::native_reflection_provider::install_profile_abis(&mut effective);
    crate::native_process_clock::install_profile_abis(&mut effective);
    crate::native_system_property::install_profile_abis(&mut effective);
    effective
}

fn summary_field_nullability_facts_from_program(
    program: &Program,
    external_facts: &FactSet,
) -> FactSet {
    let resolved = resolve::resolve_program(program, DiagnosticBag::new());
    let semantic = semantic_analysis::analyze_program_with_config(
        &resolved.program,
        &resolved.facts,
        &FactSet::default(),
        semantic_analysis_config_from_facts(external_facts),
    );
    let mut facts = FactSet::default();
    facts.field_nullability_facts = semantic.facts.field_nullability_facts;
    collect_conservative_support_field_nullability_facts(program, &mut facts);
    facts
}

fn collect_conservative_support_field_nullability_facts(program: &Program, facts: &mut FactSet) {
    for ty in &program.types {
        collect_conservative_support_field_nullability_facts_for_type(ty, facts);
    }
}

fn collect_conservative_support_field_nullability_facts_for_type(
    ty: &TypeDecl,
    facts: &mut FactSet,
) {
    for member in &ty.members {
        match member {
            Member::Field(field)
                if !matches!(field.ty, JavaType::Void | JavaType::Primitive(_))
                    && facts.field_nullability_for(&ty.name, &field.name).is_none() =>
            {
                facts
                    .field_nullability_facts
                    .push(facts::FieldNullabilityFact {
                        field: facts::FieldKey::source_field(ty, field),
                        state: facts::NullabilityState::MaybeNull,
                        provenance: facts::FieldNullabilityProvenance::ConservativeFallback,
                    });
            }
            Member::Type(nested) => {
                collect_conservative_support_field_nullability_facts_for_type(nested, facts);
            }
            Member::Field(_)
            | Member::Method(_) | Member::InstanceInitializer(_)
            | Member::Constructor(_)
            | Member::Unsupported { .. } => {}
        }
    }
}

fn typed_source_method_nullability_facts_from_program(
    program: &Program,
    facts: &FactSet,
) -> FactSet {
    let mut out = FactSet::default();
    let mut working_facts = facts.clone();
    for ty in &program.types {
        collect_typed_source_method_nullability_facts_for_type(ty, &mut working_facts, &mut out);
    }
    out
}

fn collect_typed_source_method_nullability_facts_for_type(
    ty: &TypeDecl,
    facts: &mut FactSet,
    out: &mut FactSet,
) {
    for member in &ty.members {
        match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                let return_nullability =
                    signature::typed_source_method_return_nullability_constraints(
                        ty, method, facts,
                    )
                    .into_iter()
                    .find_map(|constraint| match constraint {
                        signature::SignatureConstraint::RequiredStorageNullability(state) => {
                            Some(state)
                        }
                        _ => None,
                    })
                    .unwrap_or(facts::NullabilityState::Unknown);
                if return_nullability != facts::NullabilityState::Unknown {
                    let effect = facts::MethodEffectFact {
                        method: facts::MethodKey::source_method(ty, method),
                        receiver_mutability: facts::ReceiverMutabilityFact::Unknown,
                        return_nullability,
                        thrown: Vec::new(),
                        provenance: facts::FactProvenance::ParsedSource,
                    };
                    facts.method_effect_facts.push(effect.clone());
                    out.method_effect_facts.push(effect);
                }
            }
            Member::Type(nested) => {
                collect_typed_source_method_nullability_facts_for_type(nested, facts, out);
            }
            Member::Field(_) | Member::Constructor(_) | Member::Unsupported { .. } => {}
        }
    }
}

struct BatchTranslationContext {
    source_symbols: resolve::SourceSymbols,
    support_program: Program,
    summary_program: Program,
    context_sources_are_emitted: bool,
    external_facts: FactSet,
    semantic: semantic_analysis::SemanticFacts,
    representations: representation::RepresentationPlan,
    signatures: signature::SignaturePlan,
    callable_context: lower::LoweringCallableContext,
}

struct BatchTranslationContextBuild {
    context: BatchTranslationContext,
    diagnostics: DiagnosticBag,
    analysis_profile: BatchAnalysisProfile,
    timings: BatchTranslationTimings,
}

/// These invalidate the shared original declaration/TYPE frame. Ordinary
/// body-resolution diagnostics remain owner-local and are produced again by
/// per-file resolution; broadcasting them would reject unrelated batch files.
fn shared_batch_scope_diagnostics(resolved:&DiagnosticBag)->DiagnosticBag {
    let mut shared=DiagnosticBag::new();
    for diagnostic in resolved.iter() {
        if matches!(diagnostic.code(),
            "original_binder_body_scope_pending"
            |"original_string_type_binding_pending"
            |"original_string_type_preparation_mismatch"
            |"original_initializer_type_scope_pending"
            |"original_initializer_type_derivation_pending") {
            shared.push(diagnostic.severity(),diagnostic.code(),diagnostic.message(),diagnostic.span());
        }
    }
    shared
}

fn build_batch_translation_context(
    source_program: Program,
    summary_program: Program,
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    source_emission: &source_emission::SourceEmissionPlan,
    event_sink: Option<&(dyn Fn(BatchTranslationEvent) + Send + Sync)>,
    batch_start: Instant,
    prepared_types: Option<Arc<original_string_type_binding::PreparedOriginalTypeUnits>>,
) -> BatchTranslationContextBuild {
    build_batch_translation_context_with_world(
        source_program, summary_program, context_sources_are_emitted,
        external_facts, source_emission, event_sink, batch_start, prepared_types,
        execution_world::WorldPlan::default(),
    )
}

/// Select physical representation before solving signatures and publishing
/// layout products. A world supplies no original member/body authority.
fn build_batch_translation_context_with_world(
    source_program: Program,
    mut summary_program: Program,
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    source_emission: &source_emission::SourceEmissionPlan,
    event_sink: Option<&(dyn Fn(BatchTranslationEvent) + Send + Sync)>,
    batch_start: Instant,
    prepared_types: Option<Arc<original_string_type_binding::PreparedOriginalTypeUnits>>,
    world: execution_world::WorldPlan,
) -> BatchTranslationContextBuild {
    let mut timings = BatchTranslationTimings::default();
    let mut analysis_profile = BatchAnalysisProfile {
        program_types: count_program_types(&source_program),
        program_methods: count_program_methods(&source_program),
        program_constructors: count_program_constructors(&source_program),
        program_fields: count_program_fields(&source_program),
        external_fact_count: count_facts(external_facts),
        ..BatchAnalysisProfile::default()
    };
    emit_batch_phase_progress(
        event_sink,
        "batch_global_resolve_context",
        "running",
        batch_start.elapsed().as_millis(),
        "resolve_program_with_source_program_and_facts",
    );
    let resolve_start = Instant::now();
    // Capture exact emitted names from the full CURRENT prepared namespace,
    // before synthetic local-capture copies augment the analysis program.
    // Final selected backend facts are checked again by the origin renderer.
    let source_origin_membership = match prepared_types.as_deref().filter(|_| !world.is_jvm()) {
        Some(prepared) => source_origin_membership::SourceOriginMembership::from_current_namespace(
            &source_program, prepared, source_emission, external_facts,
        ).map(Arc::new),
        None => Ok(Arc::default()),
    };
    let source_symbols = match &prepared_types {
        Some(prepared) => resolve::source_symbols_from_prepared_original_types(&source_program,Arc::clone(prepared))
            .expect("compiler-published TYPE namespace is unchanged before symbol construction"),
        None => resolve::source_symbols_from_canonical_program(&source_program),
    };
    let mut context_diagnostics=DiagnosticBag::new();
    for reason in source_symbols.normalize_type_parameters(&mut summary_program){context_diagnostics.error("original_binder_body_scope_pending",reason);}
    let resolved_context = if prepared_types.is_some() {
        resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &source_program,context_diagnostics,&source_symbols,external_facts)
    } else {
        resolve::resolve_program_with_source_symbols_and_facts(
            &source_program,context_diagnostics,&source_symbols,external_facts)
    };
    timings.global_resolve_ms = resolve_start.elapsed().as_millis();
    emit_batch_phase_progress(
        event_sink,
        "batch_global_resolve_context",
        "ok",
        timings.global_resolve_ms,
        "resolve_program_with_source_program_and_facts",
    );

    emit_batch_phase_progress(
        event_sink,
        "batch_global_semantic",
        "running",
        batch_start.elapsed().as_millis(),
        "semantic_analysis::analyze_program",
    );
    let semantic_start = Instant::now();
    let mut resolved_context = resolved_context;
    // Resolution publishes declaration facts, not the selected native backend
    // models. The layout lease must check both at the effective-facts boundary.
    let mut charset_layout_facts = external_facts.clone();
    charset_layout_facts.extend_from(resolved_context.facts.clone());
    resolved_context.facts.native_charset_base_layouts = match native_charset_base_layout::collect(
        &resolved_context.program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &world,
    ) {
        Ok(catalog) => catalog,
        Err(reason) => {
            resolved_context.diagnostics.error("native_charset_base_layout", reason);
            Default::default()
        }
    };
    resolved_context.facts.native_hash_map_parent_layouts = native_hash_map_parent_layout::collect(
        &resolved_context.program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &world,
    );
    resolved_context.facts.native_array_list_parent_layouts = native_array_list_parent_layout::collect(
        &resolved_context.program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &world,
    );
    resolved_context.facts.native_gzip_bases = native_gzip_base::collect(
        &resolved_context.program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &world,
    );
    resolved_context.facts.native_checked_tree_map_fields = native_checked_tree_map_field::Catalog::collect(
        &resolved_context.program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &world,
    );
    resolved_context.facts.native_generic_field_object = native_generic_field_object::collect(
        &resolved_context.program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &world,
    );
    resolved_context.facts.native_generic_field_comparable = native_generic_field_comparable::collect(
        &resolved_context.program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &world,
    );
    // Charset constructor validation has a String identity fast path even
    // when the application contains no explicit String == expression.
    if resolved_context.facts.native_charset_base_layouts.has_layouts() {
        resolved_context.facts.java_string_identity_representation = true;
    }
    let support_program = program_with_synthetic_local_capture_types(
        resolved_context.program.clone(),
        &resolved_context.facts,
    );
    let mut source_emission = source_emission.clone();
    source_emission.prepare_native_executable_classes(&support_program, external_facts);
    let native_header_requirements = source_emission.native_constructor_header_requirements(&support_program);
    let mut semantic = semantic_analysis::analyze_program_with_config_and_source_symbols(
        &support_program,
        &resolved_context.facts,
        external_facts,
        semantic_analysis_config_from_facts(external_facts),
        &source_symbols,
    );
    // Keep a caller-selected carrier, while preserving the semantic pass's
    // type-aware discovery of Java String reference comparisons.
    semantic.facts.java_string_identity_representation |=
        external_facts.java_string_identity_representation;
    let mut native_storage_requirements =
        native_header_requirements.as_ref().cloned().unwrap_or_default();
    if !world.is_jvm() {
        native_monitor_call::extend_storage_requirements(
            &support_program, source_symbols.prepared_original_type_replay(),
            &semantic.facts, &mut native_storage_requirements,
        );
        native_output_stream_call::extend_storage_requirements(
            &support_program, source_symbols.prepared_original_type_replay(),
            &semantic.facts, &mut native_storage_requirements,
        );
        native_filter_stream::extend_input_storage_requirements(
            &support_program, source_symbols.prepared_original_type_replay(),
            &semantic.facts, &mut native_storage_requirements,
        );
        native_hash_map_parent_layout::extend_linked_hook_storage_requirements(
            &support_program, &semantic.facts, &mut native_storage_requirements,
        );
        semantic.facts.native_checked_tree_map_fields.extend_value_storage_requirements(
            &support_program, &mut native_storage_requirements,
        );
    }
    semantic.facts.storage_strategies = storage_strategy::plan_storage_with_provider_requirements(
        &support_program, &semantic.usage, &resolved_context.facts,
        &native_storage_requirements, &[],
    );
    timings.global_semantic_ms = semantic_start.elapsed().as_millis();
    emit_batch_phase_progress(
        event_sink,
        "batch_global_semantic",
        "ok",
        timings.global_semantic_ms,
        "semantic_analysis::analyze_program",
    );

    emit_batch_phase_progress(
        event_sink,
        "batch_global_representation",
        "running",
        batch_start.elapsed().as_millis(),
        "representation::plan_representations",
    );
    let representation_start = Instant::now();
    let mut representations =
        representation::plan_representations_with_prepared_source_aliases(
            &support_program, &semantic.facts,
            source_symbols.current_prepared_source_aliases(&support_program).as_ref(),
        );
    representations = representations.with_world_plan(world.clone());
    native_monitor_call::require_canonical_array_arguments(
        &support_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut representations,
    );
    native_output_stream_call::plan_source_representations(
        &support_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut representations, &source_emission,
    );
    native_filter_stream::plan_input_representations(
        &support_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut representations, &source_emission,
    );
    representations.admit_authenticated_abstract_templates(
        &support_program, &semantic.facts, source_symbols.prepared_original_type_replay(),
    );
    representations.project_source_hierarchy_carriers_into_facts(&mut semantic.facts);
    timings.global_representation_ms = representation_start.elapsed().as_millis();
    emit_batch_phase_progress(
        event_sink,
        "batch_global_representation",
        "ok",
        timings.global_representation_ms,
        "representation::plan_representations",
    );

    emit_batch_phase_progress(
        event_sink,
        "batch_global_signature",
        "running",
        batch_start.elapsed().as_millis(),
        "signature::solve_signatures",
    );
    let signature_start = Instant::now();
    let signature_progress = |event: signature::SignatureSolverProgressEvent| {
        emit_batch_phase_progress(
            event_sink,
            signature_solver_batch_phase(event.phase()),
            event.status(),
            event.elapsed_ms(),
            event.detail(),
        );
    };
    let profiled_signatures =
        signature::solve_signatures_and_provider_storage_with_original_types(
            &support_program,
            &mut representations,
            &semantic.usage,
            &mut semantic.facts,
            &support_program,
            &summary_program,
            &source_emission,
            event_sink.map(|_| &signature_progress as signature::SignatureSolverProgressSink<'_>),
            source_symbols.prepared_original_type_replay(),
        );
    timings.global_signature_ms = signature_start.elapsed().as_millis();
    let (signature_plan, signature_profile) = profiled_signatures.into_parts();
    if !world.is_jvm() {
        representations.record_native_linked_map_births(
            &support_program, &semantic.facts, &signature_plan, source_symbols.prepared_original_type_replay(),
        );
        representations.source_generic_allocations = signature_plan.source_generic_allocations.clone();
        representations.install_hierarchy_products(&support_program, &signature_plan);
        representations.complete_construction_headers_with_original_types(
        &support_program, &semantic.facts, &signature_plan, source_symbols.prepared_original_type_replay(),
    );
        representations.record_certified_flattened_state_base_edges_with_signatures(&support_program, &summary_program, &semantic.facts, &signature_plan);
        source_interface_projection::publish_with_signature_context_and_emission_plan(
            &support_program, &summary_program, &mut semantic.facts,
            &representations, &signature_plan, &source_emission,
        );
    }
    analysis_profile.signature = signature_profile;
    emit_batch_phase_progress(
        event_sink,
        "batch_global_signature",
        "ok",
        timings.global_signature_ms,
        "signature::solve_signatures",
    );

    // The whole batch shares one call graph and one fallibility/exception ABI
    // solution. Rebuilding these plans in every file emitter repeats an
    // identical whole-program fixpoint and dominates large-corpus runtime.
    emit_batch_phase_progress(
        event_sink, "batch_global_callable_context", "running", 0,
        "lower::plan_lowering_callable_context_with_original_types",
    );
    let callable_context_start = Instant::now();
    let mut callable_context = lower::plan_lowering_callable_context_with_source_symbols(
        &support_program,
        &summary_program,
        context_sources_are_emitted,
        &semantic.facts,
        &signature_plan,
        &representations,
        &source_symbols,
    );

    callable_context.source_emission=std::sync::Arc::new(source_emission.clone());
    callable_context.source_origin_membership = source_origin_membership.as_ref()
        .map(Arc::clone).unwrap_or_default();
    emit_batch_phase_progress(
        event_sink, "batch_global_callable_context", "ok",
        callable_context_start.elapsed().as_millis(),
        "lower::plan_lowering_callable_context_with_original_types",
    );
    BatchTranslationContextBuild {
        context: BatchTranslationContext {
            source_symbols,
            support_program,
            summary_program,
            context_sources_are_emitted,
            external_facts: external_facts.clone(),
            semantic,
            representations,
            signatures: signature_plan,
            callable_context,
        },
        diagnostics: {
            let mut diagnostics = shared_batch_scope_diagnostics(&resolved_context.diagnostics);
            if let Err(reason) = native_header_requirements {
                diagnostics.error("native_executable_catalogue_preparation", reason);
            }
            if let Err(reason) = source_origin_membership {
                diagnostics.error("native_source_origin_membership", reason);
            }
            diagnostics
        },
        analysis_profile,
        timings,
    }
}

fn emit_batch_phase_progress(
    event_sink: Option<&(dyn Fn(BatchTranslationEvent) + Send + Sync)>,
    phase: &'static str,
    status: &'static str,
    elapsed_ms: u128,
    detail: &str,
) {
    if let Some(event_sink) = event_sink {
        event_sink(BatchTranslationEvent::new(
            phase, 0, detail, elapsed_ms, status,
        ));
    }
}

fn signature_solver_batch_phase(phase: &'static str) -> &'static str {
    match phase {
        "collect_constraints" => "batch_global_signature_collect_constraints_live",
        "dependency_graph" => "batch_global_signature_dependency_graph_live",
        "scc_analysis" => "batch_global_signature_scc_live",
        "pass_plan" => "batch_global_signature_pass_plan_live",
        "fixpoint" => "batch_global_signature_fixpoint_live",
        "fixpoint_iteration" => "batch_global_signature_fixpoint_iteration_live",
        "fixpoint_iteration_cost" => "batch_global_signature_fixpoint_iteration_cost_live",
        "fixpoint_propagation_arm" => "batch_global_signature_fixpoint_propagation_arm_live",
        "fixpoint_component" => "batch_global_signature_fixpoint_component_live",
        "fixpoint_component_sweep" => "batch_global_signature_fixpoint_component_sweep_live",
        "plan_build" => "batch_global_signature_plan_build_live",
        _ => "batch_global_signature_progress",
    }
}

fn count_program_types(program: &Program) -> usize {
    program.types.iter().map(count_type_and_nested_types).sum()
}

fn count_type_and_nested_types(ty: &java_ir::TypeDecl) -> usize {
    1 + ty
        .members
        .iter()
        .filter_map(|member| match member {
            java_ir::Member::Type(nested) => Some(count_type_and_nested_types(nested)),
            _ => None,
        })
        .sum::<usize>()
}

fn count_program_methods(program: &Program) -> usize {
    program.types.iter().map(count_type_methods).sum()
}

fn count_type_methods(ty: &java_ir::TypeDecl) -> usize {
    ty.members
        .iter()
        .map(|member| match member {
            java_ir::Member::Method(_) => 1,
            java_ir::Member::Type(nested) => count_type_methods(nested),
            _ => 0,
        })
        .sum()
}

fn count_program_constructors(program: &Program) -> usize {
    program.types.iter().map(count_type_constructors).sum()
}

fn count_type_constructors(ty: &java_ir::TypeDecl) -> usize {
    ty.members
        .iter()
        .map(|member| match member {
            java_ir::Member::Constructor(_) => 1,
            java_ir::Member::Type(nested) => count_type_constructors(nested),
            _ => 0,
        })
        .sum()
}

fn count_program_fields(program: &Program) -> usize {
    program.types.iter().map(count_type_fields).sum()
}

fn count_type_fields(ty: &java_ir::TypeDecl) -> usize {
    ty.members
        .iter()
        .map(|member| match member {
            java_ir::Member::Field(_) => 1,
            java_ir::Member::Type(nested) => count_type_fields(nested),
            _ => 0,
        })
        .sum()
}

fn count_facts(facts: &FactSet) -> usize {
    facts.notes.len()
        + facts.captures.owners.len()
        + facts.captures.outer_field_plans.len()
        + usize::from(facts.captures.has_lifetime_observers)
        + facts.hierarchy_overrides.len()
        + facts.closed_hierarchy_facts.len()
        + facts.sealed_permits_facts.len()
        + facts.object_safety_facts.len()
        + facts.type_capability_overrides.len()
        + facts.owned_recovery_capability_facts.len()
        + facts.field_nullability_facts.len()
        + facts.trivial_accessor_facts.len()
        + facts.external_api_effect_facts.len()
        + facts.external_api_argument_effect_facts.len()
        + facts.external_ffi_handover_facts.len()
        + facts.external_constructor_argument_effect_facts.len()
        + facts.external_conversion_adapter_facts.len()
        + facts.external_crate_api_mapping_facts.len()
        + facts.external_crate_type_mapping_facts.len()
        + facts.external_original_reference_provider_facts.len()
        + facts.external_crate_constructor_mapping_facts.len()
        + facts.facade_abi_facts.len()
        + facts.external_rust_result_facts.len()
        + facts.external_rust_return_type_facts.len()
        + facts.external_constructor_rust_result_facts.len()
        + facts.external_constructor_facts.len()
        + facts.external_field_facts.len()
        + facts.method_effect_facts.len()
        + facts.recursion_facts.len()
        + facts.constructor_recursion_facts.len()
        + facts.control_flow_facts.len()
        + facts.unresolved_target_facts.len()
        + facts.dispatch_requirement_facts.len()
        + facts.exception_facts.len()
        + facts.catch_facts.len()
        + facts.external_library_packs.len()
        + facts.unsupported_external_api_facts.len()
        + facts.unsupported_external_constructor_facts.len()
        + facts.unsupported_external_field_facts.len()
}

fn translate_parsed_source_with_batch_context(
    parsed: parser::ParsedProgram,
    context: &BatchTranslationContext,
    mut record_phase: impl FnMut(&'static str, u128),
) -> Translation {
    let phase_start = Instant::now();
    let resolved = resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &context.source_symbols,
        &context.external_facts,
    );
    record_phase("emit_resolve", phase_start.elapsed().as_millis());
    let phase_start = Instant::now();
    let mut lowered = lower::lower_program_with_semantic_plans_support_context_and_callable_context(
        &resolved.program,
        resolved.diagnostics,
        &context.semantic.facts,
        &context.semantic.usage,
        &context.representations,
        &context.signatures,
        &context.semantic.control_flow_plans,
        &context.support_program,
        &resolved.program,
        &context.summary_program,
        context.context_sources_are_emitted,
        &context.callable_context,
    );
    record_phase("emit_lower", phase_start.elapsed().as_millis());
    let phase_start = Instant::now();
    for diagnostic in &context.semantic.diagnostics {
        lowered
            .diagnostics_mut()
            .warning(diagnostic.code(), diagnostic.message().to_string());
    }
    report_post_lowering_translation_diagnostics(
        &resolved.program,
        &context.support_program,
        &context.semantic.usage,
        &context.semantic.facts,
        &context.representations,
        &context.signatures,
        &mut lowered,
    );
    record_phase("emit_diagnostics", phase_start.elapsed().as_millis());
    let (file, diagnostics) = lowered.into_parts();
    let phase_start = Instant::now();
    let rust = emit::emit_file(&file);
    record_phase("emit_render", phase_start.elapsed().as_millis());
    Translation { rust, diagnostics }
}

fn emit_batch_translations(
    parsed_primary: Vec<(usize, String, parser::ParsedProgram)>,
    context: &BatchTranslationContext,
    context_diagnostics: &DiagnosticBag,
    emission_jobs: usize,
    event_sink: Option<&(dyn Fn(BatchTranslationEvent) + Send + Sync)>,
    completion_sink: Option<&BatchTranslationCompletionSink>,
) -> (Vec<BatchTranslation>, Vec<BatchTranslationEvent>) {
    if emission_jobs <= 1 || parsed_primary.len() <= 1 {
        let mut events = Vec::with_capacity(parsed_primary.len());
        let mut translations = Vec::with_capacity(parsed_primary.len());
        for (index, path, parsed) in parsed_primary {
            let start_event =
                BatchTranslationEvent::new("emit_start", index + 1, path.clone(), 0, "running");
            if let Some(event_sink) = event_sink {
                event_sink(start_event.clone());
            }
            events.push(start_event);
            let file_start = Instant::now();
            let mut translation =
                translate_parsed_source_with_batch_context(parsed, context, |phase, elapsed_ms| {
                    let event = BatchTranslationEvent::new(
                        phase,
                        index + 1,
                        path.clone(),
                        elapsed_ms,
                        "ok",
                    );
                    if let Some(event_sink) = event_sink {
                        event_sink(event.clone());
                    }
                    events.push(event);
                });
            translation.diagnostics.extend(context_diagnostics.clone());
            let translation =
                BatchTranslation::new(path.clone(), translation.rust, translation.diagnostics);
            if let Some(completion_sink) = completion_sink {
                completion_sink(index + 1, &translation);
            }
            let elapsed_ms = file_start.elapsed().as_millis();
            let end_event =
                BatchTranslationEvent::new("emit_end", index + 1, path.clone(), elapsed_ms, "ok");
            if let Some(event_sink) = event_sink {
                event_sink(end_event.clone());
            }
            events.push(end_event);
            translations.push(translation);
        }
        return (translations, events);
    }

    let worker_count = emission_jobs.min(parsed_primary.len());
    // Translation costs vary by orders of magnitude. A static modulo split
    // strands whole queues behind one expensive source after the other
    // workers have gone idle. Claim the next source dynamically so every
    // available worker can help drain the long tail while the final sort
    // below keeps the public report deterministic.
    let next_index = AtomicUsize::new(0);
    // Bounded recursive IR lowering has sizeable frames in debug builds.
    // Default scoped workers have only 2 MiB on common platforms, unlike the
    // CLI main thread, so otherwise the same source can succeed serially and
    // abort in parallel. Reserve a predictable worker budget; unused pages
    // are not committed, and honor larger standard Rust stack overrides.
    let worker_stack_bytes = std::env::var("RUST_MIN_STACK")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0)
        .max(8 * 1024 * 1024);

    let mut joined = Vec::with_capacity(parsed_primary.len());
    std::thread::scope(|scope| {
        let next_index = &next_index;
        let parsed_primary = &parsed_primary;
        let handles = (0..worker_count)
            .map(|worker| {
                std::thread::Builder::new()
                    .name(format!("java2rust-emit-{worker}"))
                    .stack_size(worker_stack_bytes)
                    .spawn_scoped(scope, move || {
                        let mut worker_results = Vec::new();
                        loop {
                            let index = next_index.fetch_add(1, Ordering::Relaxed);
                            let Some((original_index, path, parsed)) = parsed_primary.get(index)
                            else {
                                break;
                            };
                            let original_index = *original_index;
                            let path = path.clone();
                            let parsed = parsed.clone();
                            let file_start = Instant::now();
                            let start_event = BatchTranslationEvent::new(
                                "emit_start",
                                original_index + 1,
                                path.clone(),
                                0,
                                "running",
                            );
                            if let Some(event_sink) = event_sink {
                                event_sink(start_event.clone());
                            }
                            let mut item_events = vec![start_event];
                            let mut translation = translate_parsed_source_with_batch_context(
                                parsed,
                                context,
                                |phase, elapsed_ms| {
                                    let event = BatchTranslationEvent::new(
                                        phase,
                                        original_index + 1,
                                        path.clone(),
                                        elapsed_ms,
                                        "ok",
                                    );
                                    if let Some(event_sink) = event_sink {
                                        event_sink(event.clone());
                                    }
                                    item_events.push(event);
                                },
                            );
                            translation.diagnostics.extend(context_diagnostics.clone());
                            let translation = BatchTranslation::new(
                                path.clone(),
                                translation.rust,
                                translation.diagnostics,
                            );
                            if let Some(completion_sink) = completion_sink {
                                completion_sink(original_index + 1, &translation);
                            }
                            let elapsed_ms = file_start.elapsed().as_millis();
                            let end_event = BatchTranslationEvent::new(
                                "emit_end",
                                original_index + 1,
                                path.clone(),
                                elapsed_ms,
                                "ok",
                            );
                            if let Some(event_sink) = event_sink {
                                event_sink(end_event.clone());
                            }
                            item_events.push(end_event);
                            worker_results.push((original_index, translation, item_events));
                        }
                        worker_results
                    })
                    .expect("failed to spawn batch emission worker")
            })
            .collect::<Vec<_>>();
        for handle in handles {
            joined.extend(handle.join().expect("batch emission worker panicked"));
        }
    });

    joined.sort_by_key(|(index, _, _)| *index);
    let mut translations = Vec::with_capacity(joined.len());
    let mut events = Vec::with_capacity(joined.len() * 2);
    for (_, translation, item_events) in joined {
        translations.push(translation);
        events.extend(item_events);
    }
    (translations, events)
}

/// Diagnostic output filtering is intentionally absent here: the full
/// deployment inventory must reach global representations/signatures/catalogue.
fn batch_source_emission_plan(
    primary: &[(String, parser::ParsedProgram)], contexts: &[parser::ParsedProgram],
    contexts_are_emitted: bool, options: &BatchTranslationOptions,
) -> source_emission::SourceEmissionPlan {
    let mut plan=source_emission::SourceEmissionPlan::default();
    for(path,parsed)in primary {
        if options.emission_paths().is_none_or(|paths|paths.contains(path)) { plan.add_program(&parsed.program); }
    }
    if contexts_are_emitted { for parsed in contexts { plan.add_program(&parsed.program); } }
    plan
}

/// Only caller-selected, body-bearing source units own emitted definitions.
/// The broader support program also contains declaration-only summaries and
/// must never be used as an emission inventory, even when context is emitted.
fn single_source_emission_plan(
    primary:&Program,contexts:&[parser::ParsedProgram],contexts_are_emitted:bool,
)->source_emission::SourceEmissionPlan {
    let mut scope=source_emission::SourceEmissionPlan::default();
    scope.add_program(primary);
    if contexts_are_emitted {for context in contexts {scope.add_program(&context.program);}}
    scope
}

fn translate_parsed_source_with_context(
    mut parsed: parser::ParsedProgram,
    source_program_context: Option<Program>,
    semantic_program_context: Option<Program>,
    support_program_context: Option<Program>,
    mut summary_program_context: Option<Program>,
    source_emission_context: Option<source_emission::SourceEmissionPlan>,
    context_sources_are_emitted: bool,
    external_facts: &FactSet,
    prepared_types: Arc<original_string_type_binding::PreparedOriginalTypeUnits>,
) -> Translation {
    let standalone_facts = source_program_context.is_none().then(|| {
        let mut scoped = external_facts.clone();
        scoped.source_spliterator_ancestry = java_spliterator_plan::collect_original_units(&[&parsed.program]);
        scoped
    });
    let external_facts = standalone_facts.as_ref().unwrap_or(external_facts);
    let source_program = source_program_context.as_ref().unwrap_or(&parsed.program);
    let mut source_emission = source_emission_context.unwrap_or_default();
    source_emission.add_program(&parsed.program);
    let source_origin_membership = match source_origin_membership::SourceOriginMembership::from_current_namespace(
        source_program, &prepared_types, &source_emission, external_facts,
    ) {
        Ok(membership) => Arc::new(membership),
        Err(reason) => {
            parsed.diagnostics.error("native_source_origin_membership", reason);
            return Translation { rust: String::new(), diagnostics: parsed.diagnostics };
        }
    };
    let source_symbols = match resolve::source_symbols_from_prepared_original_types(source_program,prepared_types) {
        Ok(symbols) => symbols,
        Err(reason) => { parsed.diagnostics.error("original_string_type_preparation_mismatch",reason); return Translation{rust:String::new(),diagnostics:parsed.diagnostics}; }
    };
    if let Some(summary) = &mut summary_program_context {
        for reason in source_symbols.normalize_type_parameters(summary){parsed.diagnostics.error("original_binder_body_scope_pending",reason);}
    }
    let mut resolved = resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &source_symbols,
        external_facts,
    );
    let (semantic_program, mut semantic_resolved_facts) =
        if let Some(semantic_program_context) = semantic_program_context {
            let resolved_semantic = resolve::resolve_prepared_program_with_source_symbols_and_facts(
                &semantic_program_context,
                DiagnosticBag::new(),
                &source_symbols,
                external_facts,
            );
            (resolved_semantic.program, resolved_semantic.facts)
        } else {
            (resolved.program.clone(), resolved.facts.clone())
        };
    // The standalone/context entry owns its own complete prepared namespace.
    // Publish a fresh layout here as well as in the global batch planner;
    // primary emission must not depend on a batch-only side product.
    let mut charset_layout_facts = external_facts.clone();
    charset_layout_facts.extend_from(semantic_resolved_facts.clone());
    semantic_resolved_facts.native_charset_base_layouts = match native_charset_base_layout::collect(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &execution_world::WorldPlan::default(),
    ) {
        Ok(catalog) => catalog,
        Err(reason) => {
            resolved.diagnostics.error("native_charset_base_layout", reason);
            Default::default()
        }
    };
    semantic_resolved_facts.native_hash_map_parent_layouts = native_hash_map_parent_layout::collect(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &execution_world::WorldPlan::default(),
    );
    semantic_resolved_facts.native_array_list_parent_layouts = native_array_list_parent_layout::collect(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &execution_world::WorldPlan::default(),
    );
    semantic_resolved_facts.native_gzip_bases = native_gzip_base::collect(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &execution_world::WorldPlan::default(),
    );
    semantic_resolved_facts.native_checked_tree_map_fields = native_checked_tree_map_field::Catalog::collect(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &execution_world::WorldPlan::default(),
    );
    semantic_resolved_facts.native_generic_field_object = native_generic_field_object::collect(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &execution_world::WorldPlan::default(),
    );
    semantic_resolved_facts.native_generic_field_comparable = native_generic_field_comparable::collect(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &charset_layout_facts, &execution_world::WorldPlan::default(),
    );
    if semantic_resolved_facts.native_charset_base_layouts.has_layouts() {
        semantic_resolved_facts.java_string_identity_representation = true;
    }
    let semantic_program =
        program_with_synthetic_local_capture_types(semantic_program, &semantic_resolved_facts);
    let resolved_support_program =
        support_program_context
            .as_ref()
            .map(|support_program_context| {
                resolve::resolve_prepared_program_with_source_symbols_and_facts(
                    support_program_context,
                    DiagnosticBag::new(),
                    &source_symbols,
                    external_facts,
                )
                .program
            });
    let support_program = resolved_support_program
        .as_ref()
        .unwrap_or(&semantic_program);
    source_emission.add_program(&resolved.program);
    source_emission.prepare_native_executable_classes(support_program, external_facts);
    let native_header_requirements = source_emission.native_constructor_header_requirements(support_program);
    if let Err(reason) = &native_header_requirements {
        resolved.diagnostics.error("native_executable_catalogue_preparation", reason.clone());
    }
    let mut semantic = semantic_analysis::analyze_program_with_config_and_source_symbols(
        &semantic_program,
        &semantic_resolved_facts,
        external_facts,
        semantic_analysis_config_from_facts(external_facts),
        &source_symbols,
    );
    semantic.facts.java_string_identity_representation |=
        external_facts.java_string_identity_representation;
    // Step 3 of the 0002b design: the storage decision has to be visible to
    // *every* place that renders a type, or a struct field and a parameter of
    // the same Java type get different Rust spellings and the output does not
    // compile. The fact set is the only thing all of them already have.
    let mut native_header_requirements = native_header_requirements.unwrap_or_default();
    native_monitor_call::extend_storage_requirements(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut native_header_requirements,
    );
    native_output_stream_call::extend_storage_requirements(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut native_header_requirements,
    );
    native_filter_stream::extend_input_storage_requirements(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut native_header_requirements,
    );
    native_hash_map_parent_layout::extend_linked_hook_storage_requirements(
        &semantic_program, &semantic.facts, &mut native_header_requirements,
    );
    semantic.facts.native_checked_tree_map_fields.extend_value_storage_requirements(
        &semantic_program, &mut native_header_requirements,
    );
    semantic.facts.storage_strategies = storage_strategy::plan_storage_with_provider_requirements(
        &semantic_program, &semantic.usage, &semantic_resolved_facts,
        &native_header_requirements, &[],
    );
    let mut representations = representation::plan_representations_with_prepared_source_aliases(
        &semantic_program, &semantic.facts,
        source_symbols.current_prepared_source_aliases(&semantic_program).as_ref(),
    );
    native_monitor_call::require_canonical_array_arguments(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut representations,
    );
    native_output_stream_call::plan_source_representations(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut representations, &source_emission,
    );
    native_filter_stream::plan_input_representations(
        &semantic_program, source_symbols.prepared_original_type_replay(),
        &semantic.facts, &mut representations, &source_emission,
    );
    representations.admit_authenticated_abstract_templates(
        &semantic_program, &semantic.facts, source_symbols.prepared_original_type_replay(),
    );
    representations.project_source_hierarchy_carriers_into_facts(&mut semantic.facts);
    let empty_summary_program = Program::default();
    let summary_program = summary_program_context
        .as_ref()
        .unwrap_or(&empty_summary_program);
    let signatures = signature::solve_signatures_and_provider_storage_with_original_types(
        &semantic_program, &mut representations, &semantic.usage,
        &mut semantic.facts, support_program, summary_program, &source_emission, None,
        source_symbols.prepared_original_type_replay(),
    ).into_parts().0;
    representations.record_native_linked_map_births(
        &semantic_program, &semantic.facts, &signatures, source_symbols.prepared_original_type_replay(),
    );
    representations.source_generic_allocations = signatures.source_generic_allocations.clone();
    representations.install_hierarchy_products(support_program, &signatures);
    representations.complete_construction_headers_with_original_types(
        &semantic_program, &semantic.facts, &signatures, source_symbols.prepared_original_type_replay(),
    );
    representations.record_certified_flattened_state_base_edges_with_signatures(support_program, summary_program, &semantic.facts, &signatures);
    source_interface_projection::publish_with_signature_context_and_emission_plan(
        support_program, summary_program, &mut semantic.facts,
        &representations, &signatures, &source_emission,
    );
    let mut callable_context=lower::plan_lowering_callable_context_with_source_symbols(support_program,summary_program,context_sources_are_emitted,&semantic.facts,&signatures,&representations,&source_symbols);
    callable_context.source_emission=std::sync::Arc::new(source_emission);
    callable_context.source_origin_membership = source_origin_membership;
    let mut lowered = lower::lower_program_with_semantic_plans_support_context_and_callable_context(
        &resolved.program,
        resolved.diagnostics,
        &semantic.facts,
        &semantic.usage,
        &representations,
        &signatures,
        &semantic.control_flow_plans,
        support_program,
        &resolved.program,
        summary_program,
        context_sources_are_emitted,
        &callable_context,
    );
    for diagnostic in semantic.diagnostics {
        let (code, message) = diagnostic.into_parts();
        lowered.diagnostics_mut().warning(code, message);
    }
    report_post_lowering_translation_diagnostics(
        &resolved.program,
        support_program,
        &semantic.usage,
        &semantic.facts,
        &representations,
        &signatures,
        &mut lowered,
    );
    let (file, diagnostics) = lowered.into_parts();
    let rust = emit::emit_file(&file);
    Translation { rust, diagnostics }
}

fn program_with_synthetic_local_capture_types(program: Program, facts: &FactSet) -> Program {original_java_authority::capture_initializer_program(program,facts)}
pub(crate) fn program_with_synthetic_local_capture_types_implementation(mut program: Program, facts: &FactSet) -> (Program, Vec<(TypeDecl, TypeDecl)>) {
    let mut emitted = BTreeSet::new();
    let mut local_types = Vec::new();
    for ty in &program.types {
        collect_synthetic_local_capture_types_from_type(ty, facts, &mut emitted, &mut local_types);
    }
    program.types.extend(local_types.iter().map(|(_, derived)| derived.clone()));
    (program, local_types)
}

fn collect_synthetic_local_capture_types_from_type(
    ty: &TypeDecl,
    facts: &FactSet,
    emitted: &mut BTreeSet<String>,
    out: &mut Vec<(TypeDecl, TypeDecl)>,
) {
    for member in &ty.members {
        match member {
            Member::Method(method) => {
                if let Some(body) = &method.body {
                    collect_synthetic_local_capture_types_from_block(body, facts, emitted, out);
                }
            }
            Member::Constructor(constructor) => {
                if let Some(body) = &constructor.body {
                    collect_synthetic_local_capture_types_from_block(body, facts, emitted, out);
                }
            }
            Member::Type(nested) => {
                collect_synthetic_local_capture_types_from_type(nested, facts, emitted, out);
            }
            _ => {}
        }
    }
}

fn collect_synthetic_local_capture_types_from_block(
    block: &Block,
    facts: &FactSet,
    emitted: &mut BTreeSet<String>,
    out: &mut Vec<(TypeDecl, TypeDecl)>,
) {
    for stmt in &block.statements {
        collect_synthetic_local_capture_types_from_stmt(stmt, facts, emitted, out);
    }
}

fn collect_synthetic_local_capture_types_from_stmt(
    stmt: &Stmt,
    facts: &FactSet,
    emitted: &mut BTreeSet<String>,
    out: &mut Vec<(TypeDecl, TypeDecl)>,
) {
    match stmt {
        Stmt::LocalType(local) => {
            collect_synthetic_local_capture_types_from_type(local, facts, emitted, out);
            if emitted.insert(local.name.clone())
                && let Some(owner) = facts.captures.owners.iter().find(|owner| {
                    owner.kind == facts::CaptureOwnerKind::LocalClass
                        && owner.name.as_deref() == Some(local.name.as_str())
                })
                && let Some(derived) = local_type_with_synthetic_capture_constructor(local, owner)
            {
                out.push((local.clone(), derived));
            }
        }
        Stmt::If {
            condition: _,
            then_block,
            else_block,
        } => {
            collect_synthetic_local_capture_types_from_block(then_block, facts, emitted, out);
            if let Some(else_block) = else_block {
                collect_synthetic_local_capture_types_from_block(else_block, facts, emitted, out);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::EnhancedFor { body, .. }
        | Stmt::Block(body)
        | Stmt::LabeledBlock { body, .. } => {
            collect_synthetic_local_capture_types_from_block(body, facts, emitted, out);
        }
        Stmt::For { init, body, .. } => {
            for stmt in init {
                collect_synthetic_local_capture_types_from_stmt(stmt, facts, emitted, out);
            }
            collect_synthetic_local_capture_types_from_block(body, facts, emitted, out);
        }
        Stmt::Switch { cases, .. } => {
            for case in cases {
                for stmt in &case.statements {
                    collect_synthetic_local_capture_types_from_stmt(stmt, facts, emitted, out);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                collect_synthetic_local_capture_types_from_stmt(resource, facts, emitted, out);
            }
            collect_synthetic_local_capture_types_from_block(body, facts, emitted, out);
            for catch in catches {
                collect_synthetic_local_capture_types_from_block(&catch.body, facts, emitted, out);
            }
            if let Some(finally_block) = finally_block {
                collect_synthetic_local_capture_types_from_block(
                    finally_block,
                    facts,
                    emitted,
                    out,
                );
            }
        }
        Stmt::VarDecl { .. }
        | Stmt::Assign { .. }
        | Stmt::Expr(_)
        | Stmt::Return(_)
        | Stmt::Throw(_)
        | Stmt::ConstructorInvocation { .. }
        | Stmt::Break(_)
        | Stmt::Continue(_)
        | Stmt::Unsupported(_) => {}
    }
}

fn local_type_with_synthetic_capture_constructor(
    local: &TypeDecl,
    owner: &facts::CaptureOwner,
) -> Option<TypeDecl> {
    if local
        .members
        .iter()
        .any(|member| matches!(member, Member::Constructor(_)))
        || owner.captures.iter().any(|capture| {
            !matches!(
                capture.source,
                facts::CaptureSource::Local | facts::CaptureSource::Parameter
            ) || !capture.effectively_final
                || capture.mutable_after_capture
        })
    {
        return None;
    }
    let mut local = local.clone();
    let mut members = owner
        .captures
        .iter()
        .map(|capture| {
            Member::Field(java_ir::FieldDecl {
            original_type_use: None,
                name: capture.name.clone(),
                ty: capture.ty.clone(),
                modifiers: vec![java_ir::Modifier::Private, java_ir::Modifier::Final],
                initializer: None,
                span: Default::default(),
            })
        })
        .collect::<Vec<_>>();
    members.push(Member::Constructor(java_ir::ConstructorDecl {
            original_type_context: None,
        name: local.name.clone(),
        rust_name: Some("new".to_string()),
        type_params: Vec::new(),
        type_param_bounds: Vec::new(),
        params: owner
            .captures
            .iter()
            .map(|capture| java_ir::Param {
                name: capture.name.clone(),
                source_name: capture.name.clone(),
                ty: capture.ty.clone(),
                is_varargs: false,
                binding: None,
            })
            .collect(),
        throws: Vec::new(),
        modifiers: Vec::new(),
        body: Some(Block {
            statements: owner
                .captures
                .iter()
                .map(|capture| Stmt::Assign {
                    target: Expr::FieldAccess(Box::new(Expr::This), capture.name.clone(), Default::default()),
                    value: Expr::Var(capture.name.clone(), Default::default()),
                })
                .collect(),
        }),
        span: Default::default(),
    }));
    members.extend(local.members);
    local.members = members;
    Some(local)
}

fn report_post_lowering_translation_diagnostics(
    program: &Program,
    support_program: &Program,
    usage: &usage::UsageFacts,
    facts: &FactSet,
    representations: &representation::RepresentationPlan,
    signatures: &signature::SignaturePlan,
    lowered: &mut lower::LoweredProgram,
) {
    // Lowering copies where Java aliased, because there is no shared
    // representation to lower an alias into. Where that copy is observable the
    // output compiles and computes a different answer, so it is reported here
    // rather than left to be discovered downstream.
    let (retained_local_transfers, diagnostics) = lowered.retained_local_transfers_and_diagnostics();
    aliasing::report_observable_aliases_with_emitted_transfers(
        program,
        support_program,
        usage,
        facts,
        representations,
        signatures,
        retained_local_transfers,
        diagnostics,
    );
    // Step 2 of the 0002b design: the decision rule runs, lowering does not
    // change, and every type the plan says should be shared while lowering
    // holds it by value is reported. That list is the work queue for the
    // representation change and the size estimate it needs first.
    storage_strategy::report_storage_disagreements(program, usage, facts, diagnostics);
    // A non-static inner class compiles and then panics on construction. The
    // translator has to say so; a compile-error count cannot see it.
    inner_class_capture::report_unconstructable_inner_classes(program, facts, diagnostics);
}

fn semantic_analysis_config_from_facts(
    external_facts: &FactSet,
) -> semantic_analysis::SemanticAnalysisConfig {
    semantic_analysis::SemanticAnalysisConfig::default()
        .with_builtin_external_packs_enabled(!external_facts.disable_builtin_external_packs)
}

fn merge_program_context(target: &mut Program, source: Program) { original_java_authority::merge_initializer_units(target,source); }
pub(crate) fn merge_program_context_implementation(target: &mut Program, source: Program) {
    if target.package.is_none() {
        target.package = source.package.clone();
    }
    for import in source.imports {
        if !target.imports.contains(&import) {
            target.imports.push(import);
        }
    }
    for mut ty in source.types {
        if target.types.iter().any(|existing| existing.name == ty.name) {
            if let Some(qualified) = source
                .package
                .as_deref()
                .and_then(|package| qualified_merge_type_name(package, &ty.name))
                && !target
                    .types
                    .iter()
                    .any(|existing| existing.name == qualified)
            {
                ty.name = qualified;
                target.types.push(ty);
            }
            continue;
        }
        target.types.push(ty);
    }
}

fn qualify_duplicate_program_type_names(programs: &mut [&mut Program]) { original_java_authority::normalize_initializer_duplicate_names(programs); }
pub(crate) fn qualify_duplicate_program_type_names_implementation(programs: &mut [&mut Program]) {
    let mut packages_by_simple_name: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for program in programs.iter() {
        let package = program.package.clone().unwrap_or_default();
        for ty in &program.types {
            if !ty.name.contains('.') {
                packages_by_simple_name
                    .entry(ty.name.clone())
                    .or_default()
                    .insert(package.clone());
            }
        }
    }
    let duplicate_names = packages_by_simple_name
        .into_iter()
        .filter_map(|(name, packages)| (packages.len() > 1).then_some(name))
        .collect::<BTreeSet<_>>();

    #[derive(Debug, Clone)]
    struct TypeNamePlan {
        program_index: usize,
        type_index: usize,
        package: String,
        old_name: String,
        source_name: String,
        planned_name: String,
    }

    let mut plans = Vec::new();
    for (program_index, program) in programs.iter().enumerate() {
        let package = program.package.clone().unwrap_or_default();
        for (type_index, ty) in program.types.iter().enumerate() {
            let source_name = source_type_qualified_name(program.package.as_deref(), &ty.name);
            let planned_name = if !package.is_empty()
                && duplicate_names.contains(&ty.name)
                && let Some(qualified) = qualified_merge_type_name(&package, &ty.name)
            {
                qualified
            } else {
                ty.name.clone()
            };
            plans.push(TypeNamePlan {
                program_index,
                type_index,
                package: package.clone(),
                old_name: ty.name.clone(),
                source_name,
                planned_name,
            });
        }
    }

    let mut order = (0..plans.len()).collect::<Vec<_>>();
    order.sort_by_key(|index| {
        !plans[*index].package.is_empty() && !plans[*index].old_name.contains('.')
    });
    // These linked runtime facades also support unrelated APIs (PrintStream,
    // CharSequence). A source lookalike cannot suppress that runtime bundle.
    // Reuse the ordinary declaration/reference collision repair instead.
    let mut occupied_rust_names: BTreeMap<String, String> =
        crate::java_append_plan::NATIVE_BUILDER_TYPES
            .into_iter()
            .chain(["ByteBuffer"])
            .map(|name| (name.to_string(), format!("<native runtime {name}>")))
            .collect();
    for index in order {
        let mut attempt = 0;
        loop {
            let rust_name =
                crate::java_naming::rust_name_for_java_named_type(&plans[index].planned_name);
            if occupied_rust_names
                .get(&rust_name)
                .is_none_or(|source_name| source_name == &plans[index].source_name)
            {
                occupied_rust_names.insert(rust_name, plans[index].source_name.clone());
                break;
            }
            if let Some(disambiguated) = disambiguated_merge_type_name(
                &plans[index].package,
                &plans[index].old_name,
                attempt,
            ) {
                plans[index].planned_name = disambiguated;
                attempt += 1;
            } else {
                break;
            }
        }
    }

    let changes = plans
        .into_iter()
        .filter(|plan| plan.old_name != plan.planned_name)
        .collect::<Vec<_>>();
    if changes.is_empty() {
        return;
    }

    for change in &changes {
        let ty = &mut programs[change.program_index].types[change.type_index];
        ty.name = change.planned_name.clone();
    }
    for change in changes {
        let old_source_name = source_type_qualified_name(Some(&change.package), &change.old_name);
        for program in programs.iter_mut() {
            rewrite_type_references_in_program(program, &old_source_name, &change.planned_name);
        }
        if !change.package.is_empty() && !change.old_name.contains('.') {
            for program in programs.iter_mut() {
                let explicit_import = program.imports.iter().find(|import| {
                    !import.is_static
                        && !import.is_wildcard
                        && import.path.rsplit('.').next() == Some(change.old_name.as_str())
                });
                let visible = explicit_import.map_or_else(
                    || program.package.as_deref() == Some(change.package.as_str()),
                    |import| import.path == old_source_name,
                );
                if visible {
                    rewrite_type_references_in_program(
                        program,
                        &change.old_name,
                        &change.planned_name,
                    );
                }
            }
        }
    }
}

fn source_type_qualified_name(package: Option<&str>, name: &str) -> String {
    if name.contains('.') {
        return name.to_string();
    }
    package
        .filter(|package| !package.is_empty())
        .map(|package| format!("{package}.{name}"))
        .unwrap_or_else(|| name.to_string())
}

fn disambiguated_merge_type_name(package: &str, type_name: &str, attempt: usize) -> Option<String> {
    if type_name.contains('.') {
        return None;
    }
    let marker = if attempt == 0 {
        "JavaType".to_string()
    } else {
        format!("JavaType{attempt}")
    };
    Some(if package.is_empty() {
        format!("{marker}.{type_name}")
    } else {
        format!("{package}.{marker}.{type_name}")
    })
}

fn rewrite_type_references_in_program(program: &mut Program, old_name: &str, new_name: &str) {
    for ty in &mut program.types {
        qualify_type_references_in_type_with_name(ty, old_name, new_name);
    }
}

fn qualify_type_references_in_type_with_name(ty: &mut TypeDecl, old_name: &str, new_name: &str) {
    if !old_name.contains('.')
        && (ty.type_params.iter().any(|param| param == old_name) || ty.name == old_name)
    {
        return;
    }
    rewrite_type_name_in_string_option(&mut ty.extends, old_name, new_name);
    for implemented in &mut ty.implements {
        rewrite_type_name_in_string(implemented, old_name, new_name);
    }
    for permitted in &mut ty.permits {
        rewrite_type_name_in_string(permitted, old_name, new_name);
    }
    for bound in &mut ty.type_param_bounds {
        rewrite_type_name_in_java_type_option(bound, old_name, new_name);
    }
    for block in &mut ty.static_init_blocks {
        rewrite_type_name_in_block(&mut block.block, old_name, new_name);
    }
    for member in &mut ty.members {
        rewrite_type_name_in_member(member, old_name, new_name);
    }
}

fn rewrite_type_name_in_member(member: &mut Member, old_name: &str, new_name: &str) {
    match member {
        Member::Field(field) => {
            rewrite_type_name_in_java_type(&mut field.ty, old_name, new_name);
            if let Some(initializer) = &mut field.initializer {
                rewrite_type_name_in_expr(initializer, old_name, new_name);
            }
        }
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
            if !old_name.contains('.') && method.type_params.iter().any(|param| param == old_name) {
                return;
            }
            rewrite_type_name_in_java_type(&mut method.return_type, old_name, new_name);
            for thrown in &mut method.throws {
                rewrite_type_name_in_java_type(thrown, old_name, new_name);
            }
            for bound in &mut method.type_param_bounds {
                rewrite_type_name_in_java_type_option(bound, old_name, new_name);
            }
            for param in &mut method.params {
                rewrite_type_name_in_java_type(&mut param.ty, old_name, new_name);
            }
            if let Some(body) = &mut method.body {
                rewrite_type_name_in_block(body, old_name, new_name);
            }
        }
        Member::Constructor(constructor) => {
            if !old_name.contains('.')
                && constructor
                    .type_params
                    .iter()
                    .any(|param| param == old_name)
            {
                return;
            }
            for thrown in &mut constructor.throws {
                rewrite_type_name_in_java_type(thrown, old_name, new_name);
            }
            for bound in &mut constructor.type_param_bounds {
                rewrite_type_name_in_java_type_option(bound, old_name, new_name);
            }
            for param in &mut constructor.params {
                rewrite_type_name_in_java_type(&mut param.ty, old_name, new_name);
            }
            if let Some(body) = &mut constructor.body {
                rewrite_type_name_in_block(body, old_name, new_name);
            }
        }
        Member::Type(nested) => {
            qualify_type_references_in_type_with_name(nested, old_name, new_name)
        }
        Member::Unsupported { .. } => {}
    }
}

fn rewrite_type_name_in_block(block: &mut Block, old_name: &str, new_name: &str) {
    for stmt in &mut block.statements {
        rewrite_type_name_in_stmt(stmt, old_name, new_name);
    }
}

fn rewrite_type_name_in_stmt(stmt: &mut Stmt, old_name: &str, new_name: &str) {
    match stmt {
        Stmt::VarDecl {
            ty, initializer, ..
        } => {
            rewrite_type_name_in_java_type(ty, old_name, new_name);
            if let Some(initializer) = initializer {
                rewrite_type_name_in_expr(initializer, old_name, new_name);
            }
        }
        Stmt::Assign { target, value } => {
            rewrite_type_name_in_expr(target, old_name, new_name);
            rewrite_type_name_in_expr(value, old_name, new_name);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            rewrite_type_name_in_expr(expr, old_name, new_name);
        }
        Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            rewrite_type_name_in_expr(condition, old_name, new_name);
            rewrite_type_name_in_block(then_block, old_name, new_name);
            if let Some(else_block) = else_block {
                rewrite_type_name_in_block(else_block, old_name, new_name);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            rewrite_type_name_in_expr(condition, old_name, new_name);
            rewrite_type_name_in_block(body, old_name, new_name);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                rewrite_type_name_in_stmt(stmt, old_name, new_name);
            }
            if let Some(condition) = condition {
                rewrite_type_name_in_expr(condition, old_name, new_name);
            }
            for expr in update {
                rewrite_type_name_in_expr(expr, old_name, new_name);
            }
            rewrite_type_name_in_block(body, old_name, new_name);
        }
        Stmt::EnhancedFor {
            var_type,
            iterable,
            body,
            ..
        } => {
            rewrite_type_name_in_java_type(var_type, old_name, new_name);
            rewrite_type_name_in_expr(iterable, old_name, new_name);
            rewrite_type_name_in_block(body, old_name, new_name);
        }
        Stmt::Switch { selector, cases } => {
            rewrite_type_name_in_expr(selector, old_name, new_name);
            for case in cases {
                for label in &mut case.labels {
                    rewrite_type_name_in_switch_label(label, old_name, new_name);
                }
                for stmt in &mut case.statements {
                    rewrite_type_name_in_stmt(stmt, old_name, new_name);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                rewrite_type_name_in_stmt(resource, old_name, new_name);
            }
            rewrite_type_name_in_block(body, old_name, new_name);
            for catch in catches {
                for ty in &mut catch.types {
                    rewrite_type_name_in_java_type(ty, old_name, new_name);
                }
                rewrite_type_name_in_block(&mut catch.body, old_name, new_name);
            }
            if let Some(finally_block) = finally_block {
                rewrite_type_name_in_block(finally_block, old_name, new_name);
            }
        }
        Stmt::LocalType(ty) => qualify_type_references_in_type_with_name(ty, old_name, new_name),
        Stmt::ConstructorInvocation { args, resolved, .. } => {
            for arg in args {
                rewrite_type_name_in_expr(arg, old_name, new_name);
            }
            if let Some(resolved) = resolved {
                rewrite_type_name_in_resolved_constructor(resolved, old_name, new_name);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            rewrite_type_name_in_block(block, old_name, new_name);
        }
    }
}

fn rewrite_type_name_in_switch_label(label: &mut SwitchLabel, old_name: &str, new_name: &str) {
    if let SwitchLabel::Expr(expr) = label {
        rewrite_type_name_in_expr(expr, old_name, new_name);
    }
}

fn rewrite_type_name_in_expr(expr: &mut Expr, old_name: &str, new_name: &str) {
    // Qualified type receivers are field-access paths in the parsed AST, not
    // necessarily one Var containing dots. Rewrite the complete owner before
    // descending, otherwise merged Rust-name collision repairs miss it.
    fn is_path(expr: &Expr, path: &str) -> bool {
        match expr {
            Expr::Var(name, _) => name == path,
            Expr::FieldAccess(owner, member, _) => path
                .rsplit_once('.')
                .is_some_and(|(prefix, tail)| tail == member && is_path(owner, prefix)),
            _ => false,
        }
    }
    if old_name.contains('.') && is_path(expr, old_name) {
        *expr = Expr::Var(new_name.to_string(), expr.value_origin().cloned().unwrap_or_default());
        return;
    }
    match expr {
        Expr::Literal(_) | Expr::This | Expr::Super | Expr::Raw(_) | Expr::Unsupported { .. } => {}
        Expr::Var(name, _) => {
            if name == old_name {
                *name = new_name.to_string();
            }
        }
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => rewrite_type_name_in_expr(receiver, old_name, new_name),
        Expr::ArrayAccess(array, index) => {
            rewrite_type_name_in_expr(array, old_name, new_name);
            rewrite_type_name_in_expr(index, old_name, new_name);
        }
        Expr::ArrayCreation {
            element_type,
            dimensions,
            initializer,
        } => {
            rewrite_type_name_in_java_type(element_type, old_name, new_name);
            for dimension in dimensions {
                rewrite_type_name_in_expr(dimension, old_name, new_name);
            }
            if let Some(initializer) = initializer {
                for expr in initializer {
                    rewrite_type_name_in_expr(expr, old_name, new_name);
                }
            }
        }
        Expr::ArrayInitializer(items) => {
            for item in items {
                rewrite_type_name_in_expr(item, old_name, new_name);
            }
        }
        Expr::Binary { left, right, .. } => {
            rewrite_type_name_in_expr(left, old_name, new_name);
            rewrite_type_name_in_expr(right, old_name, new_name);
        }
        Expr::Unary { expr, .. } => rewrite_type_name_in_expr(expr, old_name, new_name),
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            rewrite_type_name_in_expr(condition, old_name, new_name);
            rewrite_type_name_in_expr(then_expr, old_name, new_name);
            rewrite_type_name_in_expr(else_expr, old_name, new_name);
        }
        Expr::Switch { selector, cases } => {
            rewrite_type_name_in_expr(selector, old_name, new_name);
            for case in cases {
                for label in &mut case.labels {
                    rewrite_type_name_in_switch_label(label, old_name, new_name);
                }
                rewrite_type_name_in_expr(&mut case.value, old_name, new_name);
            }
        }
        Expr::Call {
            receiver,
            args,
            resolved,
            ..
        } => {
            if let Some(receiver) = receiver {
                rewrite_type_name_in_expr(receiver, old_name, new_name);
            }
            for arg in args {
                rewrite_type_name_in_expr(arg, old_name, new_name);
            }
            if let Some(resolved) = resolved {
                rewrite_type_name_in_resolved_call(resolved, old_name, new_name);
            }
        }
        Expr::New {
            ty,
            qualifier,
            args,
            body,
            resolved,
            ..
        } => {
            rewrite_type_name_in_java_type(ty, old_name, new_name);
            if let Some(qualifier) = qualifier {
                rewrite_type_name_in_expr(qualifier, old_name, new_name);
            }
            for arg in args {
                rewrite_type_name_in_expr(arg, old_name, new_name);
            }
            if let Some(body) = body {
                for member in body {
                    rewrite_type_name_in_member(member, old_name, new_name);
                }
            }
            if let Some(resolved) = resolved {
                rewrite_type_name_in_resolved_constructor(resolved, old_name, new_name);
            }
        }
        Expr::Cast { ty, expr, .. } | Expr::InstanceOf { ty, expr, .. } => {
            rewrite_type_name_in_java_type(ty, old_name, new_name);
            rewrite_type_name_in_expr(expr, old_name, new_name);
        }
        Expr::Lambda { params, body, ..} => {
            for param in params {
                if let Some(ty) = &mut param.ty {
                    rewrite_type_name_in_java_type(ty, old_name, new_name);
                }
            }
            match body {
                LambdaBody::Expr(expr) => rewrite_type_name_in_expr(expr, old_name, new_name),
                LambdaBody::Block(block) => rewrite_type_name_in_block(block, old_name, new_name),
            }
        }
        Expr::MethodReference { target, .. } => {
            if target == old_name {
                *target = new_name.to_string();
            }
        }
        Expr::ClassLiteral(ty, _) => rewrite_type_name_in_java_type(ty, old_name, new_name),
    }
}

fn rewrite_type_name_in_resolved_call(
    resolved: &mut java_ir::ResolvedCall,
    old_name: &str,
    new_name: &str,
) {
    if resolved.declaring_type == old_name {
        resolved.declaring_type = new_name.to_string();
    }
    rewrite_type_name_in_java_type(&mut resolved.return_type, old_name, new_name);
    for ty in &mut resolved.arg_target_types {
        rewrite_type_name_in_java_type(ty, old_name, new_name);
    }
    for coercion in &mut resolved.arg_coercions {
        rewrite_type_name_in_java_type(&mut coercion.actual, old_name, new_name);
        rewrite_type_name_in_java_type(&mut coercion.target, old_name, new_name);
    }
}

fn rewrite_type_name_in_resolved_constructor(
    resolved: &mut java_ir::ResolvedConstructor,
    old_name: &str,
    new_name: &str,
) {
    if resolved.declaring_type == old_name {
        resolved.declaring_type = new_name.to_string();
    }
    rewrite_type_name_in_java_type(&mut resolved.constructed_type, old_name, new_name);
    for param in &mut resolved.params {
        rewrite_type_name_in_java_type(&mut param.ty, old_name, new_name);
    }
    for coercion in &mut resolved.arg_coercions {
        rewrite_type_name_in_java_type(&mut coercion.actual, old_name, new_name);
        rewrite_type_name_in_java_type(&mut coercion.target, old_name, new_name);
    }
}

fn rewrite_type_name_in_java_type_option(
    ty: &mut Option<JavaType>,
    old_name: &str,
    new_name: &str,
) {
    if let Some(ty) = ty {
        rewrite_type_name_in_java_type(ty, old_name, new_name);
    }
}

fn rewrite_type_name_in_string_option(ty: &mut Option<String>, old_name: &str, new_name: &str) {
    if let Some(ty) = ty {
        rewrite_type_name_in_string(ty, old_name, new_name);
    }
}

fn rewrite_type_name_in_string(ty: &mut String, old_name: &str, new_name: &str) {
    let original = parser::parse_hierarchy_type(ty);
    let mut rewritten = original.clone();
    rewrite_type_name_in_java_type(&mut rewritten, old_name, new_name);
    if rewritten != original {
        *ty = java_type_substitution::java_type_text(&rewritten);
    }
}

fn rewrite_type_name_in_java_type(ty: &mut JavaType, old_name: &str, new_name: &str) {
    match ty {
        JavaType::Named { name, args } => {
            if name == old_name {
                *name = new_name.to_string();
            } else if let Some(nested) = name
                .strip_prefix(old_name)
                .and_then(|suffix| suffix.strip_prefix('.'))
            {
                // Renaming an imported source owner also renames references
                // to its nested types. Keep the complete nested suffix so a
                // sibling package's same-leaf declaration cannot supply it.
                *name = format!("{new_name}.{nested}");
            }
            for arg in args {
                rewrite_type_name_in_java_type(arg, old_name, new_name);
            }
        }
        JavaType::Array(inner) | JavaType::Nullable(inner) => rewrite_type_name_in_java_type(inner, old_name, new_name),
        JavaType::Intersection(bounds) => {
            for bound in bounds {
                rewrite_type_name_in_java_type(bound, old_name, new_name);
            }
        }
        JavaType::Wildcard(Some(WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(WildcardBound::Super(bound))) => {
            rewrite_type_name_in_java_type(bound, old_name, new_name);
        }
        JavaType::Void
        | JavaType::Primitive(_)
        | JavaType::String
        | JavaType::Wildcard(None)
        | JavaType::Unknown(_) => {}
    }
}

fn qualified_merge_type_name(package: &str, type_name: &str) -> Option<String> {
    if package.is_empty() || type_name.contains('.') {
        return None;
    }
    Some(format!("{package}.{type_name}"))
}

fn prepare_program_after_parse(program:&mut Program,source:&str)->Vec<String>{
    original_java_authority::prepare_initializer_unit(program,source)
}
pub(crate) fn prepare_program_after_parse_implementation(program:&mut Program,source:&str)->Vec<String>{
    let scopes=scoped_type_parameters::original_scopes_for_programs(&[program]);
    let mut used=BTreeSet::new();if let Ok(scopes)=&scopes{scopes.reserve_identifiers(&mut used);}
    prepare_program_after_parse_with_scopes_implementation(program,source,&scopes,&mut used)
}
pub(crate) fn prepare_program_after_parse_with_scopes_implementation(
    program:&mut Program,_source:&str,
    scopes:&Result<std::sync::Arc<original_binder_body_scopes::OriginalBinderBodyScopes>,String>,
    used:&mut BTreeSet<String>,
)->Vec<String>{
    // Compiler-owned names minted before this pass are collision reservations,
    // never Java NAME authority or evidence a binder was already renamed.
    fn reserve(ty:&TypeDecl,used:&mut BTreeSet<String>){used.insert(ty.name.clone());for m in &ty.members{if let Member::Type(child)=m{reserve(child,used);}}}
    for ty in &program.types{reserve(ty,used);}
    let pending=match scopes{Ok(scopes)=>scoped_type_parameters::prepare_alpha(program,std::sync::Arc::clone(scopes),used),Err(reason)=>vec![reason.clone()]};
    qualify_same_package_class_literals(program);pending
}
fn prepare_program_after_parse_with_scopes(
    program:&mut Program,source:&str,
    scopes:&Result<std::sync::Arc<original_binder_body_scopes::OriginalBinderBodyScopes>,String>,
    used:&mut BTreeSet<String>,
)->Vec<String>{
    original_java_authority::prepare_initializer_unit_with_scopes(program,source,scopes,used)
}

/// Java permits a method or constructor type parameter to shadow one declared
/// by its enclosing class (`class C<T> { static <T> T make(...) }`). Rust does
/// not permit the same generic name on an `impl<T>` method. Platform scalar
/// and Object spellings also need distinct identities before carrier mapping. Use
/// binder-aware alpha-renaming before resolution so all later plans agree,
/// without changing qualified references to the actual platform classes.
fn platform_type_parameter_requires_distinct_identity(name:&str)->bool{
    stdlib::boxed_primitive_type(name).is_some()||matches!(name,"Object"|"Properties"|"InputStream"|"FileInputStream"|"Path"|"Paths"|"PrintWriter"|"Constructor"|"ByteBuffer")
}

fn unique_callable_type_param_name(original: &str, scope: &str, used: &BTreeSet<String>) -> String {
    let base = format!("{original}{scope}");
    if !used.contains(&base) {
        return base;
    }
    (2..)
        .map(|suffix| format!("{base}{suffix}"))
        .find(|candidate| !used.contains(candidate))
        .expect("unbounded callable type parameter suffix search")
}

fn qualify_same_package_class_literals(program: &mut Program) {
    let Some(package) = program.package.as_deref() else {
        return;
    };
    if package.is_empty() {
        return;
    }
    let top_level_type_names = program
        .types
        .iter()
        .map(|ty| ty.name.rsplit('.').next().unwrap_or(&ty.name).to_string())
        .collect::<BTreeSet<_>>();
    if top_level_type_names.is_empty() {
        return;
    }
    for ty in &mut program.types {
        qualify_same_package_class_literals_in_type(ty, package, &top_level_type_names);
    }
}

fn qualify_same_package_class_literals_in_type(
    ty: &mut TypeDecl,
    package: &str,
    top_level_type_names: &BTreeSet<String>,
) {
    for member in &mut ty.members {
        qualify_same_package_class_literals_in_member(member, package, top_level_type_names);
    }
    for static_init in &mut ty.static_init_blocks {
        qualify_same_package_class_literals_in_block(
            &mut static_init.block,
            package,
            top_level_type_names,
        );
    }
}

fn qualify_same_package_class_literals_in_member(
    member: &mut Member,
    package: &str,
    top_level_type_names: &BTreeSet<String>,
) {
    match member {
        Member::Field(field) => {
            if let Some(initializer) = &mut field.initializer {
                qualify_same_package_class_literals_in_expr(
                    initializer,
                    package,
                    top_level_type_names,
                );
            }
        }
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
            if let Some(body) = &mut method.body {
                qualify_same_package_class_literals_in_block(body, package, top_level_type_names);
            }
        }
        Member::Constructor(ctor) => {
            if let Some(body) = &mut ctor.body {
                qualify_same_package_class_literals_in_block(body, package, top_level_type_names);
            }
        }
        Member::Type(nested) => {
            qualify_same_package_class_literals_in_type(nested, package, top_level_type_names);
        }
        Member::Unsupported { .. } => {}
    }
}

fn qualify_same_package_class_literals_in_block(
    block: &mut Block,
    package: &str,
    top_level_type_names: &BTreeSet<String>,
) {
    for stmt in &mut block.statements {
        qualify_same_package_class_literals_in_stmt(stmt, package, top_level_type_names);
    }
}

fn qualify_same_package_class_literals_in_stmt(
    stmt: &mut Stmt,
    package: &str,
    top_level_type_names: &BTreeSet<String>,
) {
    match stmt {
        Stmt::VarDecl { initializer, .. } => {
            if let Some(initializer) = initializer {
                qualify_same_package_class_literals_in_expr(
                    initializer,
                    package,
                    top_level_type_names,
                );
            }
        }
        Stmt::Assign { target, value } => {
            qualify_same_package_class_literals_in_expr(target, package, top_level_type_names);
            qualify_same_package_class_literals_in_expr(value, package, top_level_type_names);
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => {
            qualify_same_package_class_literals_in_expr(expr, package, top_level_type_names);
        }
        Stmt::Return(expr) => {
            if let Some(expr) = expr {
                qualify_same_package_class_literals_in_expr(expr, package, top_level_type_names);
            }
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            qualify_same_package_class_literals_in_expr(condition, package, top_level_type_names);
            qualify_same_package_class_literals_in_block(then_block, package, top_level_type_names);
            if let Some(else_block) = else_block {
                qualify_same_package_class_literals_in_block(
                    else_block,
                    package,
                    top_level_type_names,
                );
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            qualify_same_package_class_literals_in_expr(condition, package, top_level_type_names);
            qualify_same_package_class_literals_in_block(body, package, top_level_type_names);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for init in init {
                qualify_same_package_class_literals_in_stmt(init, package, top_level_type_names);
            }
            if let Some(condition) = condition {
                qualify_same_package_class_literals_in_expr(
                    condition,
                    package,
                    top_level_type_names,
                );
            }
            for update in update {
                qualify_same_package_class_literals_in_expr(update, package, top_level_type_names);
            }
            qualify_same_package_class_literals_in_block(body, package, top_level_type_names);
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            qualify_same_package_class_literals_in_expr(iterable, package, top_level_type_names);
            qualify_same_package_class_literals_in_block(body, package, top_level_type_names);
        }
        Stmt::Switch { selector, cases } => {
            qualify_same_package_class_literals_in_expr(selector, package, top_level_type_names);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        qualify_same_package_class_literals_in_expr(
                            expr,
                            package,
                            top_level_type_names,
                        );
                    }
                }
                for stmt in &mut case.statements {
                    qualify_same_package_class_literals_in_stmt(
                        stmt,
                        package,
                        top_level_type_names,
                    );
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                qualify_same_package_class_literals_in_stmt(
                    resource,
                    package,
                    top_level_type_names,
                );
            }
            qualify_same_package_class_literals_in_block(body, package, top_level_type_names);
            for catch in catches {
                qualify_same_package_class_literals_in_block(
                    &mut catch.body,
                    package,
                    top_level_type_names,
                );
            }
            if let Some(finally_block) = finally_block {
                qualify_same_package_class_literals_in_block(
                    finally_block,
                    package,
                    top_level_type_names,
                );
            }
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                qualify_same_package_class_literals_in_expr(arg, package, top_level_type_names);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            qualify_same_package_class_literals_in_block(block, package, top_level_type_names);
        }
        Stmt::LocalType(nested) => {
            qualify_same_package_class_literals_in_type(nested, package, top_level_type_names);
        }
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}

fn qualify_same_package_class_literals_in_expr(
    expr: &mut Expr,
    package: &str,
    top_level_type_names: &BTreeSet<String>,
) {
    match expr {
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => {
            qualify_same_package_class_literals_in_expr(receiver, package, top_level_type_names);
        }
        Expr::ArrayAccess(array, index) => {
            qualify_same_package_class_literals_in_expr(array, package, top_level_type_names);
            qualify_same_package_class_literals_in_expr(index, package, top_level_type_names);
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for dimension in dimensions {
                qualify_same_package_class_literals_in_expr(
                    dimension,
                    package,
                    top_level_type_names,
                );
            }
            if let Some(initializer) = initializer {
                for element in initializer {
                    qualify_same_package_class_literals_in_expr(
                        element,
                        package,
                        top_level_type_names,
                    );
                }
            }
        }
        Expr::ArrayInitializer(elements) => {
            for element in elements {
                qualify_same_package_class_literals_in_expr(element, package, top_level_type_names);
            }
        }
        Expr::Binary { left, right, .. } => {
            qualify_same_package_class_literals_in_expr(left, package, top_level_type_names);
            qualify_same_package_class_literals_in_expr(right, package, top_level_type_names);
        }
        Expr::Unary { expr, .. } => {
            qualify_same_package_class_literals_in_expr(expr, package, top_level_type_names);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            qualify_same_package_class_literals_in_expr(condition, package, top_level_type_names);
            qualify_same_package_class_literals_in_expr(then_expr, package, top_level_type_names);
            qualify_same_package_class_literals_in_expr(else_expr, package, top_level_type_names);
        }
        Expr::Switch { selector, cases } => {
            qualify_same_package_class_literals_in_expr(selector, package, top_level_type_names);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        qualify_same_package_class_literals_in_expr(
                            expr,
                            package,
                            top_level_type_names,
                        );
                    }
                }
                qualify_same_package_class_literals_in_expr(
                    &mut case.value,
                    package,
                    top_level_type_names,
                );
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                qualify_same_package_class_literals_in_expr(
                    receiver,
                    package,
                    top_level_type_names,
                );
            }
            for arg in args {
                qualify_same_package_class_literals_in_expr(arg, package, top_level_type_names);
            }
        }
        Expr::New { args, body, .. } => {
            for arg in args {
                qualify_same_package_class_literals_in_expr(arg, package, top_level_type_names);
            }
            if let Some(body) = body {
                for member in body {
                    qualify_same_package_class_literals_in_member(
                        member,
                        package,
                        top_level_type_names,
                    );
                }
            }
        }
        Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
            qualify_same_package_class_literals_in_expr(expr, package, top_level_type_names);
        }
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => {
                qualify_same_package_class_literals_in_expr(expr, package, top_level_type_names);
            }
            LambdaBody::Block(block) => {
                qualify_same_package_class_literals_in_block(block, package, top_level_type_names);
            }
        },
        Expr::ClassLiteral(ty, _) => {
            qualify_same_package_class_literal_type(ty, package, top_level_type_names);
        }
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::Unsupported { .. }
        | Expr::Raw(_) => {}
    }
}

fn qualify_same_package_class_literal_type(
    ty: &mut JavaType,
    package: &str,
    top_level_type_names: &BTreeSet<String>,
) {
    match ty {
        JavaType::Named { name, args } => {
            if !name.contains('.') && top_level_type_names.contains(name) {
                *name = format!("{package}.{name}");
            }
            for arg in args {
                qualify_same_package_class_literal_type(arg, package, top_level_type_names);
            }
        }
        JavaType::Array(inner) | JavaType::Nullable(inner) => {
            qualify_same_package_class_literal_type(inner, package, top_level_type_names);
        }
        JavaType::Intersection(bounds) => {
            for bound in bounds {
                qualify_same_package_class_literal_type(bound, package, top_level_type_names);
            }
        }
        JavaType::Wildcard(Some(java_ir::WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(java_ir::WildcardBound::Super(bound))) => {
            qualify_same_package_class_literal_type(bound, package, top_level_type_names);
        }
        JavaType::Void
        | JavaType::String
        | JavaType::Primitive(_)
        | JavaType::Wildcard(None)
        | JavaType::Unknown(_) => {}
    }
}

fn declaration_only_program(program: Program) -> Program {original_java_authority::initializer_summary_declarations(program)}
pub(crate) fn declaration_only_program_implementation(mut program: Program) -> Program {
    for ty in &mut program.types {
        strip_summary_bodies_from_type(ty);
    }
    program
}

fn strip_summary_bodies_from_type(ty: &mut java_ir::TypeDecl) {
    for member in &mut ty.members {
        match member {
            java_ir::Member::Field(_) => {}
            java_ir::Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                method.body = None;
            }
            java_ir::Member::Constructor(constructor) => {
                constructor.body = None;
            }
            java_ir::Member::Type(nested) => strip_summary_bodies_from_type(nested),
            java_ir::Member::Unsupported { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java_ir::{JavaType, Member, MethodDecl, TypeDecl};
    use crate::java_signature::JavaCallableKey;

    #[test]
    fn source_owner_contract_reader_uses_source_representation_and_fact_precedence() {
        let source = r#"
interface Reader<Key, Other> { int read(Key value); }
class Use {
    static <Key, Other> int invoke(Reader<Key, Other> reader, Key value) { return reader.read(value); }
}
"#;
        let mut parsed = parser::parse_java_source(source);
        prepare_program_after_parse(&mut parsed.program, source);
        let external = effective_external_facts_with_stdlib(&FactSet::default(), None);
        let resolved = resolve::resolve_program_with_source_program_and_facts(
            &parsed.program,
            parsed.diagnostics,
            &parsed.program,
            &external,
        );
        let semantic = semantic_analysis::analyze_program_with_config(
            &resolved.program,
            &resolved.facts,
            &external,
            semantic_analysis_config_from_facts(&external),
        );
        assert!(
            !semantic
                .facts
                .model_fact_applies_to_owner("Reader", facts::FactProvenance::BuiltinExternalModel)
        );
        assert!(
            semantic
                .facts
                .model_fact_applies_to_owner("Reader", facts::FactProvenance::UserOverride)
        );
        assert!(semantic.facts.model_fact_applies_to_owner(
            "java.io.Reader",
            facts::FactProvenance::BuiltinExternalModel
        ));
        let representations =
            representation::plan_representations(&resolved.program, &semantic.facts);
        let reader = parser::parse_hierarchy_type("Reader<Key, Other>");
        assert!(
            matches!(
                representations.representation_for(&reader),
                object_model::ObjectRepresentation::DynTrait { .. }
            ),
            "{:#?}",
            representations.type_representation("Reader")
        );
        let signatures = signature::solve_signatures_with_facts_and_support_context(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
            &resolved.program,
        );
        let (_, invoke) = signatures
            .method_signature_by_base_name_and_arity("Use", "invoke", 2)
            .unwrap();
        assert!(
            matches!(
                invoke.params()[0].shape().dispatch,
                slot_shape::DispatchShape::DynTrait { .. }
            ),
            "{invoke:#?}"
        );
        assert_ne!(
            invoke.params()[1].shape().ownership,
            slot_shape::OwnershipShape::MutableBorrow,
            "{invoke:#?}"
        );
    }

    fn source_who_methods(
        context: &BatchTranslationContext,
    ) -> Vec<(&TypeDecl, &MethodDecl, JavaCallableKey)> {
        let mut methods = context
            .support_program
            .types
            .iter()
            .filter_map(|ty| {
                let method = ty.members.iter().find_map(|member| match member {
                    Member::Method(method) if method.name == "who" => Some(method),
                    _ => None,
                })?;
                Some((
                    ty,
                    method,
                    JavaCallableKey::source_method_for_type(ty, method),
                ))
            })
            .collect::<Vec<_>>();
        methods.sort_by(|left, right| left.2.owner().cmp(right.2.owner()));
        methods
    }

    fn assert_package_peer_who_keys_stay_in_java_owner_space(
        context: &BatchTranslationContext,
        methods: &[(&TypeDecl, &MethodDecl, JavaCallableKey)],
    ) {
        assert_eq!(
            methods
                .iter()
                .map(|(_, _, key)| key.owner())
                .collect::<Vec<_>>(),
            vec!["a.Item", "b.Item"]
        );
        assert!(
            !context
                .semantic
                .usage
                .source_method_usage_has_collapsed_owner_alias(&["Item"], "who"),
            "same-simple-name package peers must not collapse onto Item::who"
        );
        assert!(
            !context
                .semantic
                .usage
                .source_method_usage_has_collapsed_owner_alias(&["AItem", "BItem"], "who"),
            "analysis identity should stay in Java owner space, not emitted Rust spelling"
        );
        let call_graph = crate::usage::build_call_graph(&context.support_program);
        let call_graph_owners = call_graph
            .nodes()
            .iter()
            .filter_map(|key| key.method_identity_parts())
            .filter(|(_, method_name)| *method_name == "who")
            .map(|(owner, _)| owner)
            .collect::<BTreeSet<_>>();
        assert_eq!(
            call_graph_owners,
            BTreeSet::from(["a.Item", "b.Item"]),
            "call-graph nodes must retain distinct package-aware owners"
        );
    }

    #[test]
    fn batch_analysis_keys_keep_same_simple_name_package_peers_distinct() {
        let mut a = parser::parse_java_source(
            r#"
package a;

public class Item {
    public int who() { return 1; }
}
"#,
        );
        let mut b = parser::parse_java_source(
            r#"
package b;

public class Item {
    public int who() { return 2; }
}
"#,
        );
        qualify_duplicate_program_type_names(&mut [&mut a.program, &mut b.program]);

        let mut source_program = Program::default();
        merge_program_context(&mut source_program, a.program);
        merge_program_context(&mut source_program, b.program);
        let external_facts = effective_external_facts_with_stdlib(&FactSet::default(), None);
        let context = build_batch_translation_context(
            source_program,
            Program::default(),
            true,
            &external_facts,
            source_emission::SourceEmissionPlan::empty(),
            None,
            Instant::now(),
            None,
        )
        .context;

        let methods = source_who_methods(&context);
        for (ty, method, key) in &methods {
            assert!(
                context
                    .semantic
                    .usage
                    .source_method_usage(ty, method)
                    .is_some(),
                "usage facts missing {key:?}"
            );
            assert!(
                context
                    .signatures
                    .method_signature_by_java_key(key)
                    .is_some(),
                "signature plan missing {key:?}"
            );
        }
        assert!(
            context
                .semantic
                .usage
                .current_rust_method_usage("a.Item", "who")
                .is_some(),
            "exact Java owner should remain available through the legacy Rust-name map"
        );
        assert!(
            context
                .semantic
                .usage
                .current_rust_method_usage("b.Item", "who")
                .is_some(),
            "exact Java owner should remain available through the legacy Rust-name map"
        );
        assert!(
            context
                .semantic
                .usage
                .current_rust_method_usage("Item", "who")
                .is_none(),
            "bare same-simple owner must not borrow either package peer's usage facts"
        );
        assert!(
            context
                .signatures
                .method_signature_by_base_name_and_arity("a.Item", "who", 0)
                .is_some(),
            "exact Java owner should keep its signature"
        );
        assert!(
            context
                .signatures
                .method_signature_by_base_name_and_arity("b.Item", "who", 0)
                .is_some(),
            "exact Java owner should keep its signature"
        );
        assert!(
            context
                .signatures
                .method_signature_by_base_name_and_arity("Item", "who", 0)
                .is_none(),
            "bare same-simple owner must fail closed instead of selecting a package peer"
        );
        assert_package_peer_who_keys_stay_in_java_owner_space(&context, &methods);
    }

    #[test]
    fn collision_rewrites_keep_nested_generic_contracts_and_lexical_binders() {
        let mut a = parser::parse_java_source(
            r#"
package a;
interface Accumulator<T> { T combine(T value); }
interface Pair<X, Y> { }
class Sum implements Accumulator<Sum>, Pair<b.Sum, Sum> {
    public Sum combine(Sum value) { return value; }
    static class Builder { java.util.Map<b.Sum, Sum> values; }
    <Sum> Sum identity(Sum value) { return value; }
}
"#,
        );
        let mut b = parser::parse_java_source("package b; class Sum {}");
        let mut client = parser::parse_java_source(
            r#"
package a;
class Client { static class Builder { java.util.function.Function<b.Sum, Sum> factory; } }
"#,
        );
        let mut imported =
            parser::parse_java_source("package c; import b.Sum; class Imported { Sum value; }");
        qualify_duplicate_program_type_names(&mut [
            &mut a.program,
            &mut b.program,
            &mut client.program,
            &mut imported.program,
        ]);
        let sum = a
            .program
            .types
            .iter()
            .find(|ty| ty.name == "a.Sum")
            .unwrap();
        assert_eq!(sum.implements, ["Accumulator<a.Sum>", "Pair<b.Sum, a.Sum>"]);
        let named = |name: &str| JavaType::Named {
            name: name.into(),
            args: vec![],
        };
        let builder = sum
            .members
            .iter()
            .find_map(|member| match member {
                Member::Type(ty) => Some(ty),
                _ => None,
            })
            .unwrap();
        let Member::Field(values) = &builder.members[0] else {
            panic!("expected field")
        };
        assert_eq!(
            values.ty,
            JavaType::Named {
                name: "Map".into(),
                args: vec![named("b.Sum"), named("a.Sum")]
            }
        );
        let identity = sum
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "identity" => Some(method),
                _ => None,
            })
            .unwrap();
        assert_eq!(identity.return_type, parser::parse_hierarchy_type("Sum"));
        assert_eq!(identity.params[0].ty, parser::parse_hierarchy_type("Sum"));
        let Member::Type(builder) = &client.program.types[0].members[0] else {
            panic!("expected nested type")
        };
        let Member::Field(factory) = &builder.members[0] else {
            panic!("expected field")
        };
        assert_eq!(
            factory.ty,
            JavaType::Named {
                name: "Function".into(),
                args: vec![named("b.Sum"), named("a.Sum")]
            }
        );
        let Member::Field(imported) = &imported.program.types[0].members[0] else {
            panic!("expected field")
        };
        assert_eq!(imported.ty, parser::parse_hierarchy_type("b.Sum"));
    }

    #[test]
    fn duplicate_program_prepass_avoids_projected_rust_type_name_collisions() {
        let mut root = parser::parse_java_source(
            r#"
public class ABC {
    public int id() { return 0; }
}
"#,
        );
        let mut ab = parser::parse_java_source(
            r#"
package a.b;

public class C {
    public C self() { return new C(); }
}
"#,
        );
        let mut x = parser::parse_java_source(
            r#"
package x;

public class C {
    public int id() { return 1; }
}
"#,
        );
        let mut use_ab = parser::parse_java_source(
            r#"
package usecase;

public class UseAB {
    public a.b.C make() { return new a.b.C(); }
}
"#,
        );

        qualify_duplicate_program_type_names(&mut [
            &mut root.program,
            &mut ab.program,
            &mut x.program,
            &mut use_ab.program,
        ]);

        let java_names = [
            root.program.types[0].name.as_str(),
            ab.program.types[0].name.as_str(),
            x.program.types[0].name.as_str(),
        ];
        let rust_names = java_names
            .iter()
            .map(|name| crate::java_naming::rust_name_for_java_named_type(name))
            .collect::<BTreeSet<_>>();

        assert_eq!(
            rust_names.len(),
            java_names.len(),
            "projected Rust declaration names should remain injective: {java_names:?}"
        );
        assert_eq!(root.program.types[0].name, "ABC");
        assert_eq!(ab.program.types[0].name, "a.b.JavaType.C");
        assert_eq!(
            ab.program.types[0].source_names.as_ref().unwrap().canonical,
            "a.b.C"
        );
        assert_eq!(
            ab.program.types[0].source_names.as_ref().unwrap().binary,
            "a.b.C"
        );
        assert_eq!(x.program.types[0].name, "x.C");
        assert_eq!(
            rust_names,
            BTreeSet::from([
                "ABC".to_string(),
                "ABJavaType_C".to_string(),
                "XC".to_string()
            ])
        );

        let self_method = ab.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "self" => Some(method),
                _ => None,
            })
            .expect("self method should be parsed");
        assert_eq!(
            self_method.return_type,
            JavaType::Named {
                name: "a.b.JavaType.C".to_string(),
                args: Vec::new(),
            }
        );

        let make_method = use_ab.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "make" => Some(method),
                _ => None,
            })
            .expect("make method should be parsed");
        assert_eq!(
            make_method.return_type,
            JavaType::Named {
                name: "a.b.JavaType.C".to_string(),
                args: Vec::new(),
            }
        );
    }

    #[test]
    fn context_source_method_nullability_facts_follow_same_type_field_getter() {
        let parsed = parser::parse_java_source(
            r#"
class SourceHeaderReader {
    VCFHeader header;

    VCFHeader getHeader() {
        return header;
    }

    VCFHeader getFileHeader() {
        return getHeader();
    }
}
"#,
        );
        let mut facts =
            summary_field_nullability_facts_from_program(&parsed.program, &FactSet::default());
        assert_eq!(
            facts.field_nullability_for("SourceHeaderReader", "header"),
            Some(facts::NullabilityState::MaybeNull)
        );
        let get_header = parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "getHeader" => Some(method),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            signature::typed_source_method_return_nullability_constraints(
                &parsed.program.types[0],
                get_header,
                &facts,
            ),
            vec![signature::SignatureConstraint::RequiredStorageNullability(
                facts::NullabilityState::MaybeNull
            )]
        );
        let get_file_header = parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "getFileHeader" => Some(method),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            signature::typed_source_method_return_nullability_constraints(
                &parsed.program.types[0],
                get_file_header,
                &facts,
            ),
            vec![signature::SignatureConstraint::RequiredStorageNullability(
                facts::NullabilityState::MaybeNull
            )]
        );
        facts.extend_from(typed_source_method_nullability_facts_from_program(
            &parsed.program,
            &facts,
        ));

        assert_eq!(
            facts
                .method_effect_for("SourceHeaderReader", "getHeader")
                .map(|effect| effect.return_nullability),
            Some(facts::NullabilityState::MaybeNull)
        );
        assert_eq!(
            facts
                .method_effect_for("SourceHeaderReader", "getFileHeader")
                .map(|effect| effect.return_nullability),
            Some(facts::NullabilityState::MaybeNull)
        );
    }

    #[test]
    fn batch_global_representation_renders_hierarchy_carrier_inside_collection() {
        let mut program = Program::default();
        for source in [
            "public class HeaderLine { String key; }",
            "public final class FormatLine extends HeaderLine {}",
            "public final class InfoLine extends HeaderLine {}",
            r#"import java.util.Set;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.LinkedHashMap;
public class HeaderUse {
    Set<HeaderLine> scan() {
        Set<HeaderLine> lines = new LinkedHashSet<HeaderLine>();
        lines.add(new FormatLine());
        lines.add(new InfoLine());
        return lines;
    }

    Map<String, HeaderLine> index(Set<HeaderLine> lines) {
        Map<String, HeaderLine> indexed = new LinkedHashMap<String, HeaderLine>();
        for (HeaderLine line : lines) indexed.put("key", line);
        return indexed;
    }
}"#,
        ] {
            let mut parsed = parser::parse_java_source(source);
            prepare_program_after_parse(&mut parsed.program, source);
            merge_program_context(&mut program, parsed.program);
        }
        let built = build_batch_translation_context(
            program,
            Program::default(),
            true,
            &FactSet::default(),
            source_emission::SourceEmissionPlan::empty(),
            None,
            std::time::Instant::now(),
            None,
        );
        let header = JavaType::Named {
            name: "HeaderLine".to_string(),
            args: Vec::new(),
        };
        assert_eq!(
            built.context.representations.dispatch_for(&header),
            crate::slot_shape::DispatchShape::ClosedEnum {
                enum_name: "HeaderLineValue".to_string(),
            }
        );
        let set = JavaType::Named {
            name: "Set".to_string(),
            args: vec![header],
        };
        assert_eq!(
            crate::emit::emit_type(
                &crate::slot_render::rust_type_for_java_type_with_facts_and_representations(
                    &set,
                    &built.context.semantic.facts,
                    &built.context.representations,
                )
            ),
            "JavaSemanticHashSet<HeaderLineValue>"
        );
        let nullable_set = JavaType::Named {
            name: "LinkedHashSet".to_string(),
            args: vec![crate::types::optional_java_type(JavaType::Named {
                name: "HeaderLine".to_string(),
                args: Vec::new(),
            })],
        };
        assert_eq!(
            crate::emit::emit_type(
                &crate::slot_render::rust_type_for_java_type_with_facts_and_representations(
                    &nullable_set,
                    &built.context.semantic.facts,
                    &built.context.representations,
                )
            ),
            "JavaLinkedHashSet<Option<HeaderLineValue>>"
        );
        let header_use = built
            .context
            .support_program
            .types
            .iter()
            .find(|ty| ty.name == "HeaderUse")
            .expect("header user type");
        let scan = header_use
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "scan" => Some(method),
                _ => None,
            })
            .expect("scan method");
        let lines = built
            .context
            .signatures
            .method_local_shapes_or_empty(header_use, scan)
            .iter()
            .find(|local| local.name() == "lines")
            .expect("lines local");
        assert_eq!(
            lines.shape().view,
            crate::slot_shape::ViewShape::JavaSemanticHash
        );
        assert_eq!(
            crate::emit::emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    lines.shape(),
                    &built.context.semantic.facts,
                    &built.context.representations,
                )
            ),
            "JavaSemanticHashSet<HeaderLineValue>",
            "{:?}",
            lines.shape()
        );
        let index = header_use
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "index" => Some(method),
                _ => None,
            })
            .expect("index method");
        let indexed = built
            .context
            .signatures
            .method_local_shapes_or_empty(header_use, index)
            .iter()
            .find(|local| local.name() == "indexed")
            .expect("indexed local");
        assert_eq!(
            crate::emit::emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    indexed.shape(),
                    &built.context.semantic.facts,
                    &built.context.representations,
                )
            ),
            "JavaLinkedHashMap<JavaString, HeaderLineValue>",
            "{:?}",
            indexed.shape()
        );
    }
}

#[cfg(test)]
mod source_array_query_single_scope_contracts {
    #[test]
    fn source_array_query_single_source_scope_excludes_summary_owners_with_emitted_context(){
        let primary=crate::parser::parse_java_source("package p;class Use{}");
        let actual=crate::parser::parse_java_source("package p;class Actual{}");
        let summary=crate::parser::parse_java_source("package p;class Summary{static int f(Object[] a){return a.length;}}");
        for emitted in [false,true] {
            let scope=super::single_source_emission_plan(&primary.program,std::slice::from_ref(&actual),emitted);
            assert!(scope.contains_declaration(&primary.program.types[0]));
            assert_eq!(scope.contains_declaration(&actual.program.types[0]),emitted);
            assert!(!scope.contains_declaration(&summary.program.types[0]),"summary ownership is not inferred from support bodies");
        }
        let translated=crate::translate_source_with_context_sources_and_summary_sources(
            "package p;class Use{static int use(Object[] a){return Summary.f(a);}}",
            &["package p;class Actual{}".to_string()],
            &["package p;class Summary{static int f(Object[] a){return a.length;}}".to_string()],
            true,&crate::facts::FactSet::default());
        assert!(!translated.rust.contains("JavaArrayRootQuery"),"a bodyless summary is never reanimated as a query definition");
    }
}

#[cfg(test)]
mod prepared_original_type_contracts {
    use super::*;
    use crate::java_ir::{JavaType, Member};

    fn prepared(sources: &[&str]) -> (Vec<Program>, Program, resolve::SourceSymbols) {
        let mut parsed = sources.iter().map(|source| parser::parse_java_source(source)).collect::<Vec<_>>();
        let receipt = {
            let mut units = parsed.iter_mut().zip(sources).map(|(unit,text)| (&mut unit.program,*text)).collect::<Vec<_>>();
            original_string_type_binding::bind_raw_units_with_receipt(&mut units).expect("actual complete raw census")
        };
        for (unit,text) in parsed.iter_mut().zip(sources) {
            prepare_program_after_parse(&mut unit.program,text);
        }
        {
            let mut units = parsed.iter_mut().map(|unit| &mut unit.program).collect::<Vec<_>>();
            qualify_duplicate_program_type_names(&mut units);
            let binders = scoped_type_parameters::BinderCatalog::collect_many(&mut units);
            for unit in &mut units { binders.normalize(unit); }
            resolve::normalize_native_optional_units(&mut units);
        }
        let programs = parsed.into_iter().map(|unit|unit.program).collect::<Vec<_>>();
        let mut namespace = Program::default();
        for unit in &programs {merge_program_context(&mut namespace,unit.clone());}
        let inputs=programs.iter().collect::<Vec<_>>();
        let catalogue=receipt.seal_prepared(&namespace,&inputs,original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
        let symbols=resolve::source_symbols_from_prepared_original_types(&namespace,catalogue).unwrap();
        (programs,namespace,symbols)
    }
    #[test]
    fn resolved_nested_source_owners_retain_exact_prepared_alias_lease() {
        // Exercise the actual owned-census/resolver path. A nested declaration
        // must not revoke all unrelated source-owner identity conversions.
        let cases = [
            "package p; class Thing { static class Meta {} Thing pass(Thing value){return value;} }",
            "package p; class Thing { enum Mode { FIRST, SECOND } Thing pass(Thing value){return value;} }",
            "package p; class Thing { static class Meta<T> {} Thing pass(Thing value){return value;} }",
        ];
        for source in cases {
            let (_, namespace, symbols) = prepared(&[source]);
            let facts = effective_external_facts_with_stdlib(&FactSet::default(), None);
            let resolved = resolve::resolve_prepared_program_with_source_symbols_and_facts(
                &namespace, DiagnosticBag::new(), &symbols, &facts);
            let support = program_with_synthetic_local_capture_types(resolved.program, &resolved.facts);
            let admission = symbols.current_prepared_source_aliases_diagnostic(&support);
            assert!(admission.is_ok(), "{source}: {:?}", admission.as_ref().err());
            let lease = admission.unwrap();
            let aliases = lease.aliases_for(&support).unwrap();
            let owner = support.types.iter().find(|ty| ty.source_names.as_ref().is_some_and(|names| names.canonical == "p.Thing")).unwrap();
            assert_eq!(aliases.get("p.Thing").and_then(Option::as_deref), Some(owner.name.as_str()));
        }
    }
    fn returned(program: &Program) -> &JavaType {
        program.types.iter().flat_map(|ty|&ty.members).find_map(|member| match member {
            Member::Method(method) if method.name=="toString" || method.name=="to_string" => Some(&method.return_type),
            _=>None,
        }).expect("actual original toString declaration")
    }
    #[test]
    fn whole_census_survives_exact_per_file_resolution() {
        let source="class PreparedDisplay implements PreparedPeer { String label; public String toString(){ return label; } }";
        let peer="interface PreparedPeer {}";
        let (units,namespace,symbols)=prepared(&[source,peer]);
        assert_eq!(returned(&units[0]),&JavaType::String);
        let facts=effective_external_facts_with_stdlib(&FactSet::default(),None);
        let cloned_symbols=symbols.clone();
        for symbols in [&symbols,&cloned_symbols] {
            let global=resolve::resolve_prepared_program_with_source_symbols_and_facts(&namespace,DiagnosticBag::new(),symbols,&facts);
            assert_eq!(returned(&global.program),&JavaType::String);
            let per_file=resolve::resolve_prepared_program_with_source_symbols_and_facts(&units[0],DiagnosticBag::new(),symbols,&facts);
            assert_eq!(returned(&per_file.program),&JavaType::String);
            let method=per_file.program.types.iter().flat_map(|ty|&ty.members).find_map(|member| match member {
                Member::Method(method) if stdlib::source_method_is_java_to_string(method)=>Some(method),_=>None,
            }).expect("real per-file declaration still selects checked Java source toString");
            assert!(stdlib::source_method_is_java_to_string(method));
        }
        let duplicate="import java.util.List; import java.util.List; class DuplicateImports {}";
        let mut parsed=parser::parse_java_source(duplicate);
        let receipt=original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,duplicate)]).unwrap();
        prepare_program_after_parse(&mut parsed.program,duplicate);
        assert_eq!(parsed.program.imports.len(),2,"actual parser retains duplicate imports");
        let catalog=receipt.seal_prepared(&parsed.program,&[&parsed.program],original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
        assert!(resolve::source_symbols_from_prepared_original_types(&parsed.program,catalog).is_ok());
        let (_,_,_) = prepared(&["class EmptyPeerControl { String value; }","","/* empty context */"]);
        // A canonical-mode flag alone is not a prepared TYPE receipt.
        let legacy=resolve::source_symbols_from_canonical_program(&namespace);
        let rejected=resolve::resolve_prepared_program_with_source_symbols_and_facts(&units[0],DiagnosticBag::new(),&legacy,&facts);
        assert!(matches!(returned(&rejected.program),JavaType::Unknown(_)));
    }
    #[test]
    fn raw_and_stale_frames_cannot_claim_prepared_type_authority() {
        let (units,namespace,symbols)=prepared(&["class PreparedFrame { public String toString(){return \"old\";} }"]);
        let facts=FactSet::default();
        let mut changed_body=units[0].clone();
        let changed=parser::parse_java_source("class OtherBody { public String toString(){return \"new\";} }").program;
        let body=changed.types[0].members.iter().find_map(|m|match m{Member::Method(m)=>m.body.clone(),_=>None}).unwrap();
        for member in &mut changed_body.types[0].members {if let Member::Method(method)=member {method.body=Some(body.clone());}}
        let mut changed_package=units[0].clone();changed_package.package=Some("stale".into());
        let mut changed_namespace=namespace.clone();changed_namespace.types[0].name="ForeignFrame".into();
        for changed in [&changed_body,&changed_package,&changed_namespace] {
            let rejected=resolve::resolve_prepared_program_with_source_symbols_and_facts(changed,DiagnosticBag::new(),&symbols,&facts);
            assert!(matches!(returned(&rejected.program),JavaType::Unknown(_)),"mismatched frame must be tainted before resolver normalization");
        }
        // Publication preserves the entire original census, not merely roots
        // from a convenient subset. These are compiler publication failures,
        // separate from the post-publication stale-frame checks above.
        for invalid in 0..3 {
            let a="class CensusA { String value; }";
            let b="class CensusB {}";
            let mut pa=parser::parse_java_source(a).program;
            let mut pb=parser::parse_java_source(b).program;
            let receipt=original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut pa,a),(&mut pb,b)]).unwrap();
            prepare_program_after_parse(&mut pa,a);prepare_program_after_parse(&mut pb,b);
            let mut merged=Program::default();merge_program_context(&mut merged,pa.clone());merge_program_context(&mut merged,pb.clone());
            let result=match invalid {
                0=>receipt.seal_prepared(&merged,&[&pa],original_string_type_binding::PreparedNamespaceMerge::Empty),
                1=>receipt.seal_prepared(&merged,&[&pa,&pa],original_string_type_binding::PreparedNamespaceMerge::Empty),
                _=>receipt.seal_prepared(&pa,&[&pa,&pb],original_string_type_binding::PreparedNamespaceMerge::Empty),
            };
            assert!(result.is_err(),"omitted/duplicate input or omitted namespace peer must not publish");
        }
        let raw=parser::parse_java_source("class RawSource { static class String {} String value; }");
        let resolved=resolve::resolve_program_with_source_program_and_facts(&raw.program,raw.diagnostics,&raw.program,&facts);
        let field=resolved.program.types[0].members.iter().find_map(|m|match m{Member::Field(f)=>Some(f),_=>None}).unwrap();
        assert_ne!(field.ty,JavaType::String,"raw API must still bind source String, not inherit a prepared native interpretation");
        let (binder,_,_)=prepared(&["class GenericFrame<String> { String value; }"]);
        let field=binder[0].types[0].members.iter().find_map(|m|match m{Member::Field(f)=>Some(f),_=>None}).unwrap();
        assert_ne!(field.ty,JavaType::String,"actual BinderCatalog keeps TYPE binder distinct");
    }
}

#[cfg(test)]
mod current_source_alias_contracts {
    use super::*;
    use crate::java_ir::{JavaType, Member};

    fn planned(source: &str) -> (Program, FactSet, resolve::SourceSymbols, representation::RepresentationPlan) {
        let mut parsed = parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let census = original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program, source)],
        ).expect("exact original TYPE census");
        prepare_program_after_parse(&mut parsed.program, source);
        qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let prepared = census.seal_prepared(
            &parsed.program, &[&parsed.program],
            original_string_type_binding::PreparedNamespaceMerge::PrimaryInput,
        ).expect("actual single-source publication");
        let symbols = resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared).unwrap();
        let external = effective_external_facts_with_stdlib(&FactSet::default(), None);
        let resolved = resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &parsed.program, parsed.diagnostics, &symbols, &external,
        );
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut semantic = semantic_analysis::analyze_program_with_config(
            &resolved.program, &resolved.facts, &external,
            semantic_analysis_config_from_facts(&external),
        );
        semantic.facts.storage_strategies = storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program, &semantic.usage, &resolved.facts,
        );
        let receipt = symbols.current_prepared_source_aliases(&resolved.program)
            .expect("current resolved source and its scoped binder catalogue");
        let representations = representation::plan_representations_with_prepared_source_aliases(
            &resolved.program, &semantic.facts, Some(&receipt),
        );
        (resolved.program, semantic.facts, symbols, representations)
    }

    #[test]
    fn packaged_source_alias_uses_exact_saved_emitted_owner_and_preserves_carrier_axes() {
        let source = "package identitykeys; class Key { int value; } class AliasOwner { Key first; identitykeys.Key second; static <Key> Key echo(Key value){return value;} }";
        let (program, facts, symbols, reps) = planned(source);
        let key = program.types.iter().find(|ty| ty.source_names.as_ref()
            .is_some_and(|names| names.canonical == "identitykeys.Key")).unwrap();
        assert_eq!(key.name, "Key", "the real packaged declaration retains a simple wire owner");
        assert_eq!(reps.current_parsed_source_owner("identitykeys.Key"), Some("Key"));
        assert_eq!(reps.current_parsed_source_owner("Key"), Some("Key"));
        assert!(reps.current_parsed_source_owner("foreign.Key").is_none());
        let owner = program.types.iter().find(|ty| ty.name == "AliasOwner").unwrap();
        let binder = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "echo" => Some(method), _ => None,
        }).unwrap();
        assert_ne!(binder.type_params[0], "Key");
        assert!(reps.current_parsed_source_owner(&binder.type_params[0]).is_none());
        for ownership in [slot_shape::OwnershipShape::Owned, slot_shape::OwnershipShape::SharedBorrow, slot_shape::OwnershipShape::MutableBorrow] {
            for sync in [false, true] {
                let nominal = JavaType::Nullable(Box::new(JavaType::Named {
                    name: "identitykeys.Key".into(), args: vec![],
                }));
                let mut slot = slot_shape::RustSlotShape::for_storage(nominal.clone());
                slot.nominal_java_ty = Some(nominal);
                slot.ownership = ownership;
                slot.native_allocation = storage_strategy::StoragePlacement::new(true, true, sync);
                slot.borrow_target = slot_shape::BorrowTarget::Carrier;
                let mut expected = slot.clone();
                expected.java_ty = JavaType::Nullable(Box::new(JavaType::Named {
                    name: "Key".into(), args: vec![],
                }));
                expected.nominal_java_ty = Some(expected.java_ty.clone());
                assert_eq!(reps.current_source_slot_view(&slot, &facts), Some(expected.clone()));
                assert_eq!(slot_render::rust_type_for_slot_with_facts_and_representations(&slot, &facts, &reps),
                    slot_render::rust_type_for_slot_with_facts_and_representations(&expected, &facts, &reps));
            }
        }
        let mut renamed = program.clone();
        renamed.types.iter_mut().find(|ty| ty.name == "Key").unwrap().name = "InventedKey".into();
        assert!(symbols.current_prepared_source_aliases(&renamed).is_none());
        let mut omitted = program.clone();
        omitted.types.retain(|ty| ty.name != "Key");
        assert!(symbols.current_prepared_source_aliases(&omitted).is_none());
        let mut swapped = program.clone();
        let other_origin = swapped.types.iter().find(|ty| ty.name == "AliasOwner").unwrap()
            .source_names.as_ref().unwrap().original_declaration.clone();
        swapped.types.iter_mut().find(|ty| ty.name == "Key").unwrap()
            .source_names.as_mut().unwrap().original_declaration = other_origin;
        assert!(symbols.current_prepared_source_aliases(&swapped).is_none());
        let receipt = symbols.current_prepared_source_aliases(&program).unwrap();
        let mut mapped_facts = facts.clone();
        mapped_facts.external_crate_type_mapping_facts.push(facts::ExternalCrateTypeMappingFact {
            type_name: "identitykeys.Key".into(), rust_type_name: "CustomKeyCarrier".into(),
            reference_identity_method: None, provenance: facts::FactProvenance::UserOverride,
        });
        assert_eq!(mapped_facts.external_crate_rust_type_name_for("identitykeys.Key"), Some("CustomKeyCarrier"));
        let mapped = representation::plan_representations_with_prepared_source_aliases(
            &program, &mapped_facts, Some(&receipt));
        assert!(mapped.current_parsed_source_owner("identitykeys.Key").is_none());
    }

    fn owner_method<'a>(rust: &'a str, owner: &str, name: &str) -> &'a str {
        // Locate the actual source impl first. Both impl and method may carry
        // generics/lifetimes; do not select a same-named runtime helper.
        let mut search = 0;
        while let Some(relative) = rust[search..].find("impl") {
            let start = search + relative;
            let Some(open_relative) = rust[start..].find('{') else { break; };
            let open = start + open_relative;
            let header = &rust[start..open];
            let tokens = header.split(|ch: char| !ch.is_alphanumeric() && ch != '_').collect::<Vec<_>>();
            let mut depth = 1;
            let mut end = open + 1;
            for (offset, ch) in rust[open + 1..].char_indices() {
                if ch == '{' { depth += 1; }
                if ch == '}' { depth -= 1; if depth == 0 { end = open + 1 + offset; break; } }
            }
            if tokens.contains(&owner) && !tokens.contains(&"for") {
                let body = &rust[open + 1..end];
                let needle = format!("fn {name}");
                if let Some(method) = body.match_indices(&needle).find_map(|(index, _)| {
                    matches!(body.as_bytes().get(index + needle.len()), Some(b'(' | b'<'))
                        .then_some(index)
                }) {
                    let method = &body[method..];
                    let open = method.find('{').expect("source method body");
                    let mut depth = 1;
                    for (offset, ch) in method[open + 1..].char_indices() {
                        if ch == '{' { depth += 1; }
                        if ch == '}' { depth -= 1; if depth == 0 { return &method[..open + 2 + offset]; } }
                    }
                }
            }
            search = end + 1;
        }
        panic!("missing actual owner {owner} method {name}");
    }

    #[test]
    fn current_source_aliases_preserve_pipeline_storage_casts_and_identity() {
        let source = r#"class SourceAliasPipeline {
            static class String { int state; String(int n){state=n;} String touch(){state++;return this;} }
            String cell;
            String get(){return cell;}
            static String pass(String x){return x;}
            static int run(){
                SourceAliasPipeline holder=new SourceAliasPipeline();
                String first=new String(7); String equalPayload=new String(7);
                holder.cell=first; Object[] values={first};
                String again=(String)values[0];
                if(holder.get()!=first || pass(first)!=first || again!=first)return 1;
                if(equalPayload==first)return 2;
                if(again.touch()!=first || first.state!=8)return 3;
                return 0;
            }
        }"#;
        let output = translate_source(source);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        assert!(!output.rust.contains("SourceAliasPipelineString"), "no external spelling for an actual source alias: {}", output.rust);
        assert!(output.rust.contains("cell: Option<std::rc::Rc<std::cell::RefCell<SourceAliasPipeline_String>>>"), "{}", output.rust);
        let get = owner_method(&output.rust, "SourceAliasPipeline", "get");
        assert!(get.contains("Option<std::rc::Rc<std::cell::RefCell<SourceAliasPipeline_String>>>"), "{get}");
        assert!(!get.contains("compile_error!"), "same source owner requires no inheritance conversion: {get}");
        let run = owner_method(&output.rust, "SourceAliasPipeline", "run");
        assert!(run.contains("java_erased_object_downcast_ref::<std::rc::Rc<std::cell::RefCell<SourceAliasPipeline_String>>>"), "checked cast recovers the owning allocation header: {run}");
        assert!(run.contains("ptr_eq") || run.contains("java_reference_equals"), "equal source payloads are not Java reference identity: {run}");
        assert!(!run.contains("compile_error!"), "{run}");

        // The unchanged production regression remains the actual requested
        // source, including its unrelated native String/getClass operations.
        let original = include_str!("../tests/fixtures/QualifiedStringBindingProbe.java");
        let output = translate_source(original);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        assert!(!output.rust.contains("QualifiedStringBindingProbeString"), "{}", output.rust);
        assert!(!owner_method(&output.rust, "QualifiedStringBindingProbe", "source_get").contains("compile_error!"));
        let run = owner_method(&output.rust, "QualifiedStringBindingProbe", "run");
        assert!(run.contains("java_erased_object_downcast_ref::<std::rc::Rc<std::cell::RefCell<QualifiedStringBindingProbe_String>>>"), "{run}");
    }

    #[test]
    fn current_source_alias_receipt_preserves_shapes_and_rejects_raw_stale_shadowed_and_foreign_inputs() {
        let source = "class AliasOwner { static class Inner<T>{T value;} Inner<Integer> field; static <AliasOwner$Inner> AliasOwner$Inner binder(AliasOwner$Inner input){return input;} }";
        let (program, facts, symbols, reps) = planned(source);
        let canonical = "AliasOwner.Inner";
        let binary = "AliasOwner$Inner";
        assert_eq!(reps.current_parsed_source_owner(binary), Some(canonical));
        assert_eq!(reps.current_parsed_source_owner(canonical), Some(canonical));
        for foreign in ["Inner", "foreign.AliasOwner$Inner", "__JavaAnonymous_Inner"] {
            assert!(reps.current_parsed_source_owner(foreign).is_none(), "{foreign}");
        }
        let raw = representation::plan_representations(&program, &facts);
        assert!(raw.type_representation(binary).is_some(), "legacy compatibility lookup is a separate route");
        assert!(raw.current_parsed_source_owner(binary).is_none(), "raw plans cannot mint the prepared alias receipt");
        let receipt = symbols.current_prepared_source_aliases(&program).unwrap();
        let cloned = program.clone();
        assert!(receipt.aliases_for(&cloned).is_none(), "a lease cannot be replayed against a cloned/foreign program");
        let raw_symbols = resolve::source_symbols_from_program(&program);
        assert!(raw_symbols.current_prepared_source_aliases(&program).is_none());
        let mut stale = program.clone();
        if let Member::Type(inner) = stale.types[0].members.iter_mut().find(|member| matches!(member, Member::Type(_))).unwrap() {
            inner.source_names.as_mut().unwrap().binary = "foreign.Replaced".into();
        }
        assert!(symbols.current_prepared_source_aliases(&stale).is_none());
        let mut changed_scope = program.clone();
        changed_scope.package = Some("foreign".into());
        assert!(symbols.current_prepared_source_aliases(&changed_scope).is_none());
        let mut incomplete = program.clone();
        incomplete.types[0].members.retain(|member| !matches!(member, Member::Type(_)));
        assert!(symbols.current_prepared_source_aliases(&incomplete).is_none(), "omitting a peer declaration cannot recapture namespace authority");
        let binder = program.types[0].members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "binder" => Some(method), _ => None,
        }).unwrap();
        assert!(binder.type_params[0].starts_with("__JavaTypeParam_"), "actual resolver alpha-renames a binary-alias collision: {binder:?}");
        assert_eq!(binder.return_type, JavaType::Named { name: binder.type_params[0].clone(), args: vec![] });
        assert!(reps.current_parsed_source_owner(&binder.type_params[0]).is_none());
        let actual = translate_source(source);
        assert!(!actual.diagnostics.has_errors(), "{:?}", actual.diagnostics);
        let body = owner_method(&actual.rust, "AliasOwner", "binder");
        assert!(body.contains("__JavaTypeParam_"), "actual generic ABI keeps its binder, not the source payload: {body}");
        assert!(!body.contains("AliasOwner_Inner"), "{body}");

        let (mut unshadowed, _, unshadowed_symbols, _) = planned("class PlainAliasOwner{static class Inner{}}");
        let foreign_method_source = parser::parse_java_source("class MethodOnly{static <PlainAliasOwner$Inner> PlainAliasOwner$Inner inserted(PlainAliasOwner$Inner input){return input;}}").program;
        let inserted = foreign_method_source.types[0].members.iter().find(|member| matches!(member,Member::Method(_))).unwrap().clone();
        unshadowed.types[0].members.push(inserted);
        assert!(unshadowed_symbols.current_prepared_source_aliases(&unshadowed).is_none(),
            "an old catalogue cannot certify a newly inserted raw binary-name binder");

        let mut overridden = reps.clone();
        overridden.insert_test_type_representation(representation::TypeRepresentation::new(
            canonical, representation::ObjectRepresentation::ConcreteStruct,
            representation::RepresentationProvenance::UserOverride, vec![],
        ));
        assert!(overridden.current_parsed_source_owner(binary).is_none());
        let mut custom_facts = facts.clone();
        custom_facts.external_crate_type_mapping_facts.push(facts::ExternalCrateTypeMappingFact {
            type_name: binary.into(), rust_type_name: "CustomBinaryCarrier".into(),
            reference_identity_method: None, provenance: facts::FactProvenance::UserOverride,
        });
        assert_eq!(custom_facts.external_crate_rust_type_name_for(binary), Some("CustomBinaryCarrier"), "the control actually selects the binary-only mapping");
        let custom = representation::plan_representations_with_prepared_source_aliases(
            &program, &custom_facts, Some(&receipt),
        );
        assert!(custom.current_parsed_source_owner(binary).is_none(), "an alias-only physical mapping must not be dropped");
        let legacy_custom = representation::plan_representations(&program, &custom_facts);
        assert!(reps.current_parsed_source_owner_with_facts(binary, &custom_facts).is_none(), "even an earlier default plan must honor current selected facts");
        let custom_slot = slot_shape::RustSlotShape::for_storage(JavaType::Named{name:binary.into(),args:vec![]});
        assert_eq!(slot_render::rust_type_for_slot_with_facts_and_representations(&custom_slot,&custom_facts,&custom),
            slot_render::rust_type_for_slot_with_facts_and_representations(&custom_slot,&custom_facts,&legacy_custom));
        assert_eq!(slot_render::rust_type_for_slot_with_facts_and_representations(&custom_slot,&custom_facts,&reps),
            slot_render::rust_type_for_slot_with_facts_and_representations(&custom_slot,&custom_facts,&legacy_custom),
            "stale default facts at plan creation cannot erase a newly selected carrier");
        for ownership in [slot_shape::OwnershipShape::Owned, slot_shape::OwnershipShape::SharedBorrow, slot_shape::OwnershipShape::MutableBorrow] {
            for sync in [false, true] {
                let ty = JavaType::Nullable(Box::new(JavaType::Named {name: binary.into(), args: vec![JavaType::Named{name:"Integer".into(),args:vec![]}]}));
                let mut shape = slot_shape::RustSlotShape::for_storage(ty.clone());
                shape.nominal_java_ty = Some(ty);
                shape.ownership = ownership;
                shape.native_allocation = storage_strategy::StoragePlacement::new(true, true, sync);
                shape.borrow_target = slot_shape::BorrowTarget::Carrier;
                shape.require_native_allocation_at(&[0], storage_strategy::StoragePlacement::new(true, false, sync));
                let view = reps.current_source_slot_view(&shape, &facts).unwrap();
                let mut expected = shape.clone();
                expected.java_ty = JavaType::Nullable(Box::new(JavaType::Named{name:canonical.into(),args:vec![JavaType::Named{name:"Integer".into(),args:vec![]}]}));
                expected.nominal_java_ty = Some(expected.java_ty.clone());
                assert_eq!(view, expected, "only semantic source aliases change");
                assert_eq!(slot_render::rust_type_for_slot_with_facts_and_representations(&shape,&facts,&reps), slot_render::rust_type_for_slot_with_facts_and_representations(&view,&facts,&reps));
            }
        }
        let mut emitted = source_emission::SourceEmissionPlan::default();
        emitted.add_program(&program);
        assert_eq!(emitted.rust_owner(binary), Some("AliasOwner_Inner"));
        assert!(source_emission::SourceEmissionPlan::default().rust_owner(binary).is_none(), "context presence does not emit a definition");
        let foreign = parser::parse_java_source("package foreign;class AliasOwner{static class Inner{}}").program;
        assert!(!emitted.contains_declaration(&foreign.types[0]));
        let Member::Type(foreign_inner) = foreign.types[0].members.iter().find(|member|matches!(member,Member::Type(_))).unwrap() else {unreachable!()};
        let foreign_binary = &foreign_inner.source_names.as_ref().unwrap().binary;
        assert!(emitted.rust_owner(foreign_binary).is_none());
        assert!(reps.current_parsed_source_owner(foreign_binary).is_none());
        let mut collision = source_emission::SourceEmissionPlan::default();
        collision.add_program(&parser::parse_java_source("package first;class Same{static class Inner{}}").program);
        collision.add_program(&parser::parse_java_source("package second;class Same{static class Inner{}}").program);
        assert!(collision.rust_owner("Same_Inner").is_none(), "an emitted compatibility alias must remain unambiguous");
        assert_eq!(collision.rust_owner("first.Same$Inner"),Some("Same_Inner"));
        assert_eq!(collision.rust_owner("second.Same$Inner"),Some("Same_Inner"));
        let unknown = JavaType::Unknown(binary.into());
        assert!(reps.current_source_java_type(&unknown, &facts).is_none(), "unknown operation descriptors are not source receipts");
    }
}

#[cfg(test)]
mod original_type_public_entry_contracts {
    use super::*;
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use std::path::PathBuf;

    struct Inputs(PathBuf);
    impl Drop for Inputs { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn assert_identity_completed(translation: &Translation, owner: &str) {
        assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
        assert!(!translation.rust.contains("unsupported Java String reference identity comparison requires string identity representation"));
        assert!(translation.rust.contains("JavaString"), "identity retry selects the owning String backend");
        // Select the actual source owner's impl before examining its method;
        // runtime helpers also have common method names and generic impls.
        let mut found = false;
        for (start, _) in translation.rust.match_indices("impl") {
            let Some(open) = translation.rust[start..].find('{').map(|at| start + at) else { continue; };
            let header = &translation.rust[start..open];
            if !header.split(|ch: char| !ch.is_alphanumeric() && ch != '_').any(|name| name == owner) { continue; }
            let mut depth = 1usize;
            for (offset, ch) in translation.rust[open + 1..].char_indices() {
                if ch == '{' { depth += 1; }
                if ch == '}' {
                    depth -= 1;
                    if depth == 0 {
                        found |= translation.rust[open + 1..open + 1 + offset].contains("fn same");
                        break;
                    }
                }
            }
        }
        assert!(found, "source owner {owner} has its actual identity method");
    }

    #[test]
    fn owned_type_public_entries_preserve_census_roles_paths_and_identity_retry() {
        let root = std::env::temp_dir().join(format!("owned-type-public-entries-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("p")).unwrap();
        let files = Inputs(root);
        let source = "import p.*; class PublicTypeClient { String field; String echo(String camelCase){return camelCase;} boolean same(String left,String right){return left==right;} }";
        let peer = "package p; public class Other {}";
        let primary_path = files.0.join("PublicTypeClient.java");
        let peer_path = files.0.join("p/Other.java");
        std::fs::write(&primary_path, source).unwrap();
        std::fs::write(&peer_path, peer).unwrap();
        let primary = parser::parse_java_source(source);
        let summary = parser::parse_java_source(peer);
        let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
            source_files: vec![primary_path.clone(), peer_path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: files.0.join("context-analysis"),
        }).unwrap());
        let context = environment.type_selection_context(&[
            (primary_path.clone(), OriginalTypeUnitRole::Primary, &primary),
            (peer_path.clone(), OriginalTypeUnitRole::Summary, &summary),
        ]).unwrap();
        let identities = [(Some(primary_path.as_path()), OriginalTypeUnitRole::Primary),
            (Some(peer_path.as_path()), OriginalTypeUnitRole::Summary)];
        let binding = OriginalTypeSelectionBinding { context: &context, units: &identities };
        let facts = FactSet::default();
        assert!(!facts.java_string_identity_representation);
        let summaries = vec![peer.to_owned()];
        let pending = translate_source_with_context_sources_and_summary_sources(source, &[], &summaries, false, &facts);
        assert!(pending.diagnostics.has_code("original_string_type_binding_pending"), "closed source census alone is not wildcard package authority");
        // Reference identity requires the existing first-pass marker/retry path
        // with initially disabled String identity. The same TYPE bundle must
        // survive that retry; dropping it restores the Pending result above.
        let completed = translate_source_with_context_sources_and_summary_sources_and_original_type_context(
            source, &[], &summaries, false, &facts, binding);
        assert_identity_completed(&completed, "PublicTypeClient");
        assert!(!facts.java_string_identity_representation, "translation does not mutate caller facts");

        // Batch lowering has no single-unit identity retry; use the same
        // already selected owning backend explicitly for this separate route.
        let mut batch_facts = facts.clone();
        batch_facts.java_string_identity_representation = true;
        let batch_sources = vec![BatchSource::new(primary_path.to_str().unwrap(), source)];
        let report = translate_batch_sources_with_context_sources_summary_sources_and_options_and_original_type_context(
            &batch_sources, &[], &summaries, false, &batch_facts, &BatchTranslationOptions::default(), binding);
        assert_eq!(report.translations().len(), 1);
        assert_identity_completed(&Translation { rust: report.translations()[0].rust().to_owned(),
            diagnostics: report.translations()[0].diagnostics().clone() }, "PublicTypeClient");

        // The analyzed primary remains A. B exists with identical bytes but is
        // deliberately outside the owned universe, so pathless association
        // must not override the known BatchSource B identity.
        let other_path = files.0.join("UnanalyzedSameBytes.java");
        std::fs::write(&other_path, source).unwrap();
        let other_batch = vec![BatchSource::new(other_path.to_str().unwrap(), source)];
        let no_primary_path = [(None, OriginalTypeUnitRole::Primary), identities[1]];
        for units in [&identities[..], &no_primary_path[..]] {
            let rejected = translate_batch_sources_with_context_sources_summary_sources_and_options_and_original_type_context(
                &other_batch, &[], &summaries, false, &batch_facts, &BatchTranslationOptions::default(),
                OriginalTypeSelectionBinding { context: &context, units });
            assert!(rejected.translations()[0].diagnostics().has_code("original_java_authority_mismatch"));
        }
        let mislabeled = environment.type_selection_context(&[
            (primary_path.clone(), OriginalTypeUnitRole::Summary, &primary),
            (peer_path.clone(), OriginalTypeUnitRole::Summary, &summary),
        ]).unwrap();
        let false_roles = [(Some(primary_path.as_path()), OriginalTypeUnitRole::Summary), identities[1]];
        let rejected = translate_source_with_context_sources_and_summary_sources_and_original_type_context(
            source, &[], &summaries, false, &facts, OriginalTypeSelectionBinding { context: &mislabeled, units: &false_roles });
        assert!(rejected.diagnostics.has_code("original_java_authority_mismatch"), "caller roles cannot relabel the actual primary lane");
        let rejected = translate_source_with_context_sources_and_summary_sources_and_original_type_context(
            source, &[], &summaries, false, &facts, OriginalTypeSelectionBinding { context: &context, units: &identities[..1] });
        assert!(rejected.diagnostics.has_code("original_java_authority_mismatch"));

        let single_source = "package own; import own.*; class PublicSingle { String field; String echo(String name){return name;} boolean same(String left,String right){return left==right;} }";
        let single_path = files.0.join("PublicSingle.java");
        std::fs::write(&single_path, single_source).unwrap();
        let single_pending = translate_source_with_facts(single_source, &facts);
        assert!(single_pending.diagnostics.has_code("original_string_type_binding_pending"), "a single parsed file does not prove own.String absent");
        let single = parser::parse_java_source(single_source);
        let single_environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![single_path.clone()],
            encoding: OriginalEncoding::Utf8, workspace: files.0.join("single-analysis"),
        }).unwrap());
        let single_context = single_environment.type_selection_context(&[(single_path.clone(), OriginalTypeUnitRole::Primary, &single)]).unwrap();
        let single_identities = [(Some(single_path.as_path()), OriginalTypeUnitRole::Primary)];
        let completed = translate_source_with_facts_and_original_type_context(single_source, &facts,
            OriginalTypeSelectionBinding { context: &single_context, units: &single_identities });
        assert_identity_completed(&completed, "PublicSingle");
        let summary_context = single_environment.type_selection_context(&[(single_path.clone(), OriginalTypeUnitRole::Summary, &single)]).unwrap();
        let false_single_roles = [(Some(single_path.as_path()), OriginalTypeUnitRole::Summary)];
        let rejected = translate_source_with_facts_and_original_type_context(single_source, &facts,
            OriginalTypeSelectionBinding { context: &summary_context, units: &false_single_roles });
        assert!(rejected.diagnostics.has_code("original_java_authority_mismatch"));

        std::fs::write(&peer_path, "package p; public class Changed {}").unwrap();
        let stale = translate_source_with_context_sources_and_summary_sources_and_original_type_context(
            source, &[], &summaries, false, &facts, binding);
        assert!(stale.diagnostics.has_errors(), "one changed peer invalidates the complete owned census");
    }
}

#[cfg(test)]
mod original_replay_summary_entry_contracts {
    use super::*;
    #[test]
    fn public_context_emission_with_summary_keeps_source_roles_and_callable_namespace() {
        let source="package replayentry; class Main { static int work(){return Peer.value();} }";
        let context="package replayentry; class Peer { static int value(){return 7;} }";
        let summary="package replayentry; class Summary { static int neverEmitSummaryBody(){return 918273;} }";
        let primary=parser::parse_java_source(source);
        let contexts=vec![parser::parse_java_source(context)];
        let summary_unit=parser::parse_java_source(summary);
        let scope=single_source_emission_plan(&primary.program,&contexts,true);
        assert!(scope.rust_owner("replayentry.Main").is_some());
        assert!(scope.rust_owner("replayentry.Peer").is_some());
        assert!(scope.rust_owner("replayentry.Summary").is_none(),"summary source bodies have no emission permission even if a facade can be required");
        let declarations=declaration_only_program(summary_unit.program);
        assert!(declarations.types.iter().flat_map(|ty|&ty.members).all(|member|!matches!(member,Member::Method(method)if method.body.is_some())));
        let result=translate_source_with_context_sources_and_summary_sources(
            source,&[context.to_owned()],&[summary.to_owned()],true,&FactSet::default(),
        );
        assert!(!result.diagnostics.has_errors(),"actual public prepared pipeline with emitted context and explicit summary: {:?}",result.diagnostics);
        let implementation=result.rust.find("impl Main").expect("actual source owner implementation");
        let tail=&result.rust[implementation..];
        let method=tail.find("fn work(").expect("actual source work method");
        let body=&tail[method..];
        let end=body.find('}').expect("source method body end");
        assert!(body[..end].contains("Peer::value("),"current source call remains in its real owner frame: {}",&body[..end]);
    }
}

#[cfg(test)]
mod invocation_phase_regressions;

#[cfg(test)]
mod instance_initialization_contracts;

#[cfg(test)]
mod scoped_binder_preparation_contract_tests;

#[cfg(test)]
mod batch_binder_pending_diagnostic_contracts {
    use super::*;
    #[test]
    fn declaration_only_summary_pending_reaches_each_serial_and_parallel_batch_output() {
        let parsed=parser::parse_java_source("class Token{} class Outer<Token>{}");
        assert!(!parsed.diagnostics.has_errors());
        let mut stale_summary=parsed.program.clone();
        stale_summary.types[1].extends=Some("unproved.Foreign".into());
        let build=build_batch_translation_context(parsed.program,stale_summary,false,
            &FactSet::default(),&source_emission::SourceEmissionPlan::default(),None,Instant::now(),None);
        assert!(build.diagnostics.has_code("original_binder_body_scope_pending"),
            "summary normalization must retain declaration-only refusal: {:?}",build.diagnostics);
        // Exercise the two actual per-file diagnostic consumers. No receipt or
        // diagnostic is synthesized for the regression.
        for jobs in [1,2] {
            let inputs=vec![(0,"One.java".into(),parser::parse_java_source("class One{}")),
                            (1,"Two.java".into(),parser::parse_java_source("class Two{}"))];
            let (outputs,_)=emit_batch_translations(inputs,&build.context,&build.diagnostics,jobs,None,None);
            assert_eq!(outputs.len(),2);
            for output in outputs {
                assert!(output.diagnostics.has_code("original_binder_body_scope_pending"),
                    "global pending reason must reach each actual output for jobs={jobs}: {:?}",output.diagnostics);
            }
        }
    }
}

#[cfg(test)]
mod batch_scope_diagnostic_isolation_contracts {
    use super::*;
    #[test]
    fn unrelated_owner_does_not_receive_global_body_resolution_error() {
        let sources=[
            BatchSource::new("Broken.java","class Broken{static void only(int x){} void f(){only(true);}}"),
            BatchSource::new("Healthy.java","class Healthy{int value(){return 7;}}"),
        ];
        for jobs in [1,2] {
            let report=translate_batch_sources_with_context_sources_summary_sources_and_options(
                &sources,&[],&[],false,&FactSet::default(),&BatchTranslationOptions::new(jobs,None));
            assert_eq!(report.translations.len(),2);
            let broken=report.translations.iter().find(|t|t.path()=="Broken.java").unwrap();
            let healthy=report.translations.iter().find(|t|t.path()=="Healthy.java").unwrap();
            assert!(broken.diagnostics().has_code("resolve_call_ambiguous"));
            assert!(!healthy.diagnostics().has_code("resolve_call_ambiguous"),
                "ordinary owner-local error was broadcast for jobs={jobs}: {:?}",healthy.diagnostics());
            assert!(!healthy.rust().is_empty());
        }
    }
    #[test]
    fn shared_original_scope_failures_keep_severity_message_and_span_only() {
        let codes=["original_binder_body_scope_pending","original_string_type_binding_pending",
            "original_string_type_preparation_mismatch","original_initializer_type_scope_pending",
            "original_initializer_type_derivation_pending"];
        let mut all=DiagnosticBag::new();
        let span=diagnostics::Span::default();
        for code in codes {all.push(diagnostics::Severity::Error,code,"exact failure",Some(span));}
        all.error("resolve_call_ambiguous","local body failure");
        let shared=shared_batch_scope_diagnostics(&all);
        assert_eq!(shared.len(),codes.len());
        for (diagnostic,code)in shared.iter().zip(codes) {
            assert_eq!(diagnostic.code(),code);assert_eq!(diagnostic.message(),"exact failure");
            assert_eq!(diagnostic.severity(),diagnostics::Severity::Error);assert_eq!(diagnostic.span(),Some(span));
        }
        assert!(!shared.has_code("resolve_call_ambiguous"));
    }
}

#[cfg(test)]
#[path = "java_boxed_character_tests.rs"]
mod boxed_character_runtime_contracts;

#[cfg(test)]
#[path = "java_file_input_stream_runtime_tests.rs"]
mod file_input_stream_runtime_contracts;

#[cfg(test)]
#[path = "native_stream_binder_identity_tests.rs"]
mod native_stream_binder_identity_contracts;

#[cfg(test)]
#[path = "java_class_is_instance_tests.rs"]
mod class_is_instance_contracts;

#[cfg(test)]
#[path = "java_unix_path.rs"]
mod java_unix_path;
#[cfg(test)]
#[path = "java_unix_path_tests.rs"]
mod java_unix_path_contracts;

#[cfg(test)]
#[path = "java_invalid_path_exception_tests.rs"]
mod java_invalid_path_exception_contracts;

#[cfg(test)]
#[path = "java_print_writer_core.rs"]
mod java_print_writer_core;
#[cfg(test)]
#[path = "java_print_writer_core_tests.rs"]
mod java_print_writer_core_contracts;

#[cfg(test)]
mod java_hybrid_calendar;
#[cfg(test)]
mod java_hybrid_calendar_tests;

#[cfg(test)]
mod java_text_parse_exception_tests;

#[cfg(test)]
mod java_class_initialization_state_tests;

pub(crate) mod native_url_original_provider;

#[cfg(test)]
mod diagnostic_output_contracts {
    use super::*;
    fn inputs()->Vec<BatchSource>{vec![
        BatchSource::new("B.java","class B { static int value() { return 5; } }"),
        BatchSource::new("A.java","class A { static int run() { return B.value(); } }"),
    ]}
    #[test]
    fn diagnostic_inventory_equals_full_while_legacy_emission_stays_restricted() {
        let sources=inputs();
        let parsed=sources.iter().map(|source|(source.path().to_owned(),parser::parse_java_source(source.source()))).collect::<Vec<_>>();
        let full=BatchTranslationOptions::default();
        let diagnostic=BatchTranslationOptions::default().with_diagnostic_output_paths(["A.java".into()]);
        let legacy=BatchTranslationOptions::default().with_emission_paths(["A.java".into()]);
        let owners=|options:&BatchTranslationOptions|batch_source_emission_plan(&parsed,&[],false,options).java_owners().map(str::to_owned).collect::<BTreeSet<_>>();
        assert_eq!(owners(&full),BTreeSet::from(["A".into(),"B".into()]));
        assert_eq!(owners(&diagnostic),owners(&full));assert_eq!(owners(&legacy),BTreeSet::from(["A".into()]));
        let scope=diagnostic.output_scope(&sources);assert!(scope.diagnostic_only());assert_eq!(scope.declared_primary_paths().len(),2);assert_eq!(scope.requested_output_paths(),&["A.java".to_owned()]);
    }
    #[test]
    fn diagnostic_selected_body_matches_fresh_full_context_serial_and_parallel() {
        for jobs in [1,2] {
            let sources=inputs();
            let run=|options:&BatchTranslationOptions|translate_batch_sources_with_context_sources_summary_sources_and_options(&sources,&[],&[],false,&FactSet::default(),options);
            let full=run(&BatchTranslationOptions::new(jobs,None));
            let filtered=run(&BatchTranslationOptions::new(jobs,None).with_diagnostic_output_paths(["A.java".into()]));
            assert_eq!(full.translations().len(),2);assert_eq!(filtered.translations().len(),1);
            let a=full.translations().iter().find(|translation|translation.path()=="A.java").unwrap();
            let selected=&filtered.translations()[0];assert!(!a.diagnostics().has_errors(),"{:?}",a.diagnostics());assert!(!a.rust().is_empty());
            assert_eq!(a.rust(),selected.rust(),"fresh contexts must not depend on earlier B lowering, jobs={jobs}");
            assert_eq!(format!("{:?}",a.diagnostics()),format!("{:?}",selected.diagnostics()));
            assert!(filtered.events().iter().any(|event|event.phase()=="emit_start"&&event.index()==2&&event.path()=="A.java"));
            assert!(!filtered.events().iter().any(|event|event.phase()=="emit_start"&&event.path()=="B.java"));
            assert!(filtered.output_scope().diagnostic_only());assert_eq!(filtered.analysis_profile().primary_files(),2);
        }
    }
    #[test]
    fn diagnostic_invalid_selection_and_all_inputs_never_erase_scope() {
        let sources=inputs();
        for options in [
            BatchTranslationOptions::default().with_diagnostic_output_paths(Vec::<String>::new()),
            BatchTranslationOptions::default().with_diagnostic_output_paths(["foreign.java".into()]),
            BatchTranslationOptions::default().with_emission_paths(["A.java".into()]).with_diagnostic_output_paths(["A.java".into()]),
        ] {
            let report=translate_batch_sources_with_context_sources_summary_sources_and_options(&sources,&[],&[],false,&FactSet::default(),&options);
            assert!(report.output_scope().diagnostic_only());assert!(report.output_selection_error().is_some());assert!(!report.translations().is_empty());
            assert!(report.translations().iter().all(|translation|translation.diagnostics().iter().any(|diagnostic|diagnostic.code()=="invalid_diagnostic_output_selection")));
            assert!(report.events().is_empty());
        }
        let empty=translate_batch_sources_with_context_sources_summary_sources_and_options(&[],&[],&[],false,&FactSet::default(),&BatchTranslationOptions::default().with_diagnostic_output_paths(Vec::<String>::new()));
        assert!(empty.output_scope().diagnostic_only());assert!(empty.output_selection_error().is_some(),"empty source set cannot hide a selection failure");
        let options=BatchTranslationOptions::default().with_diagnostic_output_paths(sources.iter().map(|source|source.path().to_owned()));
        let scope=options.output_scope(&sources);assert!(scope.diagnostic_only());assert_eq!(scope.requested_output_paths().len(),2);
        // Real owned original metadata for a different source census must
        // fail validation before preparation, while preserving report scope.
        use crate::original_java_authority::{OriginalEncoding,OwnedOriginalAnalysisRequest,VerifiedOriginalEnvironment};
        let dir=std::env::temp_dir().join(format!("diagnostic-original-mismatch-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        let original="class AuthenticatedOriginal {}";
        let path=dir.join("AuthenticatedOriginal.java");std::fs::write(&path,original).unwrap();
        let parsed=parser::parse_java_source(original);assert!(!parsed.diagnostics.has_errors());
        let owned=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:dir.join("analysis"),
        }).unwrap());
        let context=owned.object_equals_context(&[(path,&parsed)]).unwrap();
        let mut facts=FactSet::default();facts.original_object_equals_context=Some(context);
        let report=translate_batch_sources_with_context_sources_summary_sources_and_options(&sources,&[],&[],false,&facts,&options);
        assert!(report.output_scope().diagnostic_only());
        assert!(report.output_selection_error().is_none(),"this is an authority failure, not a selector failure");
        assert!(report.translations().iter().all(|translation|translation.diagnostics().iter().any(|diagnostic|diagnostic.code()=="original_java_authority_mismatch" && diagnostic.message().contains("source census/content mismatch"))));
        assert!(report.events().is_empty(),"authority rejected before global preparation");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
#[path = "native_string_list_kernel_contracts.rs"]
mod native_string_list_kernel_contracts;
