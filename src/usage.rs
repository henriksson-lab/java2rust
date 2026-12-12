use std::collections::{HashMap, HashSet};

use crate::binding_id::BindingId;
use crate::facts::{
    ExceptionKind, ExternalFactLookupIndex, FactSet, NullabilityState, TrivialAccessorKind,
};
use crate::java_ir::{
    BinaryOp, Block, ConstructorInvocationKind, Expr, JavaType, LambdaBody, LambdaParam, Literal,
    Member, Modifier, Param, Program, ResolvedCall, ResolvedConstructor, Stmt, SwitchLabel,
    TypeDecl, UnaryOp,
};
use crate::java_signature::{JavaCallableKey, JavaOwnerKey, source_method_rust_name};
use crate::nullability_plan::{TernaryNullRefinementPlan, plan_ternary_null_refinement};
use crate::stdlib::is_content_read_method;
use crate::types::TypeEnv;

#[cfg(test)]
#[path = "usage_native_bulk_contracts.rs"]
mod native_bulk_child_transfer_contracts;

#[cfg(test)]
#[path = "usage_collection_stream_birth_tests.rs"]
mod collection_stream_birth_contracts;

#[cfg(test)]
#[path = "usage_native_throwable_text_tests.rs"]
mod native_throwable_text_contracts;

#[path = "usage_reference_return_nullability.rs"]
mod reference_return_nullability;
#[path = "usage_class_initialization.rs"]
mod class_initialization_effects;
pub(crate) use class_initialization_effects::ensure_key as source_initialization_ensure_key;
pub(crate) use class_initialization_effects::{InitializationStep, NativeInitializationDependency};
pub(crate) use reference_return_nullability::{
    ReferenceReturnNullabilitySource, is_reference_type as returned_value_is_reference_type,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsageFacts {
    source_sam_views: Vec<crate::source_native_sam_view::Selected>,
    methods: HashMap<UsageMethodKey, MethodUsageFacts>,
    methods_by_rust_name: HashMap<UsageMethodKey, MethodUsageFacts>,
    methods_by_java_key: HashMap<JavaCallableKey, MethodUsageFacts>,
    constructors: HashMap<UsageConstructorKey, MethodUsageFacts>,
    field_initializers: HashMap<crate::signature::FieldKey, MethodUsageFacts>,
}

/// Immutable semantic facts and their shared external-member index for one
/// usage-analysis pass. Large external packs make rebuilding the index at each
/// expression an accidental quadratic operation.
struct UsageAnalysisContext<'a> {
    program: Option<&'a Program>,
    source_sam_views: Vec<crate::source_native_sam_view::Selected>,
    facts: &'a FactSet,
    external_lookup: ExternalFactLookupIndex<'a>,
    source_symbols: Option<crate::resolve::SourceSymbols>,
    raw_storage: crate::erased_reference_storage::RawStorageIndex,
    source_return_tables: HashMap<String, HashMap<(String, usize), NullabilityState>>,
    nullable_native_results: HashSet<(String, usize)>,
}

impl<'a> UsageAnalysisContext<'a> {
    fn new(facts: &'a FactSet) -> Self {
        Self {
            program: None,
            source_sam_views: Vec::new(),
            facts,
            external_lookup: facts.external_lookup_index(),
            source_symbols: None,
            raw_storage: Default::default(),
            source_return_tables: HashMap::new(),
            nullable_native_results: facts.facade_abi_facts.iter()
                .filter(|abi| matches!(abi.return_slot, crate::facts::FacadeSlot::Optional(_)))
                .map(|abi| (abi.key.member_name().to_string(), abi.args.len()))
                .collect(),
        }
    }

    fn source_return_table(
        &self,
        owner: &str,
    ) -> Option<&HashMap<(String, usize), NullabilityState>> {
        let owner = self
            .source_symbols
            .as_ref()
            .map_or(owner, |symbols| symbols.source_type_name(owner));
        self.source_return_tables.get(owner)
    }

    fn collect_source_return_tables(&mut self, ty: &TypeDecl) {
        let table = source_return_nullability_by_call_name(ty, self);
        let owner = self
            .source_symbols
            .as_ref()
            .map_or(ty.name.as_str(), |symbols| {
                symbols.source_type_name(&ty.name)
            })
            .to_string();
        self.source_return_tables.insert(owner, table);
        for member in &ty.members {
            if let Member::Type(nested) = member {
                self.collect_source_return_tables(nested);
            }
        }
    }
}

impl std::ops::Deref for UsageAnalysisContext<'_> {
    type Target = FactSet;

    fn deref(&self) -> &Self::Target {
        self.facts
    }
}

/// Source identity is private to this graph's immutable compiler frame.
/// Addresses are opaque keys only, never dereferenced or used as equivalence.
#[derive(Debug, Clone, PartialEq)]
struct SourceLambdaFrame {
    types_allocation: (usize, usize),
    // One snapshot per graph: validation is once per lease, not per lambda.
    snapshot: std::sync::Arc<Program>,
    original_sites: HashSet<(u8, usize)>,
    original_anonymous_methods: HashSet<usize>,
    anonymous_callables: HashMap<usize, Option<(CallableKey, CallableKey)>>,
    callables: HashMap<(u8, usize), Option<(CallableKey, CallableKey)>>,
}

/// Holding the current Program borrow prevents capture-environment mutation
/// between frame validation and exact original-site lookups.
pub(crate) struct SourceLambdaSitesLease<'a> {
    frame: &'a SourceLambdaFrame,
    nodes: &'a HashSet<CallableKey>,
    _program: &'a Program,
}

impl SourceLambdaSitesLease<'_> {
    pub(crate) fn source_anonymous_method_callable(
        &self, site: &crate::java_ir::MethodDecl, expected_creator: &CallableKey,
    ) -> Option<&CallableKey> {
        let source = site as *const crate::java_ir::MethodDecl as usize;
        let (creator, callable) = self.frame.anonymous_callables.get(&source)?.as_ref()?;
        (creator == expected_creator && self.nodes.contains(callable)).then_some(callable)
    }
    pub(crate) fn source_lambda_callable(
        &self, site: &LambdaBody, expected_creator: &CallableKey,
    ) -> Option<&CallableKey> {
        let source = SourceLambdaBodyKey::for_lambda(site).domain_key();
        let (creator, callable) = self.frame.callables.get(&source)?.as_ref()?;
        (creator == expected_creator && self.nodes.contains(callable)).then_some(callable)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallGraph {
    nodes: HashSet<CallableKey>,
    edges: Vec<CallGraphEdge>,
    anonymous_methods: HashMap<CallableKey, crate::java_ir::MethodDecl>,
    callback_bodies: HashMap<CallableKey, (Vec<Param>, Block)>,
    callback_adapter_throws: HashSet<CallableKey>,
    native_stream_births: HashSet<CallableKey>,
    native_spliterator_calls: HashSet<CallableKey>,
    native_throwable_text_calls: HashSet<CallableKey>,
    eager_source_callback_bodies: HashSet<CallableKey>,
    source_lambda_frame: Option<SourceLambdaFrame>,
    constructor_namespace: Option<std::sync::Arc<crate::constructor_targets::NamespaceIndex>>,
    initialization: class_initialization_effects::InitializationEffects,
}

impl CallGraph {
    pub(crate) fn class_initialization_required(&self, owner: &str) -> bool { self.initialization.required(owner) }
    pub(crate) fn class_initialization_ensure_for(&self, owner: &str) -> Option<&CallableKey> { self.initialization.owner_key(owner) }
    pub(crate) fn class_initialization_ensures(&self) -> impl Iterator<Item=&CallableKey> { self.initialization.ensures.iter() }
    pub(crate) fn class_initialization_unresolved(&self) -> &HashMap<String,String> { &self.initialization.unresolved }
    pub(crate) fn class_initialization_dependencies(&self, owner: &str) -> Vec<&str> {
        self.class_initialization_steps(owner).iter().filter_map(|step| match step {
            InitializationStep::Source(parent) => Some(parent.as_str()),
            InitializationStep::Native(_) => None,
        }).collect()
    }
    pub(crate) fn class_initialization_steps(&self, owner: &str) -> &[InitializationStep] {
        self.initialization.dependencies_for(owner)
    }
    pub(crate) fn uses_checksum_bootstrap(&self) -> bool {
        self.initialization.uses_checksum_bootstrap()
    }
    pub(crate) fn constructor_namespace(&self)->Option<std::sync::Arc<crate::constructor_targets::NamespaceIndex>>{self.constructor_namespace.clone()}

    /// Positive execution metadata from the existing consumed-stream callback
    /// registration. Raw lambda creation never grants this marker.
    pub(crate) fn is_eager_source_callback_body(&self, key: &CallableKey) -> bool {
        self.nodes.contains(key) && self.eager_source_callback_bodies.contains(key)
    }
    /// Validate exact source frame and freshness once. Structural equality is
    /// only a stale-frame check AFTER allocation identity, never site identity.
    pub(crate) fn validate_source_lambda_sites<'a>(
        &'a self, program: &'a Program,
    ) -> Option<SourceLambdaSitesLease<'a>> {
        let frame = self.source_lambda_frame.as_ref()?;
        if program.types.is_empty() { return None; }
        if frame.types_allocation != (program.types.as_ptr() as usize, program.types.len())
            || frame.snapshot.as_ref() != program
        { return None; }
        Some(SourceLambdaSitesLease { frame, nodes: &self.nodes, _program: program })
    }

    fn record_source_anonymous_method_site(
        &mut self, method: &crate::java_ir::MethodDecl, creator: &CallableKey, callable: &CallableKey,
    ) {
        let Some(frame) = &mut self.source_lambda_frame else { return; };
        let source = method as *const crate::java_ir::MethodDecl as usize;
        if !frame.original_anonymous_methods.contains(&source)
            || !matches!(callable, CallableKey::AnonymousMethod { owner, .. } if owner.as_ref() == creator)
        { return; }
        let pair = (creator.clone(), callable.clone());
        match frame.anonymous_callables.entry(source) {
            std::collections::hash_map::Entry::Vacant(entry) => { entry.insert(Some(pair)); }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                if entry.get().as_ref() != Some(&pair) { entry.insert(None); }
            }
        }
    }
    fn record_source_lambda_site(
        &mut self, source: SourceLambdaBodyKey, creator: &CallableKey, callable: &CallableKey,
    ) {
        let Some(frame) = &mut self.source_lambda_frame else { return; };
        let source = source.domain_key();
        if !frame.original_sites.contains(&source)
            || !matches!(callable, CallableKey::Lambda { owner, .. } if owner.as_ref() == creator)
        { return; }
        let pair = (creator.clone(), callable.clone());
        match frame.callables.entry(source) {
            std::collections::hash_map::Entry::Vacant(entry) => { entry.insert(Some(pair)); }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                if entry.get().as_ref() != Some(&pair) { entry.insert(None); }
            }
        }
    }
    /// Selected native StreamSupport( Spliterator, boolean ) has an eager
    /// source operation and native checked failures. Keep this distinct from
    /// a lazy Supplier overload and preserve all existing callback metadata.
    pub(crate) fn record_native_stream_birth(&mut self,caller:CallableKey,characteristics:CallableKey){
        self.native_stream_births.insert(caller.clone());
        self.nodes.insert(caller.clone());self.nodes.insert(characteristics.clone());
        let edge=CallGraphEdge{caller,callee:characteristics,kind:CallGraphEdgeKind::DirectMethodCall};
        if !self.edges.contains(&edge){self.edges.push(edge);}
    }
    pub(crate) fn native_stream_births(&self)->&HashSet<CallableKey>{&self.native_stream_births}
    /// Checked native protocol calls may throw without a SOURCE callee. Keep
    /// their real caller (including callback bodies), never a fabricated edge.
    pub(crate) fn record_native_spliterator_call(&mut self, caller: CallableKey) {
        self.nodes.insert(caller.clone());
        self.native_spliterator_calls.insert(caller);
    }
    pub(crate) fn native_spliterator_calls(&self) -> &HashSet<CallableKey> {
        &self.native_spliterator_calls
    }

    /// Intrinsic effects belong to the actual executing frame, including a
    /// deferred lambda with no typed synthetic-body payload. This is only an
    /// effect upper bound; original-body and native execution authority remain
    /// the lowering selector's independent obligations.
    pub(crate) fn native_throwable_text_calls(&self) -> &HashSet<CallableKey> {
        &self.native_throwable_text_calls
    }

    pub fn nodes(&self) -> &HashSet<CallableKey> {
        &self.nodes
    }

    pub(crate) fn callback_adapter_throws(&self) -> &HashSet<CallableKey> {
        &self.callback_adapter_throws
    }

    pub fn edges(&self) -> &[CallGraphEdge] {
        &self.edges
    }

    pub(crate) fn anonymous_methods(&self) -> &HashMap<CallableKey, crate::java_ir::MethodDecl> {
        &self.anonymous_methods
    }

    /// Bodies outside named declarations still need the same intrinsic-effect
    /// analysis as source methods (throw, bounds checks, division, casts).
    pub(crate) fn synthetic_callable_bodies(
        &self,
    ) -> impl Iterator<Item = (&CallableKey, &[Param], &Block)> {
        self.anonymous_methods
            .iter()
            .filter_map(|(key, method)| {
                method
                    .body
                    .as_ref()
                    .map(|body| (key, method.params.as_slice(), body))
            })
            .chain(
                self.callback_bodies
                    .iter()
                    .map(|(key, (params, body))| (key, params.as_slice(), body)),
            )
    }

    #[cfg(test)]
    pub(crate) fn from_edges(edges: Vec<CallGraphEdge>) -> Self {
        Self {
            nodes: edges
                .iter()
                .flat_map(|edge| [edge.caller.clone(), edge.callee.clone()])
                .collect(),
            edges,
            anonymous_methods: HashMap::new(),
            callback_bodies: HashMap::new(),
            callback_adapter_throws: HashSet::new(),
            native_stream_births: HashSet::new(),
            native_spliterator_calls: HashSet::new(),
            native_throwable_text_calls: HashSet::new(),
            eager_source_callback_bodies: HashSet::new(),
            source_lambda_frame: None,
            initialization: Default::default(),
            constructor_namespace: None,
        }
    }

    pub fn from_nodes(nodes: impl IntoIterator<Item = CallableKey>) -> Self {
        Self {
            nodes: nodes.into_iter().collect(),
            edges: Vec::new(),
            anonymous_methods: HashMap::new(),
            callback_bodies: HashMap::new(),
            callback_adapter_throws: HashSet::new(),
            native_stream_births: HashSet::new(),
            native_spliterator_calls: HashSet::new(),
            native_throwable_text_calls: HashSet::new(),
            eager_source_callback_bodies: HashSet::new(),
            source_lambda_frame: None,
            initialization: Default::default(),
            constructor_namespace: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CallableKey {
    #[non_exhaustive]
    Method {
        type_name: JavaOwnerKey,
        method_name: String,
    },
    #[non_exhaustive]
    Constructor {
        type_name: JavaOwnerKey,
        rust_name: String,
    },
    /// Lexical owner of callbacks declared in a field initializer. It is
    /// distinct from every constructor body and does not invoke the callback.
    FieldInitializer {
        type_name: JavaOwnerKey,
        field_name: String,
    },
    #[non_exhaustive]
    Lambda {
        owner: Box<CallableKey>,
        ordinal: usize,
    },
    /// A declaration-scoped SAM contract, not a lexical lambda ordinal.
    CallbackParameter {
        owner: Box<CallableKey>,
        index: usize,
    },
    #[non_exhaustive]
    AnonymousMethod {
        owner: Box<CallableKey>,
        ordinal: usize,
        method_name: String,
    },
    #[non_exhaustive]
    ExternalMethod {
        receiver_type: Option<String>,
        method_name: String,
        arg_count: usize,
    },
    #[non_exhaustive]
    ExternalConstructor { type_name: String, arg_count: usize },
}

impl CallableKey {
    /// The key for a declared source method.
    ///
    /// Always use this rather than building `CallableKey::Method` by hand. The
    /// `method_name` field holds the **Rust** name, and one place built it from
    /// `method.name` — the Java name — instead: `override_groups_for_program`,
    /// whose groups therefore matched the fallibility plan's keys only when the
    /// two spellings happened to coincide. For anything camelCased or
    /// overloaded they do not, so the override equalization silently did
    /// nothing and a second store had to compensate
    /// ([0010](../claude_audits/0010-fallibility-is-decided-three-times-and-disagrees.md)).
    ///
    /// Identity spelled two ways is
    /// [0009](../claude_audits/done/0009-overload-identity-collapses-onto-rust-name.md)'s
    /// defect; this constructor makes that particular instance of it
    /// unrepresentable.
    pub(crate) fn source_method_for_type(
        ty: &crate::java_ir::TypeDecl,
        method: &crate::java_ir::MethodDecl,
    ) -> Self {
        CallableKey::Method {
            type_name: JavaOwnerKey::source_type(ty),
            method_name: crate::java_signature::source_method_rust_name(method),
        }
    }

    pub(crate) fn source_method(
        type_name: impl Into<String>,
        method: &crate::java_ir::MethodDecl,
    ) -> Self {
        CallableKey::Method {
            type_name: JavaOwnerKey::resolved_source(type_name),
            method_name: crate::java_signature::source_method_rust_name(method),
        }
    }

    pub(crate) fn source_constructor_for_type(
        ty: &crate::java_ir::TypeDecl,
        constructor: &crate::java_ir::ConstructorDecl,
    ) -> Self {
        CallableKey::Constructor {
            type_name: JavaOwnerKey::source_type(ty),
            rust_name: crate::java_signature::source_constructor_rust_name(ty, constructor),
        }
    }

    pub(crate) fn resolved_method(resolved: &ResolvedCall) -> Self {
        Self::method_identity(resolved.declaring_type.clone(), resolved.rust_name.clone())
    }

    pub(crate) fn method_identity(
        type_name: impl Into<String>,
        method_name: impl Into<String>,
    ) -> Self {
        CallableKey::Method {
            type_name: JavaOwnerKey::resolved_source(type_name),
            method_name: method_name.into(),
        }
    }

    pub(crate) fn resolved_constructor(resolved: &ResolvedConstructor) -> Self {
        Self::constructor_identity(resolved.declaring_type.clone(), resolved.rust_name.clone())
    }

    pub(crate) fn constructor_identity(
        type_name: impl Into<String>,
        rust_name: impl Into<String>,
    ) -> Self {
        CallableKey::Constructor {
            type_name: JavaOwnerKey::resolved_source(type_name),
            rust_name: rust_name.into(),
        }
    }

    pub fn external_method(
        receiver_type: Option<impl Into<String>>,
        method_name: impl Into<String>,
        arg_count: usize,
    ) -> Self {
        CallableKey::ExternalMethod {
            receiver_type: receiver_type.map(Into::into),
            method_name: method_name.into(),
            arg_count,
        }
    }

    pub(crate) fn external_constructor(type_name: impl Into<String>, arg_count: usize) -> Self {
        CallableKey::ExternalConstructor {
            type_name: type_name.into(),
            arg_count,
        }
    }

    pub fn method_identity_parts(&self) -> Option<(&str, &str)> {
        match self {
            CallableKey::Method {
                type_name,
                method_name,
            } => Some((type_name.as_str(), method_name)),
            _ => None,
        }
    }

    pub fn constructor_identity_parts(&self) -> Option<(&str, &str)> {
        match self {
            CallableKey::Constructor {
                type_name,
                rust_name,
            } => Some((type_name.as_str(), rust_name)),
            _ => None,
        }
    }

    pub fn external_method_parts(&self) -> Option<(Option<&str>, &str, usize)> {
        match self {
            CallableKey::ExternalMethod {
                receiver_type,
                method_name,
                arg_count,
            } => Some((receiver_type.as_deref(), method_name, *arg_count)),
            _ => None,
        }
    }

    pub fn external_constructor_parts(&self) -> Option<(&str, usize)> {
        match self {
            CallableKey::ExternalConstructor {
                type_name,
                arg_count,
            } => Some((type_name, *arg_count)),
            _ => None,
        }
    }

    pub fn is_lambda(&self) -> bool {
        matches!(self, CallableKey::Lambda { .. })
    }

    pub fn anonymous_method_parts(&self) -> Option<(usize, &str)> {
        match self {
            CallableKey::AnonymousMethod {
                ordinal,
                method_name,
                ..
            } => Some((*ordinal, method_name)),
            _ => None,
        }
    }

    pub(crate) fn diagnostic_label(&self) -> String {
        match self {
            CallableKey::Method {
                type_name,
                method_name,
            } => format!("{}::{method_name}", type_name.as_str()),
            CallableKey::Constructor {
                type_name,
                rust_name,
            } => format!("{}::{rust_name}", type_name.as_str()),
            CallableKey::FieldInitializer {
                type_name,
                field_name,
            } => format!("{}::{field_name}#initializer", type_name.as_str()),
            CallableKey::Lambda { owner, ordinal } => {
                format!("{}#lambda{ordinal}", owner.diagnostic_label())
            }
            CallableKey::CallbackParameter { owner, index } => {
                format!("{}#callback{index}", owner.diagnostic_label())
            }
            CallableKey::AnonymousMethod {
                owner,
                ordinal,
                method_name,
            } => format!("{}#anon{ordinal}::{method_name}", owner.diagnostic_label()),
            CallableKey::ExternalMethod {
                receiver_type,
                method_name,
                ..
            } => match receiver_type {
                Some(receiver_type) => format!("{receiver_type}::{method_name}"),
                None => method_name.clone(),
            },
            CallableKey::ExternalConstructor {
                type_name,
                arg_count,
            } => format!("{type_name}::new/{arg_count}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallGraphEdge {
    caller: CallableKey,
    callee: CallableKey,
    kind: CallGraphEdgeKind,
}

impl CallGraphEdge {
    #[cfg(test)]
    pub(crate) fn new(caller: CallableKey, callee: CallableKey, kind: CallGraphEdgeKind) -> Self {
        Self {
            caller,
            callee,
            kind,
        }
    }

    pub fn caller(&self) -> &CallableKey {
        &self.caller
    }

    pub fn callee(&self) -> &CallableKey {
        &self.callee
    }

    pub fn kind(&self) -> CallGraphEdgeKind {
        self.kind
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallGraphEdgeKind {
    DirectMethodCall,
    ConstructorCall,
    ConstructorDelegationThis,
    ConstructorDelegationSuper,
    AnonymousClassConstructor,
    AnonymousClassMethod,
    AnonymousOverrideContract,
    CallbackContractEquality,
    LambdaBody,
    HandledExceptionBoundary,
    UnresolvedExternalMethodCall,
    UnresolvedExternalConstructorCall,
    /// Separate unchecked Error-domain active use; declared checked throws on
    /// an ordinary call cannot discharge this implicit initialization edge.
    ClassInitialization,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsageMethodKey {
    owner: JavaOwnerKey,
    method_name: String,
}

impl UsageMethodKey {
    pub(crate) fn source_method(ty: &TypeDecl, method: &crate::java_ir::MethodDecl) -> Self {
        Self {
            owner: JavaOwnerKey::source_type(ty),
            method_name: source_method_rust_name(method),
        }
    }

    pub(crate) fn legacy_java_name_source_method(
        ty: &TypeDecl,
        method: &crate::java_ir::MethodDecl,
    ) -> Self {
        Self {
            owner: JavaOwnerKey::source_type(ty),
            method_name: method.name.clone(),
        }
    }

    pub(crate) fn current_rust_method_name(
        type_name: impl Into<String>,
        method_name: impl Into<String>,
    ) -> Self {
        Self {
            owner: JavaOwnerKey::resolved_source(type_name),
            method_name: method_name.into(),
        }
    }

    pub(crate) fn type_name(&self) -> &str {
        self.owner.as_str()
    }

    pub(crate) fn method_name(&self) -> &str {
        &self.method_name
    }

    pub(crate) fn owner(&self) -> &JavaOwnerKey {
        &self.owner
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsageConstructorKey {
    owner: JavaOwnerKey,
    rust_name: String,
}

impl UsageConstructorKey {
    pub(crate) fn source_constructor(
        ty: &TypeDecl,
        ctor: &crate::java_ir::ConstructorDecl,
    ) -> Self {
        Self {
            owner: JavaOwnerKey::source_type(ty),
            rust_name: crate::java_signature::source_constructor_rust_name(ty, ctor),
        }
    }

    pub(crate) fn current_rust_constructor_name(
        type_name: impl Into<String>,
        rust_name: impl Into<String>,
    ) -> Self {
        Self {
            owner: JavaOwnerKey::resolved_source(type_name),
            rust_name: rust_name.into(),
        }
    }

    pub(crate) fn type_name(&self) -> &str {
        self.owner.as_str()
    }

    pub(crate) fn rust_name(&self) -> &str {
        &self.rust_name
    }

    pub(crate) fn owner(&self) -> &JavaOwnerKey {
        &self.owner
    }
}

fn rust_method_family_key_matches(
    key: &UsageMethodKey,
    type_name: &str,
    method_name: &str,
) -> bool {
    if key.type_name() != type_name {
        return false;
    }
    let rust_base = crate::parser::to_snake_case(method_name);
    let overload_prefix = format!("{rust_base}_");
    key.method_name() == rust_base || key.method_name().starts_with(&overload_prefix)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativePropertiesEntryRole { Key, Value }
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativePropertiesSourceRetention {
    pub owner: String,
    pub ty: JavaType,
    pub source: Option<NativeCollectionStorageSlot>,
    pub receiver: NativeCollectionStorageSlot,
    pub role: NativePropertiesEntryRole,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MethodUsageFacts {
    raw_origin_context: Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>>,
    raw_binding_types: HashMap<BindingId,JavaType>,
    stored_read_binding_origins: HashMap<BindingId, (crate::original_java_authority::OriginalTypeUseId, JavaType)>,
    stored_read_return_origin: Option<(crate::original_java_authority::OriginalTypeUseId, JavaType)>,
    raw_return_type: Option<JavaType>,
    declared_return_type: Option<JavaType>,
    declared_field_types: std::sync::Arc<HashMap<String, JavaType>>,
    // Transient plans keyed by identity in this immutable AST traversal. They
    // are consumed on entering the callback and cleared before publishing facts.
    callback_value_domains: HashMap<(u8, usize), NativeCallbackValueDomains>,
    active_callback_result: Option<NativeCollectionStorageSlot>,
    checked_array_callback_results: HashSet<(u8,usize)>,
    active_checked_array_callback_result: bool,
    source_local_slots: Option<std::sync::Arc<crate::null_diagnostic::SourceLocalSlots>>,
    bindings: HashMap<String, BindingUseFacts>,
    bindings_by_id: HashMap<BindingId, BindingUseFacts>,
    type_params_in_scope: Vec<String>,
    same_type_method_arg_targets: HashMap<(String, usize), Option<Vec<JavaType>>>,
    call_sites: Vec<CallSiteUse>,
    constructor_call_sites: Vec<ConstructorCallSiteUse>,
    returned_call_results: Vec<ReturnedCallResultUse>,
    // Directional value-domain evidence, separate from reference aliasing.
    reference_return_nullability_sources: Vec<ReferenceReturnNullabilitySource>,
    assigned_call_results: Vec<AssignedCallResultUse>,
    native_collection_storage_flows:
        Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    native_collection_view_backings: Vec<(
        NativeCollectionStorageSlot,
        NativeCollectionStorageSlot,
        usize,
    )>,
    // Physical compatibility across a source reference transfer. Unlike a
    // stored child, this does not itself demand a retained allocation.
    native_collection_reference_transfers:
        Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    // Retained callbacks need compatible local/synchronized carriers without
    // aliasing identities or equating unrelated generic value domains.
    native_callback_capture_domains:
        Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    native_callback_environment_domains:
        Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    native_retained_input_domains:
        Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot, bool, bool)>,
    // Successful checked array results retain the SAME complete header and
    // nested domains. Allocation aliasing excludes root null-value flow.
    native_checked_array_result_aliases:
        Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    nullable_collection_storage_flows:
        Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    native_collection_retention_requirements: Vec<NativeCollectionStorageSlot>,
    // A selected operation copies a stored erased value header. This is an ABI
    // demand, not a native allocation requirement or a source copy receipt.
    native_erased_copy_requirements: Vec<NativeCollectionStorageSlot>,
    // A selected Object query invokes SOURCE identity without storing the
    // query. Unary header demand; deliberately no destination/alias edge.
    native_object_query_source_headers: Vec<(String, JavaType, Option<NativeCollectionStorageSlot>)>,
    // The slot holds the lexical generic reference itself. Its query-only
    // capability is published on the callable rather than the collection.
    generic_list_query_binders: std::collections::BTreeSet<String>,
    native_properties_source_retentions: Vec<NativePropertiesSourceRetention>,
    // A new owner retains defaults only by domain; Sync result demands Sync
    // defaults, while a local result may hold either original via ReadView.
    native_properties_defaults: Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    native_properties_results: Vec<(crate::native_properties_plan::NativePropertiesOperation, NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    // Selected fresh receiver results have no fictitious binding/root node.
    native_properties_fresh_results: Vec<(crate::native_properties_plan::NativePropertiesOperation, NativeCollectionStorageSlot)>,
    // Exact existing Object producers passed to the native fixed Object ABI.
    native_properties_object_inputs: Vec<(NativeCollectionStorageSlot, NativeCollectionStorageSlot)>,
    // Selected Map stores retain source headers independently of copy ABI.
    native_map_source_header_retentions: Vec<(String, JavaType, Option<NativeCollectionStorageSlot>, NativeCollectionStorageSlot)>,
    // Declared Object[] elements retain the original source allocation even
    // when their erased native payload has no explicit allocation shell.
    native_array_source_header_retentions: Vec<(String, JavaType, Option<NativeCollectionStorageSlot>, NativeCollectionStorageSlot)>,
    // Selected List stores retain the original SOURCE allocation in real child[0].
    native_list_source_header_retentions: Vec<(String, JavaType, Option<NativeCollectionStorageSlot>, NativeCollectionStorageSlot)>,
    native_value_allocation_requirements: Vec<(NativeCollectionStorageSlot, crate::storage_strategy::StoragePlacement)>,
    // Fresh source allocations and `this` need no intermediate local slot.
    // Retain their concrete type until the destination's domain is solved.
    erased_source_producers: Vec<(JavaType, NativeCollectionStorageSlot)>,
    native_list_projection_slots: Vec<NativeCollectionStorageSlot>,
    native_map_entry_backing_storage: HashMap<BindingId, NativeCollectionStorageSlot>,
    null_assigned_source_fields: Vec<crate::facts::FieldKey>,
    field_uses: Vec<FieldUse>,
    // Shared once per owner across callable facts. Static storage still
    // contributes field constraints, but never mutates an instance receiver.
    source_field_staticness: std::sync::Arc<crate::resolve::SourceValueFieldStaticness>,
    self_argument_uses: Vec<SelfArgumentUse>,
    mutates_self: bool,
    uses_receiver: bool,
    active_non_null_bindings: HashSet<BindingId>,
    active_non_null_idless_names: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SelfArgumentUse {
    name: String,
    arg_count: usize,
    boundary: CallArgumentBoundary,
}

impl UsageFacts {
    pub(crate) fn source_sam_view(&self, ty:&JavaType, scope:&[String], program:&Program,
        facts:&FactSet)->Option<&crate::source_native_sam_view::Selected> {
        let JavaType::Named{name,args}=crate::types::without_nullable(ty) else{return None;};
        if !args.is_empty()||scope.iter().any(|binder|binder==name){return None;}
        self.source_sam_views.iter().find(|view| (view.wire_owner()==name||view.owner().canonical==*name||view.owner().binary==*name)
            &&view.matches_current(program,facts))
    }
    fn method_usage_by_key(&self, key: &UsageMethodKey) -> Option<&MethodUsageFacts> {
        self.methods.get(key)
    }

    fn constructor_usage_by_key(&self, key: &UsageConstructorKey) -> Option<&MethodUsageFacts> {
        self.constructors.get(key)
    }

    pub(crate) fn current_rust_method_usage(
        &self,
        type_name: &str,
        method_name: &str,
    ) -> Option<&MethodUsageFacts> {
        let key = UsageMethodKey::current_rust_method_name(type_name, method_name);
        self.methods_by_rust_name
            .get(&key)
            .or_else(|| self.method_usage_by_key(&key))
    }

    pub(crate) fn current_rust_constructor_usage(
        &self,
        type_name: &str,
        rust_name: &str,
    ) -> Option<&MethodUsageFacts> {
        self.constructor_usage_by_key(&UsageConstructorKey::current_rust_constructor_name(
            type_name, rust_name,
        ))
    }

    #[cfg(test)]
    pub(crate) fn insert_method_usage(&mut self, key: UsageMethodKey, usage: MethodUsageFacts) {
        self.methods_by_rust_name.insert(key.clone(), usage.clone());
        self.methods.insert(key, usage);
    }

    pub(crate) fn method_entries(
        &self,
    ) -> impl Iterator<Item = (&UsageMethodKey, &MethodUsageFacts)> {
        // Enumerate declarations, not compatibility aliases. A later overload's
        // Java-name alias (e.g. build(int[])) can replace the `build` key for
        // build(), even though their emitted Rust names remain distinct.
        self.methods_by_rust_name.iter()
    }

    pub(crate) fn constructor_entries(
        &self,
    ) -> impl Iterator<Item = (&UsageConstructorKey, &MethodUsageFacts)> {
        self.constructors.iter()
    }

    pub(crate) fn field_initializer_entries(
        &self,
    ) -> impl Iterator<Item = (&crate::signature::FieldKey, &MethodUsageFacts)> {
        self.field_initializers.iter()
    }

    pub(crate) fn field_initializer_usage(
        &self,
        field: &crate::signature::FieldKey,
    ) -> Option<&MethodUsageFacts> {
        self.field_initializers.get(field)
    }

    pub(crate) fn method_usages(&self) -> impl Iterator<Item = &MethodUsageFacts> {
        self.methods_by_rust_name.values()
    }

    pub(crate) fn constructor_usages(&self) -> impl Iterator<Item = &MethodUsageFacts> {
        self.constructors.values()
    }

    pub(crate) fn binding_facts_for_rust_method_family(
        &self,
        type_name: &str,
        method_name: &str,
        binding_id: &BindingId,
    ) -> Option<&BindingUseFacts> {
        let mut matches = self
            .methods_by_rust_name
            .iter()
            .filter_map(|(key, method)| {
                rust_method_family_key_matches(key, type_name, method_name)
                    .then(|| method.binding_facts_for_id(binding_id))
                    .flatten()
            });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }

    fn source_method_usage_by_java_key(&self, key: &JavaCallableKey) -> Option<&MethodUsageFacts> {
        self.methods_by_java_key.get(key)
    }

    pub fn source_method_usage(
        &self,
        ty: &TypeDecl,
        method: &crate::java_ir::MethodDecl,
    ) -> Option<&MethodUsageFacts> {
        self.source_method_usage_for_owner(JavaOwnerKey::source_type(ty), method)
    }

    /// Whether this exact Java callable slot mutates its receiver in any
    /// equivalent package-summary copy of the declaring source type.
    pub(crate) fn source_method_or_alias_mutates(
        &self,
        ty: &TypeDecl,
        method: &crate::java_ir::MethodDecl,
    ) -> bool {
        let query = JavaCallableKey::source_method_for_type(ty, method);
        if self
            .methods_by_java_key
            .get(&query)
            .is_some_and(MethodUsageFacts::mutates_self)
        {
            return true;
        }
        let candidates = self
            .methods_by_java_key
            .iter()
            .filter(|(candidate, usage)| usage.mutates_self() && candidate.slot() == query.slot());
        let owner_query_ambiguous = legacy_usage_owner_query_is_ambiguous(
            candidates.clone().map(|(candidate, _)| candidate.owner()),
            query.owner(),
        );
        candidates.into_iter().any(|(candidate, _)| {
            legacy_usage_owner_fact_matches(candidate.owner(), query.owner(), owner_query_ambiguous)
        })
    }

    /// Whether any source implementation of this Java method family mutates
    /// its receiver. Generic and wildcard receivers can erase the concrete
    /// declaring owner, so signature and expression lowering share this
    /// conservative capability query.
    pub(crate) fn source_method_name_anywhere_mutates(&self, method_name: &str) -> bool {
        let canonical_method = crate::parser::to_snake_case(method_name);
        self.method_entries().any(|(key, method_usage)| {
            (key.method_name() == method_name || key.method_name() == canonical_method)
                && method_usage.mutates_self()
        })
    }

    fn source_method_usage_for_owner(
        &self,
        owner: JavaOwnerKey,
        method: &crate::java_ir::MethodDecl,
    ) -> Option<&MethodUsageFacts> {
        self.source_method_usage_by_java_key(&JavaCallableKey::source_method_for_owner(
            owner, method,
        ))
    }

    pub(crate) fn resolved_source_method_usage_for_owner(
        &self,
        owner: &str,
        method: &crate::java_ir::MethodDecl,
    ) -> Option<&MethodUsageFacts> {
        self.source_method_usage_for_owner(JavaOwnerKey::resolved_source(owner), method)
    }

    pub(crate) fn resolved_source_method_usage(
        &self,
        resolved: &ResolvedCall,
        source_name: &str,
    ) -> Option<&MethodUsageFacts> {
        self.source_method_usage_by_java_key(&resolved_source_method_key(resolved, source_name))
    }

    pub fn source_constructor_usage(
        &self,
        ty: &TypeDecl,
        ctor: &crate::java_ir::ConstructorDecl,
    ) -> Option<&MethodUsageFacts> {
        self.constructor_usage_by_key(&UsageConstructorKey::source_constructor(ty, ctor))
    }
}

#[cfg(test)]
impl UsageFacts {
    pub(crate) fn insert_source_method_usage(
        &mut self,
        ty: &TypeDecl,
        method: &crate::java_ir::MethodDecl,
        usage: MethodUsageFacts,
    ) {
        self.methods_by_java_key
            .insert(JavaCallableKey::source_method_for_type(ty, method), usage);
    }

    pub(crate) fn source_method_usage_has_collapsed_owner_alias(
        &self,
        aliases: &[&str],
        java_name: &str,
    ) -> bool {
        self.methods_by_java_key
            .keys()
            .any(|key| aliases.contains(&key.owner()) && key.java_name() == java_name)
    }

    pub(crate) fn insert_rust_name_method_usage(
        &mut self,
        key: UsageMethodKey,
        usage: MethodUsageFacts,
    ) {
        self.methods_by_rust_name.insert(key, usage);
    }
}

fn resolved_source_method_key(resolved: &ResolvedCall, source_name: &str) -> JavaCallableKey {
    JavaCallableKey::resolved_source_method(
        JavaOwnerKey::resolved_source(resolved.declaring_type.clone()),
        source_name,
        &resolved.arg_target_types,
        resolved.kind,
    )
}

fn contains_resolved_source_method_key(
    methods: &HashSet<JavaCallableKey>,
    resolved: &ResolvedCall,
    source_name: &str,
) -> bool {
    methods.contains(&resolved_source_method_key(resolved, source_name))
}

fn contains_aliased_resolved_source_method_key(
    methods: &HashSet<JavaCallableKey>,
    resolved: &ResolvedCall,
    source_name: &str,
) -> bool {
    let query = resolved_source_method_key(resolved, source_name);
    let owner_query_ambiguous = legacy_usage_owner_query_is_ambiguous(
        methods
            .iter()
            .filter(|candidate| candidate.slot() == query.slot())
            .map(JavaCallableKey::owner),
        query.owner(),
    );
    methods.iter().any(|candidate| {
        candidate.slot() == query.slot()
            && legacy_usage_owner_fact_matches(
                candidate.owner(),
                query.owner(),
                owner_query_ambiguous,
            )
    })
}

impl MethodUsageFacts {
    pub(crate) fn declared_return_type(&self) -> Option<&JavaType> {
        self.declared_return_type.as_ref()
    }
    pub(crate) fn declared_field_type(&self, name: &str) -> Option<&JavaType> {
        self.declared_field_types.get(name)
    }
    pub(crate) fn source_local_null_slot(
        &self,
        binding: &BindingId,
    ) -> Option<&crate::null_diagnostic::SourceLocalSlot> {
        self.source_local_slots.as_ref()?.get(binding)
    }

    pub(crate) fn source_array_loop_receiver_slot(&self, binding: &BindingId) -> Option<usize> {
        self.source_local_slots
            .as_ref()?
            .array_loop_receiver(binding)
    }
    pub(crate) fn null_assigned_source_fields(&self) -> &[crate::facts::FieldKey] {
        &self.null_assigned_source_fields
    }

    pub(crate) fn native_collection_retention_requirements(
        &self,
    ) -> &[NativeCollectionStorageSlot] {
        &self.native_collection_retention_requirements
    }

    pub(crate) fn native_properties_source_retentions(&self)->&[NativePropertiesSourceRetention]{&self.native_properties_source_retentions}
    pub(crate) fn native_properties_results(&self)->&[(crate::native_properties_plan::NativePropertiesOperation,NativeCollectionStorageSlot,NativeCollectionStorageSlot)]{&self.native_properties_results}
    pub(crate) fn native_properties_defaults(&self)->&[(NativeCollectionStorageSlot,NativeCollectionStorageSlot)]{&self.native_properties_defaults}
    pub(crate) fn native_properties_fresh_results(&self)->&[(crate::native_properties_plan::NativePropertiesOperation,NativeCollectionStorageSlot)]{&self.native_properties_fresh_results}
    pub(crate) fn native_properties_object_inputs(&self)->&[(NativeCollectionStorageSlot,NativeCollectionStorageSlot)]{&self.native_properties_object_inputs}

    pub(crate) fn native_object_query_source_headers(&self) -> &[(String, JavaType, Option<NativeCollectionStorageSlot>)] {
        &self.native_object_query_source_headers
    }

    pub(crate) fn generic_list_query_binders(&self) -> &std::collections::BTreeSet<String> {
        &self.generic_list_query_binders
    }

    pub(crate) fn native_value_allocation_requirements(&self) -> &[(NativeCollectionStorageSlot, crate::storage_strategy::StoragePlacement)] {
        &self.native_value_allocation_requirements
    }

    pub(crate) fn native_erased_copy_requirements(&self) -> &[NativeCollectionStorageSlot] {
        &self.native_erased_copy_requirements
    }

    pub(crate) fn native_map_source_header_retentions(&self) -> &[(String, JavaType, Option<NativeCollectionStorageSlot>, NativeCollectionStorageSlot)] {
        &self.native_map_source_header_retentions
    }

    pub(crate) fn native_array_source_header_retentions(&self) -> &[(String, JavaType, Option<NativeCollectionStorageSlot>, NativeCollectionStorageSlot)] {
        &self.native_array_source_header_retentions
    }

    pub(crate) fn native_list_source_header_retentions(&self) -> &[(String, JavaType, Option<NativeCollectionStorageSlot>, NativeCollectionStorageSlot)] {
        &self.native_list_source_header_retentions
    }

    pub(crate) fn erased_source_producers(&self) -> &[(JavaType, NativeCollectionStorageSlot)] {
        &self.erased_source_producers
    }

    /// Whether evaluating the body reads the enclosing instance, including
    /// field reads which do not participate in a specialized FieldUse flow.
    pub(crate) fn uses_receiver(&self) -> bool {
        self.uses_receiver
    }

    pub fn call_sites(&self) -> &[CallSiteUse] {
        &self.call_sites
    }

    pub fn constructor_call_sites(&self) -> &[ConstructorCallSiteUse] {
        &self.constructor_call_sites
    }

    pub fn returned_call_results(&self) -> &[ReturnedCallResultUse] {
        &self.returned_call_results
    }

    pub(crate) fn reference_return_nullability_sources(&self) -> &[ReferenceReturnNullabilitySource] {
        &self.reference_return_nullability_sources
    }

    pub fn field_uses(&self) -> &[FieldUse] {
        &self.field_uses
    }

    fn same_type_call_arg_target_type(
        &self,
        name: &str,
        arg_count: usize,
        arg_index: usize,
    ) -> Option<&JavaType> {
        self.same_type_method_arg_targets
            .get(&(name.to_string(), arg_count))
            .and_then(Option::as_ref)
            .and_then(|targets| targets.get(arg_index))
    }

    pub fn mutates_self(&self) -> bool {
        self.mutates_self
    }

    fn field_is_static(&self, name: &str) -> bool {
        self.source_field_staticness.is_static(name)
    }

    pub(crate) fn self_passes_unknown_boundary(&self) -> bool {
        self.self_argument_uses
            .iter()
            .any(|use_site| use_site.boundary == CallArgumentBoundary::Unknown)
    }

    pub fn type_params_in_scope(&self) -> &[String] {
        &self.type_params_in_scope
    }

    #[cfg(test)]
    pub(crate) fn mark_mutates_self_for_test(&mut self) {
        self.mutates_self = true;
    }

    #[cfg(test)]
    pub(crate) fn from_exact_binding_facts(
        bindings: impl IntoIterator<Item = BindingUseFacts>,
    ) -> Self {
        let mut facts = Self::default();
        for binding in bindings {
            if let Some(binding_id) = binding.binding.clone() {
                facts.bindings_by_id.insert(binding_id, binding);
            }
        }
        facts
    }

    #[cfg(test)]
    pub(crate) fn from_idless_compatibility_facts(
        bindings: impl IntoIterator<Item = BindingUseFacts>,
    ) -> Self {
        let mut facts = Self::default();
        for binding in bindings {
            if binding.binding.is_none() {
                facts.bindings.insert(binding.name.clone(), binding);
            }
        }
        facts
    }

    #[cfg(test)]
    fn from_visible_binding_fixture_facts(
        bindings: impl IntoIterator<Item = BindingUseFacts>,
    ) -> Self {
        let mut facts = Self::default();
        for binding in bindings {
            facts.insert_visible_binding_facts_for_scope(binding);
        }
        facts
    }

    #[cfg(test)]
    pub(crate) fn insert_binding_id_test_fact(
        &mut self,
        binding: BindingId,
        facts: BindingUseFacts,
    ) {
        self.bindings_by_id.insert(binding, facts);
    }

    #[cfg(test)]
    pub(crate) fn insert_idless_compatibility_test_fact(
        &mut self,
        name: impl Into<String>,
        facts: BindingUseFacts,
    ) {
        self.bindings.insert(name.into(), facts);
    }

    pub(crate) fn binding_facts_for_declaration_id(
        &self,
        binding: &BindingId,
    ) -> Option<&BindingUseFacts> {
        self.bindings_by_id
            .get(binding)
            .filter(|facts| binding_id_facts_are_current(binding, facts))
    }

    fn idless_compatibility_binding_facts_for_source_name(
        &self,
        name: &str,
    ) -> Option<&BindingUseFacts> {
        self.current_visible_binding_facts_for_name(name)
    }

    fn current_visible_binding_facts_for_name(&self, name: &str) -> Option<&BindingUseFacts> {
        let name_binding = self.bindings.get(name)?;
        if !self.binding_use_facts_are_current(name, name_binding) {
            return None;
        }
        if let Some(id) = &name_binding.binding {
            return self.binding_facts_for_declaration_id(id);
        }
        Some(name_binding)
    }

    pub(crate) fn binding_facts_for_param(&self, param: &Param) -> Option<&BindingUseFacts> {
        if let Some(binding) = &param.binding {
            self.binding_facts_for_declaration_id(binding)
        } else {
            self.idless_compatibility_binding_facts_for_source_name(&param.source_name)
        }
    }

    fn visible_binding_id_for_name(&self, name: &str) -> Option<BindingId> {
        self.current_visible_binding_facts_for_name(name)
            .and_then(|binding| binding.binding.clone())
    }

    fn visible_binding_java_type_for_name(&self, name: &str) -> Option<&JavaType> {
        let binding = self.current_visible_binding_facts_for_name(name)?;
        binding.binding.as_ref()?;
        Some(&binding.java_ty)
    }

    pub(crate) fn receiver_handle_java_type(&self, handle: &str) -> Option<&JavaType> {
        self.visible_binding_java_type_for_name(handle)
    }

    pub(crate) fn binding_facts_for_id(&self, binding_id: &BindingId) -> Option<&BindingUseFacts> {
        self.bindings_by_id
            .get(binding_id)
            .filter(|facts| binding_id_facts_are_current(binding_id, facts))
    }

    fn name_binding_is_current(&self, name: &str) -> bool {
        self.current_visible_binding_facts_for_name(name).is_some()
    }

    fn snapshot_visible_binding_for_scope(&self, name: &str) -> Option<BindingUseFacts> {
        self.current_visible_binding_facts_for_name(name).cloned()
    }

    fn current_visible_name_binding_mut_for_scope(
        &mut self,
        name: &str,
    ) -> Option<&mut BindingUseFacts> {
        if self.name_binding_is_current(name) {
            self.bindings.get_mut(name)
        } else {
            None
        }
    }

    fn hide_visible_binding_for_scope(&mut self, name: &str) -> Option<BindingUseFacts> {
        let saved = self.snapshot_visible_binding_for_scope(name);
        self.bindings.remove(name);
        saved
    }

    fn restore_visible_binding_for_scope(&mut self, name: String, saved: Option<BindingUseFacts>) {
        self.bindings.remove(&name);
        if let Some(saved) = saved {
            let restored = if let Some(binding) = saved.binding.as_ref() {
                let Some(current) = self.bindings_by_id.get(binding).cloned() else {
                    return;
                };
                current
            } else {
                saved
            };
            if restored.name != name {
                return;
            }
            if let Some(binding) = &restored.binding {
                self.bindings.insert(name, restored.clone());
                self.bindings_by_id.insert(binding.clone(), restored);
            } else {
                self.bindings.insert(name, restored);
            }
        }
    }

    fn insert_visible_binding_for_scope(
        &mut self,
        name: String,
        binding: Option<BindingId>,
        java_ty: JavaType,
    ) -> Option<BindingUseFacts> {
        let binding_facts = BindingUseFacts {
            name: name.clone(),
            binding: binding.clone(),
            java_ty,
            uses: Vec::new(),
        };
        self.insert_visible_binding_facts_for_scope(binding_facts)
    }

    fn insert_visible_binding_facts_for_scope(
        &mut self,
        binding_facts: BindingUseFacts,
    ) -> Option<BindingUseFacts> {
        let name = binding_facts.name.clone();
        if let Some(binding) = binding_facts.binding.clone() {
            self.bindings_by_id.insert(binding, binding_facts.clone());
        }
        self.bindings.insert(name, binding_facts)
    }

    fn record_visible_binding_use(&mut self, name: &str, usage: BindingUse) {
        if let Some(binding_id) = self.visible_binding_id_for_name(name) {
            if let Some(binding) = self.bindings_by_id.get_mut(&binding_id) {
                binding.uses.push(usage);
            }
        } else if let Some(binding) = self.current_visible_name_binding_mut_for_scope(name) {
            binding.uses.push(usage);
        }
    }

    fn record_declared_binding_use(
        &mut self,
        name: &str,
        binding_id: Option<&BindingId>,
        usage: BindingUse,
    ) {
        let mut recorded_by_id = false;
        if let Some(binding_id) = binding_id {
            let binding_is_current = self
                .bindings_by_id
                .get(binding_id)
                .is_some_and(|facts| binding_id_facts_are_current(binding_id, facts));
            if binding_is_current && let Some(binding) = self.bindings_by_id.get_mut(binding_id) {
                binding.uses.push(usage.clone());
                recorded_by_id = true;
            }
        }
        if let Some(binding) = self.current_visible_name_binding_mut_for_scope(name) {
            binding.uses.push(usage);
        } else if !recorded_by_id {
            self.record_visible_binding_use(name, usage);
        }
    }

    pub fn all_binding_facts(&self) -> Vec<&BindingUseFacts> {
        let mut facts = Vec::new();
        let mut seen_bindings = HashSet::new();
        for (binding_id, binding) in &self.bindings_by_id {
            if !binding_id_facts_are_current(binding_id, binding) {
                continue;
            }
            seen_bindings.insert(binding_id.clone());
            facts.push(binding);
        }
        for (name, binding) in &self.bindings {
            if !self.binding_use_facts_are_current(name, binding) {
                continue;
            }
            if let Some(binding_id) = &binding.binding {
                if seen_bindings.contains(binding_id) {
                    continue;
                }
            }
            facts.push(binding);
        }
        facts
    }

    fn id_less_binding_name_is_unambiguous(&self, name: &str) -> bool {
        !self.bindings_by_id.keys().any(|id| id.name() == name)
    }

    fn binding_use_facts_are_current(&self, name: &str, binding: &BindingUseFacts) -> bool {
        if binding.name != name {
            return false;
        }
        binding
            .binding
            .as_ref()
            .map(|binding_id| {
                binding_id.name() == name
                    && self
                        .bindings_by_id
                        .get(binding_id)
                        .is_some_and(|facts| binding_id_facts_are_current(binding_id, facts))
            })
            .unwrap_or_else(|| self.id_less_binding_name_is_unambiguous(name))
    }
}

fn binding_id_facts_are_current(binding_id: &BindingId, facts: &BindingUseFacts) -> bool {
    facts.name == binding_id.name()
        && facts
            .binding
            .as_ref()
            .is_none_or(|stored| stored == binding_id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingUseFacts {
    name: String,
    binding: Option<BindingId>,
    java_ty: JavaType,
    uses: Vec<BindingUse>,
}

impl BindingUseFacts {
    #[cfg(test)]
    pub(crate) fn new(
        name: impl Into<String>,
        binding: Option<BindingId>,
        java_ty: JavaType,
        uses: Vec<BindingUse>,
    ) -> Self {
        Self {
            name: name.into(),
            binding,
            java_ty,
            uses,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn binding(&self) -> Option<&BindingId> {
        self.binding.as_ref()
    }

    pub fn java_ty(&self) -> &JavaType {
        &self.java_ty
    }

    pub fn uses(&self) -> &[BindingUse] {
        &self.uses
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingUse {
    ContentRead,
    /// An array element reached through this many index operations is
    /// compared with Java null. The signature solver uses this evidence to
    /// retain `Option` at the corresponding nested sequence layer.
    IndexedElementComparedToNull {
        index_depth: usize,
    },
    AssignedSubtypeToLocal {
        local_name: String,
        local_binding: Option<BindingId>,
        actual_type: JavaType,
    },
    AssignedSubtypeToCollectionElement {
        collection_name: String,
        collection_binding: Option<BindingId>,
        element_type: JavaType,
        actual_type: JavaType,
    },
    AssignedSubtypeToCallArgument {
        target_type: JavaType,
        actual_type: JavaType,
    },
    AssignedToLocal {
        local_name: String,
        local_binding: Option<BindingId>,
    },
    AssignedFromCall {
        name: String,
        receiver_type: Option<JavaType>,
        boundary: CallArgumentBoundary,
    },
    PassedToCall {
        name: String,
        receiver_type: Option<JavaType>,
        arg_count: usize,
        arg_index: usize,
        boundary: CallArgumentBoundary,
    },
    ReceiverForCall {
        name: String,
        arg_count: usize,
        boundary: CallArgumentBoundary,
        has_literal_null_arg: bool,
        literal_null_arg_indices: Vec<usize>,
        argument_bindings: Vec<(usize, BindingId)>,
        non_null_arg_indices: Vec<usize>,
        nullable_source_call_arg_indices: Vec<usize>,
    },
    StoredInField {
        field_name: String,
    },
    /// A selected call retains the argument in its result or other storage.
    RetainedByCall,
    Returned,
    ReturnedNullableSequenceElements,
    CastTarget {
        target_ty: JavaType,
    },
    InstanceOfTarget {
        target_ty: JavaType,
    },
    Mutated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldUse {
    AssignedToLocal {
        field_name: String,
        local_name: String,
        local_binding: Option<BindingId>,
    },
    AssignedSubtypeToField {
        field_name: String,
        field_type: JavaType,
        actual_type: JavaType,
    },
    AssignedSubtypeToCallArgument {
        target_type: JavaType,
        actual_type: JavaType,
    },
    AssignedSubtypeToReturn {
        target_type: JavaType,
        actual_type: JavaType,
    },
    AssignedSubtypeToCollectionElement {
        field_name: String,
        element_type: JavaType,
        actual_type: JavaType,
    },
    AssignedFromCall {
        field_name: String,
        name: String,
        receiver_type: Option<JavaType>,
        boundary: CallArgumentBoundary,
    },
    PassedToCall {
        field_name: String,
        name: String,
        receiver_type: Option<JavaType>,
        arg_count: usize,
        arg_index: usize,
        boundary: CallArgumentBoundary,
    },
    ReceiverForCall {
        field_name: String,
        receiver_type: Option<JavaType>,
        name: String,
        arg_count: usize,
        literal_null_arg_indices: Vec<usize>,
        argument_bindings: Vec<(usize, BindingId)>,
        non_null_arg_indices: Vec<usize>,
        nullable_source_call_arg_indices: Vec<usize>,
    },
    Returned {
        field_name: String,
    },
    ReturnedNullableSequenceElements {
        field_name: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallArgumentBoundary {
    InternalSameType,
    KnownContentRead,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CollectionArgumentOrigin {
    MethodReturn(ResolvedCall),
    Field { owner: String, name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeCollectionStorageRoot {
    Binding(BindingId),
    Return,
    Origin(CollectionArgumentOrigin),
    MethodArgument {
        call: ResolvedCall,
        index: usize,
    },
    ConstructorArgument {
        call: ResolvedConstructor,
        index: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeCollectionStorageSlot {
    pub root: NativeCollectionStorageRoot,
    pub path: Vec<usize>,
    pub ty: JavaType,
    // Preserve the declaration behind a projected path. Legacy sequence-depth
    // constraints address map values at child one, not map keys at child zero.
    pub root_ty: JavaType,
}

impl NativeCollectionStorageSlot {
    fn child(&self, path: &[usize]) -> Option<Self> {
        let ty = crate::slot_shape::RustSlotShape::native_child_type_at_path(&self.ty, path)?;
        let mut child = self.clone();
        child.path.extend_from_slice(path);
        child.ty = ty;
        Some(child)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NativeCallbackValueDomains {
    result: Option<NativeCollectionStorageSlot>,
    inputs: Vec<JavaType>,
}

/// Invocation transfers a value, not ownership of its Java allocation. Use
/// the ordinary value edge for nullability and the retained-reference edge
/// for mutable native children, just as direct source calls do.
fn record_functional_value_domain_transfer(
    source: NativeCollectionStorageSlot,
    target: NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    facts
        .nullable_collection_storage_flows
        .push((source.clone(), target.clone()));
    if native_storage_value_type(&source.ty, types, context)
        && native_storage_value_type(&target.ty, types, context)
    {
        facts.native_collection_storage_flows.push((source, target));
    } else {
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        if effective.native_functional_carrier(&source.ty).is_some()
            && effective.native_functional_carrier(&target.ty).is_some()
        {
            facts
                .native_collection_reference_transfers
                .push((source, target));
        }
    }
}

/// Parsed source callable signatures own invocation nullability. Their generic
/// argument domains carry allocation placement; putting the same root null in
/// a type argument as well would instantiate Option<A> with A = Option<Payload>.
fn record_functional_projected_transfer(
    source: NativeCollectionStorageSlot,
    target: NativeCollectionStorageSlot,
    interface: &JavaType,
    facts: &mut MethodUsageFacts,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    if source_functional_call(interface, context).is_some() {
        if native_storage_value_type(&source.ty, types, context)
            && native_storage_value_type(&target.ty, types, context)
        {
            facts.native_collection_storage_flows.push((source, target));
        }
    } else {
        record_functional_value_domain_transfer(source, target, facts, types, context);
    }
}

fn source_functional_call(
    ty: &JavaType,
    context: &UsageAnalysisContext<'_>,
) -> Option<ResolvedCall> {
    let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
    context
        .source_symbols
        .as_ref()?
        .source_functional_interface_call(&ty)
}

impl MethodUsageFacts {
    pub(crate) fn native_list_projection_slots(&self) -> &[NativeCollectionStorageSlot] {
        &self.native_list_projection_slots
    }

    pub(crate) fn nullable_collection_storage_flows(
        &self,
    ) -> &[(NativeCollectionStorageSlot, NativeCollectionStorageSlot)] {
        &self.nullable_collection_storage_flows
    }

    pub(crate) fn native_collection_storage_flows(
        &self,
    ) -> &[(NativeCollectionStorageSlot, NativeCollectionStorageSlot)] {
        &self.native_collection_storage_flows
    }

    pub(crate) fn native_checked_array_result_aliases(&self)->&[(NativeCollectionStorageSlot,NativeCollectionStorageSlot)]{
        &self.native_checked_array_result_aliases
    }

    pub(crate) fn native_retained_input_domains(
        &self,
    ) -> &[(NativeCollectionStorageSlot, NativeCollectionStorageSlot, bool, bool)] {
        &self.native_retained_input_domains
    }

    pub(crate) fn native_collection_view_backings(
        &self,
    ) -> &[(
        NativeCollectionStorageSlot,
        NativeCollectionStorageSlot,
        usize,
    )] {
        &self.native_collection_view_backings
    }

    pub(crate) fn native_collection_reference_transfers(
        &self,
    ) -> &[(NativeCollectionStorageSlot, NativeCollectionStorageSlot)] {
        &self.native_collection_reference_transfers
    }

    pub(crate) fn native_callback_capture_domains(
        &self,
    ) -> &[(NativeCollectionStorageSlot, NativeCollectionStorageSlot)] {
        &self.native_callback_capture_domains
    }

    pub(crate) fn native_callback_environment_domains(
        &self,
    ) -> &[(NativeCollectionStorageSlot, NativeCollectionStorageSlot)] {
        &self.native_callback_environment_domains
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSiteUse {
    name: String,
    arg_count: usize,
    result_returned: bool,
    receiver_is_self: bool,
    receiver_targets_self_field: bool,
    receiver_type: Option<JavaType>,
    null_arg_indices: Vec<usize>,
    nullable_source_call_arg_indices: Vec<usize>,
    argument_bindings: Vec<(usize, BindingId)>,
    argument_self_fields: Vec<(usize, String)>,
    collection_argument_origins: Vec<(usize, CollectionArgumentOrigin)>,
    argument_result_calls: Vec<(usize, ResolvedCall)>,
    native_return_argument_calls: Vec<(usize, CallResultBoundaryPolicy)>,
    boundary: CallArgumentBoundary,
    resolved: Option<ResolvedCall>,
}

impl CallSiteUse {
    pub(crate) fn native_return_argument_calls(&self) -> &[(usize, CallResultBoundaryPolicy)] {
        &self.native_return_argument_calls
    }

    pub(crate) fn argument_result_calls(&self) -> &[(usize, ResolvedCall)] {
        &self.argument_result_calls
    }
    pub(crate) fn collection_argument_origins(&self) -> &[(usize, CollectionArgumentOrigin)] {
        &self.collection_argument_origins
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn arg_count(&self) -> usize {
        self.arg_count
    }

    pub fn result_returned(&self) -> bool {
        self.result_returned
    }

    pub fn receiver_is_self(&self) -> bool {
        self.receiver_is_self
    }

    pub fn receiver_targets_self_field(&self) -> bool {
        self.receiver_targets_self_field
    }

    pub fn receiver_type(&self) -> Option<&JavaType> {
        self.receiver_type.as_ref()
    }

    pub fn null_arg_indices(&self) -> &[usize] {
        &self.null_arg_indices
    }

    pub fn nullable_source_call_arg_indices(&self) -> &[usize] {
        &self.nullable_source_call_arg_indices
    }

    pub fn argument_bindings(&self) -> &[(usize, BindingId)] {
        &self.argument_bindings
    }

    pub fn argument_self_fields(&self) -> &[(usize, String)] {
        &self.argument_self_fields
    }

    pub fn boundary(&self) -> CallArgumentBoundary {
        self.boundary
    }

    pub fn resolved(&self) -> Option<&ResolvedCall> {
        self.resolved.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorCallSiteUse {
    name: String,
    arg_count: usize,
    null_arg_indices: Vec<usize>,
    nullable_source_call_arg_indices: Vec<usize>,
    argument_bindings: Vec<(usize, BindingId)>,
    argument_self_fields: Vec<(usize, String)>,
    collection_argument_origins: Vec<(usize, CollectionArgumentOrigin)>,
    argument_result_calls: Vec<(usize, ResolvedCall)>,
    native_return_argument_calls: Vec<(usize, CallResultBoundaryPolicy)>,
    compiled_charset_argument_indices: Vec<usize>,
    boundary: CallArgumentBoundary,
    resolved: Option<ResolvedConstructor>,
}

impl ConstructorCallSiteUse {
    pub(crate) fn compiled_charset_argument_indices(&self) -> &[usize] {
        &self.compiled_charset_argument_indices
    }

    pub(crate) fn native_return_argument_calls(&self) -> &[(usize, CallResultBoundaryPolicy)] {
        &self.native_return_argument_calls
    }

    pub(crate) fn argument_result_calls(&self) -> &[(usize, ResolvedCall)] {
        &self.argument_result_calls
    }
    pub(crate) fn collection_argument_origins(&self) -> &[(usize, CollectionArgumentOrigin)] {
        &self.collection_argument_origins
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn arg_count(&self) -> usize {
        self.arg_count
    }

    pub fn null_arg_indices(&self) -> &[usize] {
        &self.null_arg_indices
    }

    pub fn nullable_source_call_arg_indices(&self) -> &[usize] {
        &self.nullable_source_call_arg_indices
    }

    pub fn argument_bindings(&self) -> &[(usize, BindingId)] {
        &self.argument_bindings
    }

    pub fn argument_self_fields(&self) -> &[(usize, String)] {
        &self.argument_self_fields
    }

    pub fn boundary(&self) -> CallArgumentBoundary {
        self.boundary
    }

    pub fn resolved(&self) -> Option<&ResolvedConstructor> {
        self.resolved.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnedCallResultUse {
    name: String,
    arg_count: usize,
    receiver_type: Option<JavaType>,
    boundary: CallArgumentBoundary,
    resolved: Option<ResolvedCall>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssignedCallResultUse {
    pub binding: BindingId,
    pub call: CallResultBoundaryPolicy,
}

impl MethodUsageFacts {
    pub(crate) fn assigned_call_results(&self) -> &[AssignedCallResultUse] {
        &self.assigned_call_results
    }
}

impl ReturnedCallResultUse {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn arg_count(&self) -> usize {
        self.arg_count
    }

    pub fn receiver_type(&self) -> Option<&JavaType> {
        self.receiver_type.as_ref()
    }

    pub fn boundary(&self) -> CallArgumentBoundary {
        self.boundary
    }

    pub fn resolved(&self) -> Option<&ResolvedCall> {
        self.resolved.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallResultBoundaryPolicy {
    name: String,
    arg_count: usize,
    receiver_type: Option<JavaType>,
    boundary: CallArgumentBoundary,
    resolved: Option<ResolvedCall>,
}

impl CallResultBoundaryPolicy {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn arg_count(&self) -> usize {
        self.arg_count
    }

    pub fn receiver_type(&self) -> Option<&JavaType> {
        self.receiver_type.as_ref()
    }

    pub fn boundary(&self) -> CallArgumentBoundary {
        self.boundary
    }

    pub fn resolved(&self) -> Option<&ResolvedCall> {
        self.resolved.as_ref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstructorInvocationBoundaryPolicy {
    kind: ConstructorInvocationKind,
    boundary: CallArgumentBoundary,
}

impl ConstructorInvocationBoundaryPolicy {
    pub fn kind(&self) -> ConstructorInvocationKind {
        self.kind
    }

    pub fn boundary(&self) -> CallArgumentBoundary {
        self.boundary
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallArgumentBoundaryPolicy {
    name: String,
    boundary: CallArgumentBoundary,
}

impl CallArgumentBoundaryPolicy {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn boundary(&self) -> CallArgumentBoundary {
        self.boundary
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodApiBoundaryPolicy {
    public_api: bool,
}

impl MethodApiBoundaryPolicy {
    pub fn public_api(&self) -> bool {
        self.public_api
    }
}

pub fn analyze_usage(program: &Program) -> UsageFacts {
    analyze_usage_with_facts(program, &FactSet::default())
}

pub fn analyze_usage_with_facts(program: &Program, semantic_facts: &FactSet) -> UsageFacts {
    analyze_usage_with_optional_source_symbols(program, semantic_facts, None)
}

pub(crate) fn analyze_usage_with_facts_and_source_symbols(
    program: &Program, facts: &FactSet, symbols: &crate::resolve::SourceSymbols,
) -> UsageFacts {
    analyze_usage_with_optional_source_symbols(program, facts, Some(symbols))
}

fn analyze_usage_with_optional_source_symbols(
    program: &Program, semantic_facts: &FactSet, symbols: Option<&crate::resolve::SourceSymbols>,
) -> UsageFacts {
    let mut semantic_facts = UsageAnalysisContext::new(semantic_facts);
    semantic_facts.program = Some(program);
    semantic_facts.source_symbols = Some(symbols.cloned().unwrap_or_else(|| crate::resolve::source_symbols_from_program(program)));
    if let Some(symbols) = symbols {
        fn collect(program:&Program, items:&[TypeDecl], symbols:&crate::resolve::SourceSymbols,
            facts:&FactSet, out:&mut Vec<crate::source_native_sam_view::Selected>) {
            for ty in items {
                if let Some(view)=crate::source_native_sam_view::Selected::select(
                    &JavaType::Named{name:ty.name.clone(),args:Vec::new()},program,symbols,facts,&[]) {out.push(view);}
                for member in &ty.members {if let Member::Type(child)=member {
                    collect(program,std::slice::from_ref(child),symbols,facts,out);
                }}
            }
        }
        collect(program,&program.types,symbols,semantic_facts.facts,&mut semantic_facts.source_sam_views);
    }
    semantic_facts.raw_storage=crate::erased_reference_storage::RawStorageIndex::new(program,semantic_facts.facts);
    for ty in &program.types {
        semantic_facts.collect_source_return_tables(ty);
    }
    let mut facts = UsageFacts::default();
    facts.source_sam_views = semantic_facts.source_sam_views.clone();
    for ty in &program.types {
        analyze_type_usage(program, ty, &mut facts, &semantic_facts);
    }
    refine_source_null_assertion_call_boundaries(program, &mut facts);
    refine_source_declared_argument_call_boundaries(program, &mut facts);
    propagate_self_mutability_through_self_calls(&mut facts);
    facts
}

/// A source helper that only rejects `null` and returns its `Object` argument
/// cannot retain that argument.  Treat it like the other known content-read
/// boundaries, so the storage plan does not turn an otherwise local value into
/// `Rc<RefCell<_>>` merely because a Java null assertion was factored into a
/// sibling class.
fn refine_source_null_assertion_call_boundaries(program: &Program, facts: &mut UsageFacts) {
    let mut targets = HashSet::new();
    for ty in &program.types {
        collect_strict_null_assertion_targets(ty, &mut targets);
    }
    if targets.is_empty() {
        return;
    }
    for usage in facts
        .methods
        .values_mut()
        .chain(facts.methods_by_rust_name.values_mut())
        .chain(facts.methods_by_java_key.values_mut())
        .chain(facts.constructors.values_mut())
    {
        let mut call_groups = HashMap::<(String, usize), bool>::new();
        for call in &usage.call_sites {
            let Some(resolved) = &call.resolved else {
                continue;
            };
            let key = (call.name.clone(), call.arg_count);
            let is_assertion = targets.contains(&(
                resolved.declaring_type.clone(),
                resolved.rust_name.clone(),
                call.arg_count,
            ));
            call_groups
                .entry(key)
                .and_modify(|all_assertions| *all_assertions &= is_assertion)
                .or_insert(is_assertion);
        }
        refine_usage_call_boundaries(usage, &call_groups);
    }
}

/// A resolved source call whose parameter has the same declared source type as
/// its argument is not an FFI hand-off.  In particular, context-source
/// utilities routinely inspect such values without retaining them.  Preserve
/// that source boundary so a local does not get erased solely because its
/// helper lives in a separate input source.
fn refine_source_declared_argument_call_boundaries(program: &Program, facts: &mut UsageFacts) {
    let mut source_types = HashSet::new();
    for ty in &program.types {
        collect_source_type_names(ty, &mut source_types);
    }
    if source_types.is_empty() {
        return;
    }
    let mut targets = HashMap::<(String, usize, usize), Option<JavaType>>::new();
    for usage in facts
        .methods
        .values()
        .chain(facts.methods_by_rust_name.values())
        .chain(facts.methods_by_java_key.values())
        .chain(facts.constructors.values())
    {
        for call in &usage.call_sites {
            let Some(resolved) = &call.resolved else {
                continue;
            };
            for (index, param_ty) in resolved.arg_target_types.iter().enumerate() {
                if !source_declared_call_param_type(param_ty, &source_types) {
                    continue;
                }
                let key = (call.name.clone(), call.arg_count, index);
                targets
                    .entry(key)
                    .and_modify(|existing| {
                        if existing.as_ref() != Some(param_ty) {
                            *existing = None;
                        }
                    })
                    .or_insert_with(|| Some(param_ty.clone()));
            }
        }
    }
    if targets.is_empty() {
        return;
    }
    for usage in facts
        .methods
        .values_mut()
        .chain(facts.methods_by_rust_name.values_mut())
        .chain(facts.methods_by_java_key.values_mut())
        .chain(facts.constructors.values_mut())
    {
        for binding in usage.bindings_by_id.values_mut() {
            let binding_ty = binding.java_ty().clone();
            for use_site in &mut binding.uses {
                let BindingUse::PassedToCall {
                    name,
                    arg_count,
                    arg_index,
                    boundary,
                    ..
                } = use_site
                else {
                    continue;
                };
                if *boundary == CallArgumentBoundary::Unknown
                    && targets
                        .get(&(name.clone(), *arg_count, *arg_index))
                        .and_then(Option::as_ref)
                        .is_some_and(|target| *target == binding_ty)
                {
                    *boundary = CallArgumentBoundary::KnownContentRead;
                }
            }
        }
    }
}

fn collect_source_type_names(ty: &TypeDecl, names: &mut HashSet<String>) {
    names.insert(ty.name.clone());
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_source_type_names(nested, names);
        }
    }
}

fn source_declared_call_param_type(java_ty: &JavaType, source_types: &HashSet<String>) -> bool {
    match java_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => source_types.contains(name),
        _ => false,
    }
}

fn refine_usage_call_boundaries(
    usage: &mut MethodUsageFacts,
    call_groups: &HashMap<(String, usize), bool>,
) {
    let is_strict_assertion = |name: &str, arg_count: usize| {
        call_groups
            .get(&(name.to_string(), arg_count))
            .copied()
            .unwrap_or(false)
    };
    for binding in usage.bindings_by_id.values_mut() {
        for use_site in &mut binding.uses {
            if let BindingUse::PassedToCall {
                name,
                arg_count,
                boundary,
                ..
            } = use_site
                && *boundary == CallArgumentBoundary::Unknown
                && is_strict_assertion(name, *arg_count)
            {
                *boundary = CallArgumentBoundary::KnownContentRead;
            }
        }
    }
    for field_use in &mut usage.field_uses {
        if let FieldUse::PassedToCall {
            name,
            arg_count,
            boundary,
            ..
        } = field_use
            && *boundary == CallArgumentBoundary::Unknown
            && is_strict_assertion(name, *arg_count)
        {
            *boundary = CallArgumentBoundary::KnownContentRead;
        }
    }
    for use_site in &mut usage.self_argument_uses {
        if use_site.boundary == CallArgumentBoundary::Unknown
            && is_strict_assertion(&use_site.name, use_site.arg_count)
        {
            use_site.boundary = CallArgumentBoundary::KnownContentRead;
        }
    }
}

fn collect_strict_null_assertion_targets(
    ty: &TypeDecl,
    targets: &mut HashSet<(String, String, usize)>,
) {
    for member in &ty.members {
        match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) if method_is_strict_object_null_assertion(method) => {
                targets.insert((
                    ty.name.clone(),
                    source_method_rust_name(method),
                    method.params.len(),
                ));
            }
            Member::Type(nested) => collect_strict_null_assertion_targets(nested, targets),
            _ => {}
        }
    }
}

fn method_is_strict_object_null_assertion(method: &crate::java_ir::MethodDecl) -> bool {
    let [param] = method.params.as_slice() else {
        return false;
    };
    if !matches!(
        &param.ty,
        JavaType::Named { name, .. } | JavaType::Unknown(name)
            if crate::stdlib::canonical_external_receiver_type_key(name)
                .rsplit('.').next().is_some_and(|simple| simple == "Object")
    ) {
        return false;
    }
    let Some(body) = &method.body else {
        return false;
    };
    let [
        Stmt::If {
            condition,
            then_block,
            else_block,
        },
        rest @ ..,
    ] = body.statements.as_slice()
    else {
        return false;
    };
    else_block.is_none()
        && matches!(condition, Expr::Binary { op: BinaryOp::Eq, left, right }
            if (matches!(left.as_ref(), Expr::Var(name, _) if name == &param.name)
                && matches!(right.as_ref(), Expr::Literal(Literal::Null)))
             || (matches!(right.as_ref(), Expr::Var(name, _) if name == &param.name)
                && matches!(left.as_ref(), Expr::Literal(Literal::Null))))
        && !then_block.statements.is_empty()
        && then_block
            .statements
            .iter()
            .all(|stmt| matches!(stmt, Stmt::Throw(_)))
        && rest.iter().all(|stmt| match stmt {
            Stmt::Return(None) => true,
            Stmt::Return(Some(Expr::Var(name, _))) => name == &param.name,
            _ => false,
        })
}

fn propagate_self_mutability_through_self_calls(facts: &mut UsageFacts) {
    loop {
        let source_methods = facts
            .methods_by_java_key
            .keys()
            .cloned()
            .collect::<HashSet<_>>();
        let mutating_source_methods = facts
            .methods_by_java_key
            .iter()
            .filter_map(|(key, usage)| usage.mutates_self.then(|| key.clone()))
            .collect::<HashSet<_>>();
        let mut mutating_compat_methods = facts
            .methods
            .iter()
            .chain(facts.methods_by_rust_name.iter())
            .filter_map(|(key, usage)| {
                usage
                    .mutates_self
                    .then(|| (key.type_name().to_string(), key.method_name.clone()))
            })
            .collect::<HashSet<_>>();
        mutating_compat_methods.extend(facts.methods_by_java_key.iter().filter_map(
            |(key, usage)| {
                usage
                    .mutates_self
                    .then(|| (key.owner().to_string(), key.java_name().to_string()))
            },
        ));
        let mut changed = false;
        // The owner type is carried by each map's key, so an *unqualified* self
        // call can be identified without a resolved callee. That matters:
        // `resolve_expr_calls` does not descend into lambda bodies, so a call
        // made inside `xs.forEach(x -> take(v))` reaches here with
        // `resolved: None`, and the method that only mutates through a lambda
        // was inferred `&self`
        // ([0033](../claude_audits/done/0033-receiver-mutability-not-propagated-through-lambdas.md)).
        let mut mark = |owner: &str, usage: &mut MethodUsageFacts| {
            if usage.mutates_self {
                return;
            }
            if usage.call_sites.iter().any(|call_site| {
                if !(call_site.receiver_is_self || call_site.receiver_targets_self_field) {
                    return false;
                }
                if let Some(resolved) = &call_site.resolved {
                    if contains_resolved_source_method_key(
                        &mutating_source_methods,
                        resolved,
                        &call_site.name,
                    ) {
                        return true;
                    }
                    // Focused-package analysis can retain both an emitted
                    // declaration owner and its package-qualified summary
                    // owner. Resolution may point at the bodyless/read-only
                    // copy while the equivalent callable slot on the emitted
                    // owner contains the mutating body. Match that exact Java
                    // slot across owner aliases before concluding that a
                    // resolved source target is read-only; retaining the slot
                    // comparison preserves overload separation.
                    if contains_aliased_resolved_source_method_key(
                        &mutating_source_methods,
                        resolved,
                        &call_site.name,
                    ) {
                        return true;
                    }
                    if source_methods
                        .contains(&resolved_source_method_key(resolved, &call_site.name))
                    {
                        return false;
                    }
                    let rust_name = crate::parser::to_snake_case(&call_site.name);
                    if legacy_mutating_method_contains(
                        &mutating_compat_methods,
                        &resolved.declaring_type,
                        &call_site.name,
                    ) || legacy_mutating_method_contains(
                        &mutating_compat_methods,
                        &resolved.declaring_type,
                        &resolved.rust_name,
                    ) || legacy_mutating_method_contains(
                        &mutating_compat_methods,
                        &resolved.declaring_type,
                        &rust_name,
                    ) {
                        return true;
                    }
                }
                if call_site
                    .receiver_type
                    .as_ref()
                    .is_some_and(|receiver_type| {
                        java_type_name_for_usage(receiver_type).is_some_and(|receiver_name| {
                            legacy_mutating_method_contains(
                                &mutating_compat_methods,
                                receiver_name,
                                &call_site.name,
                            )
                        })
                    })
                {
                    return true;
                }
                // Unqualified call naming a mutating method of the enclosing
                // type. This is what an unresolved `take(v)` is.
                call_site.receiver_is_self
                    && mutating_compat_methods
                        .contains(&(owner.to_string(), call_site.name.clone()))
            }) {
                usage.mutates_self = true;
                changed = true;
            }
        };
        for (key, usage) in facts.methods.iter_mut() {
            mark(key.type_name(), usage);
        }
        for (key, usage) in facts.methods_by_rust_name.iter_mut() {
            mark(key.type_name(), usage);
        }
        for (key, usage) in facts.methods_by_java_key.iter_mut() {
            mark(key.owner(), usage);
        }
        if !changed {
            break;
        }
    }
}

fn legacy_mutating_method_contains(
    methods: &HashSet<(String, String)>,
    owner: &str,
    method: &str,
) -> bool {
    let owner_query_ambiguous = legacy_usage_owner_query_is_ambiguous(
        methods
            .iter()
            .filter_map(|(candidate_owner, candidate_method)| {
                (candidate_method == method).then_some(candidate_owner.as_str())
            }),
        owner,
    );
    methods.iter().any(|(candidate_owner, candidate_method)| {
        candidate_method == method
            && legacy_usage_owner_fact_matches(candidate_owner, owner, owner_query_ambiguous)
    })
}

fn legacy_usage_owner_query_is_ambiguous<'a>(
    candidates: impl Iterator<Item = &'a str>,
    query_owner: &str,
) -> bool {
    let query_simple = usage_type_name_simple_segment(query_owner);
    let matches = candidates
        .filter(|candidate| {
            *candidate != query_owner
                && !usage_distinct_qualified_type_owners(candidate, query_owner)
                && usage_type_name_simple_segment(candidate) == query_simple
        })
        .collect::<HashSet<_>>();
    matches.len() > 1
}

fn legacy_usage_owner_fact_matches(
    fact_owner: &str,
    query_owner: &str,
    query_ambiguous: bool,
) -> bool {
    fact_owner == query_owner
        || (!query_ambiguous
            && !usage_distinct_qualified_type_owners(fact_owner, query_owner)
            && usage_type_name_simple_segment(fact_owner)
                == usage_type_name_simple_segment(query_owner))
}

fn usage_type_name_simple_segment(type_name: &str) -> &str {
    type_name
        .rsplit(['.', '$', '_'])
        .next()
        .filter(|segment| !segment.is_empty())
        .unwrap_or(type_name)
}

fn usage_distinct_qualified_type_owners(left: &str, right: &str) -> bool {
    let package_summary_alias = |qualified: &str, emitted: &str| {
        let qualified = qualified.replace(['.', '$'], "_");
        let emitted = emitted.replace(['.', '$'], "_");
        qualified.len() > emitted.len()
            && qualified.ends_with(&emitted)
            && qualified.as_bytes()[qualified.len() - emitted.len() - 1] == b'_'
    };
    if package_summary_alias(left, right) || package_summary_alias(right, left) {
        return false;
    }
    (left.contains('.') || left.contains('$'))
        && (right.contains('.') || right.contains('$'))
        && left != right
}

pub fn build_call_graph(program: &Program) -> CallGraph {
    build_call_graph_with_facts(program, &FactSet::default())
}

pub fn build_call_graph_with_facts(program: &Program, facts: &FactSet) -> CallGraph {
    build_call_graph_with_optional_source_callbacks(program, facts, None)
}

#[cfg(test)]
pub(crate) fn build_call_graph_with_source_callbacks(
    program: &Program,
    facts: &FactSet,
    callbacks: &crate::source_callbacks::SourceCallbackPlan,
) -> CallGraph {
    build_call_graph_with_optional_source_callbacks(program, facts, Some(callbacks))
}

fn build_call_graph_with_optional_source_callbacks(
    program: &Program,
    facts: &FactSet,
    callbacks: Option<&crate::source_callbacks::SourceCallbackPlan>,
) -> CallGraph {
    let source_symbols = crate::resolve::source_symbols_from_program(program);
    build_call_graph_with_source_callback_symbols(program, facts, callbacks, &source_symbols)
}

pub(crate) fn build_call_graph_with_source_callback_symbols(
    program: &Program,
    facts: &FactSet,
    callbacks: Option<&crate::source_callbacks::SourceCallbackPlan>,
    source_symbols: &crate::resolve::SourceSymbols,
) -> CallGraph {
    let mut original_sites = HashSet::new();
    let mut original_anonymous_methods = HashSet::new();
    crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
        if let Expr::Lambda { body, .. } = expr {
            original_sites.insert(SourceLambdaBodyKey::for_lambda(body).domain_key());
        }
        if let Expr::New { body: Some(body), .. } = expr {
            for member in body {
                if let Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) = member {
                    original_anonymous_methods.insert(method as *const crate::java_ir::MethodDecl as usize);
                }
            }
        }
    });
    let constants=crate::source_constant_plan::SourceConstantViews::from_prepared(
        source_symbols.prepared_original_types(), &[program]);
    let mut graph = CallGraph::default();
    graph.initialization = class_initialization_effects::InitializationEffects::build(
        program, facts, &constants, source_symbols.prepared_original_types(),
    );
    for key in graph.initialization.ensures.clone() { graph.nodes.insert(key); }
    class_initialization_effects::install_plan_edges(&mut graph);
    graph.source_lambda_frame = Some(SourceLambdaFrame {
        types_allocation: (program.types.as_ptr() as usize, program.types.len()),
        snapshot: std::sync::Arc::new(program.clone()),
        original_sites,
        original_anonymous_methods,
        anonymous_callables: HashMap::new(),
        callables: HashMap::new(),
    });
    let constructor_owners = crate::constructor_targets::OwnerIndex::new(program);
    graph.constructor_namespace=Some(constructor_owners.namespace());
    for ty in &program.types {
        build_type_call_graph(ty, program, source_symbols, &constructor_owners, &constants, &mut graph, facts, callbacks);
    }
    graph
}

fn analyze_type_usage(
    program: &Program,
    ty: &TypeDecl,
    facts: &mut UsageFacts,
    semantic_facts: &UsageAnalysisContext<'_>,
) {
    let internal_methods = internal_method_names(ty);
    let same_type_method_arg_targets = same_type_method_arg_targets(ty);
    let fallback_return_nullability;
    let source_return_nullability = match semantic_facts.source_return_table(&ty.name) {
        Some(table) => table,
        None => {
            fallback_return_nullability =
                source_return_nullability_by_call_name(ty, semantic_facts);
            &fallback_return_nullability
        }
    };
    let mut field_names = field_names(ty, program);
    let mut field_types = field_types(ty, program);
    for field in
        crate::inherited_members::external_inherited_instance_fields_for_type(ty, semantic_facts)
    {
        for name in [field.field_name(), field.rust_name()] {
            field_names.insert(name.to_string());
            field_types
                .entry(name.to_string())
                .or_insert_with(|| field.field_type().clone());
        }
    }
    let current_super_type = ty.extends.as_deref();
    let source_field_staticness = std::sync::Arc::new(
        semantic_facts
            .source_symbols
            .as_ref()
            .map(|symbols| symbols.source_value_field_staticness(&ty.name))
            .unwrap_or_default(),
    );
    let declared_field_types = std::sync::Arc::new(field_types.clone());
    for member in &ty.members {
        match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                let mut method_facts = MethodUsageFacts::default();
                method_facts.declared_return_type = Some(method.return_type.clone());
                method_facts.raw_origin_context=method.original_type_context.clone();
                method_facts.stored_read_return_origin = method.original_type_context.as_ref().and_then(|i| i.return_at(method.span)).map(|origin| (origin.clone(), method.return_type.clone()));
                method_facts.raw_return_type=method.original_type_context.as_ref().and_then(|index|index.return_at(method.span)).and_then(|origin|crate::erased_reference_storage::physical_type_for_origin(Some(origin),&method.return_type,semantic_facts.facts));
                method_facts.declared_field_types = std::sync::Arc::clone(&declared_field_types);
                method_facts.source_local_slots =
                    crate::null_diagnostic::SourceLocalSlots::for_method(method)
                        .map(std::sync::Arc::new);
                method_facts.source_field_staticness = std::sync::Arc::clone(&source_field_staticness);
                method_facts.same_type_method_arg_targets = same_type_method_arg_targets.clone();
                method_facts.type_params_in_scope =
                    usage_type_params_in_scope(&ty.type_params, &method.type_params);
                let mut type_env =
                    usage_type_env(ty, &method.type_params, &method.type_param_bounds);
                for (index,param) in method.params.iter().enumerate() {
                    if let Some(binding) = &param.binding
                        && let Some(origin) = method.original_type_context.as_ref().and_then(|i| i.parameter_at(method.span, index)) {
                        method_facts.stored_read_binding_origins.insert(binding.clone(), (origin.clone(), param.ty.clone()));
                    }
                    if let Some(binding)=&param.binding && let Some(physical)=semantic_facts.raw_storage.param(&ty.name,&source_method_rust_name(method),index){method_facts.raw_binding_types.insert(binding.clone(),physical);}
                    type_env.insert_param(param.source_name.clone(), param.ty.clone());
                    insert_binding_use_facts(
                        &mut method_facts,
                        param.source_name.clone(),
                        param.binding.clone(),
                        param.ty.clone(),
                    );
                }
                if let Some(body) = &method.body {
                    for stmt in &body.statements {
                        analyze_stmt(
                            stmt,
                            &mut method_facts,
                            &ty.name,
                            current_super_type,
                            Some(&method.return_type),
                            &internal_methods,
                            &field_names,
                            &field_types,
                            semantic_facts,
                            &type_env,
                            &source_return_nullability,
                        );
                    }
                }
                method_facts.callback_value_domains.clear();
                let rust_key = UsageMethodKey::source_method(ty, method);
                let java_key = UsageMethodKey::legacy_java_name_source_method(ty, method);
                facts
                    .methods_by_rust_name
                    .insert(rust_key, method_facts.clone());
                let rust_key = UsageMethodKey::source_method(ty, method);
                facts.methods.insert(rust_key, method_facts.clone());
                let canonical_java_key =
                    JavaCallableKey::source_method_in_program(program, ty, method);
                let declaration_java_key = JavaCallableKey::source_method_for_type(ty, method);
                facts
                    .methods_by_java_key
                    .insert(canonical_java_key.clone(), method_facts.clone());
                // Most declaration consumers hold `&TypeDecl`, whose name is
                // simple for an ordinary packaged compilation unit because the
                // package lives on `Program`. Keep that declaration-local key
                // alongside the package-qualified identity. Batch programs
                // qualify colliding peers in `TypeDecl::name`, so this does not
                // collapse `a.Item` and `b.Item` back onto `Item`.
                if declaration_java_key != canonical_java_key {
                    facts
                        .methods_by_java_key
                        .insert(declaration_java_key, method_facts.clone());
                }
                facts.methods.insert(java_key, method_facts);
            }
            Member::Constructor(ctor) => {
                let mut ctor_facts = MethodUsageFacts::default();
                ctor_facts.raw_origin_context=ctor.original_type_context.clone();
                ctor_facts.declared_field_types = std::sync::Arc::clone(&declared_field_types);
                ctor_facts.source_field_staticness = std::sync::Arc::clone(&source_field_staticness);
                ctor_facts.same_type_method_arg_targets = same_type_method_arg_targets.clone();
                ctor_facts.type_params_in_scope =
                    usage_type_params_in_scope(&ty.type_params, &ctor.type_params);
                let mut type_env = usage_type_env(ty, &ctor.type_params, &ctor.type_param_bounds);
                for (index,param) in ctor.params.iter().enumerate() {
                    if let Some(binding) = &param.binding
                        && let Some(origin) = ctor.original_type_context.as_ref().and_then(|i| i.parameter_at(ctor.span, index)) {
                        ctor_facts.stored_read_binding_origins.insert(binding.clone(), (origin.clone(), param.ty.clone()));
                    }
                    if let Some(binding)=&param.binding && let Some(physical)=semantic_facts.raw_storage.constructor_param(&ty.name,ctor.rust_name.as_deref().unwrap_or("new"),index){ctor_facts.raw_binding_types.insert(binding.clone(),physical);}
                    type_env.insert_param(param.source_name.clone(), param.ty.clone());
                    insert_binding_use_facts(
                        &mut ctor_facts,
                        param.source_name.clone(),
                        param.binding.clone(),
                        param.ty.clone(),
                    );
                }
                if let Some(body) = &ctor.body {
                    for stmt in &body.statements {
                        analyze_stmt(
                            stmt,
                            &mut ctor_facts,
                            &ty.name,
                            current_super_type,
                            None,
                            &internal_methods,
                            &field_names,
                            &field_types,
                            semantic_facts,
                            &type_env,
                            &source_return_nullability,
                        );
                    }
                }
                ctor_facts.callback_value_domains.clear();
                facts.constructors.insert(
                    UsageConstructorKey::source_constructor(ty, ctor),
                    ctor_facts,
                );
            }
            Member::Field(field) => {
                if let Some(initializer) = &field.initializer {
                    let mut initializer_facts = MethodUsageFacts::default();
                    initializer_facts.declared_field_types =
                        std::sync::Arc::clone(&declared_field_types);
                    initializer_facts.source_field_staticness =
                        std::sync::Arc::clone(&source_field_staticness);
                    initializer_facts.same_type_method_arg_targets =
                        same_type_method_arg_targets.clone();
                    initializer_facts.type_params_in_scope = ty.type_params.clone();
                    let type_env = usage_type_env(ty, &[], &[]);
                    record_native_value_domain_storage(
                        initializer,
                        NativeCollectionStorageSlot {
                            root: NativeCollectionStorageRoot::Origin(
                                CollectionArgumentOrigin::Field {
                                    owner: ty.name.clone(),
                                    name: field.name.clone(),
                                },
                            ),
                            path: vec![],
                            ty: field.ty.clone(),
                            root_ty: field.ty.clone(),
                        },
                        &mut initializer_facts,
                        &ty.name,
                        &type_env,
                        semantic_facts,
                    );
                    analyze_expr(
                        initializer,
                        &mut initializer_facts,
                        &ty.name,
                        current_super_type,
                        &internal_methods,
                        &field_names,
                        &field_types,
                        semantic_facts,
                        &type_env,
                        &source_return_nullability,
                    );
                    initializer_facts.callback_value_domains.clear();
                    facts.field_initializers.insert(
                        crate::signature::FieldKey::source_field(ty, field),
                        initializer_facts,
                    );
                }
            }
            Member::Type(nested) => analyze_type_usage(program, nested, facts, semantic_facts),
            _ => {}
        }
    }
}

fn same_type_method_arg_targets(ty: &TypeDecl) -> HashMap<(String, usize), Option<Vec<JavaType>>> {
    let mut targets = HashMap::new();
    for member in &ty.members {
        let (Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })) = member else {
            continue;
        };
        let key = (method.name.clone(), method.params.len());
        let value = method
            .params
            .iter()
            .map(|param| param.ty.clone())
            .collect::<Vec<_>>();
        targets
            .entry(key)
            .and_modify(|existing| *existing = None)
            .or_insert(Some(value));
    }
    targets
}

fn usage_type_env(
    ty: &TypeDecl,
    member_type_params: &[String],
    member_type_param_bounds: &[Option<JavaType>],
) -> TypeEnv {
    let mut env = TypeEnv::new();
    insert_usage_type_param_bounds(&mut env, &ty.type_params, &ty.type_param_bounds);
    insert_usage_type_param_bounds(&mut env, member_type_params, member_type_param_bounds);
    env
}

fn usage_type_params_in_scope(
    type_params: &[String],
    member_type_params: &[String],
) -> Vec<String> {
    let mut scope = type_params.to_vec();
    scope.extend(member_type_params.iter().cloned());
    scope
}

fn insert_usage_type_param_bounds(
    env: &mut TypeEnv,
    type_params: &[String],
    type_param_bounds: &[Option<JavaType>],
) {
    for (name, bound) in type_params.iter().zip(type_param_bounds.iter()) {
        if let Some(bound) = bound {
            env.insert_type_param_bound(name.clone(), bound.clone());
        }
    }
}

fn build_type_call_graph(
    ty: &TypeDecl,
    program: &Program,
    source_symbols: &crate::resolve::SourceSymbols,
    constructor_owners: &crate::constructor_targets::OwnerIndex<'_>,
    constants: &crate::source_constant_plan::SourceConstantViews<'_>,
    graph: &mut CallGraph,
    facts: &FactSet,
    callbacks: Option<&crate::source_callbacks::SourceCallbackPlan>,
) {
    let internal_methods = all_method_names(ty);
    let callable_env = |params: &[Param], type_params: &[String], bounds: &[Option<JavaType>]| {
        let mut env = usage_type_env(ty, type_params, bounds);
        for (name, java_ty) in field_types(ty, program) {
            env.insert_field(name, java_ty);
        }
        for param in params {
            env.insert_local(param.name.clone(), param.ty.clone());
            env.insert_local(param.source_name.clone(), param.ty.clone());
        }
        for import in &program.imports {
            if !import.is_static
                && !import.is_wildcard
                && let Some(leaf) = import.path.rsplit('.').next()
            {
                env.insert_static_type_alias(leaf, import.path.clone());
            }
        }
        env
    };
    for member in &ty.members {
        match member {
            Member::Field(field) => {
                if let Some(initializer) = &field.initializer {
                    let owner = CallableKey::FieldInitializer {
                        type_name: JavaOwnerKey::source_type(ty),
                        field_name: field.name.clone(),
                    };
                    let mut context = CallGraphBuildContext::new(
                        ty.name.clone(),
                        internal_methods.clone(),
                        owner,
                        program,
                        source_symbols,
                        constructor_owners,
                        constants,
                        callable_env(&[], &[], &[]),
                    );
                    context.source_callbacks = callbacks;
                    // Register a source SAM's deferred contract first, then
                    // visit the original initializer under the SAME consumed
                    // set. Native lambdas gain real deferred source keys;
                    // source SAMs are not registered twice. Factory/qualifier
                    // calls remain immediate initializer effects.
                    collect_source_functional_value_contract(
                        &field.ty,
                        initializer,
                        graph,
                        &mut context,
                        facts,
                    );
                    collect_call_graph_edges_from_expr(initializer, graph, &mut context, facts);
                }
            }
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                let caller = CallableKey::source_method_for_type(ty, method);
                graph.nodes.insert(caller.clone());
                if method.modifiers.contains(&Modifier::Static) && !crate::class_initialization::is_initializer(method) {
                    class_initialization_effects::record_entry(&ty.name,&caller,graph);
                }
                if let Some(body) = &method.body {
                    let mut context = CallGraphBuildContext::new(
                        ty.name.clone(),
                        internal_methods.clone(),
                        caller,
                        program,
                        source_symbols,
                        constructor_owners,
                        constants,
                        callable_env(
                            &method.params,
                            &method.type_params,
                            &method.type_param_bounds,
                        ),
                    );
                    context.source_callbacks = callbacks;
                    context.return_type = Some(method.return_type.clone());
                    for (index, param) in method.params.iter().enumerate() {
                        if callbacks.is_some_and(|plan| plan.is_inline(ty, method, index)) {
                            let key = CallableKey::CallbackParameter {
                                owner: Box::new(context.current_callable.clone()),
                                index,
                            };
                            graph.nodes.insert(key.clone());
                            for name in [&param.name, &param.source_name] {
                                context
                                    .callback_parameters
                                    .insert(name.clone(), (key.clone(), param.ty.clone()));
                            }
                        }
                    }
                    if crate::class_initialization::is_initializer(method) {
                        for (ordinal,statement) in body.statements.iter().enumerate() {
                            if !class_initialization_effects::record_initializer_field(ty,ordinal,statement,graph,&context) {
                                collect_call_graph_edges_from_stmt(statement,graph,&mut context,facts);
                            }
                            context.type_env.learn_stmt(statement);
                        }
                    } else { collect_call_graph_edges_from_block(body, graph, &mut context, facts); }
                }
            }
            Member::Constructor(ctor) => {
                let caller = CallableKey::source_constructor_for_type(ty, ctor);
                graph.nodes.insert(caller.clone());
                class_initialization_effects::record_entry(&ty.name,&caller,graph);
                // A direct-super constructor executes these real initializer
                // phases; a this-delegating frame reaches them through its
                // selected target, never a second execution/analysis edge.
                let delegates_this = ctor.body.as_ref().and_then(|b| b.statements.first())
                    .is_some_and(|stmt| matches!(stmt, Stmt::ConstructorInvocation {
                        kind: crate::java_ir::ConstructorInvocationKind::This, ..
                    }));
                if !delegates_this {
                    for callee in ty.members.iter().filter_map(|member| match member {
                        Member::InstanceInitializer(init) => Some(CallableKey::source_method_for_type(ty, init.analysis_frame())),
                        Member::Field(field) if !field.modifiers.contains(&Modifier::Static) && field.initializer.is_some() => Some(CallableKey::FieldInitializer {
                            type_name: JavaOwnerKey::source_type(ty), field_name: field.name.clone(),
                        }),
                        _ => None,
                    }) {
                        graph.nodes.insert(callee.clone());
                        graph.edges.push(CallGraphEdge { caller: caller.clone(), callee, kind: CallGraphEdgeKind::DirectMethodCall });
                    }
                }
                if !ctor.body.as_ref().and_then(|body| body.statements.first())
                    .is_some_and(|stmt| matches!(stmt, Stmt::ConstructorInvocation { .. })) {
                    add_default_super_constructor_edges(ty, &caller, constructor_owners, graph);
                }
                if let Some(body) = &ctor.body {
                    let mut context = CallGraphBuildContext::new(
                        ty.name.clone(),
                        internal_methods.clone(),
                        caller,
                        program,
                        source_symbols,
                        constructor_owners,
                        constants,
                        callable_env(&ctor.params, &ctor.type_params, &ctor.type_param_bounds),
                    );
                    context.source_callbacks = callbacks;
                    collect_call_graph_edges_from_block(body, graph, &mut context, facts);
                }
            }
            Member::Type(nested) => {
                build_type_call_graph(nested, program, source_symbols, constructor_owners, constants, graph, facts, callbacks)
            }
            _ => {}
        }
    }
    if !ty.members.iter().any(|m| matches!(m, Member::Constructor(_))) {
        let caller = CallableKey::constructor_identity(ty.name.clone(), "new");
        if crate::constructor_targets::admits_implicit(ty) {
            graph.nodes.insert(caller.clone());
            class_initialization_effects::record_entry(&ty.name,&caller,graph);
            add_default_super_constructor_edges(ty, &caller, constructor_owners, graph);
        }
        for callee in ty.members.iter().filter_map(|member| match member {
            Member::InstanceInitializer(init) => Some(CallableKey::source_method_for_type(ty, init.analysis_frame())),
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static) && field.initializer.is_some() => Some(CallableKey::FieldInitializer {
                type_name: JavaOwnerKey::source_type(ty), field_name: field.name.clone(),
            }),
            _ => None,
        }) {
            graph.nodes.insert(caller.clone()); graph.nodes.insert(callee.clone());
            graph.edges.push(CallGraphEdge { caller: caller.clone(), callee, kind: CallGraphEdgeKind::DirectMethodCall });
        }
    }

}

#[derive(Clone)]
struct CallGraphBuildContext<'a> {
    current_type: String,
    internal_methods: HashSet<String>,
    current_callable: CallableKey,
    program: &'a Program,
    source_symbols: &'a crate::resolve::SourceSymbols,
    constructor_owners: &'a crate::constructor_targets::OwnerIndex<'a>,
    constants: &'a crate::source_constant_plan::SourceConstantViews<'a>,
    source_callbacks: Option<&'a crate::source_callbacks::SourceCallbackPlan>,
    callback_parameters: HashMap<String, (CallableKey, JavaType)>,
    return_type: Option<JavaType>,
    type_env: TypeEnv,
    consumed_callback_bodies: HashSet<SourceLambdaBodyKey>,
    anonymous_super_type: Option<&'a TypeDecl>,
    anonymous_method_param_types: HashMap<String, JavaType>,
    anonymous_member_methods: std::sync::Arc<Vec<(&'a crate::java_ir::MethodDecl, CallableKey)>>,
    next_lambda_ordinal: usize,
    next_anonymous_ordinal: usize,
    handled_catch_types: Vec<JavaType>,
}

impl<'a> CallGraphBuildContext<'a> {
    fn new(
        current_type: String,
        internal_methods: HashSet<String>,
        current_callable: CallableKey,
        program: &'a Program,
        source_symbols: &'a crate::resolve::SourceSymbols,
        constructor_owners: &'a crate::constructor_targets::OwnerIndex<'a>,
        constants: &'a crate::source_constant_plan::SourceConstantViews<'a>,
        type_env: TypeEnv,
    ) -> Self {
        Self {
            current_type,
            internal_methods,
            current_callable,
            program,
            source_symbols,
            constructor_owners,
            constants,
            source_callbacks: None,
            callback_parameters: HashMap::new(),
            return_type: None,
            type_env,
            consumed_callback_bodies: HashSet::new(),
            anonymous_super_type: None,
            anonymous_method_param_types: HashMap::new(),
            anonymous_member_methods: Default::default(),
            next_lambda_ordinal: 0,
            next_anonymous_ordinal: 0,
            handled_catch_types: Vec::new(),
        }
    }

    fn child_for(&self, current_callable: CallableKey) -> Self {
        Self {
            current_type: self.current_type.clone(),
            internal_methods: self.internal_methods.clone(),
            current_callable,
            program: self.program,
            source_symbols: self.source_symbols,
            constructor_owners: self.constructor_owners,
            constants: self.constants,
            source_callbacks: self.source_callbacks,
            callback_parameters: self.callback_parameters.clone(),
            return_type: None,
            type_env: self.type_env.clone(),
            consumed_callback_bodies: self.consumed_callback_bodies.clone(),
            anonymous_super_type: self.anonymous_super_type,
            anonymous_method_param_types: self.anonymous_method_param_types.clone(),
            anonymous_member_methods: self.anonymous_member_methods.clone(),
            next_lambda_ordinal: 0,
            next_anonymous_ordinal: 0,
            handled_catch_types: Vec::new(),
        }
    }

    fn with_handled_exception_boundary(&self, catches: &[crate::java_ir::CatchClause]) -> Self {
        let mut context = self.clone();
        for catch in catches {
            for catch_ty in &catch.types {
                if !context.handled_catch_types.contains(catch_ty) {
                    context.handled_catch_types.push(catch_ty.clone());
                }
            }
        }
        context
    }

    fn in_handled_exception_boundary(&self) -> bool {
        !self.handled_catch_types.is_empty()
    }

    fn next_lambda(&mut self) -> CallableKey {
        let ordinal = self.next_lambda_ordinal;
        self.next_lambda_ordinal += 1;
        CallableKey::Lambda {
            owner: Box::new(self.current_callable.clone()),
            ordinal,
        }
    }

    fn next_anonymous_method(&mut self, method_name: String) -> CallableKey {
        let ordinal = self.next_anonymous_ordinal;
        self.next_anonymous_ordinal += 1;
        CallableKey::AnonymousMethod {
            owner: Box::new(self.current_callable.clone()),
            ordinal,
            method_name,
        }
    }
}

/// Identity in the immutable source AST, not structural equality: two lambdas
/// with identical text still have distinct lexical captures and callables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SourceLambdaBodyKey {
    Expr(*const Expr),
    Block(*const Block),
}

impl SourceLambdaBodyKey {
    fn domain_key(self) -> (u8, usize) {
        match self {
            Self::Expr(expr) => (0, expr as usize),
            Self::Block(block) => (1, block as usize),
        }
    }
    fn for_lambda(body: &LambdaBody) -> Self {
        match body {
            LambdaBody::Expr(expr) => Self::Expr(expr.as_ref()),
            LambdaBody::Block(block) => Self::Block(block),
        }
    }
}

fn all_method_names(ty: &TypeDecl) -> HashSet<String> {
    ty.members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => Some(method.name.clone()),
            _ => None,
        })
        .collect()
}

fn collect_call_graph_edges_from_block(
    block: &Block,
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    let outer_types = context.type_env.clone();
    for stmt in &block.statements {
        collect_call_graph_edges_from_stmt(stmt, graph, context, facts);
        context.type_env.learn_stmt(stmt);
    }
    context.type_env = outer_types;
}

fn collect_call_graph_edges_from_stmt(
    stmt: &Stmt,
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    match stmt {
        Stmt::VarDecl {
            ty, initializer, ..
        } => {
            if let Some(initializer) = initializer {
                collect_source_functional_value_contract(ty, initializer, graph, context, facts);
                collect_call_graph_edges_from_expr(initializer, graph, context, facts);
            }
        }
        Stmt::Assign { target, value } => {
            if callback_value_needs_contract(value) {
                let ty = crate::types::infer_expr_type(target, &context.type_env);
                collect_source_functional_value_contract(&ty, value, graph, context, facts);
            }
            collect_call_graph_edges_from_expr(target, graph, context, facts);
            collect_call_graph_edges_from_expr(value, graph, context, facts);
        }
        Stmt::Return(Some(expr)) => {
            if let Some(ty) = context.return_type.clone() {
                collect_source_functional_value_contract(&ty, expr, graph, context, facts);
            }
            collect_call_graph_edges_from_expr(expr, graph, context, facts);
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => {
            collect_call_graph_edges_from_expr(expr, graph, context, facts);
        }
        Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            collect_call_graph_edges_from_expr(condition, graph, context, facts);
            collect_call_graph_edges_from_block(then_block, graph, context, facts);
            if let Some(else_block) = else_block {
                collect_call_graph_edges_from_block(else_block, graph, context, facts);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            collect_call_graph_edges_from_expr(condition, graph, context, facts);
            collect_call_graph_edges_from_block(body, graph, context, facts);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                collect_call_graph_edges_from_stmt(stmt, graph, context, facts);
            }
            if let Some(condition) = condition {
                collect_call_graph_edges_from_expr(condition, graph, context, facts);
            }
            for expr in update {
                collect_call_graph_edges_from_expr(expr, graph, context, facts);
            }
            collect_call_graph_edges_from_block(body, graph, context, facts);
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            collect_call_graph_edges_from_expr(iterable, graph, context, facts);
            if let Some(plan) = crate::call_plan::plan_enhanced_for_iterator(
                iterable,
                &context.type_env,
                &context.current_type,
                context.source_symbols,
                facts,
            ) {
                if let Expr::Call {
                    receiver,
                    name,
                    args,
                    resolved,
                    ..
                } = &plan.call
                {
                    let (callee, kind) = call_graph_method_target(
                        receiver.as_deref(),
                        name,
                        args,
                        resolved,
                        context,
                        facts,
                    );
                    add_call_graph_edge(graph, context, callee, kind, facts);
                }
                for operation in crate::stdlib::IteratorProtocolOperation::ALL {
                    add_call_graph_edge(
                        graph,
                        context,
                        CallableKey::external_method(
                            Some("Iterator"),
                            operation.checked_method(),
                            0,
                        ),
                        CallGraphEdgeKind::UnresolvedExternalMethodCall,
                        facts,
                    );
                }
            }
            collect_call_graph_edges_from_block(body, graph, context, facts);
        }
        Stmt::Switch { selector, cases } => {
            collect_call_graph_edges_from_expr(selector, graph, context, facts);
            for case in cases {
                for stmt in &case.statements {
                    collect_call_graph_edges_from_stmt(stmt, graph, context, facts);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            let outer_types = context.type_env.clone();
            let outer_handled = context.handled_catch_types.clone();
            if catch_clauses_do_not_rethrow_checked_exceptions(catches, facts) {
                for catch in catches {
                    for ty in &catch.types {
                        if !context.handled_catch_types.contains(ty) {
                            context.handled_catch_types.push(ty.clone());
                        }
                    }
                }
            }
            for resource in resources {
                collect_call_graph_edges_from_stmt(resource, graph, context, facts);
                context.type_env.learn_stmt(resource);
            }
            collect_call_graph_edges_from_block(body, graph, context, facts);
            // Synthetic close has no callbacks or identity-bearing expression
            // nodes. The persistent graph stores owned callable identities,
            // never this temporary Expr address. Resource declaration binding
            // identity remains the authoritative site in usage/liveness.
            for resource in resources.iter().rev() {
                if let Stmt::VarDecl { name, .. } = resource {
                    let close = Expr::Call { origin: Default::default(),
                        type_args: Vec::new(), receiver: Some(Box::new(Expr::Var(name.clone(), Default::default()))),
                        name: "close".to_string(), args: Vec::new(), resolved: None,
                    };
                    collect_call_graph_edges_from_expr(&close, graph, context, facts);
                }
            }
            context.type_env = outer_types;
            context.handled_catch_types = outer_handled;
            for catch in catches {
                collect_call_graph_edges_from_block(&catch.body, graph, context, facts);
            }
            if let Some(finally_block) = finally_block {
                collect_call_graph_edges_from_block(finally_block, graph, context, facts);
            }
        }
        Stmt::ConstructorInvocation {
            kind,
            args,
            resolved,
        } => {
            let edge_kind = match kind {
                ConstructorInvocationKind::This => CallGraphEdgeKind::ConstructorDelegationThis,
                ConstructorInvocationKind::Super => CallGraphEdgeKind::ConstructorDelegationSuper,
            };
            let callees = if let Some(resolved) = resolved {
                resolved_constructor_call_graph_keys(resolved, context)
            } else {
                let current = context.constructor_owners.exact(&context.current_type);
                let owner = match kind {
                    ConstructorInvocationKind::This => current,
                    ConstructorInvocationKind::Super => current.and_then(|owner| context.constructor_owners.parent(owner)),
                };
                let targets = owner.map(|owner| crate::constructor_targets::targets_in_owner(owner, None, args.len())).unwrap_or_default();
                if targets.is_empty() { vec![CallableKey::external_constructor(match kind {
                    ConstructorInvocationKind::This => "this",
                    ConstructorInvocationKind::Super => current.and_then(|owner|context.constructor_owners.external_parent_name(owner)).unwrap_or("super"),
                }, args.len())] } else { targets.into_iter().map(constructor_target_key).collect() }
            };
            for callee in callees { add_call_graph_edge(graph, context, callee, edge_kind.clone(), facts); }
            if let Some(resolved) = resolved {
                collect_source_constructor_callback_arguments(
                    resolved, args, graph, context, facts,
                );
            }
            for arg in args {
                collect_call_graph_edges_from_expr(arg, graph, context, facts);
            }
        }
        Stmt::LocalType(ty) => build_type_call_graph(
            ty,
            context.program,
            context.source_symbols,
            context.constructor_owners,
            context.constants,
            graph,
            facts,
            context.source_callbacks,
        ),
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            collect_call_graph_edges_from_block(block, graph, context, facts)
        }
    }
}

/// Connect actual callback bodies to the declaring formal contract. Merely
/// constructing a callback does not execute it: the invocation edge is added
/// separately where the formal's SAM is called.
fn collect_source_callback_arguments(
    call: &ResolvedCall,
    args: &[Expr],
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    let Some((owner, method)) = crate::java_signature::resolved_source_method_decl(
        context.program,
        &context.current_type,
        call,
    ) else {
        return;
    };
    for (index, (argument, param)) in args.iter().zip(&method.params).enumerate() {
        let ty = call.arg_target_types.get(index).unwrap_or(&param.ty);
        let source_sam = context.source_symbols.source_functional_interface_call(ty);
        if source_sam.is_none()
            && !context
                .source_callbacks
                .is_some_and(|callbacks| callbacks.is_inline(owner, method, index))
        {
            continue;
        }
        let JavaType::Named {
            name,
            args: type_args,
        } = ty
        else {
            continue;
        };
        let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
        let shape = crate::stdlib::functional_interface_shape(&canonical);
        let (formal, inputs, body_edge) = if let Some(source_sam) = &source_sam {
            (
                resolved_method_call_graph_key(source_sam, context),
                source_sam.arg_target_types.clone(),
                CallGraphEdgeKind::CallbackContractEquality,
            )
        } else {
            let Some(inputs) = shape
                .as_ref()
                .and_then(|shape| shape.input_types(type_args))
            else {
                continue;
            };
            (
                CallableKey::CallbackParameter {
                    owner: Box::new(CallableKey::source_method_for_type(owner, method)),
                    index,
                },
                inputs,
                CallGraphEdgeKind::LambdaBody,
            )
        };
        let result = source_sam.as_ref().map(|call| call.return_type.clone())
            .or_else(|| shape.as_ref().and_then(|shape| shape.return_type(type_args)));
        let contract = context.child_for(formal.clone());
        match argument {
            Expr::Var(name, _) if context.callback_parameters.contains_key(name) => {
                if let Some((source, _)) = context.callback_parameters.get(name) {
                    add_call_graph_edge(
                        graph,
                        &contract,
                        source.clone(),
                        CallGraphEdgeKind::CallbackContractEquality,
                        facts,
                    );
                }
            }
            Expr::Lambda { .. } | Expr::MethodReference { .. } | Expr::Cast { .. }
                if callback_value_needs_contract(argument) =>
            {
                collect_typed_callback_body(
                    argument,
                    formal,
                    inputs,
                    result,
                    body_edge,
                    graph,
                    context,
                    facts,
                );
            }
            Expr::Ternary { .. } if source_sam.is_some() => {
                collect_typed_callback_body(
                    argument,
                    formal,
                    inputs,
                    result,
                    body_edge,
                    graph,
                    context,
                    facts,
                );
            }
            _ => {
                // An existing native functional value has the checked SAM
                // ABI regardless of which lambda/source object produced it.
                // Link its invocation effect to the formal, not to argument
                // evaluation: unused and lazy callbacks must stay lazy.
                if source_sam.is_none()
                    && let Some(shape) = shape.as_ref()
                    && crate::effective_facts::EffectiveFacts::new(facts)
                        .native_functional_carrier(ty)
                        .is_some()
                {
                    add_call_graph_edge(
                        graph,
                        &contract,
                        CallableKey::external_method(
                            Some(name),
                            shape.result_method_name(),
                            inputs.len(),
                        ),
                        CallGraphEdgeKind::UnresolvedExternalMethodCall,
                        facts,
                    );
                }
            }
        }
    }
}

/// A returned/stored source SAM has the same invocation contract as a callback
/// argument. Register its typed body before generic expression traversal so
/// creation is not mistaken for execution and all adapters share one Result ABI.
fn collect_source_functional_value_contract(
    ty: &JavaType,
    expr: &Expr,
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    if !callback_value_needs_contract(expr) {
        return;
    }
    let (ty, expr) = match expr {
        Expr::Cast { ty, expr, .. }
            if context
                .source_symbols
                .source_functional_interface_call(ty)
                .is_some() =>
        {
            (ty, expr.as_ref())
        }
        _ => (ty, expr),
    };
    let Some(sam) = context.source_symbols.source_functional_interface_call(ty) else {
        return;
    };
    collect_typed_callback_body(
        expr,
        resolved_method_call_graph_key(&sam, context),
        sam.arg_target_types.clone(),
        Some(sam.return_type.clone()),
        CallGraphEdgeKind::CallbackContractEquality,
        graph,
        context,
        facts,
    );
}

/// Constructor formals retain source SAMs just like fields and ordinary
/// method arguments. Creation does not invoke the callback: only its SAM
/// descriptor is linked to the typed body here.
fn collect_source_constructor_callback_arguments(
    constructor: &crate::java_ir::ResolvedConstructor,
    args: &[Expr],
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    for (argument, param) in args.iter().zip(&constructor.params) {
        collect_source_functional_value_contract(&param.ty, argument, graph, context, facts);
    }
}

fn callback_value_needs_contract(expr: &Expr) -> bool {
    match expr {
        Expr::Lambda { .. } | Expr::MethodReference { .. } => true,
        Expr::Cast { ty, expr, .. } if !matches!(ty, JavaType::Primitive(_) | JavaType::Void) => {
            callback_value_needs_contract(expr)
        }
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => callback_value_needs_contract(then_expr) || callback_value_needs_contract(else_expr),
        _ => false,
    }
}

/// Selected argument evidence already accounts for expanded varargs, generic
/// substitutions and source precedence. Declaration parameter zips do not.
fn reference_arguments_may_unbox(coercions: &[crate::java_ir::JavaCoercionEvidence]) -> bool {
    coercions.iter().any(|coercion| {
        coercion.kind == crate::java_ir::JavaCoercionKind::Unboxing
    })
}

/// Result adaptation is not part of ResolvedCall.arg_coercions. Compare the
/// selected return type with the nominal target SAM descriptor, admitting only
/// a known platform wrapper rather than a source type sharing its simple name.
fn reference_result_may_unbox(
    actual: &JavaType,
    result: Option<&JavaType>,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    let actual = crate::types::optional_element_type(actual)
        .unwrap_or_else(|| actual.clone());
    matches!(result, Some(JavaType::Primitive(_)))
        && matches!(&actual, JavaType::Named { name, args }
            if args.is_empty()
                && !crate::call_plan::java_type_owner_is_parsed_source(name, types, facts)
                && crate::stdlib::boxed_primitive_type(
                    &crate::stdlib::canonical_external_receiver_type_key(name),
                ).is_some())
}

fn callback_cast_descriptor(
    ty: &JavaType,
    context: &CallGraphBuildContext<'_>,
    facts: &FactSet,
) -> Option<(Vec<JavaType>, JavaType)> {
    if let Some(call) = context.source_symbols.source_functional_interface_call(ty) {
        return Some((call.arg_target_types, call.return_type));
    }
    let JavaType::Named { args, .. } = ty else {
        return None;
    };
    let sam = crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(ty)?;
    Some((sam.input_types(args)?, sam.return_type(args)?))
}

fn collect_typed_callback_body(
    expr: &Expr,
    formal: CallableKey,
    inputs: Vec<JavaType>,
    result: Option<JavaType>,
    body_edge: CallGraphEdgeKind,
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    if !callback_value_needs_contract(expr) {
        return;
    }
    let contract = context.child_for(formal.clone());
    match expr {
        Expr::Lambda { params, body, ..} if params.len() == inputs.len() => {
            if !context
                .consumed_callback_bodies
                .insert(SourceLambdaBodyKey::for_lambda(body))
            {
                return;
            }
            collect_typed_callback_lambda(
                params, body, formal, inputs, result, body_edge, graph, context, facts,
            );
        }
        Expr::MethodReference {
            target,
            method,
            receiver,
         ..} => {
            // Array allocation and length unboxing are invocation effects,
            // never effects of evaluating the constructor-reference value.
            if method == "new" && target.trim_end().ends_with("[]") {
                graph.callback_adapter_throws.insert(formal.clone());
                context.consumed_callback_bodies.insert(SourceLambdaBodyKey::Expr(expr));
                return;
            }
            if method == "new"
                && let Some(call) = context
                    .source_symbols
                    .constructor_reference_with_input_types(
                        target,
                        &inputs,
                        &context.current_type,
                        &context.type_env,
                        facts,
                    )
            {
                if reference_arguments_may_unbox(&call.arg_coercions) {
                    graph.callback_adapter_throws.insert(formal.clone());
                }
                for callee in resolved_constructor_call_graph_keys(&call, context) {
                    add_call_graph_edge(graph, &contract, callee, CallGraphEdgeKind::ConstructorCall, facts);
                }
                if let Some(owner)=context.constructor_owners.exact(&call.declaring_type) {
                    class_initialization_effects::record_owner(&owner.name,graph,&contract,facts);
                }
                context
                    .consumed_callback_bodies
                    .insert(SourceLambdaBodyKey::Expr(expr));
                return;
            }
            if let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
                target,
                receiver.as_deref(),
                method,
                &inputs,
                &context.current_type,
                context.source_symbols,
                &context.type_env,
                facts,
            ) {
                let unbound = crate::resolve::source_method_reference_receiver_is_input(
                    target, receiver.as_deref(), &call,
                    context.source_symbols, &context.type_env,
                );
                let may_unbox = reference_arguments_may_unbox(&call.arg_coercions)
                    || reference_result_may_unbox(
                        &call.return_type, result.as_ref(), &context.type_env, facts,
                    );
                if unbound || may_unbox {
                    // Java invocation adaptations can throw even when the
                    // referenced method body is infallible. Keep that effect
                    // on the SAM adapter rather than changing its target.
                    graph.callback_adapter_throws.insert(formal.clone());
                }
                // Only the adapter shares the SAM contract. An infallible
                // referenced method need not acquire a fallible signature.
                add_call_graph_edge(
                    graph,
                    &contract,
                    resolved_method_call_graph_key(&call, context),
                    CallGraphEdgeKind::DirectMethodCall,
                    facts,
                );
                if call.kind==crate::java_ir::CallKind::Static
                    && let Some(owner)=context.constructor_owners.exact(&call.declaring_type) {
                    class_initialization_effects::record_owner(&owner.name,graph,&contract,facts);
                }
                context
                    .consumed_callback_bodies
                    .insert(SourceLambdaBodyKey::Expr(expr));
            } else if let Some(Expr::Lambda { params, body, ..}) =
                crate::resolve::native_method_reference_lambda_with_receiver(
                    target,
                    receiver.as_deref(),
                    method,
                    &inputs,
                    context.source_symbols,
                    &context.type_env,
                    facts,
                    &facts.external_lookup_index(),
                )
            {
                context
                    .consumed_callback_bodies
                    .insert(SourceLambdaBodyKey::Expr(expr));
                // Synthetic adapters do not have immutable-source pointer
                // identities. Register the original reference only; sharing
                // a freed temporary lambda address would merge callbacks.
                collect_typed_callback_lambda(
                    &params, &body, formal, inputs, result, body_edge, graph, context, facts,
                );
            }
        }
        Expr::Cast { ty, expr, .. } if !matches!(ty, JavaType::Primitive(_) | JavaType::Void) => {
            // The cast supplies the Java selection descriptor even when the
            // outer formal has a wider wildcard input. Invocation still uses
            // the same declaration-scoped callback effect contract.
            let (inputs, result) = callback_cast_descriptor(ty, context, facts)
                .map(|(inputs, result)| (inputs, Some(result)))
                .unwrap_or((inputs, result));
            collect_typed_callback_body(
                expr, formal, inputs, result, body_edge, graph, context, facts,
            );
        }
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            collect_typed_callback_body(
                then_expr,
                formal.clone(),
                inputs.clone(),
                result.clone(),
                body_edge,
                graph,
                context,
                facts,
            );
            collect_typed_callback_body(
                else_expr, formal, inputs, result, body_edge, graph, context, facts,
            );
        }
        _ => {}
    }
}

fn collect_typed_callback_lambda(
    params: &[crate::java_ir::LambdaParam],
    body: &LambdaBody,
    formal: CallableKey,
    inputs: Vec<JavaType>,
    result: Option<JavaType>,
    body_edge: CallGraphEdgeKind,
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    let contract = context.child_for(formal);
    let lambda = context.next_lambda();
    graph.record_source_lambda_site(SourceLambdaBodyKey::for_lambda(body), &context.current_callable, &lambda);
    add_call_graph_edge(graph, &contract, lambda.clone(), body_edge, facts);
    let mut child = context.child_for(lambda.clone());
    child.return_type = result;
    let mut typed_params = Vec::new();
    for (param, input) in params.iter().zip(inputs) {
        for name in [&param.name, &param.source_name] {
            child.type_env.insert_local(name.clone(), input.clone());
            child.callback_parameters.remove(name);
        }
        typed_params.push(Param {
            name: param.name.clone(),
            source_name: param.source_name.clone(),
            ty: input,
            is_varargs: false,
            binding: None,
        });
    }
    let body = match body {
        LambdaBody::Expr(expr) => {
            if let Some(ty) = child.return_type.clone() {
                collect_source_functional_value_contract(&ty, expr, graph, &mut child, facts);
            }
            collect_call_graph_edges_from_expr(expr, graph, &mut child, facts);
            Block {
                statements: vec![Stmt::Return(Some((**expr).clone()))],
            }
        }
        LambdaBody::Block(block) => {
            collect_call_graph_edges_from_block(block, graph, &mut child, facts);
            block.clone()
        }
    };
    graph.callback_bodies.insert(lambda, (typed_params, body));
}

fn collect_call_graph_edges_from_expr(
    expr: &Expr,
    graph: &mut CallGraph,
    context: &mut CallGraphBuildContext<'_>,
    facts: &FactSet,
) {
    class_initialization_effects::record_expression(expr, graph, context, facts);
    if let Expr::Cast { ty, expr: inner, .. } = expr {
        collect_source_functional_value_contract(ty, inner, graph, context, facts);
    }
    if let Expr::MethodReference {
        receiver: Some(receiver),
        ..
    } = expr
    {
        collect_call_graph_edges_from_expr(receiver, graph, context, facts);
    }
    if matches!(expr, Expr::MethodReference { .. })
        && context
            .consumed_callback_bodies
            .contains(&SourceLambdaBodyKey::Expr(expr))
    {
        return;
    }
    match expr {
        Expr::Call {
            receiver,
            name,
            args,
            resolved,
            ..
        } => {
            if crate::resolve::resolved_native_throwable_text_operation(expr, facts).is_some()
                && !native_throwable_text_callback_is_caught(
                    &context.handled_catch_types, &context.type_env, facts,
                )
            {
                graph.nodes.insert(context.current_callable.clone());
                graph.native_throwable_text_calls.insert(context.current_callable.clone());
            }
            if crate::native_spliterator_call::Operation::for_call(name, args.len()).is_some()
                && let Some(receiver) = receiver
            {
                let receiver_ty = crate::resolve::infer_source_expr_type_with_facts(
                    receiver, &context.current_type, context.source_symbols,
                    &context.type_env, facts,
                );
                if crate::native_spliterator_call::selected_default_operation(
                    expr, &receiver_ty, &context.type_env, facts,
                ).is_some() {
                    graph.record_native_spliterator_call(context.current_callable.clone());
                }
            }
            let (callee, edge_kind) =
                call_graph_method_target(receiver.as_deref(), name, args, resolved, context, facts);
            add_call_graph_edge(graph, context, callee, edge_kind, facts);
            if let Some(call) = resolved {
                collect_source_callback_arguments(call, args, graph, context, facts);
            }
            let stream_plan = crate::stream::build_stream_plan(expr, &context.type_env, facts);
            if let Some(comparator) = crate::call_plan::native_ordering_consumer(expr, facts, &context.type_env)
                .map(|(_, _, comparator)| comparator)
                .or_else(|| stream_plan.as_ref().and_then(|plan|
                    plan.comparator_extremum_callback().map(|(callback, _)| callback)))
            {
                if let Expr::Var(callback, _) = comparator
                    && let Some((key, _)) = context.callback_parameters.get(callback)
                {
                    add_call_graph_edge(
                        graph,
                        context,
                        key.clone(),
                        CallGraphEdgeKind::DirectMethodCall,
                        facts,
                    );
                } else {
                    // Lowering adapts each consumed value to the native
                    // checked Comparator contract. That contract also applies
                    // to source implementors and target-typed factory/lambda
                    // expressions, not just expressions already typed as the
                    // facade. Attribute invocation here, never at creation.
                    let owner = "Comparator";
                    let ty = JavaType::Named {
                        name: owner.to_string(),
                        args: Vec::new(),
                    };
                    if let Some(sam) = crate::effective_facts::EffectiveFacts::new(facts)
                        .native_functional_carrier(&ty)
                    {
                        add_call_graph_edge(
                            graph,
                            context,
                            CallableKey::external_method(Some(owner), sam.result_method_name(), 2),
                            CallGraphEdgeKind::UnresolvedExternalMethodCall,
                            facts,
                        );
                    }
                }
            }
            if let Some(stream) = stream_plan {
                // A comparator terminal invokes both parameters with the same
                // post-map element contract. Register this original body as
                // consumed so ordinary argument traversal cannot duplicate it
                // or misattribute its effects to callback creation.
                if let Some((comparator, input)) = stream.comparator_extremum_callback() {
                    if let Expr::Lambda { params, body, ..} = comparator
                        && params.len() == 2
                    {
                        let key = SourceLambdaBodyKey::for_lambda(body);
                        if context.consumed_callback_bodies.insert(key) {
                            let callback = context.next_lambda();
                            graph.record_source_lambda_site(key, &context.current_callable, &callback);
                            add_call_graph_edge(graph, context, callback.clone(), CallGraphEdgeKind::LambdaBody, facts);
                            graph.eager_source_callback_bodies.insert(callback.clone());
                            let mut child = context.child_for(callback);
                            for parameter in params {
                                child.type_env.insert_local(parameter.name.clone(), input.java_ty.clone());
                            }
                            match body {
                                LambdaBody::Expr(value) => collect_call_graph_edges_from_expr(value, graph, &mut child, facts),
                                LambdaBody::Block(block) => collect_call_graph_edges_from_block(block, graph, &mut child, facts),
                            }
                        }
                    } else if let Expr::MethodReference { target, method, receiver, ..} = comparator {
                        if let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
                            target, receiver.as_deref(), method, &[input.java_ty.clone(), input.java_ty.clone()],
                            &context.current_type, context.source_symbols, &context.type_env, facts,
                        ) {
                            let key = SourceLambdaBodyKey::Expr(comparator);
                            if context.consumed_callback_bodies.insert(key) {
                                let callback = context.next_lambda();
                                graph.record_source_lambda_site(key, &context.current_callable, &callback);
                                add_call_graph_edge(graph, context, callback.clone(), CallGraphEdgeKind::LambdaBody, facts);
                                graph.eager_source_callback_bodies.insert(callback.clone());
                                let child = context.child_for(callback);
                                add_call_graph_edge(graph, &child, resolved_method_call_graph_key(&call, context), CallGraphEdgeKind::DirectMethodCall, facts);
                            }
                        }
                    }
                }
                stream.visit_consumed_callbacks(&mut |lambda, input| {
                    let body_key = match lambda.body() {
                        crate::stream::StreamLambdaBody::Expr(expr) => {
                            Some(SourceLambdaBodyKey::Expr(expr))
                        }
                        crate::stream::StreamLambdaBody::Block(block) => {
                            Some(SourceLambdaBodyKey::Block(block))
                        }
                        _ => None,
                    };
                    if let Some(key) = body_key {
                        if context.consumed_callback_bodies.insert(key) {
                            let callback = context.next_lambda();
                            graph.record_source_lambda_site(key, &context.current_callable, &callback);
                            add_call_graph_edge(
                                graph,
                                context,
                                callback.clone(),
                                CallGraphEdgeKind::LambdaBody,
                                facts,
                            );
                            graph.eager_source_callback_bodies.insert(callback.clone());
                            let mut child = context.child_for(callback);
                            child.type_env.insert_local(
                                lambda.param_name().to_string(),
                                input.java_ty.clone(),
                            );
                            child
                                .type_env
                                .insert_local(lambda.rust_param_name(), input.java_ty.clone());
                            match lambda.body() {
                                crate::stream::StreamLambdaBody::Expr(expr) => {
                                    collect_call_graph_edges_from_expr(
                                        expr, graph, &mut child, facts,
                                    )
                                }
                                crate::stream::StreamLambdaBody::Block(block) => {
                                    collect_call_graph_edges_from_block(
                                        block, graph, &mut child, facts,
                                    )
                                }
                                _ => unreachable!(),
                            }
                        }
                        return;
                    }
                    let crate::stream::StreamLambdaBody::MethodReference {
                        target,
                        method,
                        receiver,
                    } = lambda.body()
                    else {
                        return;
                    };
                    // Preserve the established current-receiver callback
                    // handling below; add only previously absent invocation
                    // edges for bound and type-qualified source references.
                    if matches!(target, "this" | "self") {
                        return;
                    }
                    if let Some(call) =
                        crate::resolve::resolve_source_method_reference_with_receiver(
                            target,
                            receiver,
                            method,
                            std::slice::from_ref(&input.java_ty),
                            &context.current_type,
                            context.source_symbols,
                            &context.type_env,
                            facts,
                        )
                    {
                        let callback = context.next_lambda();
                        add_call_graph_edge(
                            graph,
                            context,
                            callback.clone(),
                            CallGraphEdgeKind::LambdaBody,
                            facts,
                        );
                        let child = context.child_for(callback);
                        add_call_graph_edge(
                            graph,
                            &child,
                            resolved_method_call_graph_key(&call, context),
                            CallGraphEdgeKind::DirectMethodCall,
                            facts,
                        );
                    }
                });
            }
            if let Some(receiver) = receiver {
                collect_call_graph_edges_from_expr(receiver, graph, context, facts);
            }
            for arg in args {
                collect_call_graph_edges_from_expr(arg, graph, context, facts);
            }
        }
        Expr::New {
            origin,
            ty,
            qualifier,
            args,
            body,
            resolved,
            ..
        } => {
            if let Some(qualifier) = qualifier {
                collect_call_graph_edges_from_expr(qualifier, graph, context, facts);
            }
            let callees = if let Some(resolved) = resolved {
                resolved_constructor_call_graph_keys(resolved, context)
            } else {
                let written = java_type_call_graph_name(ty);
                let binder = written.split('.').next().is_some_and(|head| context.type_env.is_type_parameter_name(head));
                let targets = if binder { Vec::new() } else {
                    context.constructor_owners.written_new(&context.current_type, origin, &written)
                        .map(|owner| crate::constructor_targets::targets_in_owner(owner, None, args.len())).unwrap_or_default()
                };
                if targets.is_empty() { vec![CallableKey::external_constructor(written, args.len())] }
                else { targets.into_iter().map(constructor_target_key).collect() }
            };
            let edge_kind = if body.is_some() {
                CallGraphEdgeKind::AnonymousClassConstructor
            } else if resolved.is_some() {
                CallGraphEdgeKind::ConstructorCall
            } else {
                CallGraphEdgeKind::UnresolvedExternalConstructorCall
            };
            for callee in callees { add_call_graph_edge(graph, context, callee, edge_kind.clone(), facts); }
            if let Some(resolved) = resolved {
                collect_source_constructor_callback_arguments(
                    resolved, args, graph, context, facts,
                );
            }
            for arg in args {
                collect_call_graph_edges_from_expr(arg, graph, context, facts);
            }
            if let Some(body) = body {
                let anonymous_base = match ty {
                    JavaType::Named { name, .. } => {
                        crate::inherited_members::find_type_decl_for_owner_context(
                            context.program,
                            &context.current_type,
                            name,
                        )
                    }
                    _ => None,
                };
                // Allocate every member identity before visiting any body, so
                // forward/sibling calls bind to this anonymous object rather
                // than to a same-named method of its enclosing class.
                let members = std::sync::Arc::new(
                    body.iter()
                        .filter_map(|member| {
                            let (Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })) = member else {
                                return None;
                            };
                            Some((method, context.next_anonymous_method(method.name.clone())))
                        })
                        .collect::<Vec<_>>(),
                );
                for (method, anonymous) in members.iter() {
                    graph.record_source_anonymous_method_site(method, &context.current_callable, anonymous);
                    graph
                        .anonymous_methods
                        .insert(anonymous.clone(), (**method).clone());
                    add_call_graph_edge(
                        graph,
                        context,
                        anonymous.clone(),
                        CallGraphEdgeKind::AnonymousClassMethod,
                        facts,
                    );
                    if let Some(base) = anonymous_base {
                        for contract in
                            anonymous_override_contract_keys(base, method, context.program)
                        {
                            let edge = CallGraphEdge {
                                caller: contract.clone(),
                                callee: anonymous.clone(),
                                kind: CallGraphEdgeKind::AnonymousOverrideContract,
                            };
                            graph.nodes.insert(contract);
                            if !graph.edges.contains(&edge) {
                                graph.edges.push(edge);
                            }
                        }
                    }
                    if let Some(method_body) = &method.body {
                        let mut child = context.child_for(anonymous.clone());
                        child.anonymous_member_methods = members.clone();
                        child
                            .type_env
                            .enter_anonymous_field_scope(body.iter().filter_map(|member| {
                                match member {
                                    Member::Field(field) => {
                                        Some((field.name.clone(), field.ty.clone()))
                                    }
                                    _ => None,
                                }
                            }));
                        for param in &method.params {
                            child
                                .type_env
                                .insert_local(param.name.clone(), param.ty.clone());
                            child
                                .type_env
                                .insert_local(param.source_name.clone(), param.ty.clone());
                        }
                        child.anonymous_super_type = anonymous_base;
                        child.return_type = Some(method.return_type.clone());
                        child.anonymous_method_param_types = method
                            .params
                            .iter()
                            .map(|param| (param.name.clone(), param.ty.clone()))
                            .collect();
                        collect_call_graph_edges_from_block(method_body, graph, &mut child, facts);
                    }
                }
            }
        }
        Expr::Lambda { body, .. } => {
            if context
                .consumed_callback_bodies
                .contains(&SourceLambdaBodyKey::for_lambda(body))
            {
                return;
            }
            let lambda = context.next_lambda();
            graph.record_source_lambda_site(SourceLambdaBodyKey::for_lambda(body), &context.current_callable, &lambda);
            add_call_graph_edge(
                graph,
                context,
                lambda.clone(),
                CallGraphEdgeKind::LambdaBody,
                facts,
            );
            let mut child = context.child_for(lambda);
            match body {
                LambdaBody::Expr(expr) => {
                    collect_call_graph_edges_from_expr(expr, graph, &mut child, facts)
                }
                LambdaBody::Block(block) => {
                    collect_call_graph_edges_from_block(block, graph, &mut child, facts)
                }
            }
        }
        Expr::MethodReference { target, method, .. }
            if matches!(target.as_str(), "this" | "self") =>
        {
            // A method reference is an implicit callback body. Model it like
            // an explicit lambda so fallibility reaches the method which
            // creates or passes the callback. The functional target type is
            // not retained on this IR node, so keep every matching overload;
            // typed overload selection happens later during lowering.
            let callback = context.next_lambda();
            add_call_graph_edge(
                graph,
                context,
                callback.clone(),
                CallGraphEdgeKind::LambdaBody,
                facts,
            );
            let child = context.child_for(callback);
            for callee in current_receiver_method_reference_targets(method, context) {
                add_call_graph_edge(
                    graph,
                    &child,
                    callee,
                    CallGraphEdgeKind::DirectMethodCall,
                    facts,
                );
            }
        }
        Expr::FieldAccess(receiver, _, _) | Expr::Unary { expr: receiver, .. } => {
            collect_call_graph_edges_from_expr(receiver, graph, context, facts);
        }
        Expr::Binary { left, right, .. } => {
            collect_call_graph_edges_from_expr(left, graph, context, facts);
            collect_call_graph_edges_from_expr(right, graph, context, facts);
        }
        Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
            collect_call_graph_edges_from_expr(expr, graph, context, facts);
        }
        Expr::ArrayAccess(array, index) => {
            collect_call_graph_edges_from_expr(array, graph, context, facts);
            collect_call_graph_edges_from_expr(index, graph, context, facts);
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for expr in dimensions {
                collect_call_graph_edges_from_expr(expr, graph, context, facts);
            }
            if let Some(initializer) = initializer {
                for expr in initializer {
                    collect_call_graph_edges_from_expr(expr, graph, context, facts);
                }
            }
        }
        Expr::ArrayInitializer(dimensions) => {
            for expr in dimensions {
                collect_call_graph_edges_from_expr(expr, graph, context, facts);
            }
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            collect_call_graph_edges_from_expr(condition, graph, context, facts);
            collect_call_graph_edges_from_expr(then_expr, graph, context, facts);
            collect_call_graph_edges_from_expr(else_expr, graph, context, facts);
        }
        Expr::Switch { selector, cases } => {
            collect_call_graph_edges_from_expr(selector, graph, context, facts);
            for case in cases {
                for label in &case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        collect_call_graph_edges_from_expr(expr, graph, context, facts);
                    }
                }
                collect_call_graph_edges_from_expr(&case.value, graph, context, facts);
            }
        }
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

/// A checked text callback can throw any Java Throwable, including Error.
/// Exception, RuntimeException and other narrow catches cannot discharge this
/// intrinsic. A SOURCE lookalike or replacement backend is not java.base's
/// root Throwable catch even when its leaf/Rust spelling is the same.
fn native_throwable_text_callback_is_caught(
    catches: &[JavaType], env: &TypeEnv, facts: &FactSet,
) -> bool {
    catches.iter().any(|ty| {
        let JavaType::Named { name, args } = ty else { return false; };
        args.is_empty()
            && !env.is_type_parameter_name(name)
            && crate::stdlib::jdk_exception_binary_name(name) == Some("java.lang.Throwable")
            && !crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
            && crate::native_operation_backend::default_owner("java.lang.Throwable", facts)
            && crate::effective_facts::EffectiveFacts::new(facts)
                .native_throwable_reference_carrier(ty)
    })
}

fn record_indexed_null_comparison_use(
    facts: &mut MethodUsageFacts,
    maybe_indexed: &Expr,
    maybe_null: &Expr,
) {
    if !matches!(maybe_null, Expr::Literal(Literal::Null)) {
        return;
    }
    record_indexed_expr_compared_to_null(facts, maybe_indexed);
}

fn record_indexed_expr_compared_to_null(facts: &mut MethodUsageFacts, maybe_indexed: &Expr) {
    match maybe_indexed {
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            record_indexed_expr_compared_to_null(facts, then_expr);
            record_indexed_expr_compared_to_null(facts, else_expr);
            return;
        }
        Expr::Switch { cases, .. } => {
            for case in cases {
                record_indexed_expr_compared_to_null(facts, &case.value);
            }
            return;
        }
        _ => {}
    }
    let mut current = maybe_indexed;
    let mut index_depth = 0;
    while let Expr::ArrayAccess(array, _) = current {
        index_depth += 1;
        current = array;
    }
    if index_depth > 0
        && let Expr::Var(name, _) = current
    {
        record_use(
            facts,
            name,
            BindingUse::IndexedElementComparedToNull { index_depth },
        );
    }
}

fn current_receiver_method_reference_targets(
    method_name: &str,
    context: &CallGraphBuildContext<'_>,
) -> Vec<CallableKey> {
    let Some(owner) = crate::inherited_members::find_type_decl_for_owner_context(
        context.program,
        &context.current_type,
        &context.current_type,
    ) else {
        return Vec::new();
    };
    let mut targets = owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })
                if method.name == method_name && !method.modifiers.contains(&Modifier::Static) =>
            {
                Some(CallableKey::source_method_for_type(owner, method))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    targets.extend(
        crate::inherited_members::inherited_instance_method_refs_for_type(owner, context.program)
            .into_iter()
            .filter(|inherited| inherited.method().name == method_name)
            .map(|inherited| {
                CallableKey::source_method_for_type(inherited.declaring_ty(), inherited.method())
            }),
    );
    targets.sort_by_key(CallableKey::diagnostic_label);
    targets.dedup();
    targets
}

fn call_graph_method_target(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    resolved: &Option<ResolvedCall>,
    context: &CallGraphBuildContext<'_>,
    facts: &FactSet,
) -> (CallableKey, CallGraphEdgeKind) {
    if name == "accept"
        && args.len() == 1
        && let Some(receiver) = receiver
        && let Some(protocol) = crate::stdlib::native_primitive_consumer_receiver_bound(
            &crate::types::infer_expr_type(receiver, &context.type_env),
            &context.type_env,
            facts,
        )
    {
        return (
            CallableKey::external_method(Some(&protocol.owner), "accept_result", args.len()),
            CallGraphEdgeKind::DirectMethodCall,
        );
    }
    if receiver.is_none_or(|receiver| matches!(receiver, Expr::This))
        && !context.anonymous_member_methods.is_empty()
    {
        let methods = context
            .anonymous_member_methods
            .iter()
            .map(|(method, _)| *method)
            .collect::<Vec<_>>();
        let arg_types = args
            .iter()
            .map(|arg| crate::types::infer_expr_type(arg, &context.type_env))
            .collect::<Vec<_>>();
        if let Some(selected) = crate::resolve::select_scoped_instance_method(
            &methods,
            name,
            &arg_types,
            &context.current_type,
            context.source_symbols,
            &context.type_env,
            facts,
        ) && let Some((_, key)) = context
            .anonymous_member_methods
            .iter()
            .find(|(method, _)| std::ptr::eq(*method, selected))
        {
            return (key.clone(), CallGraphEdgeKind::DirectMethodCall);
        }
    }
    if let Some(Expr::Var(receiver, _)) = receiver
        && let Some((key, JavaType::Named { name: owner, .. })) =
            context.callback_parameters.get(receiver)
        && let Some(shape) = crate::stdlib::functional_interface_shape(
            &crate::stdlib::canonical_external_receiver_type_key(owner),
        )
        && shape.method() == name
        && shape.inputs().len() == args.len()
    {
        return (key.clone(), CallGraphEdgeKind::DirectMethodCall);
    }
    if matches!(receiver, Some(Expr::Super)) {
        if let Some(base) = context.anonymous_super_type
            && let Some(target) =
                anonymous_super_method_key(base, name, args, resolved.as_ref(), context)
        {
            return (target, CallGraphEdgeKind::DirectMethodCall);
        }
        if let Some(resolved) = resolved {
            return (
                resolved_method_call_graph_key(resolved, context),
                CallGraphEdgeKind::DirectMethodCall,
            );
        }
        return (
            CallableKey::external_method(Some("super"), name, args.len()),
            CallGraphEdgeKind::UnresolvedExternalMethodCall,
        );
    }
    if let Some(resolved) = resolved {
        // A selected source declaration owns its call edge. Functional
        // interface metadata accepts leaf spellings, and the capability table
        // may only contain the short spelling of a qualified source owner.
        if let Some((owner, method)) = crate::java_signature::resolved_source_method_decl(
            context.program,
            &context.current_type,
            resolved,
        ) {
            return (
                CallableKey::source_method_for_type(owner, method),
                CallGraphEdgeKind::DirectMethodCall,
            );
        }
        if let Some(sam) = crate::stdlib::functional_interface_shape(
            &crate::stdlib::canonical_external_receiver_type_key(&resolved.declaring_type),
        ) && sam.method() == name
            && sam.inputs().len() == args.len()
            && !crate::call_plan::java_type_owner_is_parsed_source(
                &resolved.declaring_type,
                &context.type_env,
                facts,
            )
        {
            return (
                CallableKey::external_method(
                    Some(&resolved.declaring_type),
                    sam.result_method_name(),
                    args.len(),
                ),
                CallGraphEdgeKind::DirectMethodCall,
            );
        }
        return (
            CallableKey::resolved_method(resolved),
            CallGraphEdgeKind::DirectMethodCall,
        );
    }
    let arg_types = args
        .iter()
        .map(|arg| crate::types::infer_expr_type(arg, &context.type_env))
        .collect::<Vec<_>>();
    if let Some(resolved) = crate::resolve::resolve_source_call_with_types(
        receiver,
        name,
        &arg_types,
        &context.current_type,
        context.source_symbols,
        &context.type_env,
        facts,
    ) {
        return (
            resolved_method_call_graph_key(&resolved, context),
            CallGraphEdgeKind::DirectMethodCall,
        );
    }
    if context.internal_methods.contains(name)
        && receiver.is_none_or(|receiver| matches!(receiver, Expr::This))
    {
        return (
            CallableKey::method_identity(context.current_type.clone(), name),
            CallGraphEdgeKind::DirectMethodCall,
        );
    }
    if let Some(receiver) = receiver {
        let ty = crate::resolve::infer_source_expr_type_with_facts(
            receiver,
            &context.current_type,
            context.source_symbols,
            &context.type_env,
            facts,
        );
        let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
        if let JavaType::Named { name: owner, .. } = &ty
            && let Some(sam) = crate::stdlib::functional_interface_shape(
                &crate::stdlib::canonical_external_receiver_type_key(&owner),
            )
            && sam.method() == name
            && sam.inputs().len() == args.len()
            && !crate::call_plan::java_type_owner_is_parsed_source(&owner, &context.type_env, facts)
        {
            return (
                CallableKey::external_method(Some(owner), sam.result_method_name(), args.len()),
                CallGraphEdgeKind::UnresolvedExternalMethodCall,
            );
        }
        // A constructed/chained receiver need not have a source declaration,
        // but its modeled nominal type is still the callee's identity. Dropping
        // it here disconnected the external throw/result contract from the
        // same mapped call that lowering emits.
        if let Some(owner) = java_type_name_for_usage(&ty)
            && facts
                .external_api_effect_for_receiver_with_arity_or_rust_name(
                    Some(owner),
                    name,
                    Some(args.len()),
                )
                .is_some()
        {
            return (
                CallableKey::external_method(Some(owner), name, args.len()),
                CallGraphEdgeKind::UnresolvedExternalMethodCall,
            );
        }
    }
    (
        CallableKey::external_method(
            receiver.and_then(expr_call_graph_type_name),
            name,
            args.len(),
        ),
        CallGraphEdgeKind::UnresolvedExternalMethodCall,
    )
}

/// Translate a resolver identity back to the declaration identity used by
/// call-graph nodes. A packaged compilation unit stores its package on
/// `Program`, not on each `TypeDecl`, while a resolved call necessarily uses
/// the qualified Java owner. Keeping those two spellings as separate keys
/// disconnects cross-file fallibility propagation.
fn resolved_method_call_graph_key(
    resolved: &ResolvedCall,
    context: &CallGraphBuildContext<'_>,
) -> CallableKey {
    let Some((owner, method)) = crate::java_signature::resolved_source_method_decl(
        context.program,
        &context.current_type,
        resolved,
    ) else {
        return CallableKey::resolved_method(resolved);
    };
    CallableKey::source_method_for_type(owner, method)
}

fn constructor_target_key(target: crate::constructor_targets::Target<'_>) -> CallableKey {
    match target {
        crate::constructor_targets::Target::Declared(owner, ctor) => CallableKey::source_constructor_for_type(owner, ctor),
        crate::constructor_targets::Target::Implicit(owner) => CallableKey::constructor_identity(owner.name.clone(), "new"),
    }
}

fn add_default_super_constructor_edges(
    owner: &TypeDecl,
    caller: &CallableKey,
    owners: &crate::constructor_targets::OwnerIndex<'_>,
    graph: &mut CallGraph,
) {
    let callees=if let Some(parent)=owners.parent(owner){crate::constructor_targets::targets_in_owner(parent,None,0).into_iter().map(constructor_target_key).collect::<Vec<_>>()}
        else{owners.external_parent_name(owner).map(|name|vec![CallableKey::external_constructor(name,0)]).unwrap_or_default()};
    for callee in callees {
        graph.nodes.insert(callee.clone());
        graph.edges.push(CallGraphEdge { caller: caller.clone(), callee,
            kind: CallGraphEdgeKind::ConstructorDelegationSuper });
    }
}

fn resolved_constructor_call_graph_keys(
    resolved: &ResolvedConstructor,
    context: &CallGraphBuildContext<'_>,
) -> Vec<CallableKey> {
    let targets = context.constructor_owners.exact(&resolved.declaring_type)
        .map(|owner| crate::constructor_targets::targets_in_owner(owner,
            Some(crate::constructor_targets::Selection::resolved(resolved)),
            crate::constructor_targets::actual_count(resolved)))
        .unwrap_or_default();
    if targets.is_empty() { vec![CallableKey::resolved_constructor(resolved)] }
    else { targets.into_iter().map(constructor_target_key).collect() }
}

fn anonymous_override_contract_keys(
    base: &TypeDecl,
    override_method: &crate::java_ir::MethodDecl,
    program: &Program,
) -> Vec<CallableKey> {
    let wanted_name = &override_method.name;
    let wanted_params = crate::java_signature::erased_param_types(&override_method.params);
    let mut contracts = Vec::new();
    let mut pending = vec![base];
    let mut visited = HashSet::new();
    while let Some(owner) = pending.pop() {
        if !visited.insert(owner.name.clone()) {
            continue;
        }
        for member in &owner.members {
            let (Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })) = member else {
                continue;
            };
            if method.modifiers.contains(&Modifier::Static)
                || method.modifiers.contains(&Modifier::Private)
                || &method.name != wanted_name
            {
                continue;
            }
            let effective_params = if owner.kind == crate::java_ir::TypeKind::Interface {
                crate::representation_lowering::interface_method_types_in_target(
                    program, base, owner, method,
                )
                .1
            } else {
                method.params.iter().map(|param| param.ty.clone()).collect()
            };
            let erased_params = method
                .params
                .iter()
                .zip(&effective_params)
                .map(|(param, ty)| crate::java_signature::erased_type_name(ty, param.is_varargs))
                .collect::<Vec<_>>();
            if erased_params != wanted_params {
                continue;
            }
            let key = CallableKey::source_method_for_type(owner, method);
            if !contracts.contains(&key) {
                contracts.push(key);
            }
        }
        for parent in owner.extends.iter().chain(owner.implements.iter()) {
            if let Some(parent) = crate::inherited_members::find_type_decl_for_owner_context(
                program,
                &owner.name,
                parent,
            ) {
                pending.push(parent);
            }
        }
    }
    contracts
}

fn anonymous_super_method_key(
    base: &TypeDecl,
    name: &str,
    args: &[Expr],
    resolved: Option<&ResolvedCall>,
    context: &CallGraphBuildContext<'_>,
) -> Option<CallableKey> {
    let mut candidates = base
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })
                if !method.modifiers.contains(&Modifier::Static)
                    && method.name == name
                    && method.params.len() == args.len() =>
            {
                Some((base, method))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    candidates.extend(
        crate::inherited_members::inherited_instance_method_refs_for_type(base, context.program)
            .into_iter()
            .filter(|inherited| {
                inherited.method().name == name && inherited.method().params.len() == args.len()
            })
            .map(|inherited| (inherited.declaring_ty(), inherited.method())),
    );
    if let Some(resolved) = resolved {
        let selected = candidates
            .iter()
            .copied()
            .filter(|(_, method)| source_method_rust_name(method) == resolved.rust_name)
            .collect::<Vec<_>>();
        if let [(owner, method)] = selected.as_slice() {
            return Some(CallableKey::source_method_for_type(owner, method));
        }
    }
    let arg_types = args
        .iter()
        .map(|arg| anonymous_call_graph_arg_type(arg, context))
        .collect::<Option<Vec<_>>>();
    if let Some(arg_types) = arg_types {
        let selected = candidates
            .iter()
            .copied()
            .filter(|(_, method)| {
                method
                    .params
                    .iter()
                    .zip(&arg_types)
                    .all(|(param, actual)| param.ty == *actual)
            })
            .collect::<Vec<_>>();
        if let [(owner, method)] = selected.as_slice() {
            return Some(CallableKey::source_method_for_type(owner, method));
        }
    }
    match candidates.as_slice() {
        [(owner, method)] => Some(CallableKey::source_method_for_type(owner, method)),
        _ => None,
    }
}

fn anonymous_call_graph_arg_type(
    expr: &Expr,
    context: &CallGraphBuildContext<'_>,
) -> Option<JavaType> {
    match expr {
        Expr::Var(name, _) => context.anonymous_method_param_types.get(name).cloned(),
        Expr::Literal(literal) => Some(crate::types::literal_type(literal)),
        Expr::Cast { ty, .. } => Some(ty.clone()),
        _ => None,
    }
}

fn add_call_graph_edge(
    graph: &mut CallGraph,
    context: &CallGraphBuildContext<'_>,
    callee: CallableKey,
    kind: CallGraphEdgeKind,
    facts: &FactSet,
) {
    let caller = &context.current_callable;
    let kind = if context.in_handled_exception_boundary()
        && matches!(
            kind,
            CallGraphEdgeKind::DirectMethodCall
                | CallGraphEdgeKind::ConstructorCall
                | CallGraphEdgeKind::UnresolvedExternalMethodCall
                | CallGraphEdgeKind::UnresolvedExternalConstructorCall
        )
        && callable_checked_exceptions_are_caught(&callee, &context.handled_catch_types, facts)
    {
        CallGraphEdgeKind::HandledExceptionBoundary
    } else {
        kind
    };
    graph.nodes.insert(caller.clone());
    graph.nodes.insert(callee.clone());
    let edge = CallGraphEdge {
        caller: caller.clone(),
        callee,
        kind,
    };
    if !graph.edges.contains(&edge) {
        graph.edges.push(edge);
    }
}

fn catch_clauses_do_not_rethrow_checked_exceptions(
    catches: &[crate::java_ir::CatchClause],
    facts: &FactSet,
) -> bool {
    !catches.is_empty()
        && catches
            .iter()
            .all(|catch| block_does_not_rethrow_checked_exception(&catch.body, facts))
}

fn callable_checked_exceptions_are_caught(
    callee: &CallableKey,
    catch_types: &[JavaType],
    facts: &FactSet,
) -> bool {
    let checked = callable_checked_exception_types(callee, facts);
    !checked.is_empty()
        && checked
            .iter()
            .all(|thrown| exception_caught_by_any(thrown, catch_types, facts))
}

fn callable_checked_exception_types(callee: &CallableKey, facts: &FactSet) -> Vec<JavaType> {
    let thrown = match callee {
        CallableKey::Method {
            type_name,
            method_name,
        }
        | CallableKey::Constructor {
            type_name,
            rust_name: method_name,
        } => facts
            .method_effect_for(type_name.as_str(), method_name)
            .map(|effect| effect.thrown.clone())
            .unwrap_or_default(),
        CallableKey::ExternalMethod {
            receiver_type,
            method_name,
            arg_count,
        } => facts
            .external_api_effect_for_receiver_with_arity_or_rust_name(
                receiver_type.as_deref(),
                method_name,
                Some(*arg_count),
            )
            .map(|fact| fact.thrown.clone())
            .unwrap_or_default(),
        CallableKey::ExternalConstructor { .. }
        | CallableKey::FieldInitializer { .. }
        | CallableKey::Lambda { .. }
        | CallableKey::CallbackParameter { .. }
        | CallableKey::AnonymousMethod { .. } => Vec::new(),
    };
    thrown
        .into_iter()
        .filter(|ty| {
            java_type_name_for_usage(ty).is_some_and(|name| {
                facts.exception_kind_for(name) != Some(ExceptionKind::Unchecked)
            })
        })
        .collect()
}

fn exception_caught_by_any(thrown: &JavaType, catch_types: &[JavaType], facts: &FactSet) -> bool {
    catch_types
        .iter()
        .any(|catch_ty| exception_assignable_to_catch(thrown, catch_ty, facts))
}

fn exception_assignable_to_catch(thrown: &JavaType, catch_ty: &JavaType, facts: &FactSet) -> bool {
    let (Some(thrown_name), Some(catch_name)) = (
        java_type_name_for_usage(thrown),
        java_type_name_for_usage(catch_ty),
    ) else {
        return false;
    };
    if crate::facts::external_type_name_matches(thrown_name, catch_name)
        || matches!(
            catch_name,
            "Exception" | "java.lang.Exception" | "Throwable" | "java.lang.Throwable"
        )
    {
        return true;
    }
    facts
        .hierarchy_lookup_index()
        .hierarchy_subtype_policy(thrown, catch_ty)
        .reaches()
}

fn block_does_not_rethrow_checked_exception(block: &Block, facts: &FactSet) -> bool {
    !block
        .statements
        .iter()
        .any(|stmt| stmt_rethrows_checked_exception(stmt, facts))
}

fn stmt_rethrows_checked_exception(stmt: &Stmt, facts: &FactSet) -> bool {
    match stmt {
        Stmt::Throw(expr) => thrown_expr_is_checked_exception(expr, facts),
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            !block_does_not_rethrow_checked_exception(block, facts)
        }
        Stmt::If {
            then_block,
            else_block,
            ..
        } => {
            !block_does_not_rethrow_checked_exception(then_block, facts)
                || else_block
                    .as_ref()
                    .is_some_and(|block| !block_does_not_rethrow_checked_exception(block, facts))
        }
        Stmt::Try {
            body,
            catches,
            finally_block,
            ..
        } => {
            !block_does_not_rethrow_checked_exception(body, facts)
                || catches
                    .iter()
                    .any(|catch| !block_does_not_rethrow_checked_exception(&catch.body, facts))
                || finally_block
                    .as_ref()
                    .is_some_and(|block| !block_does_not_rethrow_checked_exception(block, facts))
        }
        _ => false,
    }
}

fn thrown_expr_is_checked_exception(expr: &Expr, facts: &FactSet) -> bool {
    let Some(type_name) = thrown_expr_type_name(expr) else {
        return true;
    };
    facts.exception_kind_for(&type_name) != Some(ExceptionKind::Unchecked)
}

fn thrown_expr_type_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::New { ty, .. } | Expr::Cast { ty, .. } => Some(java_type_call_graph_name(ty)),
        Expr::Var(name, _) => Some(name.clone()),
        _ => None,
    }
}

fn java_type_name_for_usage(java_ty: &JavaType) -> Option<&str> {
    match java_ty {
        JavaType::Nullable(inner) => java_type_name_for_usage(inner),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
        JavaType::Intersection(bounds) => bounds.iter().find_map(java_type_name_for_usage),
        JavaType::String => Some("String"),
        JavaType::Primitive(_) | JavaType::Void | JavaType::Array(_) | JavaType::Wildcard(_) => {
            None
        }
    }
}

fn expr_call_graph_type_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Cast { ty, .. } => Some(java_type_call_graph_name(ty)),
        Expr::ClassLiteral(ty, _) => Some(java_type_call_graph_name(ty)),
        Expr::Super => Some("super".to_string()),
        Expr::This => None,
        _ => None,
    }
}

fn java_type_call_graph_name(ty: &JavaType) -> String {
    match ty {
        JavaType::Nullable(inner) => java_type_call_graph_name(inner),
        JavaType::Void => "void".to_string(),
        JavaType::Primitive(primitive) => format!("{primitive:?}"),
        JavaType::String => "String".to_string(),
        JavaType::Array(element) => format!("{}[]", java_type_call_graph_name(element)),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => name.clone(),
        JavaType::Intersection(bounds) => bounds
            .iter()
            .map(java_type_call_graph_name)
            .collect::<Vec<_>>()
            .join(" & "),
        JavaType::Wildcard(_) => "?".to_string(),
    }
}

fn field_names(ty: &TypeDecl, program: &Program) -> HashSet<String> {
    let mut names = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some(field.name.clone()),
            _ => None,
        })
        .collect::<HashSet<_>>();
    names.extend(
        crate::inherited_members::inherited_instance_field_refs_for_type(ty, program)
            .into_iter()
            .map(|inherited| inherited.field().name.clone()),
    );
    names
}

fn field_types(ty: &TypeDecl, program: &Program) -> HashMap<String, JavaType> {
    let mut types = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some((field.name.clone(), field.ty.clone())),
            _ => None,
        })
        .collect::<HashMap<_, _>>();
    for inherited in crate::inherited_members::inherited_instance_field_refs_for_type(ty, program) {
        // A field declared on the subclass hides a superclass field of the
        // same Java name. Preserve that lookup rule while making all other
        // inherited storage visible to mutation analysis.
        types
            .entry(inherited.field().name.clone())
            .or_insert_with(|| inherited.field().ty.clone());
    }
    types
}

fn internal_method_names(ty: &TypeDecl) -> HashSet<String> {
    ty.members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })
                if !method_api_boundary_policy(&method.modifiers).public_api() =>
            {
                Some(method.name.clone())
            }
            _ => None,
        })
        .collect()
}

pub fn method_api_boundary_policy(modifiers: &[Modifier]) -> MethodApiBoundaryPolicy {
    MethodApiBoundaryPolicy {
        public_api: modifiers
            .iter()
            .any(|modifier| matches!(modifier, Modifier::Public | Modifier::Protected)),
    }
}

fn analyze_stmt(
    stmt: &Stmt,
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    declared_return_type: Option<&JavaType>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
) {
    match stmt {
        Stmt::VarDecl {
            original_span,
            ty,
            name,
            source_name,
            initializer,
            binding,
            ..
        } => {
            let initialized_from_field = initializer.as_ref().and_then(|initializer| {
                self_field_name(initializer, facts, field_names).map(str::to_string)
            });
            insert_binding_use_facts(facts, source_name.clone(), binding.clone(), ty.clone());
            if let Some(binding) = binding
                && let Some(origin) = facts.raw_origin_context.as_ref().and_then(|index| index.declaration_at(*original_span)) {
                facts.stored_read_binding_origins.insert(binding.clone(), (origin.clone(), ty.clone()));
            }
            if let Some(binding)=binding
                && let Some(origin)=facts.raw_origin_context.as_ref().and_then(|index|index.declaration_at(*original_span))
                && let Some(physical)=crate::erased_reference_storage::physical_type_for_origin(Some(origin),ty,semantic_facts.facts){facts.raw_binding_types.insert(binding.clone(),physical);}

            if let Some(field_name) = initialized_from_field {
                facts.field_uses.push(FieldUse::AssignedToLocal {
                    field_name,
                    local_name: name.clone(),
                    local_binding: binding.clone(),
                });
            }
            let storage_ty=binding.as_ref().and_then(|id|facts.raw_binding_types.get(id)).cloned().unwrap_or_else(||ty.clone());
            if let Some(initializer) = initializer {
                if let Some(binding) = binding
                    && has_projectable_native_value_domain(initializer)
                {
                    record_native_value_domain_storage(
                        initializer,
                        NativeCollectionStorageSlot {
                            root: NativeCollectionStorageRoot::Binding(binding.clone()),
                            path: vec![],
                            ty: storage_ty.clone(),
                            root_ty: storage_ty.clone(),
                        },
                        facts,
                        current_type,
                        type_env,
                        semantic_facts,
                    );
                }
                if crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
                    .native_iterable_element_type(ty)
                    .is_some()
                {
                    let storage_types = native_storage_type_env(
                        &[initializer],
                        facts,
                        current_type,
                        type_env,
                        semantic_facts,
                    );
                    let source_ty = native_storage_expr_type(
                        initializer,
                        facts,
                        current_type,
                        &storage_types,
                        semantic_facts,
                    );
                    if native_storage_value_type(&source_ty, &storage_types, semantic_facts)
                        && let Some(mut source) = native_collection_storage_slot(
                            initializer,
                            facts,
                            current_type,
                            &storage_types,
                            semantic_facts,
                        )
                    {
                        // A retained view needs the source allocation even
                        // when its origin is a field or a method result rather
                        // than a lexical binding. Reuse canonical origin IDs.
                        source.ty = source_ty;
                        facts.native_collection_retention_requirements.push(source);
                    }
                }
                if native_storage_value_type(ty, type_env, semantic_facts)
                    || crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
                        .native_iterable_element_type(ty)
                        .is_some()
                {
                    let storage_types = native_storage_type_env(
                        &[initializer],
                        facts,
                        current_type,
                        type_env,
                        semantic_facts,
                    );
                    if let Some(binding) = binding
                        && let Some(source) = native_collection_storage_slot(
                            initializer,
                            facts,
                            current_type,
                            &storage_types,
                            semantic_facts,
                        )
                        && !source.path.is_empty()
                    {
                        facts.native_collection_storage_flows.push((
                            source,
                            NativeCollectionStorageSlot {
                                root: NativeCollectionStorageRoot::Binding(binding.clone()),
                                path: vec![],
                                ty: ty.clone(),
                                root_ty: ty.clone(),
                            },
                        ));
                    }
                }
                if let Some(actual_type) = assigned_subtype_local_actual_type(
                    initializer,
                    ty,
                    type_env,
                    semantic_facts,
                    facts,
                ) {
                    facts.record_declared_binding_use(
                        source_name,
                        binding.as_ref(),
                        BindingUse::AssignedSubtypeToLocal {
                            local_name: name.clone(),
                            local_binding: binding.clone(),
                            actual_type,
                        },
                    );
                }
                if let Expr::Var(source_name, _) = initializer {
                    record_use(
                        facts,
                        source_name,
                        BindingUse::AssignedToLocal {
                            local_name: name.clone(),
                            local_binding: binding.clone(),
                        },
                    );
                }
                for policy in call_result_boundary_policies_with_context(
                    initializer,
                    internal_methods,
                    facts,
                    current_type,
                    current_super_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                ) {
                    if let Some(binding) = binding.as_ref() {
                        facts.assigned_call_results.push(AssignedCallResultUse {
                            binding: binding.clone(),
                            call: policy.clone(),
                        });
                    }
                    facts.record_declared_binding_use(
                        source_name,
                        binding.as_ref(),
                        BindingUse::AssignedFromCall {
                            name: policy.name,
                            receiver_type: policy.receiver_type,
                            boundary: policy.boundary,
                        },
                    );
                }
                analyze_expr(
                    initializer,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
        }
        Stmt::Assign { target, value } => {
            record_null_source_field_assignment(
                target,
                value,
                facts,
                current_type,
                type_env,
                semantic_facts,
            );
            record_native_assignment_value_domains(
                target,
                value,
                facts,
                current_type,
                type_env,
                semantic_facts,
            );
            if native_storage_value_type(
                &native_storage_expr_type(value, facts, current_type, type_env, semantic_facts),
                type_env,
                semantic_facts,
            ) {
                let storage_types = native_storage_type_env(
                    &[target, value],
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                );
                if native_storage_value_type(
                    &crate::types::infer_expr_type(value, &storage_types),
                    &storage_types,
                    semantic_facts,
                ) && let Some(source) = native_collection_storage_slot(
                    value,
                    facts,
                    current_type,
                    &storage_types,
                    semantic_facts,
                ) && let Some(target_slot) = native_collection_storage_slot(
                    target,
                    facts,
                    current_type,
                    &storage_types,
                    semantic_facts,
                ) && (!source.path.is_empty() || !target_slot.path.is_empty())
                {
                    facts
                        .native_collection_storage_flows
                        .push((source, target_slot));
                }
            }
            if let Expr::Var(name, _) = target {
                if is_unshadowed_field_name(facts, field_names, name) {
                    if !facts.field_is_static(name) {
                        facts.mutates_self = true;
                    }
                    for policy in call_result_boundary_policies_with_context(
                        value,
                        internal_methods,
                        facts,
                        current_type,
                        current_super_type,
                        field_names,
                        field_types,
                        semantic_facts,
                        type_env,
                    ) {
                        facts.field_uses.push(FieldUse::AssignedFromCall {
                            field_name: name.clone(),
                            name: policy.name,
                            receiver_type: policy.receiver_type,
                            boundary: policy.boundary,
                        });
                    }
                    if let Some(field_ty) = declared_field_type(field_types, name)
                        && let Some(actual_type) = assigned_subtype_local_actual_type(
                            value,
                            field_ty,
                            type_env,
                            semantic_facts,
                            facts,
                        )
                    {
                        facts.field_uses.push(FieldUse::AssignedSubtypeToField {
                            field_name: name.clone(),
                            field_type: field_ty.clone(),
                            actual_type,
                        });
                    }
                    analyze_stored_expr(value, facts, name);
                } else {
                    record_local_assignment_binding_uses(
                        name, value, facts, current_type, current_super_type,
                        internal_methods, field_names, field_types, semantic_facts, type_env,
                    );
                }
            }
            if let Expr::FieldAccess(_, field_name, _) = target {
                if target_is_this_field(target) && !facts.field_is_static(field_name) {
                    facts.mutates_self = true;
                }
                for policy in call_result_boundary_policies_with_context(
                    value,
                    internal_methods,
                    facts,
                    current_type,
                    current_super_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                ) {
                    facts.field_uses.push(FieldUse::AssignedFromCall {
                        field_name: field_name.clone(),
                        name: policy.name,
                        receiver_type: policy.receiver_type,
                        boundary: policy.boundary,
                    });
                }
                if let Some(field_ty) = declared_field_type(field_types, field_name)
                    && let Some(actual_type) = assigned_subtype_local_actual_type(
                        value,
                        field_ty,
                        type_env,
                        semantic_facts,
                        facts,
                    )
                {
                    facts.field_uses.push(FieldUse::AssignedSubtypeToField {
                        field_name: field_name.clone(),
                        field_type: field_ty.clone(),
                        actual_type,
                    });
                }
                analyze_stored_expr(value, facts, field_name);
            }
            if array_assignment_targets_self_field(target, facts, field_names) {
                facts.mutates_self = true;
            }
            analyze_expr(
                target,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            analyze_expr(
                value,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Stmt::Return(Some(expr)) => {
            if let Some(destination) = facts.active_callback_result.clone() {
                if facts.active_checked_array_callback_result{
                    record_checked_array_result_storage(expr,destination,facts,current_type,type_env,semantic_facts);
                }else{
                record_native_value_domain_storage(
                    expr,
                    destination,
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                );
                }
                analyze_expr(
                    expr,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
                return;
            }
            if declared_return_type.is_some_and(reference_return_nullability::is_reference_type) {
                reference_return_nullability::record_sources(
                    expr, facts, current_type, type_env, semantic_facts,
                );
            }
            if let Some(target) = facts.raw_return_type.as_ref().or(declared_return_type).cloned() {
                record_native_value_domain_storage(
                    expr,
                    NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Return,
                        path: vec![],
                        ty: target.clone(),
                        root_ty: target.clone(),
                    },
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                );
            }
            if let Some(ty) = declared_return_type
                && (native_storage_value_type(ty, type_env, semantic_facts)
                    || crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
                        .native_iterable_element_type(ty)
                        .is_some())
            {
                let storage_types =
                    native_storage_type_env(&[expr], facts, current_type, type_env, semantic_facts);
                if let Some(source) = native_collection_storage_slot(
                    expr,
                    facts,
                    current_type,
                    &storage_types,
                    semantic_facts,
                ) && !source.path.is_empty()
                {
                    facts.native_collection_storage_flows.push((
                        source,
                        NativeCollectionStorageSlot {
                            root: NativeCollectionStorageRoot::Return,
                            path: vec![],
                            ty: ty.clone(),
                            root_ty: ty.clone(),
                        },
                    ));
                }
            }
            let forwarded_array =
                stream_of_forwarded_array_source(expr, facts, field_names, field_types, type_env);
            let returned_storage = forwarded_array.unwrap_or(expr);
            let forwards_nullable_sequence_elements = forwarded_array.is_some_and(|source| {
                returned_expr_type(source, facts, field_names, field_types, type_env).is_some_and(
                    |ty| {
                    matches!(
                        ty,
                        JavaType::Array(element)
                            if !matches!(element.as_ref(), JavaType::Primitive(_) | JavaType::Void)
                    )
                    },
                )
            });
            if let Expr::Var(name, _) = returned_storage {
                if is_unshadowed_field_name(facts, field_names, name) {
                    if forwards_nullable_sequence_elements {
                        facts
                            .field_uses
                            .push(FieldUse::ReturnedNullableSequenceElements {
                                field_name: name.clone(),
                            });
                    } else {
                        facts.field_uses.push(FieldUse::Returned {
                            field_name: name.clone(),
                        });
                    }
                } else {
                    if forwards_nullable_sequence_elements {
                        record_use(facts, name, BindingUse::ReturnedNullableSequenceElements);
                    } else {
                        record_use(facts, name, BindingUse::Returned);
                    }
                }
            }
            record_returned_subtype_use(
                expr,
                declared_return_type,
                facts,
                type_env,
                semantic_facts,
            );
            record_returned_call_result_use(
                expr,
                facts,
                internal_methods,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
                type_env,
            );
            if let Some(source) = sequence_element_preserving_return_source(expr) {
                record_returned_call_result_use(
                    source,
                    facts,
                    internal_methods,
                    current_type,
                    current_super_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                );
            }
            if let Expr::FieldAccess(receiver, field_name, _) = returned_storage
                && matches!(receiver.as_ref(), Expr::This)
            {
                if forwards_nullable_sequence_elements {
                    facts
                        .field_uses
                        .push(FieldUse::ReturnedNullableSequenceElements {
                            field_name: field_name.clone(),
                        });
                } else {
                    facts.field_uses.push(FieldUse::Returned {
                        field_name: field_name.clone(),
                    });
                }
            }
            analyze_return_expr(
                expr,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Stmt::Return(None) => {}
        Stmt::Expr(expr) => {
            if expr_mutates_self_field(
                expr,
                facts,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
            ) {
                facts.mutates_self = true;
            }
            analyze_expr(
                expr,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            analyze_expr(
                condition,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            let then_pattern_bindings = save_true_pattern_bindings(facts, condition);
            let then_non_null = activate_branch_non_null_binding(facts, condition, true);
            analyze_scoped_statements(
                &then_block.statements,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            restore_branch_non_null_binding(facts, then_non_null);
            restore_scoped_binding_uses(facts, then_pattern_bindings);
            if let Some(else_block) = else_block {
                let else_pattern_bindings = save_false_pattern_bindings(facts, condition);
                let else_non_null = activate_branch_non_null_binding(facts, condition, false);
                analyze_scoped_statements(
                    &else_block.statements,
                    facts,
                    current_type,
                    current_super_type,
                    declared_return_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
                restore_branch_non_null_binding(facts, else_non_null);
                restore_scoped_binding_uses(facts, else_pattern_bindings);
            }
        }
        Stmt::While {
            condition, body, ..
        } => {
            analyze_expr(
                condition,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            let body_pattern_bindings = save_true_pattern_bindings(facts, condition);
            let body_non_null = activate_branch_non_null_binding(facts, condition, true);
            analyze_scoped_statements(
                &body.statements,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            restore_branch_non_null_binding(facts, body_non_null);
            restore_scoped_binding_uses(facts, body_pattern_bindings);
        }
        Stmt::DoWhile {
            condition, body, ..
        } => {
            analyze_scoped_statements(
                &body.statements,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            analyze_expr(
                condition,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            let saved_init_bindings = save_direct_var_decl_bindings(facts, init);
            for stmt in init {
                analyze_stmt(
                    stmt,
                    facts,
                    current_type,
                    current_super_type,
                    declared_return_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
            if let Some(condition) = condition {
                analyze_expr(
                    condition,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
            for expr in update {
                analyze_expr(
                    expr,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
            let body_pattern_bindings = condition
                .as_ref()
                .map(|condition| save_true_pattern_bindings(facts, condition))
                .unwrap_or_default();
            let body_non_null = condition
                .as_ref()
                .and_then(|condition| activate_branch_non_null_binding(facts, condition, true));
            analyze_scoped_statements(
                &body.statements,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            restore_branch_non_null_binding(facts, body_non_null);
            restore_scoped_binding_uses(facts, body_pattern_bindings);
            restore_scoped_binding_uses(facts, saved_init_bindings);
        }
        Stmt::EnhancedFor {
            var_type,
            var_name: _,
            source_var_name,
            iterable,
            body,
            binding,
            ..
        } => {
            let storage_types =
                native_storage_type_env(&[iterable], facts, current_type, type_env, semantic_facts);
            record_native_iterable_formal_item_storage(
                iterable, facts, current_type, &storage_types, semantic_facts,
            );
            let source_ty = native_storage_expr_type(
                iterable,
                facts,
                current_type,
                &storage_types,
                semantic_facts,
            );
            if native_storage_value_type(&source_ty, &storage_types, semantic_facts)
                && crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
                    .retained_native_collection_kind(&source_ty)
                    .is_some()
                && let Some(source) = native_collection_storage_slot(
                    iterable,
                    facts,
                    current_type,
                    &storage_types,
                    semantic_facts,
                )
                && matches!(
                    source.root,
                    NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { .. })
                )
                && !facts
                    .native_collection_retention_requirements
                    .contains(&source)
            {
                // Java's cursor owns a reference to stored collection state;
                // a callback can reenter the owner and change that state.
                // Retain the allocation, never a field loan or snapshot copy.
                facts.native_collection_retention_requirements.push(source);
            }
            if let Some(binding) = binding
                && let Expr::Call {
                    receiver: Some(map),
                    name,
                    args,
                    ..
                } = iterable
                && args.is_empty()
                && matches!(name.as_str(), "entrySet" | "entry_set")
            {
                let types =
                    native_storage_type_env(&[map], facts, current_type, type_env, semantic_facts);
                let ty = native_storage_expr_type(map, facts, current_type, &types, semantic_facts);
                if native_storage_value_type(&ty, &types, semantic_facts)
                    && crate::stdlib::java_collection_kind_for_type(&ty)
                        .is_some_and(|kind| kind.is_map_like())
                    && let Some(slot) = native_collection_storage_slot(
                        map,
                        facts,
                        current_type,
                        &types,
                        semantic_facts,
                    )
                    && !crate::liveness::LivenessAnalysis::body_assigns_outer_binding(
                        body,
                        source_var_name,
                    )
                {
                    facts
                        .native_map_entry_backing_storage
                        .insert(binding.clone(), slot);
                }
            }
            let native_callback = crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
                .native_functional_carrier(var_type)
                .is_some();
            let reference_element = !matches!(var_type, JavaType::Primitive(_));
            if reference_element && let Some(binding) = binding {
                // Resolve the iterable in the enclosing scope: the loop
                // declaration may shadow the very binding being iterated.
                if (native_storage_value_type(&source_ty, &storage_types, semantic_facts)
                    || crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
                        .native_iterable_element_type(&source_ty)
                        .is_some())
                    && let Some(mut source) = native_collection_storage_slot(
                        iterable,
                        facts,
                        current_type,
                        &storage_types,
                        semantic_facts,
                    )
                {
                    source.path.push(0);
                    source.ty = var_type.clone();
                    let target = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Binding(binding.clone()),
                        path: vec![],
                        ty: var_type.clone(),
                        root_ty: var_type.clone(),
                    };
                    if native_callback {
                        // Reading an array/Iterable element copies its Java
                        // callback reference. Carry the exact child ABI into
                        // the loop binding without wrapping the facade in a
                        // new native container allocation.
                        facts
                            .nullable_collection_storage_flows
                            .push((source.clone(), target.clone()));
                        facts
                            .native_collection_reference_transfers
                            .push((source, target));
                    } else if native_storage_value_type(var_type, type_env, semantic_facts) {
                        facts.native_collection_storage_flows.push((source, target));
                    } else {
                        // Reading a reference element can produce null even
                        // though its Java loop declaration is plain String,
                        // Object or a source class. Preserve this value flow
                        // into the scoped binding and its consumers without
                        // demanding a native allocation for the referent.
                        facts
                            .nullable_collection_storage_flows
                            .push((source, target));
                    }
                }
            }
            analyze_expr(
                iterable,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            let saved_binding = facts.hide_visible_binding_for_scope(source_var_name);
            insert_binding_use_facts(
                facts,
                source_var_name.clone(),
                binding.clone(),
                var_type.clone(),
            );
            analyze_scoped_statements(
                &body.statements,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            restore_binding_use_facts(facts, source_var_name.clone(), saved_binding);
        }
        Stmt::Switch { selector, cases } => {
            analyze_expr(
                selector,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            for case in cases {
                let case_pattern_bindings = save_switch_case_pattern_bindings(facts, case);
                analyze_scoped_statements(
                    &case.statements,
                    facts,
                    current_type,
                    current_super_type,
                    declared_return_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
                restore_scoped_binding_uses(facts, case_pattern_bindings);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            analyze_scoped_statements(
                &block.statements,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            let saved_resource_bindings = save_direct_var_decl_bindings(facts, resources);
            let mut resource_env = type_env.clone();
            for resource in resources {
                analyze_stmt(
                    resource,
                    facts,
                    current_type,
                    current_super_type,
                    declared_return_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    &resource_env,
                    source_return_nullability,
                );
                resource_env.learn_stmt(resource);
            }
            analyze_scoped_statements(
                &body.statements,
                facts,
                current_type,
                current_super_type,
                declared_return_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                &resource_env,
                source_return_nullability,
            );
            for resource in resources.iter().rev() {
                if let Stmt::VarDecl { name, .. } = resource {
                    let close = Expr::Call { origin: Default::default(),
                        type_args: Vec::new(), receiver: Some(Box::new(Expr::Var(name.clone(), Default::default()))),
                        name: "close".to_string(), args: Vec::new(), resolved: None,
                    };
                    analyze_expr(
                        &close, facts, current_type, current_super_type, internal_methods,
                        field_names, field_types, semantic_facts, &resource_env,
                        source_return_nullability,
                    );
                }
            }
            restore_scoped_binding_uses(facts, saved_resource_bindings);
            for catch in catches {
                let mut catch_env = type_env.clone();
                let catch_ty = catch
                    .types
                    .first()
                    .cloned()
                    .unwrap_or_else(|| JavaType::Unknown("Throwable".to_string()));
                catch_env.insert_local(catch.source_name.clone(), catch_ty);
                let saved_catch_binding = facts.hide_visible_binding_for_scope(&catch.source_name);
                insert_binding_use_facts(
                    facts,
                    catch.source_name.clone(),
                    catch.binding.clone(),
                    catch
                        .types
                        .first()
                        .cloned()
                        .unwrap_or_else(|| JavaType::Unknown("Throwable".to_string())),
                );
                analyze_scoped_statements(
                    &catch.body.statements,
                    facts,
                    current_type,
                    current_super_type,
                    declared_return_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    &mut catch_env,
                    source_return_nullability,
                );
                restore_binding_use_facts(facts, catch.source_name.clone(), saved_catch_binding);
            }
            if let Some(finally_block) = finally_block {
                let mut finally_env = type_env.clone();
                analyze_scoped_statements(
                    &finally_block.statements,
                    facts,
                    current_type,
                    current_super_type,
                    declared_return_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    &mut finally_env,
                    source_return_nullability,
                );
            }
        }
        Stmt::Throw(expr) => analyze_expr(
            expr,
            facts,
            current_type,
            current_super_type,
            internal_methods,
            field_names,
            field_types,
            semantic_facts,
            type_env,
            source_return_nullability,
        ),
        Stmt::ConstructorInvocation {
            kind,
            args,
            resolved,
        } => {
            if let Some(call) = resolved {
                record_constructor_argument_value_domains(
                    args,
                    call,
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                );
            }
            let policy = constructor_invocation_boundary_policy(*kind);
            facts.constructor_call_sites.push(ConstructorCallSiteUse {
                name: "constructor".to_string(),
                compiled_charset_argument_indices: compiled_charset_arguments(
                    args, resolved.as_ref(), facts, current_type, type_env, semantic_facts,
                ),
                native_return_argument_calls: native_return_argument_calls(
                    args,
                    internal_methods,
                    facts,
                    current_type,
                    current_super_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                ),
                argument_result_calls: argument_result_calls(args),
                arg_count: args.len(),
                null_arg_indices: null_argument_indices(args),
                nullable_source_call_arg_indices: nullable_source_call_arg_indices(
                    args,
                    source_return_nullability,
                    semantic_facts,
                    facts,
                    current_type,
                    type_env,
                ),
                argument_bindings: call_argument_bindings(args, facts),
                argument_self_fields: call_argument_self_fields(args, facts, field_names),
                boundary: policy.boundary,
                collection_argument_origins: collection_argument_origins(
                    args,
                    type_env,
                    semantic_facts,
                ),
                resolved: resolved.clone(),
            });
            for (arg_index, arg) in args.iter().enumerate() {
                record_call_arg_use(
                    facts,
                    current_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    arg,
                    "constructor",
                    None,
                    args.len(),
                    arg_index,
                    policy.boundary,
                );
                analyze_nested_argument_expr(
                    arg,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
        }
        Stmt::LocalType(_) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}

pub fn constructor_invocation_boundary_policy(
    kind: ConstructorInvocationKind,
) -> ConstructorInvocationBoundaryPolicy {
    let boundary = match kind {
        ConstructorInvocationKind::This => CallArgumentBoundary::InternalSameType,
        ConstructorInvocationKind::Super => CallArgumentBoundary::Unknown,
    };
    ConstructorInvocationBoundaryPolicy { kind, boundary }
}

fn is_unshadowed_field_name(
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
    name: &str,
) -> bool {
    field_names.contains(name) && !facts.name_binding_is_current(name)
}

fn call_result_boundary_policy_with_context(
    expr: &Expr,
    internal_methods: &HashSet<String>,
    facts: &MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
) -> Option<CallResultBoundaryPolicy> {
    match expr {
        Expr::Call {
            receiver,
            name,
            args,
            resolved,
            ..
        } => {
            let receiver_type = receiver.as_deref().and_then(|receiver| {
                call_result_receiver_type_with_context(
                    receiver,
                    facts,
                    current_type,
                    current_super_type,
                    field_names,
                    field_types,
                    semantic_facts,
                )
                .or_else(|| {
                    // Native views may have a fluent external call receiver,
                    // with no source ResolvedCall. Reuse indexed external
                    // return planning and only enrich the inspected locals.
                    if !semantic_facts
                        .facts
                        .native_return_allocations
                        .keys()
                        .any(|key| key.member_name() == name && key.arity() == args.len())
                    {
                        return None;
                    }
                    let types = native_storage_type_env(
                        &[receiver],
                        facts,
                        current_type,
                        type_env,
                        semantic_facts,
                    );
                    if let Expr::Call {
                        receiver,
                        name,
                        args,
                        ..
                    } = receiver
                    {
                        crate::call_plan::external_call_lowered_type_with_external_index(
                            receiver.as_deref(),
                            name,
                            args.len(),
                            semantic_facts.facts,
                            &semantic_facts.external_lookup,
                            &types,
                            Some(current_type),
                        )
                        .and_then(|lowered| lowered.java_ty().cloned())
                    } else {
                        Some(crate::types::infer_expr_type(receiver, &types))
                    }
                })
            });
            let boundary =
                call_argument_boundary_policy(receiver.as_deref(), name, internal_methods).boundary;
            let boundary =
                resolved_receiver_call_boundary(boundary, receiver.as_deref(), resolved.as_ref());
            let boundary = modeled_receiver_call_boundary(
                boundary,
                receiver_type.as_ref(),
                name,
                args.len(),
                semantic_facts,
                type_env,
            );
            let boundary =
                source_receiver_call_boundary(boundary, receiver_type.as_ref(), semantic_facts);
            Some(CallResultBoundaryPolicy {
                name: name.clone(),
                arg_count: args.len(),
                boundary,
                receiver_type,
                resolved: resolved.clone(),
            })
        }
        Expr::New { resolved, .. } => Some(CallResultBoundaryPolicy {
            name: "new".to_string(),
            arg_count: 0,
            receiver_type: None,
            boundary: constructor_result_boundary_policy(resolved.as_ref()),
            resolved: None,
        }),
        _ => None,
    }
}

fn call_result_boundary_policies_with_context(
    expr: &Expr,
    internal_methods: &HashSet<String>,
    facts: &MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
) -> Vec<CallResultBoundaryPolicy> {
    match expr {
        Expr::Cast { expr, .. } => call_result_boundary_policies_with_context(
            expr,
            internal_methods,
            facts,
            current_type,
            current_super_type,
            field_names,
            field_types,
            semantic_facts,
            type_env,
        ),
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            let mut policies = call_result_boundary_policies_with_context(
                then_expr,
                internal_methods,
                facts,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
                type_env,
            );
            policies.extend(call_result_boundary_policies_with_context(
                else_expr,
                internal_methods,
                facts,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
                type_env,
            ));
            policies
        }
        _ => call_result_boundary_policy_with_context(
            expr,
            internal_methods,
            facts,
            current_type,
            current_super_type,
            field_names,
            field_types,
            semantic_facts,
            type_env,
        )
        .into_iter()
        .collect(),
    }
}

fn call_result_receiver_type_with_context(
    receiver: &Expr,
    facts: &MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    match receiver {
        Expr::Var(name, _) if is_unshadowed_field_name(facts, field_names, name) => {
            source_field_type(current_type, name, field_types, semantic_facts)
        }
        Expr::FieldAccess(inner, field_name, _) if matches!(inner.as_ref(), Expr::This) => {
            source_field_type(current_type, field_name, field_types, semantic_facts)
        }
        Expr::Super => current_super_type.map(|name| JavaType::Unknown(name.to_string())),
        _ => call_result_receiver_type(receiver, facts),
    }
}

fn call_result_receiver_type(receiver: &Expr, facts: &MethodUsageFacts) -> Option<JavaType> {
    match receiver {
        Expr::Var(name, _) => agreed_binding_java_type(facts, name),
        Expr::This | Expr::Super => None,
        Expr::Cast { ty, .. } => Some(ty.clone()),
        _ => None,
    }
}

fn assigned_subtype_local_actual_type(
    value: &Expr,
    target_ty: &JavaType,
    type_env: &TypeEnv,
    semantic_facts: &UsageAnalysisContext<'_>,
    facts: &MethodUsageFacts,
) -> Option<JavaType> {
    // The usage TypeEnv contains declaration binders, not the evolving local
    // binding table. Reuse its lexical binding facts for local upcasts just
    // as source argument and return boundaries already do.
    let actual_ty = match value {
        Expr::Var(name, _) => agreed_binding_java_type(facts, name)
            .unwrap_or_else(|| crate::types::infer_expr_type(value, type_env)),
        _ => crate::types::infer_expr_type(value, type_env),
    };
    assigned_subtype_actual_type(&actual_ty, target_ty, type_env, semantic_facts)
}

fn assigned_subtype_actual_type(
    actual_ty: &JavaType,
    target_ty: &JavaType,
    type_env: &TypeEnv,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    if actual_ty != target_ty
        && semantic_facts
            .hierarchy_subtype_policy(actual_ty, target_ty)
            .reaches()
    {
        return Some(actual_ty.clone());
    }
    if let Some(bound_ty) = assigned_subtype_actual_type_from_type_param_bound(
        actual_ty,
        target_ty,
        type_env,
        semantic_facts,
    ) {
        return Some(bound_ty);
    }
    assigned_subtype_actual_type_from_source_hierarchy_alias(actual_ty, target_ty, semantic_facts)
}

fn assigned_subtype_actual_type_from_type_param_bound(
    actual_ty: &JavaType,
    target_ty: &JavaType,
    type_env: &TypeEnv,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    let actual_name = usage_java_type_name(actual_ty)?;
    let bound_ty = type_env.type_param_bound(actual_name)?;
    if bound_ty == target_ty {
        return None;
    }
    semantic_facts
        .hierarchy_subtype_policy(bound_ty, target_ty)
        .reaches()
        .then(|| bound_ty.clone())
}

fn assigned_subtype_actual_type_from_source_hierarchy_alias(
    actual_ty: &JavaType,
    target_ty: &JavaType,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    let actual_name = usage_java_type_name(actual_ty)?;
    let target_name = usage_java_type_name(target_ty)?;
    let actual_simple = simple_usage_type_name(actual_name);
    let target_simple = simple_usage_type_name(target_name);
    if actual_simple == target_simple {
        return None;
    }
    let candidates = semantic_facts
        .type_capability_overrides
        .iter()
        .filter(|fact| {
            fact.provenance == crate::facts::FactProvenance::ParsedSource
                && simple_usage_type_name(&fact.type_name) == actual_simple
        })
        .collect::<Vec<_>>();
    let [candidate] = candidates.as_slice() else {
        return None;
    };
    let qualified_actual = JavaType::Named {
        name: candidate.type_name.clone(),
        args: Vec::new(),
    };
    let reaches_target = semantic_facts
        .reachable_hierarchy_edges_for_type(&qualified_actual)
        .iter()
        .any(|edge| simple_usage_type_name(&edge.super_name) == target_simple);
    reaches_target.then_some(qualified_actual)
}

fn simple_usage_type_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn analyze_expr(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
) {
    analyze_expr_with_context(
        expr,
        facts,
        current_type,
        current_super_type,
        internal_methods,
        field_names,
        field_types,
        semantic_facts,
        type_env,
        source_return_nullability,
        false,
    );
}

fn analyze_return_expr(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    _declared_return_type: Option<&JavaType>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
) {
    analyze_expr_with_context(
        expr,
        facts,
        current_type,
        current_super_type,
        internal_methods,
        field_names,
        field_types,
        semantic_facts,
        type_env,
        source_return_nullability,
        true,
    );
}

fn analyze_nested_argument_expr(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
) {
    if matches!(expr, Expr::Var(_, _)) {
        return;
    }
    analyze_expr(
        expr,
        facts,
        current_type,
        current_super_type,
        internal_methods,
        field_names,
        field_types,
        semantic_facts,
        type_env,
        source_return_nullability,
    );
}

fn call_receiver_is_self(receiver: Option<&Expr>) -> bool {
    matches!(receiver, None | Some(Expr::This) | Some(Expr::Super))
}

fn null_argument_indices(args: &[Expr]) -> Vec<usize> {
    args.iter()
        .enumerate()
        .filter_map(|(index, arg)| expr_is_null_literal(arg).then_some(index))
        .collect()
}

fn call_argument_bindings(args: &[Expr], facts: &MethodUsageFacts) -> Vec<(usize, BindingId)> {
    args.iter()
        .enumerate()
        .filter_map(|(index, arg)| {
            let Expr::Var(name, _) = arg else {
                return None;
            };
            facts
                .visible_binding_id_for_name(name)
                .map(|binding| (index, binding))
        })
        .collect()
}

fn non_null_argument_indices(args: &[Expr], facts: &MethodUsageFacts) -> Vec<usize> {
    args.iter()
        .enumerate()
        .filter_map(|(index, arg)| {
            let Expr::Var(name, _) = arg else {
                return None;
            };
            let refined = facts
                .visible_binding_id_for_name(name)
                .is_some_and(|binding| facts.active_non_null_bindings.contains(&binding))
                || (facts.visible_binding_id_for_name(name).is_none()
                    && facts.active_non_null_idless_names.contains(name));
            refined.then_some(index)
        })
        .collect()
}

fn call_argument_self_fields(
    args: &[Expr],
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
) -> Vec<(usize, String)> {
    args.iter()
        .enumerate()
        .filter_map(|(index, arg)| {
            self_field_name(arg, facts, field_names).map(|field| (index, field.to_string()))
        })
        .collect()
}

/// Enrich only the expressions under inspection, using lexical binding facts
/// rather than copying every callable local or guessing names across scopes.
fn native_storage_expr_type(
    expr: &Expr,
    facts: &MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> JavaType {
    let ty = match expr {
        Expr::Var(name, _) => facts.visible_binding_id_for_name(name).and_then(|binding|facts.raw_binding_types.get(&binding).cloned()).or_else(||agreed_binding_java_type(facts,name))
            .or_else(|| {
                context
                    .source_symbols
                    .as_ref()?
                    .source_lexical_field_identity(owner, name)
                    .map(|(owner,name,ty)|context.raw_storage.field(&owner,&name).unwrap_or(ty))
            })
            .unwrap_or_else(|| crate::types::infer_expr_type(expr, types)),
        Expr::This => JavaType::Named {
            name: owner.into(),
            args: vec![],
        },
        Expr::FieldAccess(receiver, field, _) => {
            let ty = native_storage_expr_type(receiver, facts, owner, types, context);
            context
                .source_symbols
                .as_ref()
                .and_then(|symbols| symbols.source_field_identity_for_receiver(&ty, field))
                .map(|(owner,name,ty)|context.raw_storage.field(&owner,&name).unwrap_or(ty))
                .unwrap_or_else(|| crate::types::infer_expr_type(expr, types))
        }
        Expr::Call { receiver: Some(receiver), name, args, resolved, .. } => {
            let receiver_ty = native_storage_expr_type(receiver, facts, owner, types, context);
            let base = crate::types::optional_element_type(&receiver_ty)
                .unwrap_or_else(|| receiver_ty.clone());
            let source_owned = resolved.as_ref().is_some_and(|call| {
                crate::call_plan::java_type_owner_is_parsed_source(
                    &call.declaring_type, types, context.facts,
                )
            });
            let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
            let native_result = (!source_owned).then(|| {
                effective.native_functional_carrier(&receiver_ty)
                    .filter(|sam| sam.method() == name && sam.inputs().len() == args.len())
                    .and_then(|sam| match &base {
                        JavaType::Named { args, .. } => sam.return_type(args),
                        _ => None,
                    })
                    .or_else(|| native_stored_call_result_type(
                        receiver, name, args, &receiver_ty, types, context,
                    ))
            }).flatten();
            resolved.as_ref().and_then(|call|context.raw_storage.result(call)).or(native_result).unwrap_or_else(|| crate::types::infer_expr_type(expr, types))
        }
        Expr::Call{resolved:Some(call),..}=>context.raw_storage.result(call).unwrap_or_else(||crate::types::infer_expr_type(expr,types)),
        _ => crate::types::infer_expr_type(expr, types),
    };
    native_storage_bound_type(ty, types, context)
}

/// Successful native reads retain their stored child's Java domain. A nominal
/// external compatibility return (such as E/V) is not a new storage root.
fn native_stored_call_result_type(
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    receiver_ty: &JavaType,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    use crate::call_plan::NativeCollectionMethod;
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    let child = |index| crate::shape_projection::native_protocol_child_java_type(
        receiver_ty, index, &effective,
    );
    if let Some(element) = crate::call_plan::native_cursor_returned_child(
        receiver_ty, name, args.len(), types, context.facts,
    ) {
        return Some(element);
    }
    if args.is_empty() && effective.native_map_entry_type_args(receiver_ty).is_some()
        && let Some(index) = crate::call_plan::native_map_entry_accessor_index(name)
    {
        return child(index);
    }
    let method = native_storage_method_for_type(receiver, name, args, receiver_ty, types, context)?;
    if let Some(index) = method.result_child() {
        return child(index);
    }
    let (owner, element) = match method {
        NativeCollectionMethod::MapKeys => ("java.util.Set", child(0)?),
        NativeCollectionMethod::MapValues => ("java.util.Collection", child(1)?),
        NativeCollectionMethod::Iterator => ("java.util.Iterator", child(0)?),
        NativeCollectionMethod::ListIterator => ("java.util.ListIterator", child(0)?),
        NativeCollectionMethod::MapIter => ("java.util.Set", JavaType::Named {
            name: "java.util.Map.Entry".into(), args: vec![child(0)?, child(1)?],
        }),
        NativeCollectionMethod::ListSubList => return Some(receiver_ty.clone()),
        _ => return None,
    };
    Some(JavaType::Named { name: owner.into(), args: vec![element] })
}

fn native_storage_bound_type(
    ty: JavaType,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> JavaType {
    let mut candidate = ty.clone();
    let mut seen = HashSet::new();
    loop {
        let JavaType::Named { name, args } = &candidate else {
            return ty;
        };
        if !args.is_empty() || !seen.insert(name.clone()) {
            return ty;
        }
        let Some(bound) = types.type_param_bound(name) else {
            return ty;
        };
        if crate::effective_facts::EffectiveFacts::new(context.facts)
            .retained_native_map_kind(bound)
            .is_some()
        {
            return bound.clone();
        }
        candidate = bound.clone();
    }
}

fn native_storage_type_env(
    expressions: &[&Expr],
    facts: &MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> TypeEnv {
    let mut types = types.clone();
    for expr in expressions {
        crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut |expr| {
            // A simple bound method-reference receiver is stored as a target
            // string, not a Var child visited by the expression walker.
            let name = match expr {
                Expr::Var(name, _) => Some(name),
                Expr::MethodReference { target, receiver: None, .. } => Some(target),
                _ => None,
            };
            if let Some(name) = name {
                if let Some(ty) = facts.visible_binding_id_for_name(name).and_then(|id|facts.raw_binding_types.get(&id).cloned()).or_else(||agreed_binding_java_type(facts,name)) {
                    types.insert_local(name, ty);
                } else if let Some((declaring_owner, java_name, ty)) = context
                    .source_symbols
                    .as_ref()
                    .and_then(|symbols| symbols.source_lexical_field_identity(owner, name))
                    && (!matches!(expr, Expr::MethodReference { .. }) || java_name == *name)
                {
                    types.insert_field(name, context.raw_storage.field(&declaring_owner,&java_name).unwrap_or(ty));
                }
            }
        });
    }
    if context.source_symbols.is_some() {
        for expr in expressions {
            crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut |expr| {
                if let Expr::FieldAccess(receiver, field, _) = expr {
                    let receiver_ty =
                        native_storage_expr_type(receiver, facts, owner, &types, context);
                    let Some((declaring_owner, java_name, ty)) = context.source_symbols.as_ref().and_then(|symbols| {
                        symbols.source_field_identity_for_receiver(&receiver_ty, field)
                    }) else {
                        // An unresolved qualified owner is not evidence of a
                        // value field. Inventing one here hides SDK type paths
                        // from the shared static-owner planner.
                        return;
                    };
                    let ty=context.raw_storage.field(&declaring_owner,&java_name).unwrap_or(ty);
                    if matches!(receiver.as_ref(), Expr::This) {
                        types.insert_field(field, ty);
                    } else {
                        let receiver_ty =
                            native_storage_expr_type(receiver, facts, owner, &types, context);
                        let receiver_ty = crate::types::optional_element_type(&receiver_ty)
                            .unwrap_or(receiver_ty);
                        if let Some(owner) = usage_java_type_name(&receiver_ty) {
                            types.insert_type_field(owner, field, ty);
                        }
                    }
                }
            });
        }
    }
    types
}

fn verified_native_stored_read(
    slot: &NativeCollectionStorageSlot, facts: &MethodUsageFacts, context: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    let read = |origin: &crate::original_java_authority::OriginalTypeUseId, root: &JavaType|
        crate::erased_reference_storage::verified_native_erased_stored_read(origin, root, &slot.path, context.facts);
    match &slot.root {
        NativeCollectionStorageRoot::Binding(binding) => {
            let (origin, root) = facts.stored_read_binding_origins.get(binding)?; read(origin, root)
        }
        NativeCollectionStorageRoot::Return => {
            let (origin, root) = facts.stored_read_return_origin.as_ref()?; read(origin, root)
        }
        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { owner, name }) =>
            context.raw_storage.stored_erased_read(owner, name, usize::MAX, &slot.path, context.facts),
        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call)) =>
            context.raw_storage.stored_erased_read(&call.declaring_type, &call.rust_name, usize::MAX-1, &slot.path, context.facts),
        NativeCollectionStorageRoot::MethodArgument { call, index } =>
            context.raw_storage.stored_erased_read(&call.declaring_type, &call.rust_name, *index, &slot.path, context.facts),
        NativeCollectionStorageRoot::ConstructorArgument { call, index } =>
            context.raw_storage.stored_erased_read(&call.declaring_type, &format!("@ctor:{}", call.rust_name), *index, &slot.path, context.facts),
    }
}

fn native_storage_value_type(
    ty: &JavaType,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> bool {
    let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
    (crate::native_properties_storage::default_owner(&ty,context.facts).is_some()
        && !usage_java_type_name(&ty).is_some_and(|name|types.is_type_parameter_name(name)))
        || matches!(ty, JavaType::Array(_))
        || crate::effective_facts::EffectiveFacts::new(context.facts).native_sequence_reference_carrier(&ty)
        || crate::effective_facts::EffectiveFacts::new(context.facts).native_matcher_reference_carrier(&ty)
        || crate::effective_facts::EffectiveFacts::new(context.facts).native_number_reference_carrier(&ty)
        || crate::effective_facts::EffectiveFacts::new(context.facts).native_erased_object_carrier(&ty)
        || crate::effective_facts::EffectiveFacts::new(context.facts).native_boxed_number_primitive(&ty).is_some()
        || (crate::stdlib::java_collection_kind_for_type(&ty).is_some()
            && usage_java_type_name(&ty).is_some_and(|name| {
                crate::stdlib::is_known_java_platform_subtype(name, "Collection")
                    || crate::stdlib::is_known_java_platform_subtype(name, "Map")
            })
            && !usage_java_type_name(&ty).is_some_and(|name| {
                crate::call_plan::java_type_owner_is_parsed_source(name, types, context.facts)
            }))
}

fn native_bulk_collection_type(
    ty: &JavaType,
    facts: &MethodUsageFacts,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
    let JavaType::Named { name, args } = &ty else {
        return None;
    };
    // An unbounded declaration is absent from some lightweight TypeEnvs.
    // Its spelling is not evidence of a platform collection. Bound receivers
    // must first have a real projected storage endpoint, rather than inventing
    // child[0] under the nominal type parameter.
    if !name.contains('.') && facts.type_params_in_scope.contains(name) {
        return None;
    }
    let selected = JavaType::Named {
        name: types.static_type_alias(name).unwrap_or(name).to_string(),
        args: args.clone(),
    };
    (native_storage_value_type(&selected, types, context)
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .retained_native_collection_kind(&selected)
            .is_some())
    .then_some(selected)
}

fn record_properties_source_store(expr:&Expr, receiver:NativeCollectionStorageSlot, role:NativePropertiesEntryRole,
    facts:&mut MethodUsageFacts,owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>){
    if let Expr::Ternary{then_expr,else_expr,..}=expr{
        record_properties_source_store(then_expr,receiver.clone(),role,facts,owner,types,context);
        record_properties_source_store(else_expr,receiver,role,facts,owner,types,context);return;
    }
    if let Expr::Binary{op:BinaryOp::Assign,right,..}=expr{
        record_properties_source_store(right,receiver,role,facts,owner,types,context);return;
    }
    let ty=native_storage_expr_type(expr,facts,owner,types,context);
    let Some(name)=usage_java_type_name(crate::types::without_nullable(&ty))else{return;};
    if types.is_type_parameter_name(name)||facts.type_params_in_scope.iter().any(|binder|binder==name)
        ||!crate::effective_facts::EffectiveFacts::new(context.facts).has_parsed_source_definition(crate::types::without_nullable(&ty)){return;}
    let Some(symbols)=context.source_symbols.as_ref()else{return;};
    let selected=symbols.source_type_name(name);
    if !symbols.has_source_type(selected){return;}
    let source=native_collection_storage_slot(expr,facts,owner,types,context);
    if source.is_none()&&!matches!(expr,Expr::New{body:None,..}|Expr::This){return;}
    let row=NativePropertiesSourceRetention{owner:selected.to_string(),ty,source,receiver,role};
    if !facts.native_properties_source_retentions.contains(&row){facts.native_properties_source_retentions.push(row);}
}

fn record_native_iterator_erased_copy_requirement(
    expr: &Expr, facts: &mut MethodUsageFacts, owner: &str,
    types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call { receiver:Some(receiver), name, args, resolved, .. }=expr else{return;};
    if !matches!(name.as_str(),"iterator"|"listIterator"|"list_iterator"|"next"|"previous"|"nextElement"|"next_element"){return;}
    let types=native_storage_type_env(&[expr],facts,owner,types,context);
    let ty=native_storage_expr_type(receiver,facts,owner,&types,context);
    let effective=crate::effective_facts::EffectiveFacts::new(context.facts);
    let factory=matches!(name.as_str(),"iterator"|"listIterator"|"list_iterator");
    if crate::call_plan::facade_abi_for_receiver_call(receiver,name,args,context.facts,&context.external_lookup,&types)
        .is_some_and(|row|matches!(row.provenance,crate::facts::FactProvenance::UserOverride|crate::facts::FactProvenance::ExternalLibraryPack)){return;}
    let source=if factory {
        let crate::call_plan::CallExprPlan::Target(crate::call_plan::CallTargetPlan::NativeCollectionMethod{method,..})=
            crate::call_plan::plan_call_expr_with_external_index(Some(receiver),name,args,resolved.as_ref(),context.facts,&context.external_lookup,&types)
        else{return;};
        if !matches!(method,crate::call_plan::NativeCollectionMethod::Iterator|crate::call_plan::NativeCollectionMethod::ListIterator){return;}
        let JavaType::Named{name:native,..}=crate::types::without_nullable(&ty)else{return;};
        let short=match native.as_str(){
            "List"|"java.util.List"=>"List","Collection"|"java.util.Collection"=>"Collection",
            "ArrayList"|"java.util.ArrayList"=>"ArrayList","LinkedList"|"java.util.LinkedList"=>"LinkedList",
            "Set"|"java.util.Set"=>"Set","HashSet"|"java.util.HashSet"=>"HashSet",
            "LinkedHashSet"|"java.util.LinkedHashSet"=>"LinkedHashSet",_=>return,
        };
        let argument_types=args.iter().map(|arg|native_storage_expr_type(arg,facts,owner,&types,context)).collect::<Vec<_>>();
        let override_fact=|p|matches!(p,crate::facts::FactProvenance::UserOverride|crate::facts::FactProvenance::ExternalLibraryPack|crate::facts::FactProvenance::ParsedSource);
        for selected in [native.as_str(),&format!("java.util.{short}")] {
            if context.facts.external_rust_result_for_receiver(Some(selected),name,Some(args.len())).is_some_and(|row|override_fact(row.provenance))
                ||context.facts.external_rust_return_type_for_receiver(Some(selected),name,Some(args.len())).is_some_and(|row|override_fact(row.provenance))
                ||context.facts.external_crate_api_mapping_for_receiver(selected,name,Some(args.len())).is_some_and(|row|override_fact(row.provenance))
                ||context.facts.external_api_effect_for_call(Some(selected),name,&argument_types).is_some_and(|row|override_fact(row.provenance))
            {return;}
        }
        if types.is_type_parameter_name(native)||facts.type_params_in_scope.iter().any(|binder|binder==native)
            ||crate::call_plan::java_type_owner_is_parsed_source(native,&types,context.facts)
            ||[native.as_str(),&format!("java.util.{short}")].into_iter().any(|owner|
                !effective.allows_platform_hierarchy_fallback(owner)
                    ||crate::native_jdk_string::replacement_backend_selected(owner,&effective)){return;}
        native_sequence_element_storage_slot(receiver,facts,owner,&types,context)
    }else{
        if crate::expr_shape::native_cursor_read_child_for_type(receiver,name,args,resolved.as_ref(),&ty,&types,context.facts).is_none(){return;}
        native_collection_storage_slot(receiver,facts,owner,&types,context).and_then(|slot|slot.child(&[0]))
    };
    let Some(source)=source else{return;};
    let read = crate::shape_projection::native_protocol_child_java_type(&ty,0,&effective)
        .or_else(|| (!factory).then(||crate::expr_shape::native_cursor_read_child_for_type(receiver,name,args,resolved.as_ref(),&ty,&types,context.facts)).flatten());
    if read.as_ref().is_some_and(|read|effective.native_erased_object_carrier(read)) {
        if factory {
            // A Java cursor retains its actual collection/backing-map owner.
            // Reuse the live retained iterator path, not a Vec snapshot. The
            // copied child endpoint may already project through map.values().
            let mut parent=source.clone();
            if parent.path.pop().is_some()
                && let Some(ty)=crate::slot_shape::RustSlotShape::native_child_type_at_path(&parent.root_ty,&parent.path)
            {
                parent.ty=ty;
                if native_storage_value_type(&parent.ty,&types,context)
                    && !facts.native_collection_retention_requirements.contains(&parent)
                {facts.native_collection_retention_requirements.push(parent);}
            }
        }
        if !facts.native_erased_copy_requirements.contains(&source){facts.native_erased_copy_requirements.push(source);}
    }
}

/// A fresh SOURCE object stored through an exact native List operation is an
/// original owning-reference producer even without an intervening Object local
/// or return. The actual child endpoint remains subject to the independent
/// original erased-position proof; this is not a canonical-storage grant.
fn record_native_list_source_producer(
    expr: &Expr, facts: &mut MethodUsageFacts, owner: &str,
    types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return; };
    if !matches!(name.as_str(), "add" | "set") { return; }
    let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
    if crate::call_plan::facade_abi_for_receiver_call(receiver, name, args, context.facts,
        &context.external_lookup, &storage_types).is_some_and(|abi| matches!(abi.provenance,
            crate::facts::FactProvenance::UserOverride | crate::facts::FactProvenance::ExternalLibraryPack
                | crate::facts::FactProvenance::ParsedSource)) { return; }
    let crate::call_plan::CallExprPlan::Target(crate::call_plan::CallTargetPlan::NativeCollectionMethod {
        method, receiver_ty, ..
    }) = crate::call_plan::plan_call_expr_with_external_index(Some(receiver), name, args,
        resolved.as_ref(), context.facts, &context.external_lookup, &storage_types) else { return; };
    if !matches!(method, crate::call_plan::NativeCollectionMethod::ListAdd
        | crate::call_plan::NativeCollectionMethod::ListInsert | crate::call_plan::NativeCollectionMethod::ListSet) { return; }
    let receiver_ty = receiver_ty.unwrap_or_else(|| native_storage_expr_type(receiver, facts, owner, &storage_types, context));
    let JavaType::Named { name: native, .. } = crate::types::without_nullable(&receiver_ty) else { return; };
    let short = match native.as_str() {
        "List" | "java.util.List" => "List", "ArrayList" | "java.util.ArrayList" => "ArrayList",
        "LinkedList" | "java.util.LinkedList" => "LinkedList", _ => return,
    };
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    if storage_types.is_type_parameter_name(native) || facts.type_params_in_scope.iter().any(|binder| binder == native)
        || crate::call_plan::java_type_owner_is_parsed_source(native, &storage_types, context.facts) { return; }
    let argument_types = args.iter().map(|arg| native_storage_expr_type(arg, facts, owner, &storage_types, context)).collect::<Vec<_>>();
    let replaced = |p| matches!(p, crate::facts::FactProvenance::UserOverride
        | crate::facts::FactProvenance::ExternalLibraryPack | crate::facts::FactProvenance::ParsedSource);
    for selected in [native.as_str(), &format!("java.util.{short}")] {
        if !effective.allows_platform_hierarchy_fallback(selected)
            || crate::native_jdk_string::replacement_backend_selected(selected, &effective)
            // Exact short-name selection can otherwise return a built-in
            // before consulting the proven qualified native owner's facade.
            || context.facts.facade_abi_for_external_call(selected, name, args.len(), &argument_types)
                .is_some_and(|row| replaced(row.provenance))
            || context.facts.external_rust_result_for_receiver(Some(selected), name, Some(args.len())).is_some_and(|row| replaced(row.provenance))
            || context.facts.external_rust_return_type_for_receiver(Some(selected), name, Some(args.len())).is_some_and(|row| replaced(row.provenance))
            || context.facts.external_crate_api_mapping_for_receiver(selected, name, Some(args.len())).is_some_and(|row| replaced(row.provenance))
            || context.facts.external_api_effect_for_call(Some(selected), name, &argument_types).is_some_and(|row| replaced(row.provenance)) { return; }
    }
    let Some(container) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context) else { return; };
    for (argument, child) in method.stored_argument_children() {
        let Some(value) = args.get(*argument) else { continue; };
        let Some(target) = container.child(&[*child]) else { continue; };
        if !effective.native_erased_object_carrier(&crate::types::generic_read_type_preserving_optional(&target.ty)) { continue; }
        let source_ty = native_storage_expr_type(value, facts, owner, &storage_types, context);
        let source_ty = crate::types::without_nullable(&source_ty);
        if usage_java_type_name(source_ty).is_some_and(|name| storage_types.is_type_parameter_name(name)
            || facts.type_params_in_scope.iter().any(|binder| binder == name))
            || !effective.has_parsed_source_definition(source_ty) { continue; }
        // Existing bindings retain their ORIGINAL source header in the real
        // receiver child domain. Only birth provenance stays fresh-only.
        record_source_header_retention(value, target.clone(), facts, owner, &storage_types, context, SourceHeaderRetentionKind::List);
        if matches!(value, Expr::New { body: None, .. } | Expr::This) {
            record_native_value_domain_storage(value, target, facts, owner, &storage_types, context);
        }
    }
}

/// A selected native reference cursor delivers its Item into the actual
/// Consumer input. This is directional qualifier/value flow, not an alias of
/// cursor/Consumer roots or permission to choose either physical carrier.
fn record_native_spliterator_action_domains(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call {receiver:Some(receiver), args, ..} = expr else {return};
    let [argument] = args.as_slice() else {return};
    let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
    let receiver_type = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
    if crate::java_spliterator_shape::NativeSpliteratorKind::for_java_type(&receiver_type)
        != Some(crate::java_spliterator_shape::NativeSpliteratorKind::Object)
        || !matches!(crate::native_spliterator_call::selected_default_operation(
            expr, &receiver_type, &storage_types, context.facts),
            Some(crate::native_spliterator_call::Operation::Advance
                | crate::native_spliterator_call::Operation::Bulk))
    {return;}
    let Some(source) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
        .and_then(|slot|slot.child(&[0])) else {return};
    let item_type = crate::types::generic_read_type_preserving_optional(&source.ty);
    let expected = JavaType::Named {name:"java.util.function.Consumer".into(),args:vec![
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(item_type.clone()))))]};
    let actual_type = if matches!(argument, Expr::Lambda {..}) {expected.clone()}
        else {native_storage_expr_type(argument, facts, owner, &storage_types, context)};
    let JavaType::Named {name, args} = crate::types::without_nullable(&actual_type) else {return};
    if !matches!(name.as_str(), "Consumer"|"java.util.function.Consumer") || args.len()!=1
        || storage_types.is_type_parameter_name(name)
        || context.source_symbols.as_ref().is_some_and(|symbols|symbols.has_source_type(name))
        || crate::call_plan::java_type_owner_is_parsed_source(name, &storage_types, context.facts)
    {return;}
    let input = crate::types::generic_input_type(&args[0]);
    for spelling in ["Consumer", "java.util.function.Consumer"] {
        if !crate::native_operation_backend::default_owner(spelling, context.facts)
            || !crate::native_operation_backend::default_member(spelling,"accept",1,
                std::slice::from_ref(&input),context.facts) {return;}
    }
    let targets = if let Expr::Lambda {params, ..} = argument {
        let [param] = params.as_slice() else {return};
        let Some(binding) = param.binding.clone() else {return};
        let ty = param.ty.clone().unwrap_or(input);
        vec![NativeCollectionStorageSlot {root:NativeCollectionStorageRoot::Binding(binding),
            path:vec![],root_ty:ty.clone(),ty}]
    } else {
        let Some(targets) = functional_expr_domains(argument,Some(0),Some(&actual_type),facts,
            owner,&storage_types,context) else {return};
        targets.into_iter().filter_map(|target| match target {
            FunctionalExprDomain::Stored(slot)=>Some(slot), _=>None,
        }).collect()
    };
    for target in targets {
        record_functional_value_domain_transfer(source.clone(),target,facts,&storage_types,context);
    }
}

fn record_native_call_input_domains(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return;
    };
    record_native_spliterator_action_domains(expr, facts, owner, types, context);
    if crate::call_plan::native_reference_stream_array_generator(expr,&native_storage_type_env(&[expr],facts,owner,types,context),context.facts){
        let storage_types=native_storage_type_env(&[expr],facts,owner,types,context);
        if let Some(produced)=native_array_generator_result_slot(&args[0],facts,owner,&storage_types,context){
            if !facts.native_collection_retention_requirements.contains(&produced){facts.native_collection_retention_requirements.push(produced.clone());}
            record_native_stream_item_domains(receiver,&produced,facts,owner,&storage_types,context);
        }
    }
    {
        let mut operands=vec![receiver.as_ref()];operands.extend(args.iter());
        let storage_types=native_storage_type_env(&operands,facts,owner,types,context);
        if let Some(plan)=crate::native_properties_plan::select(expr,&storage_types,context.facts){
            use crate::native_properties_plan::NativePropertiesOperation as P;
            if matches!(plan.operation,P::Get|P::ContainsKey) {
                if let Some(query)=args.first(){record_object_query_source_header(query,facts,owner,&storage_types,context);}
            }
            if matches!(plan.operation,P::Put|P::Get|P::ContainsKey)
                && let Some(parent)=native_collection_storage_slot(receiver,facts,owner,&storage_types,context){
                for arg in args {
                    if let Some(input)=native_collection_storage_slot(arg,facts,owner,&storage_types,context)
                        && crate::effective_facts::EffectiveFacts::new(context.facts).native_erased_object_carrier(&input.ty) {
                        let row=(parent.clone(),input);
                        if !facts.native_properties_object_inputs.contains(&row){facts.native_properties_object_inputs.push(row);}
                    }
                }
            }
            if plan.operation==P::Put
                && let Some(target)=native_collection_storage_slot(receiver,facts,owner,&storage_types,context){
                for(index,role)in[(0,NativePropertiesEntryRole::Key),(1,NativePropertiesEntryRole::Value)]{
                    record_properties_source_store(&args[index],target.clone(),role,facts,owner,&storage_types,context);
                }
            }
        }
    }
    record_native_list_source_producer(expr, facts, owner, types, context);
    // Iterator reads copy original Java references. Flow edges alone cannot
    // create a canonical erased carrier; this selected copy demand retains
    // the existing signature solver's exact original-position proof gate.
    record_native_iterator_erased_copy_requirement(expr, facts, owner, types, context);
    // Map values views copy the backing map's actual value headers. Seed only
    // the selected native operation; declaration authority is checked later by
    // the signature solver at the exact receiver binding/child path.
    if args.is_empty() && matches!(name.as_str(), "values") {
        let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
        let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        if native_storage_method_for_type(receiver, name, args, &receiver_ty, &storage_types, context)
            == Some(crate::call_plan::NativeCollectionMethod::MapValues)
            && let Some(child) = crate::shape_projection::native_protocol_child_java_type(
                &receiver_ty, 1, &crate::effective_facts::EffectiveFacts::new(context.facts),
            )
            && crate::effective_facts::EffectiveFacts::new(context.facts)
                .native_erased_object_carrier(&child)
            && let Some(stored) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
                .and_then(|slot| slot.child(&[1]))
            && !facts.native_erased_copy_requirements.contains(&stored)
        {
            facts.native_erased_copy_requirements.push(stored);
        }
    }
    // A stored source reference needs an owning source-header domain even
    // when its value is known non-null. Scalar nullability flow below must not
    // be the only route retaining named or fresh Map value producers.
    if args.len() == 2 {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        let raw_map = matches!(crate::types::without_nullable(&receiver_ty), JavaType::Named { name, args }
            if matches!(name.as_str(), "Map" | "java.util.Map") && args.is_empty())
            && !effective.parsed_source_controls_native_carrier(&receiver_ty);
        if matches!(native_storage_method_for_type(receiver, name, args, &receiver_ty, &storage_types, context),
            Some(crate::call_plan::NativeCollectionMethod::MapInsert | crate::call_plan::NativeCollectionMethod::MapPutIfAbsent))
            && let Some(read) = crate::shape_projection::native_protocol_child_java_type(&receiver_ty, 1, &effective)
                .or_else(|| raw_map.then(|| JavaType::Named { name: "java.lang.Object".into(), args: vec![] }))
            && effective.native_erased_object_carrier(&read)
            && let Some(mut target) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context).and_then(|slot| {
                slot.child(&[1]).or_else(|| {
                    // This is a potential use. The signature planner grants a
                    // physical child only for an authenticated raw Map field.
                    let mut slot = slot;
                    if !raw_map || !slot.path.is_empty()
                        || !matches!(slot.root, NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { .. }))
                    {
                        return None;
                    }
                    slot.path.push(1);
                    Some(slot)
                })
            })
        {
            target.ty = read;
            record_erased_source_header_retention(&args[1], target, facts, owner, &storage_types, context);
        }
    }
    // Interface append can execute an overriding implementation which retains
    // its source argument. There need not be an intermediate CharSequence
    // declaration to establish this canonical provider requirement.
    let append_types = (name == "append").then(|| {
        let mut operands = vec![receiver.as_ref()];
        operands.extend(args.iter());
        native_storage_type_env(&operands, facts, owner, types, context)
    });
    if append_types.as_ref().is_some_and(|types| matches!(crate::java_append_plan::NativeAppendableOperation::for_call(expr, types, context.facts)
        .or_else(|| crate::java_append_plan::builder_scalar_append_type(expr, types, context.facts).map(|(_, operation)| operation))
        .or_else(|| crate::java_append_plan::builder_sequence_range_type(expr, types, context.facts).map(|_| crate::java_append_plan::NativeAppendableOperation::Range))
        .map(|operation| if let [argument] = args.as_slice() {
            operation.with_selected_argument_type(&native_storage_expr_type(argument, facts, owner, types, context), context.facts)
        } else { operation }),
        Some(crate::java_append_plan::NativeAppendableOperation::Sequence | crate::java_append_plan::NativeAppendableOperation::Range))
    )
        && let Some(input) = args.first()
    {
        if let Some(input) = native_collection_storage_slot(input, facts, owner, append_types.as_ref().unwrap(), context) {
            let placement = crate::storage_strategy::StoragePlacement::new(true, false, false);
            facts.native_collection_retention_requirements.push(input.clone());
            if !facts.native_value_allocation_requirements.contains(&(input.clone(), placement)) {
                facts.native_value_allocation_requirements.push((input, placement));
            }
        }
    }
    if context.facts.native_argument_allocations.keys()
        .any(|key| key.member_name() == name && key.arity() == args.len())
    {
        let mut inspected = vec![receiver.as_ref()];
        inspected.extend(args.iter());
        let storage_types = native_storage_type_env(&inspected, facts, owner, types, context);
        let selected_factory = context.program.zip(context.source_symbols.as_ref()
            .and_then(|symbols| symbols.prepared_original_types()))
            .and_then(|(program, prepared)| crate::native_byte_buffer_factory::in_program(
                expr, owner, program, prepared, context.facts,
            ));
        if let Some(abi) = selected_factory.as_ref().map(|factory| factory.abi()).or_else(|| crate::call_plan::facade_abi_for_receiver_call(
            receiver, name, args, context.facts, &context.external_lookup, &storage_types,
        ))
            && let Some(contract) = context.facts.native_argument_allocation_for_abi(abi)
        {
            for (index, path, placement) in &contract.arguments {
                if let Some(arg) = args.get(*index)
                    && let Some(source) = native_collection_storage_slot(
                        arg, facts, owner, &storage_types, context,
                    )
                    && let Some(target) = source.child(path)
                {
                    if placement.shared() {
                        facts.native_collection_retention_requirements.push(target.clone());
                    }
                    let requirement = (target, *placement);
                    if !facts.native_value_allocation_requirements.contains(&requirement) {
                        facts.native_value_allocation_requirements.push(requirement);
                    }
                }
            }
        }
    }
    let foreach_types = (name == "forEach" && args.len() == 1)
        .then(|| native_storage_type_env(&[receiver], facts, owner, types, context));
    if let Some((values, action)) = foreach_types
        .as_ref()
        .and_then(|types| crate::call_plan::native_iterable_for_each(expr, types, context.facts))
    {
        let storage_types =
            native_storage_type_env(&[values, action], facts, owner, types, context);
        if let Expr::Lambda { params, body, ..} = action
            && let [param] = params.as_slice()
            && let Some(source) = native_sequence_element_storage_slot(
                values, facts, owner, &storage_types, context,
            )
        {
            facts.callback_value_domains.insert(
                SourceLambdaBodyKey::for_lambda(body).domain_key(),
                NativeCallbackValueDomains { result: None, inputs: vec![source.ty.clone()] },
            );
            if let Some(binding) = &param.binding {
                let local = NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Binding(binding.clone()),
                    path: vec![],
                    ty: source.ty.clone(),
                    root_ty: source.ty.clone(),
                };
                record_functional_value_domain_transfer(source, local, facts, &storage_types, context);
            }
            return;
        }
        if let (Some(source), Some(action)) = (
            native_sequence_element_storage_slot(values, facts, owner, &storage_types, context),
            native_collection_storage_slot(action, facts, owner, &storage_types, context),
        ) && let Some(target) = native_functional_value_slot(&action, Some(0), context)
        {
            record_functional_value_domain_transfer(source, target, facts, &storage_types, context);
        }
        return;
    }
    let receiver_is_composition = matches!(receiver.as_ref(), Expr::Call { name, args, .. }
        if crate::stdlib::NativeFunctionalComposition::for_call(name, args.len()).is_some());
    let receiver_ty = if receiver_is_composition {
        let Some(native) = ephemeral_functional_invocation_type(receiver,name,args,resolved.as_ref(),facts,owner,types,context) else { return; };
        native
    } else { native_storage_expr_type(receiver, facts, owner, types, context) };
    if matches!(args.as_slice(), [_])
        && native_storage_method_for_type(receiver, name, args, &receiver_ty, types, context)
            == Some(crate::call_plan::NativeCollectionMethod::ToArray {
                has_destination: true,
            })
    {
        let storage_types =
            native_storage_type_env(&[receiver, &args[0]], facts, owner, types, context);
        if let Some(array) =
            native_collection_storage_slot(&args[0], facts, owner, &storage_types, context)
            && let Some(mut child) = array.child(&[0])
            && !matches!(
                crate::types::optional_element_type(&child.ty).unwrap_or_else(|| child.ty.clone()),
                JavaType::Primitive(_) | JavaType::Void
            )
        {
            // Calls with discarded results still evaluate and may reuse an
            // existing destination. Their operands need the same retained
            // contracts as assignment/return factory boundaries.
            facts.native_collection_retention_requirements.push(array);
            child.ty = crate::types::optional_java_type(child.ty);
            facts
                .nullable_collection_storage_flows
                .push((child.clone(), child));
            if let Some(source) =
                native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
            {
                facts.native_collection_retention_requirements.push(source);
            }
        }
    }
    if name == "forEach"
        && let [Expr::Lambda { params, body, ..}] = args.as_slice()
        && params.len() == 2
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .retained_native_map_kind(&receiver_ty)
            .is_some()
    {
        let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
        if let Some(source) =
            native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
        {
            facts.callback_value_domains.insert(
                SourceLambdaBodyKey::for_lambda(body).domain_key(),
                NativeCallbackValueDomains {
                    result: None,
                    inputs: (0..2)
                        .filter_map(|index| source.child(&[index]).map(|slot| slot.ty))
                        .collect(),
                },
            );
            for (index, param) in params.iter().enumerate() {
                if let (Some(binding), Some(child)) = (&param.binding, source.child(&[index])) {
                    let local = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Binding(binding.clone()),
                        path: vec![],
                        ty: child.ty.clone(),
                        root_ty: child.ty.clone(),
                    };
                    record_functional_value_domain_transfer(
                        child,
                        local,
                        facts,
                        &storage_types,
                        context,
                    );
                }
            }
        }
    }
    if matches!(args.as_slice(), [_])
        && native_storage_method_for_type(receiver, name, args, &receiver_ty, types, context)
            == Some(crate::call_plan::NativeCollectionMethod::Extend)
        && crate::stdlib::java_map_type_args(&receiver_ty).is_some()
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        if let (Some(destination), Some(source)) = (
            native_collection_storage_slot(receiver, facts, owner, &storage_types, context),
            native_collection_storage_slot(&args[0], facts, owner, &storage_types, context),
        ) {
            for index in 0..2 {
                if let (Some(source), Some(destination)) =
                    (source.child(&[index]), destination.child(&[index]))
                {
                    // putAll copies entries, not map allocations. Nullable
                    // children flow forward; referenced children keep their
                    // canonical owner/domain across both containers.
                    facts
                        .nullable_collection_storage_flows
                        .push((source.clone(), destination.clone()));
                    facts
                        .native_collection_reference_transfers
                        .push((source, destination));
                }
            }
        }
    }
    // addAll copies element references, independently of the two collection
    // roots. Resolve its source as a storage expression: a selected getter's
    // return is just as real an endpoint as a local variable or field.
    if crate::call_plan::NativeCollectionMethod::for_bulk_collection_name(name)
        == Some(crate::call_plan::NativeCollectionMethod::AddAll)
        && let [argument] = args.as_slice()
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        let target_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        let source_ty = native_storage_expr_type(argument, facts, owner, &storage_types, context);
        if let Some(target_ty) = native_bulk_collection_type(&target_ty, facts, &storage_types, context)
            && native_bulk_collection_type(&source_ty, facts, &storage_types, context).is_some()
            && native_storage_method_for_type(receiver, name, args, &target_ty, &storage_types, context)
                == Some(crate::call_plan::NativeCollectionMethod::AddAll)
            && let Some(source) = native_collection_storage_slot(argument, facts, owner, &storage_types, context)
                .and_then(|slot| slot.child(&[0]))
            && let Some(target) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
                .and_then(|slot| slot.child(&[0]))
        {
            let scoped_child = |ty: &JavaType| {
                let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
                matches!(ty, JavaType::Named { ref name, .. } | JavaType::Unknown(ref name)
                    if !name.contains('.') && facts.type_params_in_scope.contains(name))
            };
            if scoped_child(&source.ty) || scoped_child(&target.ty) {
                // Nullable generic values still flow forward; their spelling
                // cannot grant a native allocation or callback carrier.
                facts.nullable_collection_storage_flows.push((source, target));
            } else {
                record_functional_value_domain_transfer(source, target, facts, &storage_types, context);
            }
        }
    }
    // Stored scalar references have nullable domains too. A nullable field
    // or call result inserted into a native container must widen that child,
    // just as an explicit null does; query-only operands must never do so.
    if native_storage_value_type(&receiver_ty, types, context)
        && let Some(method) =
            native_storage_method_for_type(receiver, name, args, &receiver_ty, types, context)
        && !method.stored_argument_children().is_empty()
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        if let Some(container) =
            native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
        {
            let non_null_arguments = non_null_argument_indices(args, facts);
            for (argument, child) in method.stored_argument_children() {
                let Some(value) = args.get(*argument) else {
                    continue;
                };
                // Reference casts already have canonical destination flows.
                // Branch-refined values must not widen
                // storage back to the nullable domain of their source binding.
                if non_null_arguments.contains(argument) || matches!(value, Expr::Cast { .. }) {
                    continue;
                }
                let Some(target) = container.child(&[*child]) else {
                    continue;
                };
                if matches!(target.ty, JavaType::Primitive(_) | JavaType::Void) {
                    continue;
                }
                // A fresh source callback has no binding storage to forward.
                // Its declared SAM still owns the invocation ABI when native
                // storage selects the child type without a resolved call
                // argument target (for example Map.put with wildcards).
                // Register before walking the body so null returns reach that
                // same canonical method result domain.
                if matches!(value, Expr::Lambda { .. })
                    && record_source_callback_value_storage(
                    value,
                    &target.ty,
                    &target,
                    facts,
                    owner,
                    &storage_types,
                    context,
                ) {
                    continue;
                }
                if expr_is_null_literal(value) {
                    if crate::stdlib::java_collection_kind_for_type(&receiver_ty).is_some_and(
                        |kind| {
                            crate::call_plan::nullable_collection_element_argument_index(
                                kind,
                                name,
                                args.len(),
                            ) == Some(*argument)
                                || (*child == 0
                                    && kind.is_map_like()
                                    && kind != crate::stdlib::JavaCollectionKind::SortedMap)
                        },
                    ) {
                        // A literal null has no source binding, but it still
                        // seeds the same directional value-domain graph. This
                        // includes collections reached through another object.
                        record_native_value_domain_storage(
                            value,
                            target,
                            facts,
                            owner,
                            &storage_types,
                            context,
                        );
                    }
                    continue;
                }
                if let Some(source) =
                    native_collection_storage_slot(value, facts, owner, &storage_types, context)
                {
                    facts
                        .nullable_collection_storage_flows
                        .push((source, target));
                }
            }
        }
    }
    if let Some(receiver_name) = usage_java_type_name(&receiver_ty)
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_functional_carrier(&receiver_ty)
            .is_some()
        && crate::stdlib::NativeFunctionalComposition::fixed_for_call(
            receiver_name,
            name,
            args.len(),
        )
        .is_some()
    {
        // A composition used directly in another expression still retains
        // both operands. Its carrier ABI cannot depend on having a named
        // destination local (for example staticNoop.andThen(local) == local).
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        if let (Some(receiver), Some(argument)) = (
            native_collection_storage_slot(receiver, facts, owner, &storage_types, context),
            native_collection_storage_slot(&args[0], facts, owner, &storage_types, context),
        ) {
            facts
                .native_callback_capture_domains
                .push((argument, receiver));
        }
        return;
    }
    if !functional_value_invocation_matches(
        &receiver_ty,
        name,
        resolved.as_ref(),
        args.len(),
        context,
    ) {
        return;
    }
    let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
    let Some(receiver) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context) else {
        if !receiver_is_composition { return; }
        let Some(targets) = args.iter().enumerate().map(|(index,_)|
            functional_expr_domains(receiver,Some(index),Some(&receiver_ty),facts,owner,&storage_types,context)
                .and_then(|domains| domains.into_iter().map(|domain| match domain {
                    FunctionalExprDomain::Stored(slot) => Some(slot), _ => None,
                }).collect::<Option<Vec<_>>>())
        ).collect::<Option<Vec<_>>>() else { return; };
        for (argument, targets) in args.iter().zip(targets) { for mut target in targets {
            if expr_is_null_literal(argument) {
                target.ty=crate::types::optional_java_type(target.ty);
                facts.nullable_collection_storage_flows.push((target.clone(),target));
            } else if let Some(source)=native_collection_storage_slot(argument,facts,owner,&storage_types,context) {
                record_functional_projected_transfer(source,target,&receiver_ty,facts,&storage_types,context);
            } else if native_storage_value_type(&target.ty,&storage_types,context) {
                facts.native_collection_retention_requirements.push(target);
            }
        }}
        return;
    };
    for (index, argument) in args.iter().enumerate() {
        for (mut target, path) in functional_value_domain_slots(&receiver, Some(index), context) {
            if path.is_empty() && expr_is_null_literal(argument) {
                if source_functional_call(&receiver.ty, context).is_some() {
                    continue;
                }
                target.ty = crate::types::optional_java_type(target.ty);
                facts
                    .nullable_collection_storage_flows
                    .push((target.clone(), target));
                continue;
            }
            if let Some(source) =
                native_collection_storage_slot(argument, facts, owner, &storage_types, context)
                    .and_then(|source| source.child(&path))
            {
                record_functional_projected_transfer(
                    source,
                    target,
                    &receiver.ty,
                    facts,
                    &storage_types,
                    context,
                );
            } else if native_storage_value_type(&target.ty, &storage_types, context) {
                // A fresh argument may be retained by the invoked callback.
                facts.native_collection_retention_requirements.push(target);
            }
        }
    }
}

fn record_native_ordering_input_domains(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let Some((_, values, comparator)) =
        crate::call_plan::native_ordering_consumer(expr, context.facts, types)
    else {
        return;
    };
    let storage_types =
        native_storage_type_env(&[values, comparator], facts, owner, types, context);
    let Some(mut target) =
        native_collection_storage_slot(comparator, facts, owner, &storage_types, context)
    else {
        return;
    };
    let Some(input) = crate::slot_shape::RustSlotShape::native_child_type_at_path(&target.ty, &[0])
    else {
        return;
    };
    target.path.push(0);
    target.ty = input;
    let array_ty = native_storage_expr_type(values, facts, owner, &storage_types, context);
    if matches!(
        crate::types::optional_element_type(&array_ty).unwrap_or_else(|| array_ty.clone()),
        JavaType::Array(_)
    ) && let Some(physical) = crate::shape_projection::indexed_assignment_shape_with_facts(
        &crate::slot_shape::RustSlotShape::for_storage(array_ty),
        context.facts,
    ) {
        // The Comparator's T must admit the array's physical null elements.
        // Feed this into the existing qualified generic-domain planner so the
        // stored facade and its lambda are instantiated consistently.
        target.ty = physical.java_ty;
        facts
            .nullable_collection_storage_flows
            .push((target.clone(), target.clone()));
    }
    if let Some(mut source) =
        native_collection_storage_slot(values, facts, owner, &storage_types, context)
        && let Some(child) =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
    {
        source.path.push(0);
        source.ty = child.clone();
        facts
            .nullable_collection_storage_flows
            .push((source.clone(), target.clone()));
        if native_storage_value_type(&child, &storage_types, context) {
            facts.native_collection_storage_flows.push((source, target));
        }
    }
}

fn record_native_comparison_retention(
    left: &Expr,
    right: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    if matches!(left, Expr::Literal(crate::java_ir::Literal::Null))
        || matches!(right, Expr::Literal(crate::java_ir::Literal::Null))
    {
        return; // A null test observes presence, not allocation identity.
    }
    for operand in [left, right] {
        let ty = native_storage_expr_type(operand, facts, owner, types, context);
        if !matches!(
            crate::types::optional_element_type(&ty).unwrap_or_else(|| ty.clone()),
            JavaType::Array(_)
        ) && crate::effective_facts::EffectiveFacts::new(context.facts)
            .retained_native_container_kind(&ty)
            .is_none()
        {
            continue;
        }
        let storage_types = native_storage_type_env(&[operand], facts, owner, types, context);
        if let Some(slot) =
            native_collection_storage_slot(operand, facts, owner, &storage_types, context)
        {
            // Comparison requires observable allocations, but proves neither
            // aliasing nor equal element domains between the two operands.
            facts.native_collection_retention_requirements.push(slot);
        }
    }
}

/// Map.getOrDefault evaluates its fallback eagerly. Snapshot the selected
/// receiver's original header before that expression can replace its alias.
/// Neither fallback nor lookup key is a write into the map's stored values.
fn record_map_default_receiver_retention(
    expr: &Expr, facts: &mut MethodUsageFacts, owner: &str,
    types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return; };
    if args.len() != 2 || !matches!(name.as_str(), "getOrDefault" | "get_or_default") { return; }
    let declared = match receiver.as_ref() {
        Expr::Var(name, _) => facts.visible_binding_java_type_for_name(name).cloned()
            .unwrap_or_else(|| crate::types::infer_expr_type(receiver, types)),
        _ => crate::types::infer_expr_type(receiver, types),
    };
    if usage_java_type_name(crate::types::without_nullable(&declared)).is_some_and(|name|
        types.is_type_parameter_name(name) || facts.type_params_in_scope.iter().any(|binder| binder == name)) { return; }
    let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
    if crate::call_plan::facade_abi_for_receiver_call(receiver, name, args,
        context.facts, &context.external_lookup, &storage_types).is_some_and(|abi|
            matches!(abi.provenance, crate::facts::FactProvenance::UserOverride
                | crate::facts::FactProvenance::ExternalLibraryPack)) { return; }
    let crate::call_plan::CallExprPlan::Target(crate::call_plan::CallTargetPlan::NativeCollectionMethod {
        method: crate::call_plan::NativeCollectionMethod::MapGetOrDefault, receiver_ty, ..
    }) = crate::call_plan::plan_call_expr_with_external_index(Some(receiver), name, args,
        resolved.as_ref(), context.facts, &context.external_lookup, &storage_types)
    else { return; };
    let receiver_ty = receiver_ty.unwrap_or_else(|| native_storage_expr_type(receiver, facts, owner, &storage_types, context));
    let effective = crate::effective_facts::EffectiveFacts::with_external_index(context.facts, &context.external_lookup);
    if effective.retained_native_map_kind(&receiver_ty).is_none() { return; }
    let JavaType::Named { name: actual_owner, .. } = crate::types::without_nullable(&receiver_ty) else { return; };
    // Match the existing default Map ABI registry exactly. A foreign QName
    // with the same leaf is not authority for this native storage contract.
    let (short_owner, qualified_owner) = match actual_owner.as_str() {
        "Map" | "java.util.Map" => ("Map", "java.util.Map"),
        "HashMap" | "java.util.HashMap" => ("HashMap", "java.util.HashMap"),
        "LinkedHashMap" | "java.util.LinkedHashMap" => ("LinkedHashMap", "java.util.LinkedHashMap"),
        _ => return,
    };
    if crate::call_plan::java_type_owner_is_parsed_source(actual_owner, &storage_types, context.facts)
        || [short_owner, qualified_owner].into_iter()
            .any(|owner| !effective.allows_platform_hierarchy_fallback(owner)
                || effective.external_rust_crate_mapping_pack_for_type(owner).is_some()
                || effective.external_crate_rust_type_name_for(owner).is_some()
                || effective.type_capability_overrides_for(&JavaType::Named { name: owner.into(), args: vec![] })
                    .any(|capability| capability.provenance == crate::facts::FactProvenance::UserOverride)) { return; }
    let Some(slot) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context) else { return; };
    if crate::shape_projection::native_protocol_child_java_type(&receiver_ty, 1, &effective)
        .is_some_and(|child| effective.native_erased_object_carrier(&child))
        && let Some(child) = slot.child(&[1])
        && !facts.native_erased_copy_requirements.contains(&child) {
        // A demand only: exact original erased-position proof remains in the
        // signature producer. Raw/unknown arguments cannot invent Object.
        facts.native_erased_copy_requirements.push(child);
    }
    if !facts.native_collection_retention_requirements.contains(&slot) {
        facts.native_collection_retention_requirements.push(slot);
    }
}

/// Java Object equality may reenter this list through arbitrary SOURCE state.
/// Publish the receiver header before allocation birth, without treating the
/// query as a stored value or transferring its nullable/element domain.
fn record_list_object_query_receiver_retention(
    expr: &Expr, facts: &mut MethodUsageFacts, owner: &str,
    types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return; };
    if args.len() != 1 || !matches!(name.as_str(), "contains" | "indexOf" | "index_of" | "remove") { return; }
    let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
    // Native collection target selection predates typed facade retargeting.
    // An exact selected external provider owns its operation and storage ABI.
    if crate::call_plan::facade_abi_for_receiver_call(
        receiver, name, args, context.facts, &context.external_lookup, &storage_types,
    ).is_some_and(|abi| matches!(abi.provenance,
        crate::facts::FactProvenance::UserOverride | crate::facts::FactProvenance::ExternalLibraryPack)) { return; }
    let crate::call_plan::CallExprPlan::Target(crate::call_plan::CallTargetPlan::NativeCollectionMethod {
        method, receiver_ty, ..
    }) = crate::call_plan::plan_call_expr_with_external_index(
        Some(receiver), name, args, resolved.as_ref(), context.facts,
        &context.external_lookup, &storage_types,
    ) else { return; };
    if !matches!(method, crate::call_plan::NativeCollectionMethod::Contains
        | crate::call_plan::NativeCollectionMethod::ListIndexOf
        | crate::call_plan::NativeCollectionMethod::ListRemoveObject) { return; }
    let receiver_ty = receiver_ty.unwrap_or_else(|| native_storage_expr_type(receiver, facts, owner, &storage_types, context));
    if crate::effective_facts::EffectiveFacts::new(context.facts).retained_native_collection_kind(&receiver_ty)
        != Some(crate::stdlib::JavaCollectionKind::List) { return; }
    if context.facts.original_object_equals_context.is_some()
        && matches!(method, crate::call_plan::NativeCollectionMethod::Contains
            | crate::call_plan::NativeCollectionMethod::ListIndexOf)
    {
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        if let Some(child) = crate::shape_projection::native_protocol_child_java_type(&receiver_ty, 0, &effective)
            && let JavaType::Named { name, args } = crate::types::without_nullable(&child)
            && args.is_empty() && facts.type_params_in_scope.contains(name)
        {
            facts.generic_list_query_binders.insert(name.clone());
        }
    }
    record_object_query_source_header(&args[0], facts, owner, &storage_types, context);
    if let Some(slot) = native_collection_storage_slot(receiver, facts, owner, &storage_types, context) {
        // Copying an erased stored reference needs its canonical header. This
        // is only a demand: signature publication still requires the exact
        // verified original declaration/child position. No raw-args fallback.
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        if crate::shape_projection::native_protocol_child_java_type(&receiver_ty, 0, &effective)
            .is_some_and(|child| effective.native_erased_object_carrier(&child))
            && let Some(child) = slot.child(&[0])
            && !facts.native_erased_copy_requirements.contains(&child) {
            facts.native_erased_copy_requirements.push(child);
        }
        if !facts.native_collection_retention_requirements.contains(&slot) {
            // Keep the exact receiver endpoint (including a projected path).
            // Its unary allocation demand is not a query-to-storage alias edge.
            facts.native_collection_retention_requirements.push(slot);
        }
    }
}

/// A direct key view copies its original references into a fresh Object[].
fn record_map_key_array_reference(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    use crate::call_plan::{CallExprPlan, CallTargetPlan, NativeCollectionMethod};

    if context.facts.original_object_equals_context.is_none()
        || !context.facts.java_string_identity_representation
    {
        return;
    }
    let Expr::Call { receiver: Some(view), name, args, resolved, .. } = expr else {
        return;
    };
    if !args.is_empty() || !matches!(name.as_str(), "toArray" | "to_array") {
        return;
    }
    let Expr::Call { receiver: Some(map), name: view_name, args: view_args, resolved: view_resolved, .. } = view.as_ref() else {
        return;
    };
    if !view_args.is_empty() || !matches!(view_name.as_str(), "keySet" | "key_set") {
        return;
    }
    let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
    let selected = |receiver: &Expr, name: &str, args: &[Expr], resolution: Option<&ResolvedCall>| {
        if crate::call_plan::facade_abi_for_receiver_call(
            receiver, name, args, context.facts, &context.external_lookup, &storage_types,
        ).is_some_and(|abi| matches!(abi.provenance,
            crate::facts::FactProvenance::UserOverride | crate::facts::FactProvenance::ExternalLibraryPack))
        {
            return None;
        }
        match crate::call_plan::plan_call_expr_with_external_index(
            Some(receiver), name, args, resolution, context.facts, &context.external_lookup, &storage_types,
        ) {
            CallExprPlan::Target(CallTargetPlan::NativeCollectionMethod { method, .. }) => Some(method),
            _ => None,
        }
    };
    if selected(view, name, args, resolved.as_ref()) != Some(NativeCollectionMethod::ToArray { has_destination: false })
        || selected(map, view_name, view_args, view_resolved.as_ref()) != Some(NativeCollectionMethod::MapKeys)
    {
        return;
    }
    let map_ty = native_storage_expr_type(map, facts, owner, &storage_types, context);
    let effective = crate::effective_facts::EffectiveFacts::with_external_index(context.facts, &context.external_lookup);
    if effective.retained_native_map_kind(&map_ty).is_none() {
        return;
    }
    let Some(key) = crate::shape_projection::native_protocol_child_java_type(&map_ty, 0, &effective)
    else {
        return;
    };
    let key = crate::types::without_nullable(&key);
    let binder = match key {
        JavaType::Named { name, args } if args.is_empty() && facts.type_params_in_scope.contains(name) => Some(name),
        _ => None,
    };
    if binder.is_none() && crate::native_jdk_string::owner(key, &effective).is_none() {
        return;
    }
    if let Some(binder) = binder {
        facts.generic_list_query_binders.insert(binder.clone());
    }
    if let Some(slot) = native_collection_storage_slot(map, facts, owner, &storage_types, context)
        && !facts.native_collection_retention_requirements.contains(&slot)
    {
        facts.native_collection_retention_requirements.push(slot);
    }
}

/// Query-only SOURCE header capability. Unlike a retained Map/array input,
/// this has no erased storage destination and does not mark a value escaping.
fn record_object_query_source_header(
    expr: &Expr, facts: &mut MethodUsageFacts, owner: &str,
    types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    match expr {
        Expr::Ternary { then_expr, else_expr, .. } => {
            record_object_query_source_header(then_expr, facts, owner, types, context);
            record_object_query_source_header(else_expr, facts, owner, types, context);
            return;
        }
        Expr::Binary { op: BinaryOp::Assign, right, .. } => {
            record_object_query_source_header(right, facts, owner, types, context);
            return;
        }
        Expr::Cast { ty, expr: value, .. }
            if crate::effective_facts::EffectiveFacts::new(context.facts).native_erased_object_carrier(ty)
                && !usage_java_type_name(ty).is_some_and(|name| types.is_type_parameter_name(name)
                    || facts.type_params_in_scope.iter().any(|binder| binder == name)) => {
            // A proven platform Object upcast preserves the original SOURCE
            // value; it does not turn an arbitrary erased value into SOURCE.
            record_object_query_source_header(value, facts, owner, types, context);
            return;
        }
        _ => {}
    }
    let declared = match expr {
        Expr::Var(name, _) => facts.visible_binding_java_type_for_name(name).cloned()
            .unwrap_or_else(|| crate::types::infer_expr_type(expr, types)),
        _ => crate::types::infer_expr_type(expr, types),
    };
    if usage_java_type_name(crate::types::without_nullable(&declared)).is_some_and(|name|
        types.is_type_parameter_name(name) || facts.type_params_in_scope.iter().any(|binder| binder == name)) { return; }
    let source_ty = native_storage_expr_type(expr, facts, owner, types, context);
    if !crate::effective_facts::EffectiveFacts::new(context.facts)
        .has_parsed_source_definition(crate::types::without_nullable(&source_ty)) { return; }
    let Some(name) = usage_java_type_name(crate::types::without_nullable(&source_ty)) else { return; };
    if types.is_type_parameter_name(name) || facts.type_params_in_scope.iter().any(|binder| binder == name) { return; }
    let Some(symbols) = context.source_symbols.as_ref() else { return; };
    let source_owner = symbols.source_type_name(name).to_string();
    if !symbols.has_source_type(&source_owner) { return; }
    let slot = native_collection_storage_slot(expr, facts, owner, types, context);
    if slot.is_none() && !matches!(expr, Expr::New { body: None, .. } | Expr::This) { return; }
    let requirement = (source_owner, source_ty, slot);
    if !facts.native_object_query_source_headers.contains(&requirement) {
        facts.native_object_query_source_headers.push(requirement);
    }
}

fn native_storage_method(
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<crate::call_plan::NativeCollectionMethod> {
    let ty = crate::types::infer_expr_type(receiver, types);
    native_storage_method_for_type(receiver, name, args, &ty, types, context)
}

fn native_storage_method_for_type(
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    ty: &JavaType,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<crate::call_plan::NativeCollectionMethod> {
    if !native_storage_value_type(ty, types, context) {
        return None;
    }
    match crate::call_plan::plan_native_collection_receiver_call_for_type(
        receiver,
        name,
        Some(args),
        ty,
        types,
    )? {
        crate::call_plan::CallTargetPlan::NativeCollectionMethod { method, .. } => Some(method),
        _ => None,
    }
}

fn record_null_source_field_assignment(
    target: &Expr,
    value: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    if !matches!(value, Expr::Literal(Literal::Null)) {
        return;
    }
    let storage_types = native_storage_type_env(&[target], facts, owner, types, context);
    if let Some(slot) =
        native_collection_storage_slot(target, facts, owner, &storage_types, context)
        && slot.path.is_empty()
        && let NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { owner, name }) =
            slot.root
    {
        let field = crate::facts::FieldKey::named(owner, name);
        if !facts.null_assigned_source_fields.contains(&field) {
            facts.null_assigned_source_fields.push(field);
        }
    }
}

fn has_projectable_native_value_domain(expr: &Expr) -> bool {
    if matches!(
        expr,
        Expr::Binary {
            op: BinaryOp::Assign,
            ..
        }
    ) {
        return true;
    }
    matches!(
        expr,
        Expr::ArrayCreation { .. }
            | Expr::ArrayInitializer(_)
            | Expr::Var(_, _)
            | Expr::Literal(Literal::Null)
            | Expr::FieldAccess(..)
            | Expr::Lambda { .. }
            | Expr::MethodReference { .. }
            | Expr::Call { .. }
            | Expr::New { .. }
            | Expr::ArrayAccess(..)
            | Expr::Cast { .. }
            | Expr::Ternary { .. }
    )
}

/// Statements and nested Java assignment expressions write the same physical
/// slot. Both must connect the RHS value domain before later reads are planned.
/// Java evaluates every selected array row in a nested assignment location
/// before later indices/RHS. This is a real use of that original child
/// reference, even when no source local/field explicitly receives the row.
/// Feed the existing retained-child graph, never a synthetic declaration or
/// a new operation/copy certificate.
fn record_assignment_selected_array_rows(
    target:&Expr,facts:&mut MethodUsageFacts,owner:&str,types:&TypeEnv,
    context:&UsageAnalysisContext<'_>,
){
    fn required(ty:&JavaType)->Option<&JavaType>{
        match ty{JavaType::Nullable(inner) if !matches!(inner.as_ref(),JavaType::Nullable(_))=>Some(inner),
            JavaType::Nullable(_)=>None,ty=>Some(ty)}
    }
    fn original_endpoint<'a>(mut ty:&'a JavaType,path:&[usize])->Option<&'a JavaType>{
        fn position(mut ty:&JavaType)->Option<&JavaType>{
            let mut nullable=false;
            loop{match ty{
                JavaType::Nullable(inner)=>{if nullable{return None;}nullable=true;ty=inner;},
                JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(inner)))=>ty=inner,
                _=>return Some(ty),
            }}
        }
        for index in path{ty=match position(ty)?{
            JavaType::Array(child) if *index==0=>child,
            JavaType::Named{args,..}=>args.get(*index)?,
            _=>return None,
        };}
        position(ty)
    }
    fn collect<'a>(target:&'a Expr,prefixes:&mut Vec<&'a Expr>){
        if let Expr::ArrayAccess(prefix,_) = target {
            collect(prefix,prefixes);
            if matches!(prefix.as_ref(),Expr::ArrayAccess(..)){prefixes.push(prefix);}
        }
    }
    let mut prefixes=Vec::new();collect(target,&mut prefixes);
    if prefixes.is_empty(){return;}
    let storage_types=native_storage_type_env(&prefixes,facts,owner,types,context);
    for prefix in prefixes {
        let ty=native_storage_expr_type(prefix,facts,owner,&storage_types,context);
        if !matches!(required(&ty),Some(JavaType::Array(_))){continue;}
        let Some(row)=native_collection_storage_slot(prefix,facts,owner,&storage_types,context)else{continue;};
        if row.path.is_empty() || !matches!(required(&row.ty),Some(JavaType::Array(_)))
            || required(&row.ty)!=required(&ty)
            || original_endpoint(&row.root_ty,&row.path)!=required(&ty){continue;}
        if !facts.native_collection_retention_requirements.contains(&row){
            facts.native_collection_retention_requirements.push(row);
        }
    }
}

fn record_native_assignment_value_domains(
    target: &Expr,
    value: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    record_assignment_selected_array_rows(target,facts,owner,types,context);
    // An Object[] cast of an erased header is an operation view, not a
    // structural child slot beneath Object. Couple only the stored reference
    // domain to that original backing header, never nullability or identity.
    if let Expr::ArrayAccess(array, _) = target
        && let Expr::Cast { ty: JavaType::Array(element), expr: original, .. } = array.as_ref()
    {
        let storage_types = native_storage_type_env(&[original, value], facts, owner, types, context);
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        let original_ty = native_storage_expr_type(original, facts, owner, &storage_types, context);
        if effective.native_erased_object_carrier(element)
            && effective.native_erased_object_carrier(&original_ty)
            && let Some(backing) = native_collection_storage_slot(original, facts, owner, &storage_types, context)
        {
            if let Some(stored) = native_collection_storage_slot(value, facts, owner, &storage_types, context) {
                record_retained_input_domains(stored, backing.clone(), facts, context.facts);
            }
            if let Expr::New { ty, .. } = value
                && effective.has_parsed_source_definition(ty)
            {
                facts.erased_source_producers.push((ty.clone(), backing));
            }
        }
    }
    if !has_projectable_native_value_domain(value) {
        return;
    }
    let storage_types = native_storage_type_env(&[target], facts, owner, types, context);
    if let Some(destination) =
        native_collection_storage_slot(target, facts, owner, &storage_types, context)
    {
        record_native_value_domain_storage(
            value,
            destination,
            facts,
            owner,
            &storage_types,
            context,
        );
    }
}

/// A successful reference cast preserves Java null, but it does not equate
/// ownership, dispatch, or native allocation carriers. Feed its value domain
/// into the existing directional nullable-storage graph, including casts in
/// conditional branches. Primitive casts/unboxing are not reference copies.
fn record_reference_cast_value_domain(
    expr: &Expr,
    destination: &NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    match expr {
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            for branch in [then_expr, else_expr] {
                record_reference_cast_value_domain(
                    branch,
                    destination,
                    facts,
                    owner,
                    types,
                    context,
                );
            }
        }
        Expr::Cast { ty, expr: source, .. }
            if !matches!(ty, JavaType::Primitive(_) | JavaType::Void) =>
        {
            let mut source = source.as_ref();
            while let Expr::Cast { ty, expr, .. } = source {
                if matches!(ty, JavaType::Primitive(_) | JavaType::Void) {
                    return;
                }
                source = expr;
            }
            let types = native_storage_type_env(&[source], facts, owner, types, context);
            if !matches!(
                native_storage_expr_type(source, facts, owner, &types, context),
                JavaType::Primitive(_) | JavaType::Void
            ) && let Some(source) =
                native_collection_storage_slot(source, facts, owner, &types, context)
            {
                facts
                    .nullable_collection_storage_flows
                    .push((source, destination.clone()));
            }
        }
        _ => {}
    }
}

/// Allocation/value contracts are the same for `new`, `this(...)` and
/// `super(...)`. Resolve their destination slots once from constructor identity.
fn record_constructor_argument_value_domains(
    args: &[Expr],
    call: &ResolvedConstructor,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    for (index, (arg, param)) in args.iter().zip(&call.params).enumerate() {
        if has_projectable_native_value_domain(arg) {
            record_native_value_domain_storage(
                arg,
                NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::ConstructorArgument {
                        call: call.clone(),
                        index,
                    },
                    path: vec![],
                    ty: param.ty.clone(),
                    root_ty: param.ty.clone(),
                },
                facts,
                owner,
                types,
                context,
            );
        }
    }
}

// This only demands a representation at the destination. It cannot certify
// the factories of the selected actual SOURCE value.
fn compiled_charset_arguments(
    args: &[Expr],
    resolved: Option<&ResolvedConstructor>,
    body: &MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Vec<usize> {
    let (Some(call), Some(program)) = (resolved, context.program) else { return Vec::new(); };
    args.iter().zip(&call.params).enumerate().filter_map(|(index, (arg, formal))| {
        let JavaType::Named { name, args } = crate::types::without_nullable(&formal.ty) else { return None; };
        if !args.is_empty() || !matches!(name.as_str(), "Charset" | "java.nio.charset.Charset") {
            return None;
        }
        crate::native_charset_original_provider::selected(name, context.facts)?;
        let actual = native_storage_expr_type(arg, body, owner, types, context);
        let JavaType::Named { name, args } = crate::types::without_nullable(&actual) else { return None; };
        if !args.is_empty() || types.is_type_parameter_name(name) {
            return None;
        }
        let source = crate::inherited_members::find_type_decl_for_owner_context(program, owner, name)?;
        context.facts.native_charset_base_layouts.lookup(source, context.facts)?;
        Some(index)
    }).collect()
}

fn record_native_lambda_environment(
    params: &[LambdaParam],
    body: &LambdaBody,
    destination: &NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    let captures = crate::resolve::captures_for_lambda(
        params,
        body,
        facts.bindings.iter().filter_map(|(name, binding)| {
            binding
                .binding
                .clone()
                .map(|id| (name.as_str(), &binding.java_ty, id))
        }),
    );
    for capture in captures {
        let ty = capture.ty;
        if (native_storage_value_type(&ty, types, context)
            || effective.native_functional_carrier(&ty).is_some())
            && let Some(binding) = capture.binding
        {
            let captured = NativeCollectionStorageSlot {
                root: NativeCollectionStorageRoot::Binding(binding),
                path: vec![],
                ty: ty.clone(),
                root_ty: ty,
            };
            // Publishing a Java array/container through a stored callback
            // retains its reference even when no other lexical alias survives.
            // Mutability belongs in that allocation, allowing the callback's
            // shared invocation path to reenter without an exclusive closure
            // borrow or a copied payload.
            if native_storage_value_type(&captured.ty, types, context)
                && !facts
                    .native_collection_retention_requirements
                    .contains(&captured)
            {
                facts
                    .native_collection_retention_requirements
                    .push(captured.clone());
            }
            facts
                .native_callback_environment_domains
                .push((captured, destination.clone()));
        }
    }
}

/// Project by SAM invocation position. UnaryOperator's two invocation endpoints
/// share child zero, unlike Function's distinct input/result children.
fn native_functional_value_slot(
    root: &NativeCollectionStorageSlot,
    input: Option<usize>,
    context: &UsageAnalysisContext<'_>,
) -> Option<NativeCollectionStorageSlot> {
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    let sam = effective.native_functional_carrier(&root.ty)?;
    let value = match input {
        Some(index) => *sam.inputs().get(index)?,
        None => sam.returns()?,
    };
    let (index, path) = value.type_argument_projection()?;
    // These generic composition families expose whole type arguments. An
    // applied endpoint would need a value root as well as its child domain.
    if !path.is_empty() {
        return None;
    }
    root.child(&[index])
}

/// Both native and parsed source SAMs transfer invocation values through the
/// same storage graph. Project symbolic binders, never equal actual Java types.
fn functional_value_domain_slots(
    root: &NativeCollectionStorageSlot,
    input: Option<usize>,
    context: &UsageAnalysisContext<'_>,
) -> Vec<(NativeCollectionStorageSlot, Vec<usize>)> {
    let ty = crate::types::optional_element_type(&root.ty).unwrap_or_else(|| root.ty.clone());
    if let Some(symbols) = &context.source_symbols
        && let Some(projections) = symbols.source_functional_value_projections(&ty, input)
    {
        if !projections.is_empty() {
            return projections
                .into_iter()
                .filter_map(|(index, path)| Some((root.child(&[index])?, path)))
                .collect();
        }
        // A fixed signature, e.g. int[] apply(int[]), has no generic child.
        // Its ordinary source callable parameter/result is the value domain.
        if let Some(call) = symbols.source_functional_interface_call(&ty) {
            let (domain, value) = match input {
                Some(index) => {
                    let Some(value) = call.arg_target_types.get(index).cloned() else {
                        return Vec::new();
                    };
                    (
                        NativeCollectionStorageRoot::MethodArgument { call, index },
                        value,
                    )
                }
                None => {
                    let value = call.return_type.clone();
                    (
                        NativeCollectionStorageRoot::Origin(
                            CollectionArgumentOrigin::MethodReturn(call),
                        ),
                        value,
                    )
                }
            };
            return vec![(
                NativeCollectionStorageSlot {
                    root: domain,
                    path: vec![],
                    ty: value.clone(),
                    root_ty: value,
                },
                vec![],
            )];
        }
        return Vec::new();
    }
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    let Some(sam) = effective.native_functional_carrier(&ty) else {
        return Vec::new();
    };
    let value = match input {
        Some(index) => sam.inputs().get(index).copied(),
        None => sam.returns(),
    };
    value
        .and_then(|value| value.type_argument_projection())
        .and_then(|(index, path)| Some((root.child(&[index])?, path.to_vec())))
        .into_iter()
        .collect()
}

fn functional_value_invocation_matches(
    ty: &JavaType,
    name: &str,
    resolved: Option<&ResolvedCall>,
    arity: usize,
    context: &UsageAnalysisContext<'_>,
) -> bool {
    let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
    if let Some(call) = context
        .source_symbols
        .as_ref()
        .and_then(|symbols| symbols.source_functional_interface_call(&ty))
    {
        let selected_name = resolved
            .map(|call| call.rust_name.clone())
            .unwrap_or_else(|| crate::parser::to_snake_case(name));
        return call.arg_target_types.len() == arity && call.rust_name == selected_name;
    }
    crate::effective_facts::EffectiveFacts::new(context.facts)
        .native_functional_carrier(&ty)
        .is_some_and(|sam| sam.method() == name && sam.inputs().len() == arity)
}

fn functional_value_input_types(
    ty: &JavaType,
    context: &UsageAnalysisContext<'_>,
) -> Option<Vec<JavaType>> {
    let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
    if let Some(call) = context
        .source_symbols
        .as_ref()?
        .source_functional_interface_call(&ty)
    {
        return Some(call.arg_target_types);
    }
    let JavaType::Named { args, .. } = &ty else {
        return None;
    };
    crate::effective_facts::EffectiveFacts::new(context.facts)
        .native_functional_carrier(&ty)?
        .input_types(args)
}

// Query invocation-value origins of an ACTUAL composition expression. These
// are declaration/binding domains, not aliases of the fresh callback object.
#[derive(Clone)]
enum FunctionalExprDomain<'a> {
    Stored(NativeCollectionStorageSlot),
    LambdaResult(&'a LambdaBody),
}
fn owned_source_sam_view<'a>(ty:&JavaType, types:&TypeEnv, context:&'a UsageAnalysisContext<'_>)
    ->Option<&'a crate::source_native_sam_view::Selected> {
    let JavaType::Named{name,args}=crate::types::without_nullable(ty) else{return None;};
    if !args.is_empty()||types.is_type_parameter_name(name){return None;}
    context.source_sam_views.iter().find(|view|
        (view.wire_owner()==name||view.owner().canonical==*name||view.owner().binary==*name)
        &&context.program.is_some_and(|program|view.matches_current(program,context.facts)))
}
fn functional_actual_default_call(call:Option<&ResolvedCall>,name:&str,arity:usize,context:&UsageAnalysisContext<'_>)->bool {
    call.is_none_or(|call| call.invocation_is_consistent()
        && call.kind==crate::java_ir::CallKind::Instance
        && call.arg_target_types.len()==arity
        && call.rust_name==crate::parser::to_snake_case(name)
        && crate::native_operation_backend::default_owner(&call.declaring_type,context.facts)
        && crate::native_operation_backend::default_member(&call.declaring_type,name,arity,&call.arg_target_types,context.facts))
}

fn record_iterable_formal_item_presence(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else {
        return;
    };
    if name != "iterator" || !args.is_empty()
        || !functional_actual_default_call(resolved.as_ref(), name, args.len(), context)
        || resolved.as_ref().is_some_and(|call| {
            !matches!(call.declaring_type.as_str(), "Iterable" | "java.lang.Iterable")
        })
    {
        return;
    }
    let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
    record_native_iterable_formal_item_storage(receiver, facts, owner, &storage_types, context);
}

fn record_native_iterable_formal_item_storage(
    receiver: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let Expr::Var(binding, _) = receiver else { return; };
    if !facts.visible_binding_id_for_name(binding)
        .is_some_and(|binding| binding.kind() == crate::binding_id::BindingKind::Param)
    {
        return;
    }
    let Some(slot) = native_collection_storage_slot(receiver, facts, owner, types, context)
    else { return; };
    if usage_java_type_name(&slot.ty).is_some_and(|name| types.is_type_parameter_name(name))
        || crate::source_callbacks::default_native_iterable_element(&slot.ty, context.facts).is_none()
    {
        return;
    }
    let Some(mut item) = slot.child(&[0]) else { return; };
    if matches!(item.ty, JavaType::Primitive(_) | JavaType::Void) {
        return;
    }
    // The incoming implementation controls the items of the returned cursor.
    // Both explicit iterator() calls and enhanced for read this item coordinate.
    // It is independent of whether the iterator reference itself is null.
    item.ty = crate::types::optional_java_type(item.ty);
    facts.nullable_collection_storage_flows.push((item.clone(), item));
}

// Backend vetoes are not positive owner selection. Accept only the exact
// modeled SAM/default-declaring names supplied by the selected native types.
fn functional_actual_owner_matches(call:Option<&ResolvedCall>,selected:&[&JavaType])->bool {
    call.is_none_or(|call| selected.iter().any(|ty| {
        let JavaType::Named { name, .. } = crate::types::without_nullable(ty) else { return false; };
        let owner=crate::stdlib::native_functional_owner(name);
        !owner.contains('.') && (call.declaring_type==owner
            ||call.declaring_type==format!("java.util.function.{owner}"))
    }))
}
fn functional_expr_native_type(expr:&Expr, expected:Option<&JavaType>, facts:&MethodUsageFacts,
    owner:&str, types:&TypeEnv, context:&UsageAnalysisContext<'_>)->Option<JavaType> {
    if let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr
        && crate::stdlib::NativeFunctionalComposition::for_call(name,args.len()).is_some() {
        if !functional_actual_default_call(resolved.as_ref(),name,args.len(),context){return None;}
        let actual=native_storage_expr_type(receiver,facts,owner,types,context);
        if let Some(view)=owned_source_sam_view(&actual,types,context)
            &&view.dispatch(name)!=crate::source_native_sam_view::Dispatch::Default{return None;}
        let receiver=functional_expr_native_type(receiver,None,facts,owner,types,context)?;
        let contract=crate::stdlib::NativeGenericCompositionContract::for_call(&receiver,name,args.len())?;
        let declaring = crate::stdlib::native_functional_parent_type(&receiver).unwrap_or_else(|| receiver.clone());
        crate::source_native_sam_view::native_type(&declaring,&types.type_parameter_names(),context.facts)?;
        if !functional_actual_owner_matches(resolved.as_ref(),&[&receiver,&declaring]) { return None; }
        let JavaType::Named { name: declaring_owner, .. } = &declaring else { return None; };
        for owner in [declaring_owner.clone(),format!("java.util.function.{}",crate::stdlib::native_functional_owner(declaring_owner))] {
            if !crate::native_operation_backend::default_owner(&owner,context.facts)
                || !crate::native_operation_backend::default_member(&owner,name,args.len(),&[],context.facts) { return None; }
        }
        let inferred=native_storage_expr_type(expr,facts,owner,types,context);
        let target=expected.filter(|target|contract.argument_type_for_result(crate::types::without_nullable(target)).is_some())
            .or_else(||contract.argument_type_for_result(crate::types::without_nullable(&inferred)).is_some().then_some(&inferred));
        let argument_expected=target.and_then(|target|contract.argument_type_for_result(crate::types::without_nullable(target)))
            .or_else(|| {
                // For compose, the explicitly written lambda input determines
                // V; the selected receiver determines its required output T.
                // This does not infer V from the receiver output R, nor infer
                // an andThen output from its input parameter.
                if expected.is_some() { return None; }
                if crate::stdlib::NativeFunctionalComposition::for_call(name,args.len())?
                    != crate::stdlib::NativeFunctionalComposition::Before { return None; }
                let Expr::Lambda { params, .. } = &args[0] else { return None; };
                let [parameter] = params.as_slice() else { return None; };
                parameter.binding.as_ref()?;
                let input = parameter.ty.as_ref()?;
                if matches!(input, JavaType::Unknown(_) | JavaType::Wildcard(_)) { return None; }
                Some(contract.instantiate(input).0)
            });
        let argument=functional_expr_native_type(&args[0],argument_expected.as_ref(),facts,owner,types,context)?;
        return contract.result_type_for_argument(&argument);
    }
    if let Expr::Lambda{params,..}=expr {
        let expected=expected?;
        let native=crate::source_native_sam_view::native_type(expected,&types.type_parameter_names(),context.facts)?;
        let sam=crate::effective_facts::EffectiveFacts::new(context.facts).native_functional_carrier(&native)?;
        let JavaType::Named{args,..}=&native else{return None;};
        let inputs=sam.input_types(args)?;
        if params.len()!=inputs.len()||params.iter().zip(inputs).any(|(param,ty)|param.binding.is_none()||param.ty.as_ref()!=Some(&ty)){return None;}
        return Some(native);
    }
    if let Expr::Cast{ty,expr,..}=expr
        &&matches!(expr.as_ref(),Expr::Lambda{..}) {
        return functional_expr_native_type(expr,Some(ty),facts,owner,types,context);
    }
    let ty=native_storage_expr_type(expr,facts,owner,types,context);
    crate::source_native_sam_view::native_type(&ty,&types.type_parameter_names(),context.facts)
        .or_else(||owned_source_sam_view(&ty,types,context).map(|view|view.native_type().clone()))
}
// An invocation on a fresh selected composition has real operand value
// endpoints even though the callback object has no named storage slot.
fn ephemeral_functional_invocation_type(receiver:&Expr,name:&str,args:&[Expr],resolved:Option<&ResolvedCall>,
    facts:&MethodUsageFacts,owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>)->Option<JavaType> {
    let Expr::Call{name:operation,args:operands,..}=receiver else{return None;};
    crate::stdlib::NativeFunctionalComposition::for_call(operation,operands.len())?;
    if !functional_actual_default_call(resolved,name,args.len(),context){return None;}
    let native=functional_expr_native_type(receiver,None,facts,owner,types,context)?;
    if !functional_actual_owner_matches(resolved,&[&native]) { return None; }
    let sam=crate::effective_facts::EffectiveFacts::new(context.facts).native_functional_carrier(&native)?;
    let JavaType::Named{name:native_owner,args:native_args}=&native else{return None;};
    let inputs=sam.input_types(native_args)?;
    if sam.method()!=name||inputs.len()!=args.len(){return None;}
    for candidate in [native_owner.clone(),format!("java.util.function.{}",crate::stdlib::native_functional_owner(native_owner))] {
        if !crate::native_operation_backend::default_owner(&candidate,context.facts)
            ||!crate::native_operation_backend::default_member(&candidate,name,args.len(),&inputs,context.facts){return None;}
    }
    Some(native)
}
fn functional_expr_domains<'a>(expr:&'a Expr,input:Option<usize>,expected:Option<&JavaType>,facts:&MethodUsageFacts,
    owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>)->Option<Vec<FunctionalExprDomain<'a>>> {
    if let Expr::Call{receiver:Some(receiver),name,args,..}=expr
        &&crate::stdlib::NativeFunctionalComposition::for_call(name,args.len()).is_some() {
        let result=functional_expr_native_type(expr,expected,facts,owner,types,context)?;
        let receiver_type=functional_expr_native_type(receiver,None,facts,owner,types,context)?;
        let contract=crate::stdlib::NativeGenericCompositionContract::for_call(&receiver_type,name,args.len())?;
        let argument_type=contract.argument_type_for_result(&result)?;
        let before=crate::stdlib::NativeFunctionalComposition::for_call(name,args.len())?==crate::stdlib::NativeFunctionalComposition::Before;
        return if before==input.is_some() {
            functional_expr_domains(&args[0],input,Some(&argument_type),facts,owner,types,context)
        }else{functional_expr_domains(receiver,input,Some(&receiver_type),facts,owner,types,context)};
    }
    if let Expr::Cast{expr,ty,..}=expr && matches!(expr.as_ref(),Expr::Lambda{..}) {
        return functional_expr_domains(expr,input,Some(ty),facts,owner,types,context);
    }
    if let Expr::Lambda{params,body,..}=expr {
        functional_expr_native_type(expr,expected,facts,owner,types,context)?;
        return match input {
            None=>Some(vec![FunctionalExprDomain::LambdaResult(body)]),
            Some(index)=>{let param=params.get(index)?;let ty=param.ty.clone()?;
                Some(vec![FunctionalExprDomain::Stored(NativeCollectionStorageSlot{
                    root:NativeCollectionStorageRoot::Binding(param.binding.clone()?),path:vec![],ty:ty.clone(),root_ty:ty})])},
        };
    }
    let ty=native_storage_expr_type(expr,facts,owner,types,context);
    if let Some(view)=owned_source_sam_view(&ty,types,context) {
        let call=view.contract_call().clone();
        let (root,ty)=match input {
            Some(index)=>{let ty=call.arg_target_types.get(index)?.clone();(NativeCollectionStorageRoot::MethodArgument{call,index},ty)},
            None=>{let ty=call.return_type.clone();(NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call)),ty)},
        };
        return Some(vec![FunctionalExprDomain::Stored(NativeCollectionStorageSlot{root,path:vec![],ty:ty.clone(),root_ty:ty})]);
    }
    let slot=native_collection_storage_slot(expr,facts,owner,types,context)?;
    let domains=functional_value_domain_slots(&slot,input,context).into_iter().filter_map(|(slot,path)|{
        if path.is_empty(){Some(FunctionalExprDomain::Stored(slot))}else{None}
    }).collect::<Vec<_>>();
    (!domains.is_empty()).then_some(domains)
}
fn connect_functional_expr_domains(from:Vec<FunctionalExprDomain<'_>>,to:Vec<FunctionalExprDomain<'_>>,facts:&mut MethodUsageFacts,
    types:&TypeEnv,context:&UsageAnalysisContext<'_>)->bool {
    for source in from {for target in &to {match (&source,target) {
        (FunctionalExprDomain::Stored(source),FunctionalExprDomain::Stored(target))=>
            record_functional_value_domain_transfer(source.clone(),target.clone(),facts,types,context),
        (FunctionalExprDomain::LambdaResult(body),FunctionalExprDomain::Stored(target))=>{
            let key=SourceLambdaBodyKey::for_lambda(body).domain_key();
            if let Some(previous)=facts.callback_value_domains.get(&key).and_then(|domain|domain.result.clone()) {
                if previous!=*target {record_functional_value_domain_transfer(previous,target.clone(),facts,types,context);}
            } else {facts.callback_value_domains.entry(key).or_insert_with(||NativeCallbackValueDomains{result:None,inputs:Vec::new()}).result=Some(target.clone());}
        },
        (FunctionalExprDomain::LambdaResult(a),FunctionalExprDomain::LambdaResult(b))if std::ptr::eq(*a,*b)=>{},
        _=>return false,
    }}}
    true
}
fn record_recursive_composition_storage(expr:&Expr,destination:Option<&NativeCollectionStorageSlot>,facts:&mut MethodUsageFacts,
    owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>)->bool {
    fn record(expr:&Expr,expected:&JavaType,destination:Option<&NativeCollectionStorageSlot>,facts:&mut MethodUsageFacts,
        owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>)->Option<()> {
        use crate::stdlib::NativeCompositionValueEndpoint::*;
        let Expr::Call{receiver:Some(receiver),name,args,..}=expr else{return None;};
        let result=functional_expr_native_type(expr,Some(expected),facts,owner,types,context)?;
        let receiver_type=functional_expr_native_type(receiver,None,facts,owner,types,context)?;
        let contract=crate::stdlib::NativeGenericCompositionContract::for_call(&receiver_type,name,args.len())?;
        let argument_type=contract.argument_type_for_result(&result)?;
        let endpoint=|role,facts:&MethodUsageFacts|->Option<Vec<FunctionalExprDomain<'_>>>{match role {
            ReceiverInput(index)=>functional_expr_domains(receiver,Some(index),Some(&receiver_type),facts,owner,types,context),
            ReceiverResult=>functional_expr_domains(receiver,None,Some(&receiver_type),facts,owner,types,context),
            ArgumentInput(index)=>functional_expr_domains(&args[0],Some(index),Some(&argument_type),facts,owner,types,context),
            ArgumentResult=>functional_expr_domains(&args[0],None,Some(&argument_type),facts,owner,types,context),
            ResultInput(_)|ResultResult=>{
                let input=if let ResultInput(index)=role{Some(index)}else{None};
                if let Some(destination)=destination {
                    let out=functional_value_domain_slots(destination,input,context).into_iter()
                        .filter_map(|(slot,path)|path.is_empty().then_some(FunctionalExprDomain::Stored(slot))).collect::<Vec<_>>();
                    (!out.is_empty()).then_some(out)
                }else{functional_expr_domains(expr,input,Some(&result),facts,owner,types,context)}
            },
        }};
        for(from,to)in contract.value_transfers(){
            let from=endpoint(from,facts)?;let to=endpoint(to,facts)?;
            if !connect_functional_expr_domains(from,to,facts,types,context){return None;}
        }
        for(operand,expected)in[(receiver.as_ref(),&receiver_type),(&args[0],&argument_type)]{
            if matches!(operand,Expr::Call{name,args,..}if crate::stdlib::NativeFunctionalComposition::for_call(name,args.len()).is_some()) {
                record(operand,expected,None,facts,owner,types,context)?;
            }
        }
        Some(())
    }
    fn capture(expr:&Expr,destination:&NativeCollectionStorageSlot,expected:&JavaType,facts:&mut MethodUsageFacts,
        owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>)->Option<()> {
        if let Expr::Call{receiver:Some(receiver),name,args,..}=expr
            &&crate::stdlib::NativeFunctionalComposition::for_call(name,args.len()).is_some() {
            let result=functional_expr_native_type(expr,Some(expected),facts,owner,types,context)?;
            let receiver_type=functional_expr_native_type(receiver,None,facts,owner,types,context)?;
            let contract=crate::stdlib::NativeGenericCompositionContract::for_call(&receiver_type,name,args.len())?;
            let argument_type=contract.argument_type_for_result(&result)?;
            capture(receiver,destination,&receiver_type,facts,owner,types,context)?;
            capture(&args[0],destination,&argument_type,facts,owner,types,context)?;
        }else if let Expr::Lambda{params,body,..}=expr {
            record_native_lambda_environment(params,body,destination,facts,types,context);
        }else if let Expr::Cast{expr,ty,..}=expr&&matches!(expr.as_ref(),Expr::Lambda{..}) {
            capture(expr,destination,ty,facts,owner,types,context)?;
        }else if let Some(captured)=native_collection_storage_slot(expr,facts,owner,types,context) {
            facts.native_callback_environment_domains.push((captured,destination.clone()));
        }else if matches!(expr,Expr::New{body:None,..})
            &&owned_source_sam_view(&native_storage_expr_type(expr,facts,owner,types,context),types,context).is_some() {
            // A fresh selected SOURCE birth has no preexisting storage alias.
            // Its real apply domains were recorded above; actual header birth
            // and retention stay obligations of the existing owning adapter.
        }else{return None;}
        Some(())
    }
    let Expr::Call{name,args,..}=expr else{return false;};
    if crate::stdlib::NativeFunctionalComposition::for_call(name,args.len()).is_none(){return false;}
    let storage_types=native_storage_type_env(&[expr],facts,owner,types,context);
    // This recorder only appends these five edge vectors and edits callback
    // result annotations. Roll back precisely those products on late refusal.
    let lengths=(facts.native_collection_storage_flows.len(),facts.nullable_collection_storage_flows.len(),
        facts.native_collection_reference_transfers.len(),facts.native_callback_environment_domains.len(),
        facts.native_collection_retention_requirements.len());
    let callbacks=facts.callback_value_domains.clone();
    let inferred;
    let result = if let Some(destination) = destination {
        crate::types::without_nullable(&destination.ty)
    } else {
        let Some(result) = functional_expr_native_type(expr,None,facts,owner,&storage_types,context) else { return false; };
        inferred = result;
        &inferred
    };
    let accepted=record(expr,result,destination,facts,owner,&storage_types,context).is_some()
        && destination.is_none_or(|destination| capture(expr,destination,result,facts,owner,&storage_types,context).is_some());
    if !accepted {
        facts.native_collection_storage_flows.truncate(lengths.0);
        facts.nullable_collection_storage_flows.truncate(lengths.1);
        facts.native_collection_reference_transfers.truncate(lengths.2);
        facts.native_callback_environment_domains.truncate(lengths.3);
        facts.native_collection_retention_requirements.truncate(lengths.4);
        facts.callback_value_domains=callbacks;
    }
    accepted
}

fn record_native_generic_composition_storage(
    expr: &Expr,
    destination: &NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> bool {
    if record_recursive_composition_storage(expr,Some(destination),facts,owner,types,context){return true;}
    use crate::stdlib::NativeCompositionValueEndpoint::*;
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return false;
    };
    if crate::stdlib::NativeFunctionalComposition::for_call(name, args.len()).is_none() {
        return false;
    }
    let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
    let Some(receiver) =
        native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
    else {
        return false;
    };
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    if effective.native_functional_carrier(&receiver.ty).is_none()
        || effective
            .native_functional_carrier(&destination.ty)
            .is_none()
    {
        return false;
    }
    let receiver_ty =
        crate::types::optional_element_type(&receiver.ty).unwrap_or_else(|| receiver.ty.clone());
    let Some(contract) =
        crate::stdlib::NativeGenericCompositionContract::for_call(&receiver_ty, name, args.len())
    else {
        return false;
    };
    let result_ty = crate::types::optional_element_type(&destination.ty)
        .unwrap_or_else(|| destination.ty.clone());
    if contract.argument_type_for_result(&result_ty).is_none() {
        return false;
    }
    let lambda = match &args[0] {
        Expr::Lambda { params, body, ..}
            if params.len() == 1 && params[0].binding.is_some() && params[0].ty.is_some() =>
        {
            Some((params, body))
        }
        _ => None,
    };
    let argument = native_collection_storage_slot(&args[0], facts, owner, &storage_types, context);
    if lambda.is_none()
        && !argument.as_ref().is_some_and(|argument| {
            effective.native_functional_carrier(&argument.ty).is_some()
                && contract
                    .result_type_for_argument(
                        &crate::types::optional_element_type(&argument.ty)
                            .unwrap_or_else(|| argument.ty.clone()),
                    )
                    .is_some()
        })
    {
        return false;
    }
    let endpoint = |value| match value {
        ReceiverInput(index) => native_functional_value_slot(&receiver, Some(index), context),
        ReceiverResult => native_functional_value_slot(&receiver, None, context),
        ResultInput(index) => native_functional_value_slot(destination, Some(index), context),
        ResultResult => native_functional_value_slot(destination, None, context),
        ArgumentInput(index) => {
            if let Some((params, _)) = lambda {
                let param = params.get(index)?;
                let ty = param.ty.clone()?;
                Some(NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Binding(param.binding.clone()?),
                    path: vec![],
                    ty: ty.clone(),
                    root_ty: ty,
                })
            } else {
                native_functional_value_slot(argument.as_ref()?, Some(index), context)
            }
        }
        ArgumentResult => native_functional_value_slot(argument.as_ref()?, None, context),
    };
    for (from, to) in contract.value_transfers() {
        if from == ArgumentResult
            && let Some((_, body)) = lambda
        {
            facts.callback_value_domains.insert(
                SourceLambdaBodyKey::for_lambda(body).domain_key(),
                NativeCallbackValueDomains {
                    result: endpoint(to),
                    inputs: Vec::new(),
                },
            );
        } else if let (Some(source), Some(target)) = (endpoint(from), endpoint(to)) {
            record_functional_value_domain_transfer(source, target, facts, &storage_types, context);
        }
    }
    // These are independent callback objects retained by a fresh factory
    // result, not aliases of that result or of each other's generic children.
    for captured in std::iter::once(receiver).chain(argument) {
        facts
            .native_callback_environment_domains
            .push((captured, destination.clone()));
    }
    if let Some((params, body)) = lambda {
        record_native_lambda_environment(params, body, destination, facts, &storage_types, context);
    }
    true
}

/// Source SAM declarations own their invocation ABI, including nullable
/// results. Connect typed bodies to those ordinary callable roots rather than
/// duplicating the null bit inside an instantiated generic type argument.
fn record_source_callback_value_storage(
    expr: &Expr,
    ty: &JavaType,
    destination: &NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> bool {
    let Some(sam) = source_functional_call(ty, context) else {
        return false;
    };
    let argument = |index: usize| {
        sam.arg_target_types
            .get(index)
            .map(|ty| NativeCollectionStorageSlot {
                root: NativeCollectionStorageRoot::MethodArgument {
                    call: sam.clone(),
                    index,
                },
                path: vec![],
                ty: ty.clone(),
                root_ty: ty.clone(),
            })
    };
    let result = NativeCollectionStorageSlot {
        root: NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(
            sam.clone(),
        )),
        path: vec![],
        ty: sam.return_type.clone(),
        root_ty: sam.return_type.clone(),
    };
    match expr {
        Expr::Lambda { params, body, ..} if params.len() == sam.arg_target_types.len() => {
            record_native_lambda_environment(params, body, destination, facts, types, context);
            for (index, param) in params.iter().enumerate() {
                let (Some(binding), Some(source)) = (&param.binding, argument(index)) else {
                    continue;
                };
                let local = NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Binding(binding.clone()),
                    path: vec![],
                    ty: source.ty.clone(),
                    root_ty: source.ty.clone(),
                };
                record_functional_value_domain_transfer(
                    source.clone(),
                    local.clone(),
                    facts,
                    types,
                    context,
                );
                record_functional_value_domain_transfer(local, source, facts, types, context);
            }
            facts.callback_value_domains.insert(
                SourceLambdaBodyKey::for_lambda(body).domain_key(),
                NativeCallbackValueDomains {
                    result: Some(result),
                    inputs: Vec::new(),
                },
            );
            true
        }
        Expr::MethodReference {
            target,
            method,
            receiver,
         ..} if method != "new" => {
            let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
            let Some(symbols) = context.source_symbols.as_ref() else {
                return false;
            };
            let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
                target,
                receiver.as_deref(),
                method,
                &sam.arg_target_types,
                owner,
                symbols,
                &storage_types,
                context.facts,
            ) else {
                return false;
            };
            let offset = sam
                .arg_target_types
                .len()
                .saturating_sub(call.arg_target_types.len());
            for (index, ty) in call.arg_target_types.iter().enumerate() {
                let Some(source) = argument(index + offset) else {
                    continue;
                };
                let target = NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::MethodArgument {
                        call: call.clone(),
                        index,
                    },
                    path: vec![],
                    ty: ty.clone(),
                    root_ty: ty.clone(),
                };
                record_functional_value_domain_transfer(
                    source,
                    target,
                    facts,
                    &storage_types,
                    context,
                );
            }
            let source = NativeCollectionStorageSlot {
                root: NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(
                    call.clone(),
                )),
                path: vec![],
                ty: call.return_type.clone(),
                root_ty: call.return_type,
            };
            record_functional_value_domain_transfer(source, result, facts, &storage_types, context);
            true
        }
        _ => false,
    }
}

/// Retain only the source allocation captured by a native stored pipeline.
/// Array roots, stream protocol roots and yielded child values are distinct.
/// In particular, primitive streams have no synthetic generic child path.
fn record_native_stream_backing_retention(
    expr: &Expr, destination: &NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts, owner: &str,
    types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return; };
    let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
    if resolved.as_ref().is_some_and(|call| crate::call_plan::java_type_owner_is_parsed_source(
        &call.declaring_type, &storage_types, context.facts)) { return; }
    if let Expr::Var(api, _) = receiver.as_ref()
        && ((name == "stream" && crate::stdlib::canonical_external_receiver_type_key(api) == "Arrays")
            || (name == "of" && crate::stdlib::canonical_external_receiver_type_key(api) == "Stream"))
        && storage_types.local_type(api).is_none() && storage_types.field_type(api).is_none()
        && !storage_types.is_type_parameter_name(api)
        && !crate::call_plan::java_type_owner_is_parsed_source(api, &storage_types, context.facts)
        && let [array] = args.as_slice()
    {
        let array_types = native_storage_type_env(&[array], facts, owner, &storage_types, context);
        let ty = native_storage_expr_type(array, facts, owner, &array_types, context);
        if matches!(crate::types::without_nullable(&ty), JavaType::Array(_))
            && let Some(root) = native_collection_storage_slot(array, facts, owner, &array_types, context)
            && !facts.native_collection_retention_requirements.contains(&root)
        { facts.native_collection_retention_requirements.push(root); }
        return;
    }
    let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
    let receiver_ty = crate::types::without_nullable(&receiver_ty);
    let JavaType::Named { name: receiver_owner, .. } = receiver_ty else { return; };
    if (crate::stdlib::canonical_external_receiver_type_key(receiver_owner) != "Stream"
        && crate::call_plan::PrimitiveStreamKind::for_owner(receiver_owner).is_none())
        || crate::call_plan::java_type_owner_is_parsed_source(receiver_owner, &storage_types, context.facts)
    { return; }
    let stage = (matches!(name.as_str(), "map" | "filter" | "mapToInt" | "map_to_int"
        | "mapToLong" | "map_to_long" | "mapToDouble" | "map_to_double") && args.len() == 1)
        || (name == "distinct" && args.is_empty() && crate::stream::native_integral_stream_type(receiver_ty))
        || (name == "limit" && args.len() == 1)
        || (name == "sequential" && args.is_empty());
    if stage {
        // Each linked stage retains its callback environment even when a
        // later stage changes the scalar payload or has no generic child.
        if let Some(callback) = args.first().filter(|_| matches!(name.as_str(), "map" | "filter"
            | "mapToInt" | "map_to_int" | "mapToLong" | "map_to_long" | "mapToDouble" | "map_to_double")) {
            if let Expr::Lambda { params, body, ..} = callback {
                record_native_lambda_environment(params, body, destination, facts, &storage_types, context);
            } else if let Some(callback) = native_collection_storage_slot(callback, facts, owner, &storage_types, context) {
                let edge = (callback, destination.clone());
                if !facts.native_callback_environment_domains.contains(&edge) {
                    facts.native_callback_environment_domains.push(edge);
                }
            }
        }
        record_native_stream_backing_retention(receiver, destination, facts, owner, &storage_types, context);
    }
}

/// Record only the selected collection birth relation. This is pre-solve
/// storage demand; the final native birth receipt still checks the complete
/// physical collection and yielded item before emission.
fn record_collection_stream_birth_domains(
    expr: &Expr,
    destination: &NativeCollectionStorageSlot,
    usage: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> bool {
    let Expr::Call { receiver: Some(source), name, args, resolved, .. } = expr else {
        return false;
    };
    if name != "stream" || !args.is_empty() {
        return false;
    }
    let storage_types = native_storage_type_env(&[source.as_ref()], usage, owner, types, context);
    let source_ty = native_storage_expr_type(source, usage, owner, &storage_types, context);
    let JavaType::Named { name: collection_owner, args: collection_args } =
        crate::types::without_nullable(&source_ty) else { return false; };
    let JavaType::Named { name: stream_owner, args: stream_args } =
        crate::types::without_nullable(&destination.ty) else { return false; };
    let source_or_binder = |name: &str| {
        storage_types.is_type_parameter_name(name)
            || usage.type_params_in_scope.iter().any(|binder| binder == name)
            || crate::call_plan::java_type_owner_is_parsed_source(name, &storage_types, context.facts)
            || context.source_symbols.as_ref().is_some_and(|symbols| symbols.has_source_type(name))
    };
    if collection_args.len() != 1 || stream_args.len() != 1
        || source_or_binder(collection_owner) || source_or_binder(stream_owner)
        || !crate::call_plan::native_static_owner_matches(stream_owner, "Stream")
        || !crate::native_collection_stream_birth::default_collection_operation(collection_owner, context.facts)
    {
        return false;
    }
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance
            || !call.invocation_is_consistent() || !call.arg_target_types.is_empty()
            || source_or_binder(&call.declaring_type)
            || !crate::native_collection_stream_birth::default_collection_operation(&call.declaring_type, context.facts)
        {
            return false;
        }
        if let Some(invocation) = &call.invocation
            && (invocation.declaration.java_name != "stream"
                || !invocation.declaration.declared_params.is_empty())
        {
            return false;
        }
        let JavaType::Named { name, args } = crate::types::without_nullable(&call.return_type)
            else { return false; };
        if !crate::call_plan::native_static_owner_matches(name, "Stream") || args.len() != 1 {
            return false;
        }
    }
    let Some(source) = native_collection_storage_slot(source, usage, owner, &storage_types, context)
        else { return false; };
    // An external signature has no SOURCE return node in the storage graph.
    // Native view projections may instead resolve directly to a real backing
    // binding/field endpoint, which remains an ordinary supported source.
    if let NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call)) = &source.root
        && (!call.invocation_is_consistent()
            || !context.source_symbols.as_ref().is_some_and(|symbols| symbols.has_source_type(&call.declaring_type)))
    {
        return false;
    }
    let (Some(item), Some(target)) = (source.child(&[0]), destination.child(&[0]))
        else { return false; };
    // Retain the original collection separately from its yielded references.
    // Collection and Stream outer allocations are never aliases of each other.
    if !usage.native_collection_retention_requirements.contains(&source) {
        usage.native_collection_retention_requirements.push(source);
    }
    record_functional_value_domain_transfer(item, target, usage, &storage_types, context);
    true
}

/// Stored stream stages retain callback and yielded reference domains even
/// when no terminal is present in the expression being assigned or returned.
fn record_stored_stream_stage_domains(
    expr: &Expr,
    destination: &NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> bool {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return false;
    };
    if !matches!(name.as_str(), "map" | "filter" | "mapToInt" | "map_to_int"
        | "mapToLong" | "map_to_long" | "mapToDouble" | "map_to_double") || args.len() != 1 {
        return false;
    }
    let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
    let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
    let receiver_ty = crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
    let JavaType::Named {
        name: receiver_name,
        ..
    } = &receiver_ty
    else {
        return false;
    };
    if (crate::stdlib::canonical_external_receiver_type_key(receiver_name) != "Stream"
        && crate::call_plan::PrimitiveStreamKind::for_owner(receiver_name).is_none())
        || crate::call_plan::java_type_owner_is_parsed_source(
            receiver_name,
            &storage_types,
            context.facts,
        )
    {
        return false;
    }
    let Some(input_ty) = crate::types::stream_element_type(&receiver_ty) else { return false; };
    let source = native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
        .and_then(|source| source.child(&[0]));
    let target = destination.child(&[0]);
    // Primitive stream owners have no generic child slot. Their scalar input
    // still determines the callback ABI, but never supplies a fake root/path.
    // Callback captures belong to the resulting stream's environment.
    if name == "filter" && let (Some(source), Some(target)) = (&source, &target) {
        record_functional_value_domain_transfer(
            source.clone(), target.clone(), facts, &storage_types, context,
        );
    }
    if let Expr::Lambda { params, body, ..} = &args[0]
        && let [param] = params.as_slice()
    {
        record_native_lambda_environment(params, body, destination, facts, &storage_types, context);
        if let (Some(binding), Some(source)) = (&param.binding, &source) {
            record_functional_value_domain_transfer(
                source.clone(),
                NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Binding(binding.clone()),
                    path: vec![],
                    ty: source.ty.clone(),
                    root_ty: source.ty.clone(),
                },
                facts,
                &storage_types,
                context,
            );
        }
        facts.callback_value_domains.insert(
            SourceLambdaBodyKey::for_lambda(body).domain_key(),
            NativeCallbackValueDomains {
                result: (name != "filter").then_some(target.clone()).flatten(),
                inputs: vec![input_ty.clone()],
            },
        );
        return true;
    }
    if let Some(callback) =
        native_collection_storage_slot(&args[0], facts, owner, &storage_types, context)
    {
        for (input, path) in functional_value_domain_slots(&callback, Some(0), context) {
            if let (Some(input), Some(source)) = (input.child(&path), &source) {
                record_functional_value_domain_transfer(
                    source.clone(),
                    input,
                    facts,
                    &storage_types,
                    context,
                );
            }
        }
        if name != "filter" && let Some(target) = &target {
            for (result, path) in functional_value_domain_slots(&callback, None, context) {
                if let Some(result) = result.child(&path) {
                    record_functional_value_domain_transfer(
                        result,
                        target.clone(),
                        facts,
                        &storage_types,
                        context,
                    );
                }
            }
        }
        facts
            .native_callback_environment_domains
            .push((callback, destination.clone()));
        return true;
    }
    if let Expr::MethodReference {
        target: callback_owner,
        method,
        receiver: callback_receiver,
     ..} = &args[0]
        && let Some(symbols) = context.source_symbols.as_ref()
        && let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
            callback_owner,
            callback_receiver.as_deref(),
            method,
            std::slice::from_ref(&input_ty),
            owner,
            symbols,
            &storage_types,
            context.facts,
        )
    {
        if let [input] = call.arg_target_types.as_slice()
            && let Some(source) = source {
            record_functional_value_domain_transfer(
                source,
                NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::MethodArgument {
                        call: call.clone(),
                        index: 0,
                    },
                    path: vec![],
                    ty: input.clone(),
                    root_ty: input.clone(),
                },
                facts,
                &storage_types,
                context,
            );
        }
        if name != "filter" && let Some(target) = &target {
            let ty = call.return_type.clone();
            record_functional_value_domain_transfer(
                NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Origin(
                        CollectionArgumentOrigin::MethodReturn(call),
                    ),
                    path: vec![],
                    ty: ty.clone(),
                    root_ty: ty,
                },
                target.clone(),
                facts,
                &storage_types,
                context,
            );
        }
    }
    true
}

fn record_iterator_stream_factory_domains(
    expr: &Expr,
    destination: &NativeCollectionStorageSlot,
    usage: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> bool {
    use crate::call_plan::{CallTargetPlan, NativeCollectionStaticMethod};
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return false;
    };
    if !matches!(name.as_str(), "iterator" | "limit" | "sequential" | "onClose" | "on_close" | "generate"
        | "spliteratorUnknownSize" | "spliterator_unknown_size" | "stream")
    {
        return false;
    }
    // Native transparent stages preserve the yielded value contract, not the
    // presence or allocation identity of their receiver/protocol object.
    let storage_types = native_storage_type_env(&[expr], usage, owner, types, context);
    if matches!(crate::call_plan::plan_call_target_with_facts_and_arity(
        receiver.as_deref(), name, args.len(), resolved.as_ref(), context.facts, &storage_types,
    ), CallTargetPlan::NativeJavaInstance {
        method: crate::call_plan::NativeJavaInstanceMethod::StreamLimit
            | crate::call_plan::NativeJavaInstanceMethod::StreamSequential
            | crate::call_plan::NativeJavaInstanceMethod::StreamIterator
            | crate::call_plan::NativeJavaInstanceMethod::ReferenceStreamOnClose, ..
    }) && let Some(receiver) = receiver.as_deref()
    {
        if !record_iterator_stream_factory_domains(
            receiver, destination, usage, owner, &storage_types, context,
        ) && let Some(source) = native_collection_storage_slot(
            receiver, usage, owner, &storage_types, context,
        ).and_then(|source| source.child(&[0]))
            && let Some(target) = destination.child(&[0])
        {
            record_functional_value_domain_transfer(
                source, target, usage, &storage_types, context,
            );
        }
        return true;
    }
    let Some(CallTargetPlan::NativeCollectionStatic { method }) =
        crate::call_plan::plan_native_collection_static_call(
            receiver.as_deref(),
            name,
            resolved.as_ref(),
            types,
            context.facts,
        )
    else {
        return false;
    };
    if method == NativeCollectionStaticMethod::StreamGenerate && args.len() == 1 {
        let Some(target) = destination.child(&[0]) else {
            return false;
        };
        let supplier_ty = JavaType::Named {
            name: "java.util.function.Supplier".into(), args: vec![target.ty.clone()],
        };
        let callback = context.source_symbols.as_ref().and_then(|symbols| {
            crate::resolve::exact_functional_creation_cast_inner(
                &args[0], &supplier_ty, owner, symbols, &storage_types, context.facts,
            )
        }).unwrap_or(&args[0]);
        if let Expr::Lambda { params, body, ..} = callback
            && params.is_empty()
        {
            record_native_lambda_environment(
                params, body, destination, usage, &storage_types, context,
            );
            usage.callback_value_domains.insert(
                SourceLambdaBodyKey::for_lambda(body).domain_key(),
                NativeCallbackValueDomains { result: Some(target), inputs: Vec::new() },
            );
        } else if let Some(source) = native_collection_storage_slot(
            callback, usage, owner, &storage_types, context,
        ).filter(|source| crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_functional_carrier(&source.ty).is_some_and(|sam| sam.inputs().is_empty()))
        {
            if let Some(result) = native_functional_value_slot(&source, None, context) {
                record_functional_value_domain_transfer(
                    result, target, usage, &storage_types, context,
                );
            }
            // Retain the supplier's environment separately from the produced
            // values. A nullable Supplier never makes every element nullable.
            usage.native_callback_environment_domains.push((source, destination.clone()));
        } else if let Expr::MethodReference { target: callback_owner, method, receiver, ..} = callback
            && let Some(symbols) = context.source_symbols.as_ref()
        {
            if let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
                callback_owner, receiver.as_deref(), method, &[], owner, symbols,
                &storage_types, context.facts,
            ).filter(|call| symbols.has_source_type(&call.declaring_type)) {
                let ty = call.return_type.clone();
                record_functional_value_domain_transfer(
                    NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Origin(
                            CollectionArgumentOrigin::MethodReturn(call),
                        ), path: vec![], ty: ty.clone(), root_ty: ty,
                    }, target, usage, &storage_types, context,
                );
            } else if let Some(Expr::Lambda { body: LambdaBody::Expr(body), .. }) =
                crate::resolve::native_method_reference_lambda_with_receiver(
                    callback_owner, receiver.as_deref(), method, &[], symbols,
                    &storage_types, context.facts, &context.external_lookup,
                )
            {
                record_native_value_domain_storage(
                    &body, target, usage, owner, &storage_types, context,
                );
            }
        }
        return true;
    }
    if !matches!(
        method,
        NativeCollectionStaticMethod::SpliteratorUnknownSize
            | NativeCollectionStaticMethod::StreamFromSpliterator
    ) || args.len() != 2
    {
        return false;
    }
    let Some(target) = destination.child(&[0]) else {
        return false;
    };
    // Follow an inline factory's producer before a generic storage lookup
    // mistakes its external logical return origin for solved child evidence.
    if record_iterator_stream_factory_domains(&args[0], destination, usage, owner, types, context) {
        return true;
    }
    let storage_types = native_storage_type_env(&[&args[0]], usage, owner, types, context);
    if let Some(parent) =
        native_collection_storage_slot(&args[0], usage, owner, &storage_types, context)
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_cursor_element_type(&parent.ty)
            .is_some()
        && let Some(source) = parent.child(&[0])
    {
        record_functional_value_domain_transfer(source, target, usage, &storage_types, context);
        return true;
    }
    if method == NativeCollectionStaticMethod::SpliteratorUnknownSize
        && let Some(symbols) = context.source_symbols.as_ref()
        && let Some(call) = crate::resolve::resolve_source_call_with_types(
            Some(&args[0]),
            "next",
            &[],
            owner,
            symbols,
            &storage_types,
            context.facts,
        )
    {
        let ty = call.return_type.clone();
        record_functional_value_domain_transfer(
            NativeCollectionStorageSlot {
                root: NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(
                    call,
                )),
                path: vec![],
                ty: ty.clone(),
                root_ty: ty,
            },
            target,
            usage,
            &storage_types,
            context,
        );
        return true;
    }
    // A nested factory has no binding, but its same child value contract still
    // reaches the outer destination. Never equate the protocol object roots.
    record_iterator_stream_factory_domains(
        &args[0],
        destination,
        usage,
        owner,
        &storage_types,
        context,
    );
    true
}

fn record_retained_input_domains(
    input: NativeCollectionStorageSlot, result: NativeCollectionStorageSlot,
    usage: &mut MethodUsageFacts, facts: &FactSet,
) {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let native = |slot: &NativeCollectionStorageSlot| {
        let ty = crate::types::optional_element_type(&slot.ty).unwrap_or_else(|| slot.ty.clone());
        crate::slot_render::native_allocation_has_outer_carrier(&ty, &effective)
            || effective.native_functional_carrier(&ty).is_some()
            || effective.native_appendable_reference_carrier(&ty)
            || effective.native_shared_reference_carrier(&ty)
    };
    let input_native = native(&input);
    let result_native = native(&result);
    usage.native_retained_input_domains.push((input, result, input_native, result_native));
}

/// Record source allocation/header retention without attaching a native
/// container shell to that source, or widening branch-refined nullability.
fn record_erased_source_header_retention(
    expr: &Expr, destination: NativeCollectionStorageSlot, facts: &mut MethodUsageFacts,
    owner: &str, types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    record_source_header_retention(expr, destination, facts, owner, types, context, SourceHeaderRetentionKind::Map);
}

#[derive(Clone, Copy)]
enum SourceHeaderRetentionKind { Map, Array, List }

fn record_source_header_retention(
    expr: &Expr, destination: NativeCollectionStorageSlot, facts: &mut MethodUsageFacts,
    owner: &str, types: &TypeEnv, context: &UsageAnalysisContext<'_>, kind: SourceHeaderRetentionKind,
) {
    if let Expr::Ternary { then_expr, else_expr, .. } = expr {
        record_source_header_retention(then_expr, destination.clone(), facts, owner, types, context, kind);
        record_source_header_retention(else_expr, destination, facts, owner, types, context, kind);
        return;
    }
    if let Expr::Binary { op: BinaryOp::Assign, right, .. } = expr {
        record_source_header_retention(right, destination, facts, owner, types, context, kind);
        return;
    }
    let source_ty = native_storage_expr_type(expr, facts, owner, types, context);
    if usage_java_type_name(crate::types::without_nullable(&source_ty)).is_some_and(|name|
        types.is_type_parameter_name(name)
            || (matches!(kind, SourceHeaderRetentionKind::Array | SourceHeaderRetentionKind::List)
                && facts.type_params_in_scope.iter().any(|binder| binder == name)))
        || !crate::effective_facts::EffectiveFacts::new(context.facts).has_parsed_source_definition(crate::types::without_nullable(&source_ty))
    { return; }
    let Some(name) = usage_java_type_name(crate::types::without_nullable(&source_ty)) else { return; };
    // Resolve the source identity in the producer's actual scope, before it
    // crosses a field/parameter destination owned by a different declaration.
    let Some(symbols) = context.source_symbols.as_ref() else { return; };
    let source_owner = symbols.source_type_name(name);
    if !symbols.has_source_type(source_owner) { return; }
    let source = native_collection_storage_slot(expr, facts, owner, types, context);
    if source.is_none() && !matches!(expr, Expr::New { body: None, .. } | Expr::This) { return; }
    let retention = (source_owner.to_string(), source_ty, source, destination);
    let retentions = match kind {
        SourceHeaderRetentionKind::Map => &mut facts.native_map_source_header_retentions,
        SourceHeaderRetentionKind::Array => &mut facts.native_array_source_header_retentions,
        SourceHeaderRetentionKind::List => &mut facts.native_list_source_header_retentions,
    };
    if !retentions.contains(&retention) { retentions.push(retention); }
}

fn native_array_generator_result_slot(generator:&Expr,facts:&MethodUsageFacts,owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>)->Option<NativeCollectionStorageSlot>{
    if let Some(root)=native_collection_storage_slot(generator,facts,owner,types,context){
        let ty=crate::types::without_nullable(&root.ty);
        return matches!(ty,JavaType::Named{name,..} if crate::stdlib::canonical_external_receiver_type_key(name)=="IntFunction")
            .then(||native_functional_value_slot(&root,None,context)).flatten();
    }
    let Expr::MethodReference{target,method,receiver, ..}=generator else{return None;};
    let call=crate::resolve::resolve_source_method_reference_with_receiver(target,receiver.as_deref(),method,
        &[JavaType::Primitive(crate::java_ir::PrimitiveType::Int)],owner,context.source_symbols.as_ref()?,types,context.facts)?;
    if !matches!(crate::types::without_nullable(&call.return_type),JavaType::Array(_)){return None;}
    Some(NativeCollectionStorageSlot{root:NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call.clone())),
        path:vec![],ty:call.return_type.clone(),root_ty:call.return_type})
}

fn record_checked_array_header_alias(source:NativeCollectionStorageSlot,target:NativeCollectionStorageSlot,facts:&mut MethodUsageFacts){
    if !facts.native_checked_array_result_aliases.contains(&(source.clone(),target.clone())){
        facts.native_checked_array_result_aliases.push((source.clone(),target.clone()));
    }
    if !facts.native_collection_retention_requirements.contains(&source){facts.native_collection_retention_requirements.push(source.clone());}
    if !facts.native_collection_retention_requirements.contains(&target){facts.native_collection_retention_requirements.push(target.clone());}
    if let (Some(source),Some(target))=(source.child(&[0]),target.child(&[0]))
        && !matches!(crate::types::without_nullable(&source.ty),JavaType::Primitive(_)|JavaType::Void){
        facts.nullable_collection_storage_flows.push((source,target));
    }
}

fn record_checked_array_result_storage(expr:&Expr,destination:NativeCollectionStorageSlot,facts:&mut MethodUsageFacts,owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>){
    if expr_is_null_literal(expr){return;} // terminal checks this after invocation
    if let Expr::Ternary{then_expr,else_expr,..}=expr{
        record_checked_array_result_storage(then_expr,destination.clone(),facts,owner,types,context);
        record_checked_array_result_storage(else_expr,destination,facts,owner,types,context);return;
    }
    if let Some(source)=native_collection_storage_slot(expr,facts,owner,types,context)
        && matches!(crate::types::without_nullable(&source.ty),JavaType::Array(_)){
        record_checked_array_header_alias(source,destination,facts);return;
    }
    // A fresh array is non-null; ordinary allocation/default-element facts
    // remain applicable to its actual checked-result destination.
    if matches!(expr,Expr::ArrayCreation{..}){
        record_native_value_domain_storage(expr,destination,facts,owner,types,context);
    }
}

fn record_native_stream_item_domains(expr:&Expr,destination:&NativeCollectionStorageSlot,facts:&mut MethodUsageFacts,owner:&str,types:&TypeEnv,context:&UsageAnalysisContext<'_>)->bool{
    if !crate::call_plan::native_reference_stream_expression(expr,types,context.facts){return false;}
    let Some(target)=destination.child(&[0]) else{return false;};
    // External inline factories have no source method-return storage node.
    // Follow their actual argument producer before considering stored roots.
    let call=match expr{Expr::Call{receiver:Some(receiver),name,args,resolved,..}=>Some((receiver,name,args,resolved)),_=>None};
    if !call.is_some_and(|(_,name,_,_)|name=="of"||name=="filter"){
        let real_root=matches!(expr,Expr::Var(_, _)|Expr::FieldAccess(_, _, _))
            || call.is_some_and(|(_,_,_,resolved)|resolved.as_ref().is_some_and(|call|
                context.source_symbols.as_ref().is_some_and(|symbols|symbols.has_source_type(&call.declaring_type))));
        if real_root && let Some(source)=native_collection_storage_slot(expr,facts,owner,types,context).and_then(|root|root.child(&[0])){
            record_functional_value_domain_transfer(source,target,facts,types,context);return true;
        }
        return false;
    }
    let Some((receiver,name,args,_))=call else{return false;};
    if name=="filter"&&args.len()==1{return record_native_stream_item_domains(receiver,destination,facts,owner,types,context);}
    if name!="of"{return false;}
    if let [array]=args.as_slice()
        && matches!(crate::types::without_nullable(&native_storage_expr_type(array,facts,owner,types,context)),JavaType::Array(_)){
        if let Some(source)=native_collection_storage_slot(array,facts,owner,types,context).and_then(|root|root.child(&[0])){
            record_functional_value_domain_transfer(source,target,facts,types,context);
        }else if let Expr::ArrayCreation{initializer:Some(values),..}=array{
            for value in values{record_native_value_domain_storage(value,target.clone(),facts,owner,types,context);}
        }
        return true;
    }
    for value in args{record_native_value_domain_storage(value,target.clone(),facts,owner,types,context);}
    true
}

fn record_native_value_domain_storage(
    expr: &Expr,
    destination: NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let destination=physical_raw_storage_destination(destination,facts,context);
    if let Expr::Call{receiver:Some(receiver),..}=expr{
        let storage_types=native_storage_type_env(&[expr],facts,owner,types,context);
        if let Some(plan)=crate::native_properties_plan::select(expr,&storage_types,context.facts)
            && matches!(plan.operation,crate::native_properties_plan::NativePropertiesOperation::GetProperty
                |crate::native_properties_plan::NativePropertiesOperation::PropertyNames
                |crate::native_properties_plan::NativePropertiesOperation::Get
                |crate::native_properties_plan::NativePropertiesOperation::Put
                |crate::native_properties_plan::NativePropertiesOperation::SetProperty)
            && let Some(parent)=native_collection_storage_slot(receiver,facts,owner,&storage_types,context){
            let row=(plan.operation,parent,destination.clone());
            if !facts.native_properties_results.contains(&row){facts.native_properties_results.push(row);}
        } else if let Some(plan)=crate::native_properties_plan::select(expr,&storage_types,context.facts)
            && plan.operation==crate::native_properties_plan::NativePropertiesOperation::PropertyNames
            && matches!(receiver.as_ref(),Expr::New{body:None,..})
            && crate::native_properties_plan::select(receiver,&storage_types,context.facts).is_some_and(|ctor|
                matches!(ctor.operation,crate::native_properties_plan::NativePropertiesOperation::Constructor
                    |crate::native_properties_plan::NativePropertiesOperation::ConstructorDefaults)) {
            let row=(plan.operation,destination.clone());
            if !facts.native_properties_fresh_results.contains(&row){facts.native_properties_fresh_results.push(row);}
        }
    }
    if matches!(expr,Expr::New{..}) {
        let storage_types=native_storage_type_env(&[expr],facts,owner,types,context);
        if let Some(plan)=crate::native_properties_plan::select(expr,&storage_types,context.facts)
            && plan.operation==crate::native_properties_plan::NativePropertiesOperation::ConstructorDefaults
            && let Some(defaults)=native_collection_storage_slot(&plan.args[0],facts,owner,&storage_types,context){
            let edge=(defaults,destination.clone());
            if !facts.native_properties_defaults.contains(&edge){facts.native_properties_defaults.push(edge);}
        }
    }
    record_native_stream_backing_retention(expr, &destination, facts, owner, types, context);

    // toArray(generator) returns the array actually supplied by the selected
    // callback. Its null result is checked by the terminal, so transfer the
    // retained allocation without widening the successful result to Option.
    if crate::call_plan::native_reference_stream_array_generator(expr,&native_storage_type_env(&[expr],facts,owner,types,context),context.facts)
        && let Expr::Call{args,..}=expr
    {
        let generator=&args[0];
        let storage_types=native_storage_type_env(&[expr],facts,owner,types,context);
        let produced=native_array_generator_result_slot(generator,facts,owner,&storage_types,context);
        if let Expr::Lambda{params,body, ..}=generator && params.len()==1{
            let key=SourceLambdaBodyKey::for_lambda(body).domain_key();
            facts.checked_array_callback_results.insert(key);
            facts.callback_value_domains.insert(key,NativeCallbackValueDomains{result:Some(destination.clone()),
                inputs:vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Int)]});
        }
        if !facts.native_collection_retention_requirements.contains(&destination){
            facts.native_collection_retention_requirements.push(destination.clone());
        }
        if let Some(produced)=produced
            && matches!(crate::types::without_nullable(&produced.ty),JavaType::Array(_))
            && matches!(crate::types::without_nullable(&destination.ty),JavaType::Array(_))
        {
            record_checked_array_header_alias(produced.clone(),destination.clone(),facts);
            if let Expr::Call{receiver:Some(stream),..}=expr{
                record_native_stream_item_domains(stream,&produced,facts,owner,&storage_types,context);
            }
        }
    }

    if crate::call_plan::native_reference_stream_array_generator(expr,&native_storage_type_env(&[expr],facts,owner,types,context),context.facts)
        && let Expr::Call{receiver:Some(stream),..}=expr{
        record_native_stream_item_domains(stream,&destination,facts,owner,types,context);
    }

    // Native calls have no source method-return node. Their selected physical
    // nullable result still qualifies the destination, including a SAM's
    // projected result child. Never infer this from a method spelling alone.
    // Successful reference casts preserve null. Follow only that value path;
    // primitive conversions and other producers do not forward this contract.
    let mut text_result = expr;
    while let Expr::Cast { ty, expr: inner, .. } = text_result {
        if !matches!(ty, JavaType::String | JavaType::Array(_) | JavaType::Named { .. }) {
            break;
        }
        text_result = inner;
    }
    let selected_text_nullable = crate::resolve::resolved_native_throwable_text_operation(text_result, context.facts)
        .is_some_and(|(slot, lexical)| slot.result_nullability(lexical) == crate::facts::NullabilityState::MaybeNull);
    let facade_nullable = (|| {
        let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else { return false; };
        if !context.nullable_native_results.contains(&(name.clone(), args.len())) { return false; }
        let mut operands = vec![receiver.as_ref()];
        operands.extend(args.iter());
        let storage_types = native_storage_type_env(&operands, facts, owner, types, context);
        let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        !crate::effective_facts::EffectiveFacts::new(context.facts).has_parsed_source_definition(&receiver_ty)
            && crate::call_plan::facade_abi_for_receiver_call(
                receiver, name, args, context.facts, &context.external_lookup, &storage_types,
            ).is_some_and(|abi| matches!(abi.return_slot, crate::facts::FacadeSlot::Optional(_)))
    })();
    if !matches!(destination.ty, JavaType::Primitive(_) | JavaType::Void)
        && (selected_text_nullable || facade_nullable)
    {
        let mut nullable = destination.clone();
        nullable.ty = crate::types::optional_java_type(
            crate::types::optional_element_type(&nullable.ty).unwrap_or_else(|| nullable.ty.clone()),
        );
        let requirement = (nullable.clone(), nullable);
        if !facts.nullable_collection_storage_flows.contains(&requirement) {
            facts.nullable_collection_storage_flows.push(requirement);
        }
    }
    if let Expr::Call { receiver: Some(receiver), name, args, .. } = expr
        && context.facts.native_retained_inputs.keys()
            .any(|key| key.member_name() == name && key.arity() == args.len())
    {
        let mut inspected = vec![receiver.as_ref()];
        inspected.extend(args.iter());
        let storage_types = native_storage_type_env(&inspected, facts, owner, types, context);
        let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        let source_receiver = usage_java_type_name(&receiver_ty).is_some_and(|name|
            crate::call_plan::java_type_owner_is_parsed_source(name, &storage_types, context.facts));
        if let Some(abi) = crate::call_plan::facade_abi_for_receiver_call(
            receiver, name, args, context.facts, &context.external_lookup, &storage_types,
        ) && !source_receiver && let Some(contract) = context.facts.native_retained_input_for_abi(abi) {
            for (index, input_path, result_path) in &contract.inputs {
                if let Some(input) = args.get(*index)
                    && let Some(input) = native_collection_storage_slot(input, facts, owner, &storage_types, context)
                    && let (Some(input), Some(result)) = (input.child(input_path), destination.child(result_path))
                {
                    record_retained_input_domains(input, result, facts, context.facts);
                }
            }
        }
    }
    // Native producers have no source method-return node. Seed the actual
    // physical result directly at its destination, including a callback's
    // projected generic result child. This is a requirement, not an alias edge.
    if let Expr::Call { receiver: Some(receiver), name, args, .. } = expr
        && context.facts.native_return_allocations.keys().any(|key| key.member_name() == name && key.arity() == args.len())
    {
        let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
        let ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
        let receiver_owner = match &ty {
            JavaType::String => Some("String"),
            JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name.as_str()),
            _ => None,
        };
        if let Some(receiver_owner) = receiver_owner
            && !crate::effective_facts::EffectiveFacts::new(context.facts).has_parsed_source_definition(&ty)
            && let Some(contract) = context.facts.native_return_allocation_for(receiver_owner, name, args.len())
        {
            for (path, placement) in &contract.allocations {
                if let Some(target) = destination.child(path) {
                    let requirement = (target, *placement);
                    if !facts.native_value_allocation_requirements.contains(&requirement) {
                        facts.native_value_allocation_requirements.push(requirement);
                    }
                }
            }
        }
    }
    // Upcasting a source Iterator creates a live native capability whose child
    // contract is the selected source next() result, including nullability and
    // retained allocation. The nominal source object is not its yielded value.
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    let destination_ty = crate::types::optional_element_type(&destination.ty)
        .unwrap_or_else(|| destination.ty.clone());
    if let Expr::Cast { ty: JavaType::Array(_), expr: source, .. } = expr
        && matches!(destination_ty, JavaType::Array(_))
    {
        let storage_types = native_storage_type_env(&[source], facts, owner, types, context);
        let source_ty = native_storage_expr_type(source, facts, owner, &storage_types, context);
        if effective.native_erased_object_carrier(&source_ty)
            && let Some(backing) = native_collection_storage_slot(source, facts, owner, &storage_types, context)
        {
            // Couple the original erased header's domain to this operation
            // view without attaching array element paths to Object storage.
            record_retained_input_domains(backing.clone(), destination.clone(), facts, context.facts);
            facts.nullable_collection_storage_flows.push((backing, destination));
            return;
        }
    }
    if effective.native_erased_object_carrier(&destination_ty)
        && matches!(expr, Expr::New { body: None, .. } | Expr::This)
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        let source_ty = native_storage_expr_type(expr, facts, owner, &storage_types, context);
        if effective.has_parsed_source_definition(&source_ty) {
            let producer = (source_ty, destination.clone());
            if !facts.erased_source_producers.contains(&producer) {
                facts.erased_source_producers.push(producer);
            }
        }
    }
    if effective
        .native_cursor_element_type(&destination_ty)
        .is_some()
        && matches!(&destination_ty, JavaType::Named { name, .. }
            if matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(), "Iterator" | "java.util.Iterator"))
        && let Some(symbols) = context.source_symbols.as_ref()
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        let source_ty = native_storage_expr_type(expr, facts, owner, &storage_types, context);
        if effective.native_cursor_element_type(&source_ty).is_none()
            && let Some(call) = crate::resolve::resolve_source_call_with_types(
                Some(expr),
                "next",
                &[],
                owner,
                symbols,
                &storage_types,
                context.facts,
            )
            && let Some(target) = destination.child(&[0])
        {
            let ty = call.return_type.clone();
            record_functional_value_domain_transfer(
                NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Origin(
                        CollectionArgumentOrigin::MethodReturn(call),
                    ),
                    path: vec![],
                    ty: ty.clone(),
                    root_ty: ty,
                },
                target,
                facts,
                &storage_types,
                context,
            );
            return;
        }
    }
    if let Expr::Cast { ty, expr: source, .. } = expr
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_iterable_element_type(ty)
            .is_some()
        && matches!(ty, JavaType::Named { args, .. } if args == &[JavaType::Wildcard(None)])
        && {
            let source_ty = native_storage_expr_type(source, facts, owner, types, context);
            let source_ty = crate::types::optional_element_type(&source_ty).unwrap_or(source_ty);
            crate::shape_projection::java_type_is_erased_object_storage(&source_ty)
        }
        && let Some(mut child) = destination.child(&[0])
    {
        // An erased wildcard producer may yield Java null. This qualifies
        // the cursor value domain; the cast's outer null remains independent.
        child.ty = crate::types::optional_java_type(crate::types::generic_read_type(&child.ty));
        facts
            .nullable_collection_storage_flows
            .push((child.clone(), child));
    }
    if expr_is_null_literal(expr)
        && !matches!(destination.ty, JavaType::Primitive(_) | JavaType::Void)
    {
        let mut nullable = destination;
        nullable.ty = crate::types::optional_java_type(nullable.ty);
        facts
            .nullable_collection_storage_flows
            .push((nullable.clone(), nullable));
        return;
    }
    if let Expr::Cast { ty, expr: inner, .. } = expr
        && record_source_callback_value_storage(
            inner,
            ty,
            &destination,
            facts,
            owner,
            types,
            context,
        )
    {
        return;
    }
    if matches!(expr, Expr::Lambda { .. })
        && record_source_callback_value_storage(
            expr,
            &destination.ty,
            &destination,
            facts,
            owner,
            types,
            context,
        )
    {
        return;
    }
    if let Expr::Binary {
        op: BinaryOp::Assign,
        right,
        ..
    } = expr
    {
        // Assignment yields the converted RHS reference, also stored by the
        // ordinary assignment rule. It does not manufacture a new allocation.
        record_native_value_domain_storage(right, destination, facts, owner, types, context);
        return;
    }
    if let Expr::Ternary {
        then_expr,
        else_expr,
        ..
    } = expr
    {
        // Each arm can forward a local allocation or construct a fresh value.
        // Apply the same value-transfer rules as a direct return/assignment;
        // merely recording calls misses the named-local arm of the join.
        record_native_value_domain_storage(
            then_expr,
            destination.clone(),
            facts,
            owner,
            types,
            context,
        );
        record_native_value_domain_storage(else_expr, destination, facts, owner, types, context);
        return;
    }
    if let Expr::ArrayCreation {
        element_type: JavaType::Array(_),
        dimensions,
        initializer: None,
    } = expr
    {
        // Unsized trailing dimensions are null child references, including
        // when the sized prefix is empty. Record the actual stored value
        // domain so returns and callers agree with locals/fields on row ABI.
        if let Some(mut child) = destination.child(&vec![0; dimensions.len()]) {
            child.ty = crate::types::optional_java_type(child.ty);
            facts
                .nullable_collection_storage_flows
                .push((child.clone(), child));
        }
        return;
    }
    if let Expr::ArrayCreation {
        initializer: Some(values),
        ..
    }
    | Expr::ArrayInitializer(values) = expr
    {
        // A fresh array has distinct outer identity but retains each element's
        // reference. Project those elements through the existing value graph.
        if let Some(child) = destination.child(&[0]) {
            let ty = crate::types::optional_element_type(&destination.ty)
                .unwrap_or_else(|| destination.ty.clone());
            if crate::types::ndarray_array2_element_type(&ty).is_some() && !values.is_empty() {
                let row_length = |value: &Expr| match value {
                    Expr::ArrayInitializer(items)
                    | Expr::ArrayCreation { initializer: Some(items), .. } => Some(items.len()),
                    _ => None,
                };
                let length = row_length(&values[0]);
                if length.is_none() || values.iter().any(|value| row_length(value) != length) {
                    // A rectangular value carrier cannot express varying or
                    // unknown row lengths. Plan native references here so the
                    // producer, declaration, signatures and indexed consumers
                    // all select the same nested-array representation.
                    facts.native_collection_retention_requirements.push(destination.clone());
                    facts.native_collection_retention_requirements.push(child.clone());
                }
            }
            // Only the actual declared rank-one native Object[] birth can
            // impose this source-header demand. A physical Object payload or
            // an erased type parameter is not declaration authority.
            let declared_object_array = destination.path.is_empty()
                && matches!(crate::types::without_nullable(&destination.root_ty), JavaType::Array(component)
                    if crate::effective_facts::EffectiveFacts::new(context.facts).native_erased_object_carrier(component)
                        && !usage_java_type_name(component).is_some_and(|name|
                            types.is_type_parameter_name(name)
                                || facts.type_params_in_scope.iter().any(|binder| binder == name)));
            for value in values {
                if declared_object_array {
                    record_source_header_retention(value, child.clone(), facts, owner, types, context, SourceHeaderRetentionKind::Array);
                }
                record_native_value_domain_storage(
                    value,
                    child.clone(),
                    facts,
                    owner,
                    types,
                    context,
                );
            }
        }
        return;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
        && let Expr::Var(api, _) = receiver.as_ref()
        && ((name == "of" && crate::stdlib::canonical_external_receiver_type_key(api) == "Stream")
            || (name == "stream"
                && crate::stdlib::canonical_external_receiver_type_key(api) == "Arrays"))
        && types.local_type(api).is_none() && types.field_type(api).is_none()
        && !types.is_type_parameter_name(api)
        && !resolved.as_ref().is_some_and(|call| crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, types, context.facts))
        && !crate::call_plan::java_type_owner_is_parsed_source(api, types, context.facts)
        && let [array] = args.as_slice()
    {
        let storage_types = native_storage_type_env(&[array], facts, owner, types, context);
        let array_ty = native_storage_expr_type(array, facts, owner, &storage_types, context);
        let array_ty = crate::types::optional_element_type(&array_ty).unwrap_or(array_ty);
        if matches!(array_ty, JavaType::Array(_))
            && matches!(
                array,
                Expr::ArrayCreation { .. } | Expr::ArrayInitializer(_)
            )
        {
            // A fresh array has no declaration slot to connect to the stream.
            // Its elements still supply the destination's yielded value domain.
            // Do not turn the stream object into an alias of the array object.
            if matches!(
                array,
                Expr::ArrayCreation {
                    initializer: None,
                    ..
                }
            ) {
                if let Some(mut child) = destination.child(&[0])
                    && !matches!(child.ty, JavaType::Primitive(_) | JavaType::Void)
                {
                    child.ty = crate::types::optional_java_type(child.ty);
                    facts
                        .nullable_collection_storage_flows
                        .push((child.clone(), child));
                }
            } else {
                record_native_value_domain_storage(
                    array,
                    destination,
                    facts,
                    owner,
                    types,
                    context,
                );
            }
            return;
        }
        if matches!(array_ty, JavaType::Array(_))
            && let Some(source) = native_collection_storage_slot(array, facts, owner, &storage_types, context)
        {
            // Capture the original array even when the destination is a
            // primitive stream with no generic yielded-value child slot.
            if !facts.native_collection_retention_requirements.contains(&source) {
                facts.native_collection_retention_requirements.push(source.clone());
            }
            if let (Some(target), Some(child)) = (destination.child(&[0]), source.child(&[0])) {
                facts.nullable_collection_storage_flows.push((child.clone(), target.clone()));
                if native_storage_value_type(&child.ty, &storage_types, context) {
                    facts.native_collection_storage_flows.push((child, target));
                }
            }
            return;
        }
    }
    if record_collection_stream_birth_domains(expr, &destination, facts, owner, types, context) {
        return;
    }
    if record_iterator_stream_factory_domains(expr, &destination, facts, owner, types, context) {
        return;
    }
    if record_stored_stream_stage_domains(expr, &destination, facts, owner, types, context) {
        return;
    }
    if record_native_generic_composition_storage(expr, &destination, facts, owner, types, context) {
        return;
    }
    if let Expr::MethodReference {
        target,
        method,
        receiver,
     ..} = expr
        && let Some(inputs) = functional_value_input_types(&destination.ty, context)
        && let Some(symbols) = context.source_symbols.as_ref()
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        let source_sam = source_functional_call(&destination.ty, context);
        if method == "new"
            && let Some(call) = symbols.constructor_reference_with_input_types(
                target,
                &inputs,
                owner,
                &storage_types,
                context.facts,
            )
        {
            for (index, param) in call.params.iter().enumerate() {
                for (source, path) in
                    functional_value_domain_slots(&destination, Some(index), context)
                {
                    let target = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::ConstructorArgument {
                            call: call.clone(),
                            index,
                        },
                        path: vec![],
                        ty: param.ty.clone(),
                        root_ty: param.ty.clone(),
                    };
                    if let Some(sam) = &source_sam {
                        let sam_index = index;
                        if let Some(ty) = sam.arg_target_types.get(sam_index) {
                            facts.nullable_collection_storage_flows.push((
                                NativeCollectionStorageSlot {
                                    root: NativeCollectionStorageRoot::MethodArgument {
                                        call: sam.clone(),
                                        index: sam_index,
                                    },
                                    path: vec![],
                                    ty: ty.clone(),
                                    root_ty: ty.clone(),
                                },
                                target.clone(),
                            ));
                        }
                    }
                    let Some(target) = target.child(&path) else {
                        continue;
                    };
                    record_functional_projected_transfer(
                        source,
                        target,
                        &destination.ty,
                        facts,
                        &storage_types,
                        context,
                    );
                }
            }
            return;
        }
        if let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
            target,
            receiver.as_deref(),
            method,
            &inputs,
            owner,
            symbols,
            &storage_types,
            context.facts,
        ) && symbols.has_source_type(&call.declaring_type) {
            // Source references and source-to-native SAM adapters share the
            // same invocation domains. Unbound instance references consume
            // their first SAM input as a receiver rather than a parameter.
            let offset = inputs.len().saturating_sub(call.arg_target_types.len());
            for (index, ty) in call.arg_target_types.iter().enumerate() {
                for (source, path) in
                    functional_value_domain_slots(&destination, Some(index + offset), context)
                {
                    let target = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::MethodArgument {
                            call: call.clone(),
                            index,
                        },
                        path: vec![],
                        ty: ty.clone(),
                        root_ty: ty.clone(),
                    };
                    if let Some(sam) = &source_sam {
                        let sam_index = index + offset;
                        if let Some(ty) = sam.arg_target_types.get(sam_index) {
                            facts.nullable_collection_storage_flows.push((
                                NativeCollectionStorageSlot {
                                    root: NativeCollectionStorageRoot::MethodArgument {
                                        call: sam.clone(),
                                        index: sam_index,
                                    },
                                    path: vec![],
                                    ty: ty.clone(),
                                    root_ty: ty.clone(),
                                },
                                target.clone(),
                            ));
                        }
                    }
                    let Some(target) = target.child(&path) else {
                        continue;
                    };
                    record_functional_projected_transfer(
                        source,
                        target,
                        &destination.ty,
                        facts,
                        &storage_types,
                        context,
                    );
                }
            }
            for (target, path) in functional_value_domain_slots(&destination, None, context) {
                let ty = call.return_type.clone();
                let source = NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Origin(
                        CollectionArgumentOrigin::MethodReturn(call.clone()),
                    ),
                    path: vec![],
                    ty: ty.clone(),
                    root_ty: ty,
                };
                if let Some(sam) = &source_sam {
                    facts.nullable_collection_storage_flows.push((
                        source.clone(),
                        NativeCollectionStorageSlot {
                            root: NativeCollectionStorageRoot::Origin(
                                CollectionArgumentOrigin::MethodReturn(sam.clone()),
                            ),
                            path: vec![],
                            ty: sam.return_type.clone(),
                            root_ty: sam.return_type.clone(),
                        },
                    ));
                }
                let Some(source) = source.child(&path) else {
                    continue;
                };
                record_functional_projected_transfer(
                    source,
                    target,
                    &destination.ty,
                    facts,
                    &storage_types,
                    context,
                );
            }
            return;
        }
    }
    if let Expr::MethodReference { target, receiver, method, ..} = expr
        && let Some(inputs) = functional_value_input_types(&destination.ty, context)
        && let Some(symbols) = context.source_symbols.as_ref()
    {
        let mut storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        if let Some(Expr::Lambda { params, body: LambdaBody::Expr(body) , ..}) =
            crate::resolve::native_method_reference_lambda_with_receiver(
                target, receiver.as_deref(), method, &inputs, symbols,
                &storage_types, context.facts, &context.external_lookup,
            )
        {
            // Read the synthetic adapter's typed result without registering a
            // temporary lambda address or manufacturing source binding IDs.
            for param in params {
                if let Some(ty) = param.ty { storage_types.insert_local(param.name, ty); }
            }
            for (result, path) in functional_value_domain_slots(&destination, None, context) {
                if let Some(result) = result.child(&path) {
                    record_native_value_domain_storage(&body, result, facts, owner, &storage_types, context);
                }
            }
        }
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && let JavaType::Named { name: target, .. } =
            crate::types::optional_element_type(&destination.ty)
                .unwrap_or_else(|| destination.ty.clone())
        && effective
            .native_functional_carrier(&destination.ty)
            .is_some()
        && crate::stdlib::NativeFunctionalComposition::fixed_for_call(&target, name, args.len())
            .is_some()
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        for operand in [receiver.as_ref(), &args[0]] {
            if let Some(source) =
                native_collection_storage_slot(operand, facts, owner, &storage_types, context)
            {
                facts
                    .native_callback_capture_domains
                    .push((source, destination.clone()));
            }
        }
        return;
    }
    if let Expr::New {
        ty,
        args,
        body: None,
        ..
    } = expr
        && args.len() == 2
        && effective.native_map_entry_constructor(ty)
        && effective
            .native_map_entry_type_args(&destination.ty)
            .is_some()
    {
        // Entry construction retains each Java component reference. Feed
        // these transfers into the same storage graph as native factories.
        for (index, arg) in args.iter().enumerate() {
            let Some(child) = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &destination.ty,
                &[index],
            ) else {
                continue;
            };
            let mut target = destination.clone();
            target.path.push(index);
            target.ty = child;
            record_native_value_domain_storage(arg, target, facts, owner, types, context);
        }
        return;
    }
    if let Expr::New { ty, body: None, .. } = expr
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_collection_requires_runtime_policy(ty)
        && native_storage_value_type(&destination.ty, types, context)
        && !facts
            .native_collection_retention_requirements
            .contains(&destination)
    {
        // The factory's policy survives even a Collection-typed destination.
        // Seed the existing unary storage graph, not a new variable-name rule.
        facts
            .native_collection_retention_requirements
            .push(destination.clone());
    }
    if let Some(value) =
        crate::call_plan::checked_identity_source_argument(expr, types, context.facts)
        && native_storage_value_type(&destination.ty, types, context)
    {
        let storage_types = native_storage_type_env(&[value], facts, owner, types, context);
        if let Some(source) =
            native_collection_storage_slot(value, facts, owner, &storage_types, context)
        {
            // A stored/returned checked identity is an alias, never a copy.
            // Do not connect outer nullable domains: success proves non-null.
            facts
                .native_collection_retention_requirements
                .push(source.clone());
            facts
                .native_collection_retention_requirements
                .push(destination.clone());
            facts
                .native_collection_storage_flows
                .push((source.clone(), destination.clone()));
            for index in 0..2 {
                if let (Some(source_ty), Some(target_ty)) = (
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(
                        &source.ty,
                        &[index],
                    ),
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(
                        &destination.ty,
                        &[index],
                    ),
                ) {
                    let mut child = source.clone();
                    child.path.push(index);
                    child.ty = source_ty;
                    let mut target = destination.clone();
                    target.path.push(index);
                    target.ty = target_ty;
                    facts
                        .nullable_collection_storage_flows
                        .push((child.clone(), target.clone()));
                    facts
                        .nullable_collection_storage_flows
                        .push((target, child));
                }
            }
        }
        return;
    }
    if let Expr::New {
        ty,
        args,
        body: None,
        ..
    } = expr
        && let [source] = args.as_slice()
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .retained_native_collection_kind(ty)
            .is_some()
    {
        let storage_types = native_storage_type_env(&[source], facts, owner, types, context);
        if matches!(
            crate::call_plan::plan_native_collection_constructor_for_args(
                ty,
                args,
                &storage_types,
                context.facts,
            ),
            Some(crate::call_plan::NativeCollectionNewTarget::FromSource { .. })
        ) && let Some(mut source) = native_sequence_element_storage_slot(
            source, facts, owner, &storage_types, context,
        )
            && let Some(target) = destination.child(&[0])
        {
            if let Some(read) = verified_native_stored_read(&source, facts, context) {
                source.ty = if crate::types::optional_element_type(&source.ty).is_some() {
                    crate::types::nullable_java_type(crate::types::without_nullable(&read).clone())
                } else { read };
            }
            // A copy preserves child values/references, never outer identity
            // or writes from the new collection back into its input.
            facts
                .nullable_collection_storage_flows
                .push((source.clone(), target.clone()));
            if native_storage_value_type(&source.ty, &storage_types, context) {
                facts.native_collection_storage_flows.push((source, target));
            }
            return;
        }
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && matches!(&destination.ty, JavaType::Named { name, args }
            if args.len() == 1 && matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(), "ListIterator" | "java.util.ListIterator"))
    {
        let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
        if native_storage_method(receiver, name, args, &storage_types, context)
            == Some(crate::call_plan::NativeCollectionMethod::ListIterator)
            && let Some(mut source) =
                native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
            && let Some(child) =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
        {
            facts
                .native_collection_retention_requirements
                .push(source.clone());
            source.path.push(0);
            source.ty = child.clone();
            let mut cursor = destination;
            cursor.path.push(0);
            cursor.ty = child.clone();
            // next/previous read this storage; set/add write the same Java
            // references back. Only child domains join, never cursor roots.
            facts
                .nullable_collection_storage_flows
                .push((source.clone(), cursor.clone()));
            facts
                .nullable_collection_storage_flows
                .push((cursor.clone(), source.clone()));
            let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
            if effective.native_functional_carrier(&child).is_some() {
                // Mutable cursors read and replace the same callable headers;
                // bidirectional null value edges alone do not join their
                // canonical SAM reference/argument allocation domains.
                record_functional_value_domain_transfer(
                    source, cursor, facts, &storage_types, context,
                );
            } else if native_storage_value_type(&child, &storage_types, context) {
                facts.native_collection_storage_flows.push((source, cursor));
            }
            return;
        }
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    {
        let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
        let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        if let Some(native)=ephemeral_functional_invocation_type(receiver,name,args,resolved.as_ref(),facts,owner,&storage_types,context)
            && let Some(domains)=functional_expr_domains(receiver,None,Some(&native),facts,owner,&storage_types,context)
        {
            // Every returned value reaches this real assignment/return/field
            // destination. The fresh composed callback itself is not aliased.
            if connect_functional_expr_domains(domains,vec![FunctionalExprDomain::Stored(destination.clone())],facts,&storage_types,context){return;}
        }
        if functional_value_invocation_matches(
            &receiver_ty,
            name,
            resolved.as_ref(),
            args.len(),
            context,
        ) && let Some(receiver_slot) =
            native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
        {
            let domains = functional_value_domain_slots(&receiver_slot, None, context);
            if !domains.is_empty() {
                for (source, path) in domains {
                    if let Some(target) = destination.child(&path) {
                        record_functional_projected_transfer(
                            source,
                            target,
                            &receiver_ty,
                            facts,
                            &storage_types,
                            context,
                        );
                    }
                }
                return;
            }
        }
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        let applied_cursor = effective
            .native_functional_carrier(&receiver_ty)
            .filter(|sam| sam.method() == name && sam.inputs().len() == args.len())
            .and_then(|sam| sam.returns())
            .and_then(|result| match result {
                crate::stdlib::FunctionalTypeSource::AppliedUnary { argument, .. } => {
                    Some(argument)
                }
                _ => None,
            });
        let cursor_child = applied_cursor.or_else(|| {
            (native_storage_method_for_type(
                receiver, name, args, &receiver_ty, &storage_types, context,
            ).is_some_and(|method| matches!(method,
                crate::call_plan::NativeCollectionMethod::Iterator
                    | crate::call_plan::NativeCollectionMethod::ListIterator)))
            .then_some(0)
        });
        if effective
            .native_cursor_element_type(&destination.ty)
            .is_some()
            && matches!(name.as_str(), "iterator")
            && args.is_empty()
            && let Expr::Call {
                receiver: factory,
                name,
                args,
                resolved,
                ..
            } = receiver.as_ref()
            && matches!(
                crate::call_plan::plan_native_collection_static_call(
                    factory.as_deref(),
                    name,
                    resolved.as_ref(),
                    &storage_types,
                    context.facts
                ),
                Some(crate::call_plan::CallTargetPlan::NativeCollectionStatic {
                    method: crate::call_plan::NativeCollectionStaticMethod::ArraysAsList
                })
            )
            && let [array] = args.as_slice()
            && let JavaType::Array(element) = crate::types::optional_element_type(
                &native_storage_expr_type(array, facts, owner, &storage_types, context),
            )
            .unwrap_or_else(|| {
                native_storage_expr_type(array, facts, owner, &storage_types, context)
            })
            && !matches!(element.as_ref(), JavaType::Primitive(_))
            && let Some(mut target) = destination.child(&[0])
        {
            // An inline backed-list factory has no binding/return storage
            // node. Its iterator still reads the original array's qualified
            // elements. Join only those children, never the three owners.
            target.ty = crate::shape_projection::indexed_assignment_shape_with_facts(
                &crate::slot_shape::RustSlotShape::for_storage(JavaType::Array(element)),
                context.facts,
            )
            .map(|shape| shape.java_ty)
            .unwrap_or(target.ty);
            let backing =
                native_collection_storage_slot(array, facts, owner, &storage_types, context);
            if let Some(backing) = backing {
                facts
                    .native_collection_retention_requirements
                    .push(backing.clone());
                if let Some(source) = backing.child(&[0]) {
                    facts
                        .nullable_collection_storage_flows
                        .push((source, target.clone()));
                }
            }
            facts
                .nullable_collection_storage_flows
                .push((target.clone(), target));
            return;
        }
        if effective
            .native_cursor_element_type(&destination.ty)
            .is_some()
            && let Some(child_index) = cursor_child
            && let Some(mut source) = if applied_cursor.is_some() {
                native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
                    .and_then(|source| source.child(&[child_index]))
            } else {
                native_sequence_element_storage_slot(receiver, facts, owner, &storage_types, context)
            }
            && let Some(mut target) = destination.child(&[0])
        {
            // A cursor has its own identity; its stored callback elements are
            // canonical references to the producer's same callable headers.
            // Their invocation ABI must join in both directions, including a
            // later nullable input used only after escape from the collection.
            if effective.native_functional_carrier(&source.ty).is_some()
                && effective.native_functional_carrier(&target.ty).is_some()
            {
                record_functional_value_domain_transfer(
                    source, target, facts, &storage_types, context,
                );
            } else {
                // Native Iterator retains the same erased READ carrier. Its
                // cursor identity stays independent from the backing owner.
                let overriding = |p| matches!(p, crate::facts::FactProvenance::UserOverride
                    | crate::facts::FactProvenance::ExternalLibraryPack | crate::facts::FactProvenance::ParsedSource);
                let selected_provider = if let JavaType::Named { name: native_owner, .. } = crate::types::without_nullable(&receiver_ty) {
                    !resolved.as_ref().is_some_and(|call| crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, &storage_types, context.facts))
                        && !crate::native_jdk_string::replacement_backend_selected(native_owner, &effective)
                        && !crate::call_plan::facade_abi_for_receiver_call(receiver, name, args, context.facts, &context.external_lookup, &storage_types).is_some_and(|row| overriding(row.provenance))
                        && !context.facts.external_rust_result_for_receiver(Some(native_owner), name, Some(args.len())).is_some_and(|row| overriding(row.provenance))
                        && !context.facts.external_rust_return_type_for_receiver(Some(native_owner), name, Some(args.len())).is_some_and(|row| overriding(row.provenance))
                        && !context.facts.external_crate_api_mapping_for_receiver(native_owner, name, Some(args.len())).is_some_and(|row| overriding(row.provenance))
                        && !context.facts.external_api_effect_for_call(Some(native_owner), name, &[]).is_some_and(|row| overriding(row.provenance))
                } else { false };
                let selected_native_iterator = applied_cursor.is_none() && selected_provider && matches!(
                    crate::call_plan::plan_call_expr_with_external_index(
                        Some(receiver), name, args, resolved.as_ref(), context.facts,
                        &context.external_lookup, &storage_types,
                    ),
                    crate::call_plan::CallExprPlan::Target(
                        crate::call_plan::CallTargetPlan::NativeCollectionMethod {
                            method: crate::call_plan::NativeCollectionMethod::Iterator, ..
                        }
                    )
                );
                if selected_native_iterator
                    && let Some(source_read) = verified_native_stored_read(&source, facts, context)
                    && let Some(target_read) = verified_native_stored_read(&target, facts, context)
                {
                    source.ty = if crate::types::optional_element_type(&source.ty).is_some() {
                        crate::types::nullable_java_type(crate::types::without_nullable(&source_read).clone())
                    } else { source_read };
                    target.ty = if crate::types::optional_element_type(&target.ty).is_some() {
                        crate::types::nullable_java_type(crate::types::without_nullable(&target_read).clone())
                    } else { target_read };
                    facts.native_collection_storage_flows.push((source.clone(), target.clone()));
                }
                facts.nullable_collection_storage_flows.push((source, target));
            }
            return;
        }
        if args.is_empty()
            && effective.retained_native_map_kind(&receiver_ty).is_some()
            && effective
                .retained_native_collection_kind(&destination.ty)
                .is_some()
            && native_storage_method_for_type(
                receiver,
                name,
                args,
                &receiver_ty,
                &storage_types,
                context,
            )
            .is_some_and(|method| {
                matches!(
                    method,
                    crate::call_plan::NativeCollectionMethod::MapKeys
                        | crate::call_plan::NativeCollectionMethod::MapValues
                )
            })
            && let Some(source) =
                native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
        {
            let child = if matches!(name.as_str(), "keySet" | "key_set") {
                0
            } else {
                1
            };
            // The view owns a backing reference, but is a distinct object.
            // Root placement propagates separately from the key-only child
            // mapping; map values must never become view element constraints.
            facts.native_collection_view_backings.push((
                source.clone(),
                destination.clone(),
                child,
            ));
            if let (Some(key), Some(element)) = (
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[child]),
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&destination.ty, &[0]),
            ) {
                let mut key_slot = source;
                key_slot.path.push(child);
                key_slot.ty = key.clone();
                let mut view_slot = destination;
                view_slot.path.push(0);
                view_slot.ty = element;
                // Map keys have a qualified nullability domain, unlike the
                // legacy sequence-element domain (which denotes map values).
                // The view-backing relation transfers that domain explicitly.
                if native_storage_value_type(&key, &storage_types, context) {
                    facts
                        .native_collection_storage_flows
                        .push((key_slot, view_slot));
                }
            }
            return;
        }
    }
    if matches!(expr, Expr::Call { .. })
        && (native_storage_value_type(&destination.ty, types, context)
            || crate::effective_facts::EffectiveFacts::new(context.facts)
                .native_iterable_element_type(&destination.ty)
                .is_some())
    {
        // Every value-transfer boundary, including inline method/constructor
        // arguments, must establish the same producer's storage contract.
        // Keep declaration/store/return handling here too, avoiding duplicate
        // constraints and a separate factory rule for each consumer kind.
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        record_native_factory_storage(
            expr,
            destination.clone(),
            facts,
            owner,
            &storage_types,
            context,
        );
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && name == "clone"
        && args.is_empty()
    {
        let storage_types = native_storage_type_env(&[receiver.as_ref()], facts, owner, types, context);
        let receiver_ty = native_storage_expr_type(receiver, facts, owner, &storage_types, context);
        let receiver_ty = crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
        if matches!(receiver_ty, JavaType::Array(_))
            && let Some(mut source) =
                native_collection_storage_slot(receiver, facts, owner, &storage_types, context)
            && let Some(element) =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
            && let Some(target_element) =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&destination.ty, &[0])
        {
            let mut target = destination;
            source.path.push(0);
            source.ty = element.clone();
            target.path.push(0);
            target.ty = target_element;
            // Java clone creates a distinct outer array but retains every
            // child reference. Never join the two outer allocation roots.
            facts
                .nullable_collection_storage_flows
                .push((source.clone(), target.clone()));
            if native_storage_value_type(&element, &storage_types, context) {
                facts.native_collection_storage_flows.push((source, target));
            }
            return;
        }
    }
    if matches!(expr, Expr::Call { name, args, .. }
        if (name == "collect" && args.len() == 1)
            || (matches!(name.as_str(), "toArray" | "to_array") && args.is_empty()))
        && native_storage_value_type(&destination.ty, types, context)
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        if let Some(stream) = crate::stream::build_stream_plan(expr, &storage_types, context.facts)
            && matches!(stream.terminal(), crate::stream::StreamTerminal::Collect(_)
                | crate::stream::StreamTerminal::ToArray)
            && stream.forwards_source_reference_domain()
        {
            // Inline factories/stages have no independent source return
            // storage. Trace their original producer directly to the terminal
            // child before a compatibility return invents an external origin.
            if record_iterator_stream_factory_domains(
                stream.source().expr(), &destination, facts, owner, &storage_types, context,
            ) {
                return;
            }
            if let Some(mut source) = native_collection_storage_slot(
                stream.source().expr(),
                facts,
                owner,
                &storage_types,
                context,
            )
            && let Some(element) =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
            && let Some(target_element) =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&destination.ty, &[0])
            {
                let mut target = destination;
                source.path.push(0);
                source.ty = element.clone();
                target.path.push(0);
                target.ty = target_element;
                // Materialization creates a distinct outer allocation. Only
                // values flow forward; writes to the copy cannot widen input.
                facts
                    .nullable_collection_storage_flows
                    .push((source.clone(), target.clone()));
                if native_storage_value_type(&element, &storage_types, context) {
                    // Copied children denote their original Java allocations.
                    facts.native_collection_storage_flows.push((source.clone(), target.clone()));
                    facts.native_collection_storage_flows.push((target, source));
                }
                return;
            }
        }
    }
    if let Expr::Cast { ty, expr: source, .. } = expr {
        let storage_types = native_storage_type_env(&[source], facts, owner, types, context);
        let actual = native_storage_expr_type(source, facts, owner, &storage_types, context);
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        if let Some(element) = effective.native_iterable_list_projection_element(&actual, ty)
            && effective
                .native_iterable_list_projection_element(&actual, &destination.ty)
                .is_some()
            && let Some(mut source) =
                native_collection_storage_slot(source, facts, owner, &storage_types, context)
        {
            facts.native_list_projection_slots.push(destination.clone());
            // A reference cast preserves Java null without equating the
            // Iterable and List view's ownership/dispatch/storage contracts.
            facts
                .nullable_collection_storage_flows
                .push((source.clone(), destination.clone()));
            let mut target = destination;
            source.path.push(0);
            source.ty = element.clone();
            target.path.push(0);
            target.ty = element.clone();
            // The view and its receiver expose the same element references,
            // but not the same physical outer Rust carrier. Do not lift the
            // Iterable itself to a native allocation handle.
            facts
                .nullable_collection_storage_flows
                .push((source.clone(), target.clone()));
            facts
                .nullable_collection_storage_flows
                .push((target.clone(), source.clone()));
            if native_storage_value_type(&element, &storage_types, context) {
                facts
                    .native_collection_storage_flows
                    .push((source.clone(), target.clone()));
                facts.native_collection_storage_flows.push((target, source));
            }
            return;
        }
    }
    // Specialized projections above already record the same root value flow
    // alongside their child/view relationships. Record ordinary reference
    // casts only after those handlers to keep one canonical edge per flow.
    record_reference_cast_value_domain(expr, &destination, facts, owner, types, context);
    if !matches!(expr, Expr::Lambda { .. } | Expr::MethodReference { .. })
        && let Some(sam) = crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_functional_carrier(&destination.ty)
        && let Some(symbols) = &context.source_symbols
    {
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        let actual = native_storage_expr_type(expr, facts, owner, &storage_types, context);
        if usage_java_type_name(&actual).is_some_and(|name| {
            crate::call_plan::java_type_owner_is_parsed_source(name, &storage_types, context.facts)
        }) {
            if let Expr::Var(name, _) = expr {
                // The native facade retains this source receiver after the
                // conversion returns. Reuse canonical escaping-storage facts
                // so a parameter carries its Java handle, not &payload.
                record_use(facts, name, BindingUse::RetainedByCall);
            }
            // The selected source method and the native facade share the
            // invocation's input/result domains. Nominal implements arguments
            // alone do not preserve retained arrays or nullable results.
            let mut receiver_types = storage_types.clone();
            receiver_types.insert_local("__java_usage_sam_receiver", actual);
            let target_ty = crate::types::optional_element_type(&destination.ty)
                .unwrap_or_else(|| destination.ty.clone());
            if let Some(target_name) = usage_java_type_name(&target_ty) {
                for name in ["andThen", "compose"] {
                    if crate::stdlib::NativeFunctionalComposition::fixed_for_call(
                        target_name,
                        name,
                        1,
                    )
                    .is_none()
                    {
                        continue;
                    }
                    let Some(call) =
                        crate::resolve::resolve_source_method_reference_with_input_types(
                            "__java_usage_sam_receiver",
                            name,
                            &[target_ty.clone()],
                            owner,
                            symbols,
                            &receiver_types,
                            context.facts,
                        )
                    else {
                        continue;
                    };
                    if !crate::call_plan::java_type_owner_is_parsed_source(
                        &call.declaring_type,
                        &receiver_types,
                        context.facts,
                    ) {
                        continue;
                    }
                    let ty = call.arg_target_types[0].clone();
                    let parameter = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::MethodArgument {
                            call: call.clone(),
                            index: 0,
                        },
                        path: vec![],
                        ty: ty.clone(),
                        root_ty: ty,
                    };
                    let mut nullable = parameter.clone();
                    nullable.ty = crate::types::optional_java_type(nullable.ty);
                    facts
                        .nullable_collection_storage_flows
                        .push((nullable.clone(), nullable));
                    facts
                        .native_callback_capture_domains
                        .push((parameter, destination.clone()));
                    let result = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Origin(
                            CollectionArgumentOrigin::MethodReturn(call.clone()),
                        ),
                        path: vec![],
                        ty: call.return_type.clone(),
                        root_ty: call.return_type,
                    };
                    facts
                        .native_callback_capture_domains
                        .push((result, destination.clone()));
                }
            }
            if let JavaType::Named { args, .. } = target_ty
                && let Some(inputs) = sam.input_types(&args)
                && let Some(call) = crate::resolve::resolve_source_method_reference_with_input_types(
                    "__java_usage_sam_receiver",
                    sam.method(),
                    &inputs,
                    owner,
                    symbols,
                    &receiver_types,
                    context.facts,
                )
            {
                for (parameter, input) in sam.inputs().iter().enumerate() {
                    let Some((index, path)) = input.type_argument_projection() else {
                        continue;
                    };
                    let Some(ty) = call.arg_target_types.get(parameter) else {
                        continue;
                    };
                    let parameter = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::MethodArgument {
                            call: call.clone(),
                            index: parameter,
                        },
                        path: vec![],
                        ty: ty.clone(),
                        root_ty: ty.clone(),
                    };
                    if let Some(source) = destination.child(&[index])
                        && let Some(target) = parameter.child(path)
                    {
                        record_functional_value_domain_transfer(
                            source,
                            target,
                            facts,
                            &storage_types,
                            context,
                        );
                    }
                }
                if let Some((index, path)) = sam
                    .returns()
                    .and_then(|result| result.type_argument_projection())
                {
                    if sam.method() == "iterator"
                        && (crate::source_callbacks::default_native_iterable_element(
                            &destination.ty, context.facts,
                        ).is_none()
                            || !symbols.has_source_type(&call.declaring_type)
                            || crate::effective_facts::EffectiveFacts::new(context.facts)
                                .native_cursor_element_type(&call.return_type).is_none())
                    {
                        return;
                    }
                    // A source Iterable adapter publishes its selected cursor
                    // result child as the facade item. Its nominal owner
                    // parameter is a different coordinate from this child.
                    let result = NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Origin(
                            CollectionArgumentOrigin::MethodReturn(call.clone()),
                        ),
                        path: vec![],
                        ty: call.return_type.clone(),
                        root_ty: call.return_type.clone(),
                    };
                    if let Some(source) = result.child(path)
                        && let Some(target) = destination.child(&[index])
                    {
                        record_functional_value_domain_transfer(
                            source,
                            target,
                            facts,
                            &storage_types,
                            context,
                        );
                    }
                }
                return;
            }
        }
    }
    let Expr::Lambda { body, params, ..} = expr else {
        if !has_projectable_native_value_domain(expr) {
            return;
        }
        let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
        // Ordinary reference presence also flows through source classes and
        // generic SAM results. Native allocation handling below still checks
        // eligibility separately; this gate only excludes scalar values.
        if matches!(destination.ty, JavaType::Primitive(_) | JavaType::Void) {
            return;
        }
        let storage_types = native_storage_type_env(&[expr], facts, owner, types, context);
        if let Some(mut source) =
            native_collection_storage_slot(expr, facts, owner, &storage_types, context)
        {
            let target = crate::types::optional_element_type(&destination.ty)
                .unwrap_or_else(|| destination.ty.clone());
            if matches!(target, JavaType::Named { ref name, .. } | JavaType::Unknown(ref name)
                if matches!(name.as_str(), "Object" | "java.lang.Object"))
                && native_storage_value_type(&source.ty, &storage_types, context)
                && !effective.native_erased_object_carrier(&source.ty)
            {
                // Erasure owns the original Java reference. Retain the native
                // source, but do not give Object an array/collection shell.
                record_retained_input_domains(source.clone(), destination.clone(), facts, context.facts);
                facts
                    .native_collection_retention_requirements
                    .push(source.clone());
                facts
                    .nullable_collection_storage_flows
                    .push((source, destination));
                return;
            }
            if effective.native_cursor_element_type(&source.ty).is_some()
                && effective
                    .native_cursor_element_type(&destination.ty)
                    .is_some()
                && let Some(element) =
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
                && let Some(target_element) =
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(
                        &destination.ty,
                        &[0],
                    )
            {
                source.path.push(0);
                source.ty = element;
                let mut target = destination;
                target.path.push(0);
                target.ty = target_element;
                facts
                    .nullable_collection_storage_flows
                    .push((source, target));
                return;
            }
            if effective.native_functional_carrier(&source.ty).is_some()
                && effective
                    .native_functional_carrier(&destination.ty)
                    .is_some()
            {
                // Native SAM facades already clone a canonical callback
                // reference. Propagate its local/synchronized ABI without
                // adding a container-style RefCell/Mutex allocation shell.
                facts
                    .nullable_collection_storage_flows
                    .push((source.clone(), destination.clone()));
                facts
                    .native_collection_reference_transfers
                    .push((source.clone(), destination.clone()));
            }
            if let Some(source_functional) = effective.native_functional_carrier(&source.ty)
                && let Some(target_functional) =
                    effective.native_functional_carrier(&destination.ty)
                && source_functional.inputs().len() == target_functional.inputs().len()
            {
                // Parent views can reorder generic arguments (UnaryOperator<T>
                // becomes Function<T,T>). Connect invocation domains by SAM
                // position, never by coincident generic child indices. Inputs
                // flow into the original callback, results flow out of it.
                let inputs = target_functional
                    .inputs()
                    .iter()
                    .copied()
                    .zip(source_functional.inputs().iter().copied())
                    .map(|(input, output)| (&destination, &source, input, output));
                let result = source_functional
                    .returns()
                    .zip(target_functional.returns())
                    .map(|(input, output)| (&source, &destination, input, output));
                for (from, to, input, output) in inputs.chain(result) {
                    let (Some((input_index, _)), Some((output_index, _))) = (
                        input.type_argument_projection(),
                        output.type_argument_projection(),
                    ) else {
                        continue;
                    };
                    if let Some(from) = from.child(&[input_index])
                        && let Some(to) = to.child(&[output_index])
                    {
                        record_functional_value_domain_transfer(
                            from,
                            to,
                            facts,
                            &storage_types,
                            context,
                        );
                    }
                }
                return;
            }
            let child = |ty: &JavaType| {
                crate::types::sequence_element_type(ty)
                    .or_else(|| effective.native_iterable_element_type(ty))
            };
            if source.path.is_empty()
                && (effective.native_iterable_element_type(&source.ty).is_some()
                    || effective
                        .native_iterable_element_type(&destination.ty)
                        .is_some())
                && let (Some(source_element), Some(target_element)) =
                    (child(&source.ty), child(&destination.ty))
                && source_element == target_element
            {
                // The view preserves presence of its Java receiver as well
                // as the shared child storage domain. Nullable producers must
                // not become required merely by being exposed as Iterable.
                facts
                    .nullable_collection_storage_flows
                    .push((source.clone(), destination.clone()));
                let mut target = destination;
                source.path.push(0);
                source.ty = source_element;
                target.path.push(0);
                target.ty = target_element;
                facts
                    .nullable_collection_storage_flows
                    .push((source.clone(), target.clone()));
                facts
                    .nullable_collection_storage_flows
                    .push((target, source));
                return;
            }
            if source.path.is_empty() {
                if ((effective.native_sequence_reference_carrier(&destination.ty)
                    && !effective.native_sequence_reference_carrier(&source.ty))
                    || (effective.native_number_reference_carrier(&destination.ty)
                        && !effective.native_number_reference_carrier(&source.ty))
                    || (effective.native_erased_object_carrier(&destination.ty)
                        && !effective.native_erased_object_carrier(&source.ty)))
                    && !matches!(source.ty, JavaType::Primitive(_) | JavaType::Void)
                {
                    // Interface erasure retains the actual provider owner.
                    // Its domain is independent from the wrapper's null slot.
                    record_retained_input_domains(source.clone(), destination.clone(), facts, context.facts);
                }
                // Nullability belongs to every Java reference value, including
                // source-class results of a typed callback. Allocation tier
                // propagation remains restricted to native carriers below.
                if !matches!(source.ty, JavaType::Primitive(_) | JavaType::Void)
                    && !matches!(destination.ty, JavaType::Primitive(_) | JavaType::Void)
                {
                    facts
                        .nullable_collection_storage_flows
                        .push((source.clone(), destination.clone()));
                }
                // Native container references cross source field and callable boundaries
                // without materialization. Keep the whole producer/consumer
                // edge, including a returned array forwarded into a call.
                // Unrelated local-only value transfers still do not imply
                // outer allocation retention. Fresh-copy constructors are
                // handled separately and never alias these outer roots.
                if native_storage_value_type(&source.ty, &storage_types, context)
                    && native_storage_value_type(&destination.ty, &storage_types, context)
                    && (matches!(
                        crate::types::optional_element_type(&source.ty)
                            .unwrap_or_else(|| source.ty.clone()),
                        JavaType::Array(_)
                    ) || [&source.root, &destination.root].iter().any(|root| {
                        matches!(
                            root,
                            NativeCollectionStorageRoot::Origin(
                                CollectionArgumentOrigin::Field { .. }
                                    | CollectionArgumentOrigin::MethodReturn(_)
                            ) | NativeCollectionStorageRoot::MethodArgument { .. }
                                | NativeCollectionStorageRoot::ConstructorArgument { .. }
                                | NativeCollectionStorageRoot::Return
                        ) || matches!(root, NativeCollectionStorageRoot::Binding(binding)
                            if binding.kind() == crate::binding_id::BindingKind::Param)
                    }))
                {
                    if matches!(
                        crate::types::optional_element_type(&source.ty)
                            .unwrap_or_else(|| source.ty.clone()),
                        JavaType::Array(_)
                    ) {
                        facts
                            .native_collection_storage_flows
                            .push((source, destination));
                    } else {
                        let stored_alias = matches!(
                            source.root,
                            NativeCollectionStorageRoot::Origin(
                                CollectionArgumentOrigin::Field { .. }
                            )
                        ) || matches!(
                            destination.root,
                            NativeCollectionStorageRoot::Origin(
                                CollectionArgumentOrigin::Field { .. }
                            )
                        );
                        let borrowed_return = matches!(
                            destination.root,
                            NativeCollectionStorageRoot::Return
                        ) && matches!(&source.root, NativeCollectionStorageRoot::Binding(binding)
                                if binding.kind() == crate::binding_id::BindingKind::Param);
                        if (stored_alias || borrowed_return)
                            && !facts
                                .native_collection_retention_requirements
                                .contains(&source)
                        {
                            // Stored/caller-owned references can outlive this
                            // transfer. A fresh unaliased local may still move
                            // its value carrier when returned; do not retain
                            // every unique result merely because it is named.
                            facts
                                .native_collection_retention_requirements
                                .push(source.clone());
                        }
                        facts
                            .native_collection_reference_transfers
                            .push((source, destination));
                    }
                }
                return;
            }
            // Reading a structural child transfers its value domain to the
            // destination. This is directional, not allocation aliasing.
            if native_storage_value_type(&source.ty, &storage_types, context)
                && native_storage_value_type(&destination.ty, &storage_types, context)
            {
                // A retrieved native container is itself a reference, even
                // when the outer is a value carrier. Retain the child, not
                // the enclosing collection/array allocation.
                facts
                    .native_collection_storage_flows
                    .push((source.clone(), destination.clone()));
            }
            facts
                .nullable_collection_storage_flows
                .push((source, destination));
        }
        return;
    };
    let effective = crate::effective_facts::EffectiveFacts::new(context.facts);
    let Some(functional) = effective.native_functional_carrier(&destination.ty) else {
        return;
    };
    record_native_lambda_environment(params, body, &destination, facts, types, context);
    if params.iter().all(|param| param.binding.is_some()) {
        let target_ty = crate::types::optional_element_type(&destination.ty)
            .unwrap_or_else(|| destination.ty.clone());
        let JavaType::Named { args, .. } = target_ty else {
            return;
        };
        let Some(inputs) = functional.input_types(&args) else {
            return;
        };
        if inputs.len() != params.len() {
            return;
        }
        for ((param, ty), input) in params.iter().zip(inputs).zip(functional.inputs()) {
            let Some((index, path)) = input.type_argument_projection() else {
                continue;
            };
            let parameter = NativeCollectionStorageSlot {
                root: NativeCollectionStorageRoot::Binding(param.binding.clone().unwrap()),
                path: vec![],
                ty: ty.clone(),
                root_ty: ty,
            };
            if let Some(source) = destination.child(&[index])
                && let Some(target) = parameter.child(path)
            {
                if native_lambda_parameter_observes_null(param, body)
                    && !matches!(target.ty, JavaType::Primitive(_) | JavaType::Void)
                {
                    let mut nullable = target.clone();
                    nullable.ty = crate::types::nullable_java_type(nullable.ty);
                    facts.nullable_collection_storage_flows.push((nullable.clone(), nullable));
                }
                // The formal and its mutable local binding share one emitted
                // callback ABI, unlike a source call's independent argument slot.
                facts
                    .nullable_collection_storage_flows
                    .push((target.clone(), source.clone()));
                record_functional_value_domain_transfer(source, target, facts, types, context);
            }
        }
        let result = match functional.returns() {
            Some(crate::stdlib::FunctionalTypeSource::TypeArgument(index)) => {
                destination.child(&[index])
            }
            _ => None,
        };
        facts.callback_value_domains.insert(
            SourceLambdaBodyKey::for_lambda(body).domain_key(),
            NativeCallbackValueDomains {
                result,
                inputs: Vec::new(),
            },
        );
        return;
    }
    let Some(crate::stdlib::FunctionalTypeSource::TypeArgument(index)) = functional.returns()
    else {
        return;
    };
    let target = crate::types::optional_element_type(&destination.ty)
        .unwrap_or_else(|| destination.ty.clone());
    let JavaType::Named { args, .. } = target else {
        return;
    };
    let Some(result) = functional.return_type(&args) else {
        return;
    };
    let Some(inputs) = functional.input_types(&args) else {
        return;
    };
    if inputs.len() != params.len() {
        return;
    }
    let mut lambda_types = types.clone();
    for (param, ty) in params.iter().zip(inputs) {
        lambda_types.insert_local(param.name.clone(), ty.clone());
        lambda_types.insert_local(param.source_name.clone(), ty);
    }
    let mut target = destination;
    target.path.push(index);
    target.ty = result;
    let mut callback_bindings = params
        .iter()
        .flat_map(|param| [param.name.clone(), param.source_name.clone()])
        .collect::<HashSet<_>>();
    if let LambdaBody::Block(block) = body {
        crate::semantic_analysis::walk_block_stmts(block, &mut |stmt| {
            if let Stmt::VarDecl {
                name, source_name, ..
            } = stmt
            {
                callback_bindings.insert(name.clone());
                callback_bindings.insert(source_name.clone());
            }
        });
    }
    let mut record = |source: &Expr| {
        // Record a directional value-domain edge, not an allocation alias.
        // Canonical binding identities keep captures separate from fields or
        // same-named declarations in other scopes.
        // This edge represents a capture of an enclosing canonical slot.
        // Callback-local bindings need their own result-flow identities; do
        // not accidentally resolve one to a same-named enclosing capture.
        let mut callback_local = false;
        crate::semantic_analysis::walk_expr_outside_lambdas(source, &mut |expr| {
            callback_local |= matches!(expr, Expr::Var(name, _) if callback_bindings.contains(name));
        });
        if callback_local {
            return;
        }
        let storage_types =
            native_storage_type_env(&[source], facts, owner, &lambda_types, context);
        if let Some(source) =
            native_collection_storage_slot(source, facts, owner, &storage_types, context)
        {
            facts
                .nullable_collection_storage_flows
                .push((source.clone(), target.clone()));
            // A native Iterable facade exposes the returned collection's
            // actual element storage, not a copy. Both carriers must agree
            // on descendant nullability even when another caller widens the
            // generic callback parameter. Root presence remains directional.
            if effective.native_iterable_element_type(&target.ty).is_some()
                && (native_storage_value_type(&source.ty, &storage_types, context)
                    || effective.native_iterable_element_type(&source.ty).is_some())
                && let Some(element) =
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
                && let Some(target_element) =
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(&target.ty, &[0])
            {
                let mut child = source.clone();
                child.path.push(0);
                child.ty = element;
                let mut target_child = target.clone();
                target_child.path.push(0);
                target_child.ty = target_element;
                facts
                    .nullable_collection_storage_flows
                    .push((child.clone(), target_child.clone()));
                facts
                    .nullable_collection_storage_flows
                    .push((target_child, child));
            }
        }
    };
    match body {
        LambdaBody::Expr(source) => record(source),
        LambdaBody::Block(block) => {
            crate::semantic_analysis::walk_block_stmts(block, &mut |stmt| {
                if let Stmt::Return(Some(source)) = stmt {
                    record(source);
                }
            })
        }
    }
}

/// Null observations qualify the selected native SAM input, not its nominal
/// Java descriptor. Nested lambdas and anonymous/local classes own other scopes.
fn native_lambda_parameter_observes_null(param: &crate::java_ir::LambdaParam, body: &LambdaBody) -> bool {
    let Some(binding) = &param.binding else { return false; };
    if binding.name() != param.source_name { return false; }
    let mut found = false;
    let mut inspect = |expr: &Expr| crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut |expr| {
        if let Expr::Binary { op: BinaryOp::Eq | BinaryOp::Ne, left, right } = expr {
            found |= (matches!(left.as_ref(), Expr::Var(name, _) if name == &param.source_name) && expr_is_null_literal(right))
                || (matches!(right.as_ref(), Expr::Var(name, _) if name == &param.source_name) && expr_is_null_literal(left));
        }
    });
    match body {
        LambdaBody::Expr(expr) => inspect(expr),
        LambdaBody::Block(block) => crate::semantic_analysis::walk_block_stmts(block, &mut |stmt| match stmt {
            Stmt::VarDecl { initializer: Some(expr), .. } | Stmt::Expr(expr)
                | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => inspect(expr),
            Stmt::Assign { target, value } => { inspect(target); inspect(value); }
            Stmt::If { condition, .. } | Stmt::While { condition, .. } | Stmt::DoWhile { condition, .. } => inspect(condition),
            Stmt::For { condition, update, .. } => { if let Some(condition)=condition {inspect(condition);} for expr in update {inspect(expr);} }
            Stmt::EnhancedFor { iterable, .. } => inspect(iterable),
            Stmt::Switch { selector, .. } => inspect(selector),
            Stmt::ConstructorInvocation { args, .. } => {for expr in args {inspect(expr);}}
            _ => {}
        }),
    }
    found
}

fn record_native_factory_storage(
    expr: &Expr,
    destination: NativeCollectionStorageSlot,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return;
    };
    if let Some(receiver) = receiver.as_deref()
        && crate::call_plan::native_class_enum_constants_element(
            &native_storage_expr_type(receiver, facts, owner, types, context),
            name,
            args.len(),
            types,
            context.facts,
        )
        .is_some()
    {
        // The runtime component class is more precise than a generic Class<T>
        // view. Keep an original allocation on which to register that class.
        facts
            .native_collection_retention_requirements
            .push(destination);
        return;
    }
    if let Some(receiver) = receiver.as_deref()
        && matches!(args.as_slice(), [Expr::ArrayCreation { initializer, dimensions, .. }]
            if (initializer.is_none() && dimensions.len() == 1)
                || (initializer.as_ref().is_some_and(Vec::is_empty) && dimensions.is_empty()))
        && matches!(
            native_storage_method(receiver, name, args, types, context),
            Some(crate::call_plan::NativeCollectionMethod::ToArray {
                has_destination: true
            })
        )
        && let Some(source) = native_collection_storage_slot(receiver, facts, owner, types, context)
        && let (Some(source), Some(target)) = (source.child(&[0]), destination.child(&[0]))
    {
        // Like Arrays.copyOf below, toArray creates a fresh outer allocation
        // while transferring element references. Null padding belongs only to
        // the destination domain; never widen the source collection backwards.
        facts
            .nullable_collection_storage_flows
            .push((source.clone(), target.clone()));
        if !matches!(target.ty, JavaType::Primitive(_) | JavaType::Void) {
            let mut nullable = target.clone();
            nullable.ty = crate::types::optional_java_type(nullable.ty);
            facts
                .nullable_collection_storage_flows
                .push((nullable.clone(), nullable));
        }
        if native_storage_value_type(&source.ty, types, context) {
            facts.native_collection_storage_flows.push((source, target));
        }
        return;
    }
    if let Some(receiver) = receiver.as_deref()
        && let [array] = args.as_slice()
        && matches!(
            native_storage_method(receiver, name, args, types, context),
            Some(crate::call_plan::NativeCollectionMethod::ToArray {
                has_destination: true
            })
        )
        && let Some(array_slot) =
            native_collection_storage_slot(array, facts, owner, types, context)
        && array_slot.child(&[0]).is_some_and(|child| {
            !matches!(
                crate::types::optional_element_type(&child.ty).unwrap_or(child.ty),
                JavaType::Primitive(_) | JavaType::Void
            )
        })
    {
        // This factory can return its existing argument. Keep that allocation
        // and the result in one retained domain, rather than wrapping a copied
        // destination. Root nullability is not a success-result null proof.
        facts
            .native_collection_storage_flows
            .push((array_slot.clone(), destination.clone()));
        if let Some(source) = native_collection_storage_slot(receiver, facts, owner, types, context)
        {
            facts
                .native_collection_retention_requirements
                .push(source.clone());
            if let (Some(source), Some(target)) = (source.child(&[0]), destination.child(&[0])) {
                if native_storage_value_type(&source.ty, types, context) {
                    // Copy nested array/collection references, retaining the
                    // original child allocation independently of the outer
                    // destination's reuse-or-grow decision.
                    facts
                        .native_collection_storage_flows
                        .push((source.clone(), target.clone()));
                }
                facts
                    .nullable_collection_storage_flows
                    .push((source, target.clone()));
                let mut nullable = target;
                nullable.ty = crate::types::optional_java_type(nullable.ty);
                facts
                    .nullable_collection_storage_flows
                    .push((nullable.clone(), nullable));
            }
        }
        return;
    }
    let Some(crate::call_plan::CallTargetPlan::NativeCollectionStatic { method }) =
        crate::call_plan::plan_native_collection_static_call(
            receiver.as_deref(),
            name,
            resolved.as_ref(),
            types,
            context.facts,
        )
    else {
        return;
    };
    if matches!(
        method,
        crate::call_plan::NativeCollectionStaticMethod::ArraysCopyOf
            | crate::call_plan::NativeCollectionStaticMethod::ArraysCopyOfRange
    ) && let Some(array) = args.first()
        && let Some(mut source) =
            native_collection_storage_slot(array, facts, owner, types, context)
        && let Some(child) =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
        && crate::slot_shape::RustSlotShape::native_child_type_at_path(&destination.ty, &[0])
            .is_some()
    {
        // Shallow copies own a new outer allocation but retain each child
        // reference. Never connect the roots: writes to one array stay local.
        let mut target = destination;
        source.path.push(0);
        source.ty = child.clone();
        target.path.push(0);
        target.ty = child.clone();
        facts
            .nullable_collection_storage_flows
            .push((source.clone(), target.clone()));
        if native_storage_value_type(&child, types, context) {
            facts.native_collection_storage_flows.push((source, target));
        }
        return;
    }
    if matches!(
        method,
        crate::call_plan::NativeCollectionStaticMethod::CollectionsUnmodifiableList
            | crate::call_plan::NativeCollectionStaticMethod::CollectionsUnmodifiableSet
            | crate::call_plan::NativeCollectionStaticMethod::CollectionsUnmodifiableCollection
    ) && let [source] = args.as_slice()
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .retained_native_collection_kind(&destination.ty)
            .is_some()
    {
        // A view's policy is observable even if neither reference otherwise
        // escapes. Retain both allocations and share their element domain,
        // not their outer nullability: factory success proves a non-null view.
        facts
            .native_collection_retention_requirements
            .push(destination.clone());
        let storage_types = native_storage_type_env(&[source], facts, owner, types, context);
        if let Some(backing) =
            native_collection_storage_slot(source, facts, owner, &storage_types, context)
        {
            facts
                .native_collection_retention_requirements
                .push(backing.clone());
            facts
                .native_collection_storage_flows
                .push((backing.clone(), destination.clone()));
            if let (Some(source_ty), Some(target_ty)) = (
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&backing.ty, &[0]),
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&destination.ty, &[0]),
            ) {
                let mut child = backing;
                child.path.push(0);
                child.ty = source_ty;
                let mut view = destination;
                view.path.push(0);
                view.ty = target_ty;
                facts
                    .nullable_collection_storage_flows
                    .push((child.clone(), view.clone()));
                facts.nullable_collection_storage_flows.push((view, child));
            }
        }
        return;
    }
    if method == crate::call_plan::NativeCollectionStaticMethod::ArraysAsList
        && let [array] = args.as_slice()
        && let JavaType::Array(element) = crate::types::optional_element_type(
            &native_storage_expr_type(array, facts, owner, types, context),
        )
        .unwrap_or_else(|| native_storage_expr_type(array, facts, owner, types, context))
        && !matches!(element.as_ref(), JavaType::Primitive(_))
    {
        // The view is a distinct fixed-size collection, but its storage must
        // retain the original array allocation. A synchronized view requires
        // synchronized backing; an Arc backing can also serve a local view.
        // Elements share their qualified storage in both directions.
        let mut array_shape =
            crate::slot_shape::RustSlotShape::for_storage(JavaType::Array(element.clone()));
        crate::java_reference_array_plan::select_stored_view(
            &mut array_shape,
            context.facts,
            &types.type_parameter_names(),
        );
        if array_shape.view == crate::slot_shape::ViewShape::ReferenceArray
            && crate::stdlib::java_collection_kind_for_type(&destination.ty)
                == Some(crate::stdlib::JavaCollectionKind::List)
        {
            facts.native_list_projection_slots.push(destination.clone());
        }
        let backing = native_collection_storage_slot(array, facts, owner, types, context);
        if let Some(backing) = &backing {
            facts
                .native_collection_retention_requirements
                .push(backing.clone());
        }
        if crate::stdlib::java_collection_kind_for_type(&destination.ty).is_some()
            || crate::effective_facts::EffectiveFacts::new(context.facts)
                .native_iterable_element_type(&destination.ty)
                .is_some()
        {
            facts
                .native_collection_retention_requirements
                .push(destination.clone());
            if let Some(backing) = &backing {
                facts.native_collection_view_backings.push((
                    backing.clone(),
                    destination.clone(),
                    0,
                ));
            }
            if let Some(child) =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&destination.ty, &[0])
            {
                let mut view = destination;
                // Reference arrays have a canonical nullable element carrier
                // even when their initializer contains no Java nulls. Reuse
                // indexed storage projection rather than the nominal T.
                let physical = crate::shape_projection::indexed_assignment_shape_with_facts(
                    &crate::slot_shape::RustSlotShape::for_storage(JavaType::Array(element)),
                    context.facts,
                )
                .map(|shape| shape.java_ty)
                .unwrap_or_else(|| child.clone());
                view.path.push(0);
                view.ty = physical.clone();
                // A fresh inline array has no source storage node, but its
                // canonical element carrier constrains the view just as well.
                facts
                    .nullable_collection_storage_flows
                    .push((view.clone(), view.clone()));
                if let Some(mut backing) = backing {
                    backing.path.push(0);
                    backing.ty = physical;
                    if native_storage_value_type(&backing.ty, types, context) {
                        facts
                            .native_collection_storage_flows
                            .push((backing.clone(), view.clone()));
                    }
                    facts
                        .nullable_collection_storage_flows
                        .push((backing.clone(), view.clone()));
                    facts
                        .nullable_collection_storage_flows
                        .push((view, backing));
                }
            }
        }
        return;
    }
    let array_varargs = method == crate::call_plan::NativeCollectionStaticMethod::ArraysAsList;
    if array_varargs && matches!(args.as_slice(), [Expr::Literal(Literal::Null)]) {
        return; // Java selects the null varargs array; there is no produced element.
    }
    if array_varargs && crate::stdlib::java_collection_kind_for_type(&destination.ty).is_some()
        || matches!(
            method,
            crate::call_plan::NativeCollectionStaticMethod::CollectionsEmptyList
                | crate::call_plan::NativeCollectionStaticMethod::CollectionsEmptySet
                | crate::call_plan::NativeCollectionStaticMethod::CollectionsSingletonList
                | crate::call_plan::NativeCollectionStaticMethod::CollectionsSingleton
        )
    {
        // Immutability is observable even for a unique reference. Keep the
        // factory's runtime policy instead of degrading its result to Vec/Set.
        facts
            .native_collection_retention_requirements
            .push(destination.clone());
    }
    let stored_arguments = if array_varargs {
        (0..args.len())
            .map(|argument| (argument, 0))
            .collect::<Vec<_>>()
    } else {
        method.stored_argument_children().to_vec()
    };
    for (argument, child) in stored_arguments {
        let Some(arg) = args.get(argument) else {
            continue;
        };
        let Some(ty) =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&destination.ty, &[child])
        else {
            continue;
        };
        let native_value = native_storage_value_type(&ty, types, context);
        let mut stored = destination.clone();
        stored.path.push(child);
        stored.ty = ty;
        if array_varargs {
            // Java reference presence is independent from native allocation.
            // Cast/literal null is a value producer, not another factory call.
            record_native_value_domain_storage(arg, stored.clone(), facts, owner, types, context);
        } else if native_value {
            record_native_factory_storage(arg, stored.clone(), facts, owner, types, context);
        }
        if !native_value { continue; }
        if array_varargs {
            facts
                .native_collection_retention_requirements
                .push(stored.clone());
        }
        if let Some(value) = native_collection_storage_slot(arg, facts, owner, types, context) {
            facts.native_collection_storage_flows.push((stored, value));
        }
    }
}

/// An inline map view has a distinct root and may have no bound storage node.
/// Its element still belongs to the backing map's key/value domain. Project
/// that child directly without treating the map and collection as aliases.
fn native_sequence_element_storage_slot(
    expr: &Expr,
    facts: &MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<NativeCollectionStorageSlot> {
    if let Expr::Call { receiver: Some(receiver), name, args, .. } = expr
        && args.is_empty()
    {
        let child = match native_storage_method_for_type(
            receiver, name, args,
            &native_storage_expr_type(receiver, facts, owner, types, context), types, context,
        ) {
            Some(crate::call_plan::NativeCollectionMethod::MapKeys) => Some(0),
            Some(crate::call_plan::NativeCollectionMethod::MapValues) => Some(1),
            _ => None,
        };
        if let Some(child) = child {
            return native_collection_storage_slot(receiver, facts, owner, types, context)?
                .child(&[child]);
        }
    }
    native_collection_storage_slot(expr, facts, owner, types, context)?.child(&[0])
}

/// Inline iterator factories need no invented facade storage node: a read
/// still belongs to the producer's stored element, including a map value view.
fn native_inline_cursor_element_storage_slot(
    expr: &Expr,
    facts: &MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<NativeCollectionStorageSlot> {
    let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else { return None; };
    let receiver_ty = native_storage_expr_type(receiver, facts, owner, types, context);
    if native_storage_method_for_type(receiver, name, args, &receiver_ty, types, context)
        .is_some_and(|method| matches!(method,
            crate::call_plan::NativeCollectionMethod::Iterator
                | crate::call_plan::NativeCollectionMethod::ListIterator))
    {
        return native_sequence_element_storage_slot(receiver, facts, owner, types, context);
    }
    let sam = crate::effective_facts::EffectiveFacts::new(context.facts)
        .native_functional_carrier(&receiver_ty)?;
    if sam.method() != name || sam.inputs().len() != args.len() { return None; }
    let crate::stdlib::FunctionalTypeSource::AppliedUnary { argument, .. } = sam.returns()? else {
        return None;
    };
    native_collection_storage_slot(receiver, facts, owner, types, context)?.child(&[argument])
}

fn native_collection_storage_slot(
    expr: &Expr,
    facts: &MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<NativeCollectionStorageSlot> {
    if let Expr::Binary {
        op: BinaryOp::Assign | BinaryOp::CompoundAssign(_),
        left,
        ..
    } = expr
    {
        return native_collection_storage_slot(left, facts, owner, types, context);
    }
    if let Some(value) =
        crate::call_plan::checked_identity_source_argument(expr, types, context.facts)
    {
        return native_collection_storage_slot(value, facts, owner, types, context);
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && args.is_empty()
        && let Expr::Var(entry, _) = receiver.as_ref()
        && let Some(index) = crate::call_plan::native_map_entry_accessor_index(name)
        && let Some(binding) = facts.visible_binding_id_for_name(entry)
        && let Some(origin) = facts.native_map_entry_backing_storage.get(&binding)
    {
        let mut slot = origin.clone();
        slot.path.push(index);
        slot.ty = crate::types::generic_read_type_preserving_optional(
            &crate::slot_shape::RustSlotShape::native_child_type_at_path(&origin.ty, &[index])?,
        );
        return Some(slot);
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && args.is_empty()
        && let Some(index) = crate::call_plan::native_map_entry_accessor_index(name)
        && crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_map_entry_type_args(&native_storage_expr_type(
                receiver, facts, owner, types, context,
            ))
            .is_some()
    {
        let mut slot = native_collection_storage_slot(receiver, facts, owner, types, context)?;
        slot.ty = crate::types::generic_read_type_preserving_optional(
            &crate::slot_shape::RustSlotShape::native_child_type_at_path(&slot.ty, &[index])?,
        );
        slot.path.push(index);
        return Some(slot);
    }
    let root = match expr {
        Expr::Var(name, _) => {
            if let Some(binding) = facts.visible_binding_id_for_name(name) {
                return Some(NativeCollectionStorageSlot {
                    root: NativeCollectionStorageRoot::Binding(binding),
                    path: vec![],
                    ty: native_storage_expr_type(expr, facts, owner, types, context),
                    root_ty: native_storage_expr_type(expr, facts, owner, types, context),
                });
            }
            let (owner, name, _) = context
                .source_symbols
                .as_ref()?
                .source_lexical_field_identity(owner, name)?;
            NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { owner, name })
        }
        Expr::FieldAccess(receiver, field, _) => {
            let ty = crate::types::infer_expr_type(receiver, types);
            let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
            let owner = if matches!(receiver.as_ref(), Expr::This) {
                owner
            } else {
                usage_java_type_name(&ty)?
            };
            let (owner, name, _) = context
                .source_symbols
                .as_ref()?
                .source_field_identity(owner, field)?;
            NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { owner, name })
        }
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if crate::call_plan::native_cursor_returned_child(
            &native_storage_expr_type(receiver, facts, owner, types, context),
            name,
            args.len(),
            types,
            context.facts,
        )
        .is_some() =>
        {
            if let Some(element) = native_inline_cursor_element_storage_slot(
                receiver, facts, owner, types, context,
            ) {
                return Some(element);
            }
            let mut slot = native_collection_storage_slot(receiver, facts, owner, types, context)?;
            slot.ty = crate::slot_shape::RustSlotShape::native_child_type_at_path(&slot.ty, &[0])?;
            slot.path.push(0);
            return Some(slot);
        }
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if crate::effective_facts::EffectiveFacts::new(context.facts)
            .native_functional_carrier(&native_storage_expr_type(
                receiver, facts, owner, types, context,
            ))
            .is_some_and(|functional| {
                functional.method() == name && functional.inputs().len() == args.len()
            }) =>
        {
            let ty = native_storage_expr_type(receiver, facts, owner, types, context);
            let functional = crate::effective_facts::EffectiveFacts::new(context.facts)
                .native_functional_carrier(&ty)?;
            let crate::stdlib::FunctionalTypeSource::TypeArgument(child) = functional.returns()?
            else {
                return None;
            };
            let mut slot = native_collection_storage_slot(receiver, facts, owner, types, context)?;
            // The selected SAM descriptor identifies the stored result child.
            // Context-free expression inference can erase a nested callback's
            // type here and disconnect nullable input demands on that result.
            slot.ty = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &slot.ty, &[child],
            )?;
            slot.path.push(child);
            return Some(slot);
        }
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if native_storage_method_for_type(
            receiver, name, args,
            &native_storage_expr_type(receiver, facts, owner, types, context), types, context,
        ).and_then(|method| method.result_child()).is_some() =>
        {
            let child = native_storage_method_for_type(
                receiver, name, args,
                &native_storage_expr_type(receiver, facts, owner, types, context), types, context,
            )?.result_child()?;
            let mut slot = native_collection_storage_slot(receiver, facts, owner, types, context)?;
            slot.ty = crate::shape_projection::native_protocol_child_java_type(
                &slot.ty, child, &crate::effective_facts::EffectiveFacts::new(context.facts),
            )?;
            slot.path.push(child);
            return Some(slot);
        }
        Expr::Call {
            resolved: Some(call),
            ..
        } => NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(
            call.clone(),
        )),
        Expr::ArrayAccess(array, _) => {
            let mut slot = native_collection_storage_slot(array, facts, owner, types, context)?;
            slot.path.push(0);
            slot.ty = crate::types::infer_expr_type(expr, types);
            return Some(slot);
        }
        Expr::Cast { ty, expr, .. } => {
            let source_ty = native_storage_expr_type(expr, facts, owner, types, context);
            if matches!(ty, JavaType::Array(_))
                && !matches!(
                    crate::types::optional_element_type(&source_ty).unwrap_or(source_ty),
                    JavaType::Array(_)
                )
            {
                // A checked cast from erased storage supplies an operation
                // view, not a typed array slot at the Object's storage node.
                // Retaining its backing must not attach an array allocation
                // shell (or element paths) to the erased source reference.
                return None;
            }
            return native_collection_storage_slot(expr, facts, owner, types, context);
        }
        _ => return None,
    };
    Some(NativeCollectionStorageSlot {
        root,
        path: vec![],
        ty: native_storage_expr_type(expr,facts,owner,types,context),
        root_ty: native_storage_expr_type(expr,facts,owner,types,context),
    })
}

fn collection_argument_origins(
    args: &[Expr],
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Vec<(usize, CollectionArgumentOrigin)> {
    fn visit(
        expr: &Expr,
        index: usize,
        types: &TypeEnv,
        context: &UsageAnalysisContext<'_>,
        out: &mut Vec<(usize, CollectionArgumentOrigin)>,
    ) {
        match expr {
            Expr::Cast { expr, .. } => {
                visit(expr, index, types, context, out);
                return;
            }
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                visit(then_expr, index, types, context, out);
                visit(else_expr, index, types, context, out);
                return;
            }
            _ => {}
        }
        let (origin, ty) = match expr {
            Expr::Call {
                resolved: Some(call),
                ..
            } => (
                CollectionArgumentOrigin::MethodReturn(call.clone()),
                call.return_type.clone(),
            ),
            Expr::FieldAccess(receiver, field, _) => {
                let owner = crate::types::infer_expr_type(receiver, types);
                let owner = crate::types::optional_element_type(&owner).unwrap_or(owner);
                let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = owner else {
                    return;
                };
                let Some((owner, name, ty)) = context
                    .source_symbols
                    .as_ref()
                    .and_then(|symbols| symbols.source_field_identity(&name, field))
                else {
                    return;
                };
                (CollectionArgumentOrigin::Field { owner, name }, ty)
            }
            _ => return,
        };
        let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
        if crate::stdlib::java_collection_kind_for_type(&ty).is_none() {
            return;
        }
        if let JavaType::Named { name, .. } | JavaType::Unknown(name) = &ty
            && crate::call_plan::java_type_owner_is_parsed_source(name, types, context.facts)
        {
            return;
        }
        out.push((index, origin));
    }
    let mut out = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        visit(arg, index, types, context, &mut out);
    }
    out
}

fn expr_is_null_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Literal(crate::java_ir::Literal::Null) => true,
        // A reference cast preserves the null value. Primitive casts instead
        // unbox at invocation and can throw rather than yield a null result.
        Expr::Cast { ty, expr, .. } if !matches!(ty, JavaType::Primitive(_) | JavaType::Void) => {
            expr_is_null_literal(expr)
        }
        _ => false,
    }
}

fn nullable_source_call_arg_indices(
    args: &[Expr],
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
    semantic_facts: &UsageAnalysisContext<'_>,
    facts: &MethodUsageFacts,
    current_type: &str,
    type_env: &TypeEnv,
) -> Vec<usize> {
    args.iter()
        .enumerate()
        .filter_map(|(index, arg)| {
            source_call_arg_nullability(
                arg,
                source_return_nullability,
                semantic_facts,
                facts,
                current_type,
                type_env,
            )
            .is_some_and(|state| {
                matches!(
                    state,
                    NullabilityState::DefinitelyNull | NullabilityState::MaybeNull
                )
            })
            .then_some(index)
        })
        .collect()
}

/// Keep expression-result producers until signature saturation. A syntactic
/// source-nullability summary can still be unknown before nullable field or
/// parameter storage reaches the producer's solved return contract.
fn native_return_argument_calls(
    args: &[Expr],
    internal_methods: &HashSet<String>,
    facts: &MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
) -> Vec<(usize, CallResultBoundaryPolicy)> {
    // Retain only native storage producers, including unresolved SDK calls.
    // The normal source-result records continue to drive source contract joins.
    args.iter()
        .enumerate()
        .flat_map(|(index, arg)| {
            call_result_boundary_policies_with_context(
                arg,
                internal_methods,
                facts,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
                type_env,
            )
            .into_iter()
            .filter(|call| {
                let owner = call
                    .receiver_type()
                    .and_then(|ty| match ty {
                        JavaType::String => Some("String"),
                        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
                            Some(name.as_str())
                        }
                        _ => None,
                    })
                    .or_else(|| call.resolved().map(|call| call.declaring_type.as_str()));
                owner.is_some_and(|owner| {
                    semantic_facts
                        .facts
                        .native_return_allocation_for(owner, call.name(), call.arg_count())
                        .is_some()
                }) || call.receiver_type().is_some_and(|receiver| {
                    // A coder's retained Charset access view has no array or
                    // collection allocation shell. Preserve this exact typed
                    // producer for the receiving SOURCE formal nonetheless.
                    crate::native_charset_coder_provider::charset_access_operation(
                        receiver, call.name(), call.arg_count(), call.resolved(),
                        type_env, semantic_facts.facts,
                    ).is_some()
                })
            })
            .map(move |call| (index, call))
        })
        .collect()
}

fn argument_result_calls(args: &[Expr]) -> Vec<(usize, ResolvedCall)> {
    fn visit(expr: &Expr, index: usize, out: &mut Vec<(usize, ResolvedCall)>) {
        match expr {
            Expr::Cast {
                ty: JavaType::Primitive(_),
                ..
            } => {}
            Expr::Cast { expr, .. } => visit(expr, index, out),
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                visit(then_expr, index, out);
                visit(else_expr, index, out);
            }
            Expr::Call {
                resolved: Some(call),
                ..
            } if !matches!(call.return_type, JavaType::Void | JavaType::Primitive(_)) => {
                out.push((index, call.clone()));
            }
            _ => {}
        }
    }
    let mut results = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        visit(arg, index, &mut results);
    }
    results
}

fn source_call_arg_nullability(
    arg: &Expr,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
    semantic_facts: &UsageAnalysisContext<'_>,
    facts: &MethodUsageFacts,
    current_type: &str,
    type_env: &TypeEnv,
) -> Option<NullabilityState> {
    if matches!(arg, Expr::Literal(crate::java_ir::Literal::Null)) {
        return Some(NullabilityState::DefinitelyNull);
    }
    if let Expr::ArrayAccess(array, _) = arg {
        let types =
            native_storage_type_env(&[array], facts, current_type, type_env, semantic_facts);
        let ty = native_storage_expr_type(array, facts, current_type, &types, semantic_facts);
        if crate::shape_projection::reference_array_read_may_be_null(&ty) {
            // Reference-array elements (including rows) may be null even if
            // the array itself is non-null. No literal-null call is needed
            // to establish the source parameter's nullable carrier.
            return Some(NullabilityState::MaybeNull);
        }
    }
    if let Expr::Ternary {
        then_expr,
        else_expr,
        ..
    } = arg
    {
        let then_state = source_call_arg_nullability(
            then_expr,
            source_return_nullability,
            semantic_facts,
            facts,
            current_type,
            type_env,
        )
        .unwrap_or(NullabilityState::DefinitelyNonNull);
        let else_state = source_call_arg_nullability(
            else_expr,
            source_return_nullability,
            semantic_facts,
            facts,
            current_type,
            type_env,
        )
        .unwrap_or(NullabilityState::DefinitelyNonNull);
        return Some(crate::lattice::field_nullability_join(
            then_state, else_state,
        ));
    }
    if let Expr::Cast { ty, expr, .. } = arg {
        if matches!(ty, JavaType::Primitive(_)) {
            return Some(NullabilityState::DefinitelyNonNull);
        }
        return source_call_arg_nullability(
            expr,
            source_return_nullability,
            semantic_facts,
            facts,
            current_type,
            type_env,
        );
    }
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = arg
    else {
        return None;
    };
    // Selected native calls have no SOURCE return node. Publish their actual
    // nullable value contract to the formal receiving this argument as well.
    if let Some((slot, lexical)) = crate::resolve::resolved_native_throwable_text_operation(arg, semantic_facts.facts) {
        return Some(slot.result_nullability(lexical));
    }
    if let Some(call) = resolved
        && let Some(table) = semantic_facts.source_return_table(&call.declaring_type)
    {
        return table.get(&(call.rust_name.clone(), args.len())).copied();
    }
    if !matches!(
        receiver.as_deref(),
        None | Some(Expr::This) | Some(Expr::Super)
    ) {
        return None;
    }
    let key = resolved
        .as_ref()
        .map(|resolved| (resolved.rust_name.clone(), args.len()))
        .unwrap_or_else(|| (name.clone(), args.len()));
    source_return_nullability.get(&key).copied()
}

fn source_return_nullability_by_call_name(
    ty: &TypeDecl,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> HashMap<(String, usize), NullabilityState> {
    ty.members
        .iter()
        .filter_map(|member| {
            let (Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })) = member else {
                return None;
            };
            // Usage analysis needs the same body- and API-aware return
            // nullability that signature solving will use. The syntax-only
            // pass cannot see through returns such as `return values.get(i)`,
            // so a direct `out.add(first(values))` would otherwise miss the
            // nullable element carrier and emit `Vec<T>::push(Option<T>)`.
            let constraints = crate::signature::typed_source_method_return_nullability_constraints(
                ty,
                method,
                semantic_facts,
            );
            let state = constraints
                .into_iter()
                .filter_map(|constraint| match constraint {
                    crate::signature::SignatureConstraint::RequiredStorageNullability(state) => {
                        Some(state)
                    }
                    _ => None,
                })
                .reduce(crate::lattice::field_nullability_join)
                .or_else(|| {
                    // An abstract reference-returning API does not promise a
                    // non-null value. Preserve its Java value domain in
                    // containers even when no implementation body is present.
                    (method.body.is_none()
                        && !matches!(method.return_type, JavaType::Void | JavaType::Primitive(_)))
                    .then_some(NullabilityState::MaybeNull)
                })?;
            Some((source_method_rust_name(method), method.params.len(), state))
        })
        .flat_map(|(rust_name, arity, state)| {
            let mut entries = vec![((rust_name.clone(), arity), state)];
            if let Some(method) = ty.members.iter().find_map(|member| match member {
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })
                    if source_method_rust_name(method) == rust_name
                        && method.params.len() == arity =>
                {
                    Some(method)
                }
                _ => None,
            }) {
                entries.push(((method.name.clone(), arity), state));
            }
            entries
        })
        .collect()
}

/// Feed deferred source invocations into the ordinary source-call constraint
/// propagation. Nullable callback inputs are not literal null arguments and
/// do not execute at reference creation, but the eventual callee must accept
/// the complete input domain.
#[cfg(test)]
#[path = "usage_comparator_domains_tests.rs"]
mod comparator_input_domain_contracts;

/// Feed an actual sequence producer into an existing callback input slot.
/// Native inline calls have no SOURCE method-return node in the solver.
fn record_comparator_source_values(
    expr: &Expr, destination: NativeCollectionStorageSlot, usage: &mut MethodUsageFacts,
    owner: &str, types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    let real_root = matches!(expr, Expr::Var(_, _) | Expr::FieldAccess(_, _, _) | Expr::ArrayAccess(_, _))
        || matches!(expr, Expr::Call { resolved: Some(call), .. } if context.source_symbols.as_ref()
            .is_some_and(|symbols| symbols.has_source_type(&call.declaring_type)));
    if real_root && let Some(source) = native_collection_storage_slot(expr, usage, owner, types, context)
        .and_then(|slot| slot.child(&[0])) {
        record_functional_value_domain_transfer(source, destination, usage, types, context);
        return;
    }
    let Expr::Call { receiver, name, args, resolved, .. } = expr else { return; };
    if !matches!(crate::call_plan::plan_native_collection_static_call(
        receiver.as_deref(), name, resolved.as_ref(), types, context.facts,
    ), Some(crate::call_plan::CallTargetPlan::NativeCollectionStatic {
        method: crate::call_plan::NativeCollectionStaticMethod::ArraysAsList,
    })) { return; }
    if let [arg] = args.as_slice() {
        let ty = native_storage_expr_type(arg, usage, owner, types, context);
        if let JavaType::Array(child) = crate::types::without_nullable(&ty)
            && !matches!(child.as_ref(), JavaType::Primitive(_)) {
            if let Some(source) = native_collection_storage_slot(arg, usage, owner, types, context)
                .and_then(|slot| slot.child(&[0])) {
                record_functional_value_domain_transfer(source, destination, usage, types, context);
            } else if let Expr::ArrayCreation { initializer: Some(values), .. } | Expr::ArrayInitializer(values) = arg {
                for value in values { record_native_value_domain_storage(value, destination.clone(), usage, owner, types, context); }
            }
            return;
        }
        if matches!(arg, Expr::Literal(Literal::Null)) { return; } // null varargs array never yields a value
    }
    for value in args { record_native_value_domain_storage(value, destination.clone(), usage, owner, types, context); }
}

fn record_comparator_input_producer(
    stream: &crate::stream::StreamPlan<'_>, terminal_receiver: Option<&Expr>,
    destination: NativeCollectionStorageSlot, usage: &mut MethodUsageFacts,
    owner: &str, types: &TypeEnv, context: &UsageAnalysisContext<'_>,
) {
    if stream.forwards_source_reference_domain() {
        record_comparator_source_values(stream.source().expr(), destination, usage, owner, types, context);
        return;
    }
    let Some(crate::stream::StreamOp::Map { lambda, .. }) = stream.ops().last() else { return; };
    // Only an actual selected map expression authorizes inspecting its callback.
    let Some(Expr::Call { name, args, .. }) = terminal_receiver else { return; };
    if name != "map" || args.len() != 1 { return; }
    let mut mapper_bindings = HashSet::from([lambda.param_name().to_owned()]);
    if let crate::stream::StreamLambdaBody::Block(block) = lambda.body() {
        crate::semantic_analysis::walk_block_stmts(block, &mut |stmt| match stmt {
            Stmt::VarDecl { source_name, .. } => { mapper_bindings.insert(source_name.clone()); }
            Stmt::EnhancedFor { source_var_name, .. } => { mapper_bindings.insert(source_var_name.clone()); }
            Stmt::Try { catches, .. } => { for catch in catches { mapper_bindings.insert(catch.source_name.clone()); } }
            _ => {}
        });
    }
    let mut record = |value: &Expr| {
        if matches!(value, Expr::Var(name, _) if name == lambda.param_name()) {
            if stream.ops()[..stream.ops().len()-1].iter().all(|op| matches!(op,
                crate::stream::StreamOp::Filter(crate::stream::FilterPlan::Predicate(_)))) {
                record_comparator_source_values(stream.source().expr(), destination.clone(), usage, owner, types, context);
            }
            return;
        }
        let mut parameter_use = false;
        crate::semantic_analysis::walk_expr_outside_lambdas(value, &mut |expr| {
            parameter_use |= matches!(expr, Expr::Var(name, _) if mapper_bindings.contains(name));
        });
        let source_result = matches!(value, Expr::Call { resolved: Some(call), .. } if context.source_symbols.as_ref()
            .is_some_and(|symbols| symbols.has_source_type(&call.declaring_type)));
        if !parameter_use || source_result {
            record_native_value_domain_storage(value, destination.clone(), usage, owner, types, context);
        }
    };
    // Recurse value alternatives, not the condition. Local mapper parameters
    // must never be resolved as equally named captures in the outer frame.
    fn alternatives(value: &Expr, record: &mut impl FnMut(&Expr)) {
        match value {
            Expr::Ternary { then_expr, else_expr, .. } => { alternatives(then_expr, record); alternatives(else_expr, record); }
            _ => record(value),
        }
    }
    match lambda.body() {
        crate::stream::StreamLambdaBody::Expr(value) => alternatives(value, &mut record),
        crate::stream::StreamLambdaBody::Block(block) => crate::semantic_analysis::walk_block_stmts(block, &mut |stmt| {
            if let Stmt::Return(Some(value)) = stmt { alternatives(value, &mut record); }
        }),
        crate::stream::StreamLambdaBody::MethodReference { target, method, receiver } => {
            if let Some(symbols) = context.source_symbols.as_ref() {
                let input = crate::types::without_nullable(stream.source_element().shape().nominal_java_type()).clone();
                if let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
                    target, receiver, method, &[input], owner, symbols, types, context.facts,
                ).filter(|call| symbols.has_source_type(&call.declaring_type)) {
                    let ty = call.return_type.clone();
                    record_functional_value_domain_transfer(NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call)),
                        path: vec![], ty: ty.clone(), root_ty: ty,
                    }, destination, usage, types, context);
                }
            }
        }
    }
}

fn record_stream_collection_element_transfers(
    stream: &crate::stream::StreamPlan<'_>,
    terminal_receiver: Option<&Expr>,
    usage: &mut MethodUsageFacts,
    owner: &str,
    context: &UsageAnalysisContext<'_>,
    types: &TypeEnv,
) {
    fn forwards_reference(expr: &Expr, param: &str) -> bool {
        match expr {
            Expr::Var(name, _) => name == param,
            Expr::Cast { ty, expr, .. } if !matches!(ty, JavaType::Primitive(_)) => {
                forwards_reference(expr, param)
            }
            _ => false,
        }
    }
    // Only identity-preserving pipelines retain the source element domain.
    // Non-null filters discharge this root-nullability obligation. Arbitrary
    // maps and flat maps instead have their own result domains.
    if let Some((callback, element)) = stream.comparator_extremum_callback() {
        let mut destinations = Vec::new();
        if let Expr::Lambda { params, body, ..} = callback {
            if params.len() != 2 { return; }
            for param in params {
                if let Some(binding) = &param.binding {
                    destinations.push(NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::Binding(binding.clone()),
                        path: vec![], ty: element.java_ty.clone(), root_ty: element.java_ty.clone(),
                    });
                }
            }
            usage.callback_value_domains.insert(
                SourceLambdaBodyKey::for_lambda(body).domain_key(),
                NativeCallbackValueDomains { result: None, inputs: vec![element.java_ty.clone(); 2] },
            );
        } else if let Expr::MethodReference { target, method, receiver, ..} = callback {
            if let Some(symbols) = context.source_symbols.as_ref() {
                let inputs = vec![crate::types::without_nullable(element.nominal_java_type()).clone(); 2];
                if let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
                    target, receiver.as_deref(), method, &inputs, owner,
                    symbols, types, context.facts,
                ).filter(|call| symbols.has_source_type(&call.declaring_type)) {
                    for (index, ty) in call.arg_target_types.iter().enumerate() {
                        destinations.push(NativeCollectionStorageSlot {
                            root: NativeCollectionStorageRoot::MethodArgument { call: call.clone(), index },
                            path: vec![], ty: ty.clone(), root_ty: ty.clone(),
                        });
                    }
                }
            }
        } else if let Some(callback) = native_collection_storage_slot(callback, usage, owner, types, context) {
            if let Some(call) = source_functional_call(&callback.ty, context) {
                // SOURCE SAM callables own root presence in their real formal
                // slots; do not duplicate it inside a generic instantiation.
                for (index, ty) in call.arg_target_types.iter().enumerate().take(2) {
                    destinations.push(NativeCollectionStorageSlot {
                        root: NativeCollectionStorageRoot::MethodArgument { call: call.clone(), index },
                        path: vec![], ty: ty.clone(), root_ty: ty.clone(),
                    });
                }
            } else {
                for index in 0..2 {
                    for (input, path) in functional_value_domain_slots(&callback, Some(index), context) {
                        if let Some(target) = input.child(&path) { destinations.push(target); }
                    }
                }
            }
        }
        for destination in destinations {
            record_comparator_input_producer(stream, terminal_receiver, destination, usage, owner, types, context);
        }
        return;
    }
    if !stream.forwards_source_reference_domain() {
        return;
    }
    let crate::stream::StreamTerminal::ForEach(lambda) = stream.terminal() else {
        return;
    };
    let Some(mut source) =
        native_collection_storage_slot(stream.source().expr(), usage, owner, types, context)
    else {
        return;
    };
    let Some(element) =
        crate::slot_shape::RustSlotShape::native_child_type_at_path(&source.ty, &[0])
    else {
        return;
    };
    source.path.push(0);
    source.ty = element;
    let mut transfers = Vec::new();
    let mut visit = |expr: &Expr| {
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } = expr
        else {
            return;
        };
        let receiver_types = native_storage_type_env(&[receiver], usage, owner, types, context);
        let Some(method) = native_storage_method(receiver, name, args, &receiver_types, context)
        else {
            return;
        };
        for (argument, child) in method.stored_argument_children() {
            if !args
                .get(*argument)
                .is_some_and(|arg| forwards_reference(arg, lambda.param_name()))
            {
                continue;
            }
            let Some(mut target) =
                native_collection_storage_slot(receiver, usage, owner, &receiver_types, context)
            else {
                continue;
            };
            let Some(ty) =
                crate::slot_shape::RustSlotShape::native_child_type_at_path(&target.ty, &[*child])
            else {
                continue;
            };
            target.path.push(*child);
            target.ty = ty;
            transfers.push((source.clone(), target));
        }
    };
    match lambda.body() {
        crate::stream::StreamLambdaBody::Expr(expr) => {
            crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut visit)
        }
        crate::stream::StreamLambdaBody::Block(block) => {
            crate::semantic_analysis::walk_block_exprs(block, &mut visit)
        }
        crate::stream::StreamLambdaBody::MethodReference {
            target,
            method,
            receiver,
        } => {
            let call = Expr::Call { origin: Default::default(),
                receiver: Some(Box::new(
                    receiver
                        .cloned()
                        .unwrap_or_else(|| crate::parser::parse_expr(target)),
                )),
                name: method.to_string(),
                type_args: Vec::new(),
                args: vec![Expr::Var(lambda.param_name().to_string(), Default::default())],
                resolved: None,
            };
            visit(&call);
        }
    }
    usage.nullable_collection_storage_flows.extend(transfers);
}

fn record_nullable_source_callback_calls(
    expr: &Expr,
    usage: &mut MethodUsageFacts,
    current_type: &str,
    context: &UsageAnalysisContext<'_>,
    types: &TypeEnv,
) {
    let source = crate::stream::stream_chain_source_expression(expr).or_else(|| {
        let Expr::Call {
            receiver: Some(receiver),
            ..
        } = expr
        else {
            return None;
        };
        crate::stream::native_stored_stream_source(receiver, types, context.facts)
            .then_some(receiver.as_ref())
    });
    let Some(source) = source else {
        return;
    };
    let source_types = native_storage_type_env(&[source], usage, current_type, types, context);
    let types = &source_types;
    let Some(stream) = crate::stream::build_stream_plan(expr, types, context.facts) else {
        return;
    };
    let terminal_receiver = match expr {
        Expr::Call { receiver: Some(receiver), .. } => Some(receiver.as_ref()),
        _ => None,
    };
    record_stream_collection_element_transfers(&stream, terminal_receiver, usage, current_type, context, types);
    let Some(symbols) = context.source_symbols.as_ref() else {
        return;
    };
    let reference_argument = |ty: &JavaType| !matches!(ty, JavaType::Primitive(_) | JavaType::Void);
    let mut record = |name: &str, call: ResolvedCall, indices: Vec<usize>| {
        if indices.is_empty() {
            return;
        }
        usage.call_sites.push(CallSiteUse {
            name: name.to_string(),
            argument_result_calls: Vec::new(),
            native_return_argument_calls: Vec::new(),
            arg_count: call.arg_target_types.len(),
            result_returned: false,
            receiver_is_self: false,
            receiver_targets_self_field: false,
            receiver_type: Some(JavaType::Named {
                name: call.declaring_type.clone(),
                args: Vec::new(),
            }),
            null_arg_indices: Vec::new(),
            nullable_source_call_arg_indices: indices,
            argument_bindings: Vec::new(),
            argument_self_fields: Vec::new(),
            collection_argument_origins: Vec::new(),
            boundary: CallArgumentBoundary::Unknown,
            resolved: Some(call),
        });
    };
    stream.visit_callbacks(&mut |lambda, input| {
        let Some(payload) = input.optional_element_type() else { return; };
        if let crate::stream::StreamLambdaBody::MethodReference { target, method, receiver } = lambda.body() {
            if let Some(call) = crate::resolve::resolve_source_method_reference_with_receiver(
                target, receiver, method, std::slice::from_ref(&payload), current_type, symbols, types, context.facts,
            ) {
                if call.arg_target_types.len() == 1 && reference_argument(&call.arg_target_types[0]) {
                    record(method, call, vec![0]);
                }
            }
            return;
        }
        let mut callback_types = types.clone();
        callback_types.insert_local(lambda.param_name(), payload.clone());
        callback_types.insert_local(lambda.rust_param_name(), payload.clone());
        let mut visit = |expr: &Expr| {
            let Expr::Call { receiver, name, args, resolved, .. } = expr else { return; };
            // Lambda parameter types are contextual, so the initial resolver
            // may not yet have selected a source overload. Resolve with the
            // pipeline's input type, using the ordinary applicability rules.
            let contextual_call = resolved.as_ref().filter(|call| {
                crate::call_plan::java_type_owner_is_parsed_source(
                    &call.declaring_type, &callback_types, context.facts,
                )
            }).cloned().or_else(|| {
                let arg_types = args.iter().map(|arg| crate::types::infer_expr_type(arg, &callback_types)).collect::<Vec<_>>();
                crate::resolve::resolve_source_call_with_types(
                    receiver.as_deref(), name, &arg_types, current_type, symbols,
                    &callback_types, context.facts,
                )
            });
            let Some(call) = contextual_call else { return; };
            let indices = args.iter().enumerate().filter_map(|(index, arg)| {
                (matches!(arg, Expr::Var(name, _) if name == lambda.param_name() || name == lambda.rust_param_name())
                    && call.arg_target_types.get(index).is_some_and(reference_argument)).then_some(index)
            }).collect();
            record(name, call, indices);
        };
        match lambda.body() {
            crate::stream::StreamLambdaBody::Expr(expr) => crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut visit),
            crate::stream::StreamLambdaBody::Block(block) => crate::semantic_analysis::walk_block_exprs(block, &mut visit),
            crate::stream::StreamLambdaBody::MethodReference { .. } => unreachable!(),
        }
    });
}

// Assignment expressions and assignment statements store the same reference
// into the same live declaration. Keep their mutation, alias and call-result
// producer facts together without visiting either child a second time.
fn record_local_assignment_binding_uses(
    name: &str,
    value: &Expr,
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
) {
    record_use(facts, name, BindingUse::Mutated);
    let local_binding = facts.visible_binding_id_for_name(name);
    if let Some(field_name) = self_field_name(value, facts, field_names) {
        facts.field_uses.push(FieldUse::AssignedToLocal {
            field_name: field_name.to_string(),
            local_name: name.to_string(),
            local_binding: local_binding.clone(),
        });
    }
    if let Some(target_binding) = facts.current_visible_binding_facts_for_name(name)
        && let Some(actual_type) = assigned_subtype_local_actual_type(
            value,
            target_binding.java_ty(),
            type_env,
            semantic_facts,
            facts,
        )
    {
        record_use(
            facts,
            name,
            BindingUse::AssignedSubtypeToLocal {
                local_name: name.to_string(),
                local_binding: local_binding.clone(),
                actual_type,
            },
        );
    }
    if let Expr::Var(source_name, _) = value {
        record_use(
            facts,
            source_name,
            BindingUse::AssignedToLocal {
                local_name: name.to_string(),
                local_binding,
            },
        );
    }
    for policy in call_result_boundary_policies_with_context(
        value,
        internal_methods,
        facts,
        current_type,
        current_super_type,
        field_names,
        field_types,
        semantic_facts,
        type_env,
    ) {
        if let Some(binding) = facts.visible_binding_id_for_name(name) {
            facts.assigned_call_results.push(AssignedCallResultUse {
                binding,
                call: policy.clone(),
            });
        }
        record_use(
            facts,
            name,
            BindingUse::AssignedFromCall {
                name: policy.name,
                receiver_type: policy.receiver_type,
                boundary: policy.boundary,
            },
        );
    }
}

fn analyze_expr_with_context(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
    result_returned: bool,
) {
    if let Expr::Binary {
        op: BinaryOp::Assign,
        left,
        right,
    } = expr
    {
        record_null_source_field_assignment(
            left,
            right,
            facts,
            current_type,
            type_env,
            semantic_facts,
        );
        record_native_assignment_value_domains(
            left,
            right,
            facts,
            current_type,
            type_env,
            semantic_facts,
        );
        if let Expr::Var(name, _) = left.as_ref()
            && !is_unshadowed_field_name(facts, field_names, name)
        {
            record_local_assignment_binding_uses(
                name, right, facts, current_type, current_super_type,
                internal_methods, field_names, field_types, semantic_facts, type_env,
            );
        }
    }
    if let Expr::Binary {op:BinaryOp::CompoundAssign(_),left,..}=expr {
        record_assignment_selected_array_rows(left,facts,current_type,type_env,semantic_facts);
        // Computation makes a new String/boxed numeric result; it does not
        // retain the original RHS reference in the target. Record the WRITE
        // separately, while the generic Binary walk reads target and RHS once.
        if let Expr::Var(name, _)=left.as_ref() {
            if is_unshadowed_field_name(facts,field_names,name) {
                if !facts.field_is_static(name) {facts.mutates_self=true;}
            } else {record_use(facts,name,BindingUse::Mutated);}
        }
    }
    if matches!(expr, Expr::Call { .. }) {
        // Even an ephemeral/discarded selected composition invokes the same
        // operand value domains. No fresh callback identity/root is invented.
        record_recursive_composition_storage(expr,None,facts,current_type,type_env,semantic_facts);
        record_nullable_source_callback_calls(expr, facts, current_type, semantic_facts, type_env);
        record_iterable_formal_item_presence(expr, facts, current_type, type_env, semantic_facts);
        record_native_call_input_domains(expr, facts, current_type, type_env, semantic_facts);
        record_native_ordering_input_domains(expr, facts, current_type, type_env, semantic_facts);
    }
    if let Some((left, right)) =
        crate::call_plan::native_objects_equals_operands(expr, type_env, semantic_facts.facts)
    {
        record_native_comparison_retention(
            left,
            right,
            facts,
            current_type,
            type_env,
            semantic_facts,
        );
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && name == "equals"
        && args.len() == 1
        && crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
            .retained_native_container_kind(&native_storage_expr_type(
                receiver,
                facts,
                current_type,
                type_env,
                semantic_facts,
            ))
            .is_some()
    {
        record_native_comparison_retention(
            receiver,
            &args[0],
            facts,
            current_type,
            type_env,
            semantic_facts,
        );
    }
    if matches!(expr, Expr::This | Expr::Super)
        // Qualified Outer.this reads this object's enclosing-instance capture.
        // Treating the qualifier as a static type name would let private
        // receiver elision emit a body using self.__outer with no receiver.
        || matches!(expr, Expr::FieldAccess(_, field, _) if field == "this")
        || self_field_name(expr, facts, field_names).is_some()
    {
        facts.uses_receiver = true;
    }
    if expr_mutates_self_field(
        expr,
        facts,
        current_type,
        current_super_type,
        field_names,
        field_types,
        semantic_facts,
    ) {
        facts.mutates_self = true;
    }
    match expr {
        Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => {
            analyze_expr(
                receiver,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Expr::FieldAccess(receiver, field, _) => {
            if field == "length"
                && let Expr::Var(name, _) = receiver.as_ref()
            {
                record_use(facts, name, BindingUse::ContentRead);
            }
            analyze_expr(
                receiver,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Expr::Call {
            receiver,
            name,
            args,
            resolved,
            ..
        } => {
            if matches!(name.as_str(), "set" | "add")
                && args.len() == 1
                && let Some(receiver) = receiver.as_deref()
            {
                let receiver_ty = native_storage_expr_type(
                    receiver,
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                );
                if let Some(child) = crate::call_plan::native_list_cursor_written_child(
                    &receiver_ty,
                    name,
                    args.len(),
                    type_env,
                    semantic_facts.facts,
                ) {
                    // Reject ordinary collection mutations before cloning
                    // their environment; only a selected cursor needs this.
                    let storage_types = native_storage_type_env(
                        &[expr],
                        facts,
                        current_type,
                        type_env,
                        semantic_facts,
                    );
                    if let Some(mut stored) = native_collection_storage_slot(
                        receiver,
                        facts,
                        current_type,
                        &storage_types,
                        semantic_facts,
                    ) {
                        stored.path.push(0);
                        stored.ty = child.clone();
                        if source_call_arg_nullability(
                            &args[0],
                            source_return_nullability,
                            semantic_facts,
                            facts,
                            current_type,
                            &storage_types,
                        )
                        .is_some_and(|state| {
                            matches!(
                                state,
                                NullabilityState::DefinitelyNull | NullabilityState::MaybeNull
                            )
                        }) {
                            let mut nullable = stored.clone();
                            nullable.ty = crate::types::optional_java_type(child.clone());
                            facts
                                .nullable_collection_storage_flows
                                .push((nullable.clone(), nullable));
                        }
                        if let Some(value) = native_collection_storage_slot(
                            &args[0],
                            facts,
                            current_type,
                            &storage_types,
                            semantic_facts,
                        ) {
                            facts
                                .nullable_collection_storage_flows
                                .push((value.clone(), stored.clone()));
                            if native_storage_value_type(&child, &storage_types, semantic_facts) {
                                facts.native_collection_storage_flows.push((value, stored));
                            }
                        }
                    }
                }
            }
            // A selected native generator's callback result already belongs
            // to its produced stream child. Its external generic formal has
            // no emitted source ABI node; recording it again would overwrite
            // that body domain before analyze_lambda_body consumes it.
            let native_generator_domain = name == "generate" && matches!(
                crate::call_plan::plan_native_collection_static_call(
                    receiver.as_deref(), name, resolved.as_ref(), type_env, semantic_facts.facts,
                ),
                Some(crate::call_plan::CallTargetPlan::NativeCollectionStatic {
                    method: crate::call_plan::NativeCollectionStaticMethod::StreamGenerate,
                })
            );
            if let Some(call) = resolved && !native_generator_domain {
                for (actual_index, arg) in args.iter().enumerate() {
                    if !has_projectable_native_value_domain(arg) {
                        continue;
                    }
                    let Some((index, path, ty, root_ty)) =
                        crate::java_signature::resolved_argument_storage_projection(
                            call,
                            actual_index,
                        )
                    else {
                        continue;
                    };
                    record_native_value_domain_storage(
                        arg,
                        NativeCollectionStorageSlot {
                            root: NativeCollectionStorageRoot::MethodArgument {
                                call: call.clone(),
                                index,
                            },
                            path,
                            ty,
                            root_ty,
                        },
                        facts,
                        current_type,
                        type_env,
                        semantic_facts,
                    );
                }
            }
            let policy = call_argument_boundary_policy(receiver.as_deref(), name, internal_methods);
            let receiver_type = call_receiver_java_type_with_context(
                receiver.as_deref(),
                facts,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
            );
            let call_boundary = resolved_receiver_call_boundary(
                policy.boundary,
                receiver.as_deref(),
                resolved.as_ref(),
            );
            let call_boundary = modeled_receiver_call_boundary(
                call_boundary,
                receiver_type.as_ref(),
                name,
                args.len(),
                semantic_facts,
                type_env,
            );
            let call_boundary = source_receiver_call_boundary(
                call_boundary,
                receiver_type.as_ref(),
                semantic_facts,
            );
            let usage_resolved =
                resolved_call_for_usage(receiver.as_deref(), resolved.as_ref(), current_super_type);
            record_trivial_accessor_call_use(
                facts,
                current_type,
                receiver.as_deref(),
                name,
                args,
                resolved.as_ref(),
                semantic_facts,
                result_returned,
            );
            let argument_bindings = call_argument_bindings(args, facts);
            if !receiver.as_deref().is_some_and(|receiver| matches!(receiver, Expr::Var(name, _) if facts.visible_binding_id_for_name(name).is_some()))
                && let Some(crate::call_plan::CallTargetPlan::NativeCollectionStatic { method }) =
                crate::call_plan::plan_native_collection_static_call(
                    receiver.as_deref(),
                    name,
                    resolved.as_ref(),
                    type_env,
                    semantic_facts.facts,
                )
            {
                for (index, binding) in &argument_bindings {
                    if method.stored_argument_children().iter().any(|(argument, _)| argument == index) {
                        if let Some(name) = facts
                            .binding_facts_for_declaration_id(binding)
                            .map(|binding| binding.name().to_string())
                        {
                            facts.record_declared_binding_use(
                                &name,
                                Some(binding),
                                BindingUse::RetainedByCall,
                            );
                        }
                    }
                }
            }
            let non_null_arg_indices = non_null_argument_indices(args, facts);
            let nullable_source_call_arg_indices = nullable_source_call_arg_indices(
                args,
                source_return_nullability,
                semantic_facts,
                facts,
                current_type,
                type_env,
            );
            facts.call_sites.push(CallSiteUse {
                native_return_argument_calls: native_return_argument_calls(
                    args,
                    internal_methods,
                    facts,
                    current_type,
                    current_super_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                ),
                argument_result_calls: argument_result_calls(args),
                name: name.clone(),
                arg_count: args.len(),
                result_returned,
                receiver_is_self: call_receiver_is_self(receiver.as_deref()),
                receiver_targets_self_field: receiver
                    .as_deref()
                    .is_some_and(|receiver| expr_targets_self_field(receiver, facts, field_names)),
                receiver_type: receiver_type.clone(),
                null_arg_indices: null_argument_indices(args),
                nullable_source_call_arg_indices: nullable_source_call_arg_indices.clone(),
                argument_bindings: argument_bindings.clone(),
                argument_self_fields: call_argument_self_fields(args, facts, field_names),
                collection_argument_origins: collection_argument_origins(
                    args,
                    type_env,
                    semantic_facts,
                ),
                boundary: call_boundary,
                resolved: usage_resolved.clone(),
            });
            // Stream traversal transfers Java references, not copies of the
            // child collection's contents. Seed the same canonical storage
            // graph used by enhanced-for and collection argument flow.
            if args.is_empty()
                && matches!(
                    name.as_str(),
                    "stream" | "parallelStream" | "parallel_stream"
                )
                && let Some(receiver) = receiver.as_deref()
                && let receiver_ty = native_storage_expr_type(
                    receiver,
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                )
                && crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
                    .retained_native_collection_kind(&receiver_ty)
                    .is_some()
                && let Some(child_ty) =
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(&receiver_ty, &[0])
                && native_storage_value_type(&child_ty, type_env, semantic_facts)
            {
                let storage_types = native_storage_type_env(
                    &[receiver],
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                );
                if let Some(mut source) = native_collection_storage_slot(
                    receiver,
                    facts,
                    current_type,
                    &storage_types,
                    semantic_facts,
                ) {
                    source.path.push(0);
                    source.ty = child_ty;
                    facts.native_collection_retention_requirements.push(source);
                }
            }
            record_list_object_query_receiver_retention(expr, facts, current_type, type_env, semantic_facts);
            record_map_key_array_reference(expr, facts, current_type, type_env, semantic_facts);
            record_map_default_receiver_retention(expr, facts, current_type, type_env, semantic_facts);
            // Reject scalar/non-storage operations before enriching nested
            // expression types. This must not turn every call in a deep
            // expression into another full subtree traversal.
            if let Some(receiver) = receiver.as_deref()
                && let receiver_ty = native_storage_expr_type(
                    receiver,
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                )
                && let Some(method) = native_storage_method_for_type(
                    receiver,
                    name,
                    args,
                    &receiver_ty,
                    type_env,
                    semantic_facts,
                )
                && method.argument_children().iter().any(|(_, child)| {
                    crate::slot_shape::RustSlotShape::native_child_type_at_path(
                        &receiver_ty,
                        &[*child],
                    )
                    .is_some_and(|ty| native_storage_value_type(&ty, type_env, semantic_facts))
                })
            {
                let storage_types =
                    native_storage_type_env(&[expr], facts, current_type, type_env, semantic_facts);
                if let Some(method) =
                    native_storage_method(receiver, name, args, &storage_types, semantic_facts)
                    && let Some(container) = native_collection_storage_slot(
                        receiver,
                        facts,
                        current_type,
                        &storage_types,
                        semantic_facts,
                    )
                {
                    for (argument, child) in method.argument_children() {
                        let Some(child_ty) =
                            crate::slot_shape::RustSlotShape::native_child_type_at_path(
                                &container.ty,
                                &[*child],
                            )
                        else {
                            continue;
                        };
                        if !native_storage_value_type(&child_ty, &storage_types, semantic_facts) {
                            continue;
                        }
                        let Some(value) = args.get(*argument) else {
                            continue;
                        };
                        if !native_storage_value_type(
                            &crate::types::infer_expr_type(value, &storage_types),
                            &storage_types,
                            semantic_facts,
                        ) {
                            continue;
                        }
                        let value_slot = native_collection_storage_slot(
                            value,
                            facts,
                            current_type,
                            &storage_types,
                            semantic_facts,
                        );
                        let mut stored = container.clone();
                        stored.path.push(*child);
                        stored.ty = child_ty;
                        if method
                            .stored_argument_children()
                            .contains(&(*argument, *child))
                        {
                            if let Some(value) = value_slot {
                                facts.native_collection_storage_flows.push((stored, value));
                            }
                        } else {
                            // Equal physical representations do not imply an
                            // alias or a nullable write flowing into storage.
                            facts.native_collection_retention_requirements.push(stored);
                            if let Some(value) = value_slot {
                                facts.native_collection_retention_requirements.push(value);
                            }
                        }
                    }
                }
            }
            if is_content_read_method(name)
                && let Some(receiver) = receiver
                && let Expr::Var(binding, _) = receiver.as_ref()
            {
                record_use(facts, binding, BindingUse::ContentRead);
            }
            if let Some(field_name) = receiver
                .as_deref()
                .and_then(|receiver| self_field_name(receiver, facts, field_names))
            {
                facts.field_uses.push(FieldUse::ReceiverForCall {
                    field_name: field_name.to_string(),
                    receiver_type: receiver_type.clone(),
                    name: name.clone(),
                    arg_count: args.len(),
                    literal_null_arg_indices: null_argument_indices(args),
                    argument_bindings: argument_bindings.clone(),
                    non_null_arg_indices: non_null_arg_indices.clone(),
                    nullable_source_call_arg_indices: nullable_source_call_arg_indices.clone(),
                });
            }
            if let Some(receiver) = receiver
                && let Expr::Var(binding, _) = receiver.as_ref()
            {
                record_use(
                    facts,
                    binding,
                    BindingUse::ReceiverForCall {
                        name: name.clone(),
                        arg_count: args.len(),
                        boundary: call_boundary,
                        has_literal_null_arg: args.iter().any(expr_is_null_literal),
                        literal_null_arg_indices: null_argument_indices(args),
                        argument_bindings,
                        non_null_arg_indices,
                        nullable_source_call_arg_indices,
                    },
                );
            }
            if let Some(receiver) = receiver.as_deref() {
                for (arg_index, arg) in args.iter().enumerate() {
                    record_collection_element_subtype_use(
                        facts,
                        current_type,
                        receiver,
                        name,
                        args.len(),
                        arg_index,
                        arg,
                        receiver_type.as_ref(),
                        field_names,
                        type_env,
                        semantic_facts,
                    );
                }
            }
            if call_mut_borrow_arg_targets_self_field(
                receiver.as_deref(),
                name,
                args,
                facts,
                field_names,
                semantic_facts,
            ) {
                facts.mutates_self = true;
            }
            for (arg_index, arg) in args.iter().enumerate() {
                let arg_boundary =
                    call_argument_use_boundary_policy(name, arg_index, call_boundary);
                record_call_argument_subtype_use(
                    facts,
                    arg,
                    name,
                    args.len(),
                    usage_resolved.as_ref(),
                    arg_index,
                    type_env,
                    semantic_facts,
                );
                record_call_arg_use(
                    facts,
                    current_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    arg,
                    name,
                    receiver_type.clone(),
                    args.len(),
                    arg_index,
                    arg_boundary,
                );
                analyze_nested_argument_expr(
                    arg,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
            if let Some(receiver) = receiver {
                analyze_expr(
                    receiver,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
        }
        Expr::Binary {
            op: BinaryOp::And,
            left,
            right,
        } => {
            analyze_expr(
                left,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            let right_pattern_bindings = save_true_pattern_bindings(facts, left);
            analyze_expr(
                right,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            restore_scoped_binding_uses(facts, right_pattern_bindings);
        }
        Expr::Binary {
            op: BinaryOp::Or,
            left,
            right,
        } => {
            analyze_expr(
                left,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            let right_pattern_bindings = save_false_pattern_bindings(facts, left);
            analyze_expr(
                right,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            restore_scoped_binding_uses(facts, right_pattern_bindings);
        }
        Expr::Binary {
            op: BinaryOp::Eq | BinaryOp::Ne,
            left,
            right,
        } => {
            record_indexed_null_comparison_use(facts, left, right);
            record_indexed_null_comparison_use(facts, right, left);
            record_native_comparison_retention(
                left,
                right,
                facts,
                current_type,
                type_env,
                semantic_facts,
            );
            analyze_expr(
                left,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            analyze_expr(
                right,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Expr::Binary { left, right, .. } => {
            analyze_expr(
                left,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            analyze_expr(
                right,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Expr::Cast { expr, ty, .. } => {
            if let Expr::Var(binding, _) = expr.as_ref() {
                record_use(
                    facts,
                    binding,
                    BindingUse::CastTarget {
                        target_ty: ty.clone(),
                    },
                );
            }
            analyze_expr_with_context(
                expr,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
                result_returned,
            )
        }
        Expr::Unary { op, expr: operand } => {
            if matches!(op, UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec) {
                // An update reads and writes the same live declaration even
                // when nested in a condition, return, argument or initializer.
                // Field/array contents do not rebind their receiver local.
                if let Expr::Var(name, _) = operand.as_ref()
                    && !is_unshadowed_field_name(facts, field_names, name)
                {
                    record_use(facts, name, BindingUse::Mutated);
                }
                if expr_mutates_self_field(
                    expr, facts, current_type, current_super_type,
                    field_names, field_types, semantic_facts,
                ) {
                    facts.mutates_self = true;
                }
            }
            analyze_expr(
                operand,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Expr::InstanceOf { expr, ty, .. } => {
            if let Expr::Var(binding, _) = expr.as_ref() {
                record_use(
                    facts,
                    binding,
                    BindingUse::InstanceOfTarget {
                        target_ty: ty.clone(),
                    },
                );
            }
            analyze_expr(
                expr,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Expr::ArrayAccess(array, index) => {
            analyze_expr(
                array,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            analyze_expr(
                index,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for expr in dimensions {
                analyze_expr(
                    expr,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
            if let Some(initializer) = initializer {
                for expr in initializer {
                    analyze_expr(
                        expr,
                        facts,
                        current_type,
                        current_super_type,
                        internal_methods,
                        field_names,
                        field_types,
                        semantic_facts,
                        type_env,
                        source_return_nullability,
                    );
                }
            }
        }
        Expr::ArrayInitializer(dimensions) => {
            for expr in dimensions {
                analyze_expr(
                    expr,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            analyze_expr(
                condition,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            let then_pattern_bindings = save_true_pattern_bindings(facts, condition);
            analyze_expr_with_context(
                then_expr,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
                result_returned,
            );
            restore_scoped_binding_uses(facts, then_pattern_bindings);
            let else_pattern_bindings = save_false_pattern_bindings(facts, condition);
            analyze_expr_with_context(
                else_expr,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
                result_returned,
            );
            restore_scoped_binding_uses(facts, else_pattern_bindings);
        }
        Expr::New {
            ty, qualifier, args, resolved, ..
        } => {
            // An enclosing instance is evaluated before constructor arguments,
            // even when capture planning needs no stored outer-this field.
            if let Some(qualifier) = qualifier {
                analyze_expr_with_context(
                    qualifier, facts, current_type, current_super_type,
                    internal_methods, field_names, field_types, semantic_facts,
                    type_env, source_return_nullability, false,
                );
                // Retaining a parsed inner class also retains its actual
                // enclosing object. Its caller must supply an owning Java
                // header rather than a borrowed payload that cannot recover
                // the original identity. Require the selected source owner
                // and its real capture fact; spelling/arity are not evidence.
                if let Some(call) = resolved
                    && let Some(symbols) = &semantic_facts.source_symbols
                {
                    let owner = symbols.source_type_name(&call.declaring_type);
                    if symbols.has_source_type(owner)
                        && semantic_facts.facts.captures.outer_this_capture_for_type(owner).is_some()
                    {
                        record_retained_enclosing_instance(qualifier, facts);
                    }
                }
            }
            if crate::call_plan::plan_native_string_constructor(
                ty, args.len(), Some((args, type_env)), semantic_facts,
            ).is_some_and(|plan| plan.array_runtime_function().is_some())
                && let Some(array) = args.first()
            {
                let storage_types = native_storage_type_env(
                    &[array], facts, current_type, type_env, semantic_facts,
                );
                if let Some(array) = native_collection_storage_slot(
                    array, facts, current_type, &storage_types, semantic_facts,
                ) {
                    // The constructor snapshots after all index/count
                    // expressions. Retain the reference so those expressions
                    // can mutate/replace the original array without a loan.
                    facts.native_collection_retention_requirements.push(array);
                }
            }
            if let Some(call) = resolved {
                record_constructor_argument_value_domains(
                    args,
                    call,
                    facts,
                    current_type,
                    type_env,
                    semantic_facts,
                );
            }
            facts.constructor_call_sites.push(ConstructorCallSiteUse {
                name: "new".to_string(),
                compiled_charset_argument_indices: compiled_charset_arguments(
                    args, resolved.as_ref(), facts, current_type, type_env, semantic_facts,
                ),
                native_return_argument_calls: native_return_argument_calls(
                    args,
                    internal_methods,
                    facts,
                    current_type,
                    current_super_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                ),
                argument_result_calls: argument_result_calls(args),
                arg_count: args.len(),
                null_arg_indices: null_argument_indices(args),
                nullable_source_call_arg_indices: nullable_source_call_arg_indices(
                    args,
                    source_return_nullability,
                    semantic_facts,
                    facts,
                    current_type,
                    type_env,
                ),
                argument_bindings: call_argument_bindings(args, facts),
                argument_self_fields: call_argument_self_fields(args, facts, field_names),
                boundary: constructor_invocation_boundary_policy_for_expr(resolved.as_ref()),
                collection_argument_origins: collection_argument_origins(
                    args,
                    type_env,
                    semantic_facts,
                ),
                resolved: resolved.clone(),
            });
            for (arg_index, arg) in args.iter().enumerate() {
                record_call_arg_use(
                    facts,
                    current_type,
                    field_names,
                    field_types,
                    semantic_facts,
                    arg,
                    "new",
                    Some(ty.clone()),
                    args.len(),
                    arg_index,
                    constructor_argument_boundary_policy(
                        current_type,
                        resolved.as_ref(),
                        arg_index,
                    ),
                );
                record_constructor_argument_subtype_use(
                    facts,
                    arg,
                    resolved.as_ref(),
                    arg_index,
                    type_env,
                    semantic_facts,
                );
                analyze_nested_argument_expr(
                    arg,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
            }
        }
        Expr::Lambda { params, body, ..} => analyze_lambda_body(
            params,
            body,
            facts,
            current_type,
            current_super_type,
            internal_methods,
            field_names,
            field_types,
            semantic_facts,
            type_env,
            source_return_nullability,
        ),
        Expr::Switch { selector, cases } => {
            analyze_expr(
                selector,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                type_env,
                source_return_nullability,
            );
            for case in cases {
                for label in &case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        analyze_expr(
                            expr,
                            facts,
                            current_type,
                            current_super_type,
                            internal_methods,
                            field_names,
                            field_types,
                            semantic_facts,
                            type_env,
                            source_return_nullability,
                        );
                    }
                }
                let case_pattern_bindings = save_switch_expr_case_pattern_bindings(facts, case);
                analyze_expr(
                    &case.value,
                    facts,
                    current_type,
                    current_super_type,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    type_env,
                    source_return_nullability,
                );
                restore_scoped_binding_uses(facts, case_pattern_bindings);
            }
        }
        Expr::Var(name, _) => record_use(facts, name, BindingUse::ContentRead),
        Expr::Literal(_)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

fn analyze_lambda_body(
    params: &[crate::java_ir::LambdaParam],
    body: &LambdaBody,
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
) {
    let previous_result = facts.active_callback_result.take();
    let previous_checked=facts.active_checked_array_callback_result;
    facts.active_checked_array_callback_result=facts.checked_array_callback_results.remove(&SourceLambdaBodyKey::for_lambda(body).domain_key());
    let domain = facts
        .callback_value_domains
        .remove(&SourceLambdaBodyKey::for_lambda(body).domain_key());
    facts.active_callback_result = domain.as_ref().and_then(|domain| domain.result.clone());
    let mut lambda_env = type_env.clone();
    let saved_params = params
        .iter()
        .enumerate()
        .map(|(index, param)| {
            let saved = facts.hide_visible_binding_for_scope(&param.source_name);
            let ty = param
                .ty
                .clone()
                .or_else(|| {
                    domain
                        .as_ref()
                        .and_then(|domain| domain.inputs.get(index))
                        .cloned()
                })
                .unwrap_or_else(|| JavaType::Unknown("lambda parameter".to_string()));
            lambda_env.insert_local(param.name.clone(), ty.clone());
            lambda_env.insert_local(param.source_name.clone(), ty.clone());
            insert_binding_use_facts(facts, param.source_name.clone(), param.binding.clone(), ty);
            (param.source_name.clone(), saved)
        })
        .collect::<Vec<_>>();

    match body {
        LambdaBody::Expr(expr) => {
            if let Some(result) = facts.active_callback_result.clone() {
                if facts.active_checked_array_callback_result{
                    record_checked_array_result_storage(expr,result,facts,current_type,&lambda_env,semantic_facts);
                }else{
                record_native_value_domain_storage(
                    expr,
                    result,
                    facts,
                    current_type,
                    &lambda_env,
                    semantic_facts,
                );
                }
            }
            analyze_expr(
                expr,
                facts,
                current_type,
                current_super_type,
                internal_methods,
                field_names,
                field_types,
                semantic_facts,
                &lambda_env,
                source_return_nullability,
            )
        }
        LambdaBody::Block(block) => {
            for stmt in &block.statements {
                analyze_stmt(
                    stmt,
                    facts,
                    current_type,
                    current_super_type,
                    None,
                    internal_methods,
                    field_names,
                    field_types,
                    semantic_facts,
                    &lambda_env,
                    source_return_nullability,
                );
            }
        }
    }

    for (name, saved) in saved_params {
        restore_binding_use_facts(facts, name, saved);
    }
    facts.active_callback_result = previous_result;
    facts.active_checked_array_callback_result=previous_checked;
}

fn record_returned_call_result_use(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    internal_methods: &HashSet<String>,
    current_type: &str,
    current_super_type: Option<&str>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
) {
    match expr {
        Expr::Call { .. } | Expr::New { .. } => {
            let Some(policy) = call_result_boundary_policy_with_context(
                expr,
                internal_methods,
                facts,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
                type_env,
            ) else {
                return;
            };
            let boundary = match expr {
                Expr::New {
                    resolved: Some(resolved),
                    ..
                } if resolved.declaring_type != current_type => CallArgumentBoundary::Unknown,
                _ => policy.boundary,
            };
            facts.returned_call_results.push(ReturnedCallResultUse {
                name: policy.name,
                arg_count: policy.arg_count,
                receiver_type: policy.receiver_type,
                boundary,
                resolved: policy.resolved,
            });
        }
        Expr::Cast { expr, .. } => record_returned_call_result_use(
            expr,
            facts,
            internal_methods,
            current_type,
            current_super_type,
            field_names,
            field_types,
            semantic_facts,
            type_env,
        ),
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            record_returned_call_result_use(
                then_expr,
                facts,
                internal_methods,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
                type_env,
            );
            record_returned_call_result_use(
                else_expr,
                facts,
                internal_methods,
                current_type,
                current_super_type,
                field_names,
                field_types,
                semantic_facts,
                type_env,
            );
        }
        _ => {}
    }
}

fn record_returned_subtype_use(
    expr: &Expr,
    declared_return_type: Option<&JavaType>,
    facts: &mut MethodUsageFacts,
    type_env: &TypeEnv,
    semantic_facts: &UsageAnalysisContext<'_>,
) {
    let Some(declared_return_type) = declared_return_type else {
        return;
    };
    let declared = crate::types::nullable_element_type(declared_return_type)
        .unwrap_or_else(|| declared_return_type.clone());
    let (target_type, value_expr) = if let Some(value) = optional_of_present_argument(expr, type_env, semantic_facts)
        && let Some(payload) = crate::stdlib::canonical_native_optional_payload_type(&declared, semantic_facts.facts)
    {
        (payload, value)
    } else {
        (declared, expr)
    };
    if let Expr::Ternary {
        then_expr,
        else_expr,
        ..
    } = value_expr
    {
        record_returned_subtype_use(
            then_expr,
            Some(declared_return_type),
            facts,
            type_env,
            semantic_facts,
        );
        record_returned_subtype_use(
            else_expr,
            Some(declared_return_type),
            facts,
            type_env,
            semantic_facts,
        );
        return;
    }

    // `TypeEnv` intentionally carries type parameters, not the method's full
    // lexical binding table. For `Sub value = ...; return value;`, use the
    // authoritative live binding fact so the declared supertype return slot is
    // marked as polymorphic just as it is for `return new Sub(...)`.
    let actual_type = match value_expr {
        Expr::Var(name, _) => facts
            .visible_binding_java_type_for_name(name)
            .and_then(|actual| {
                assigned_subtype_actual_type(actual, &target_type, type_env, semantic_facts)
            }),
        _ => assigned_subtype_local_actual_type(
            value_expr,
            &target_type,
            type_env,
            semantic_facts,
            facts,
        ),
    };
    let Some(actual_type) = actual_type else {
        return;
    };
    facts.field_uses.push(FieldUse::AssignedSubtypeToReturn {
        target_type,
        actual_type,
    });
}

fn optional_of_present_argument<'a>(
    expr: &'a Expr,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) -> Option<&'a Expr> {
    let Expr::Call { receiver, name, args, resolved, .. } = expr else { return None; };
    if args.len() != 1 { return None; }
    let selected = crate::call_plan::plan_call_target_with_external_index_and_args(
        receiver.as_deref(), name, args, resolved.as_ref(),
        context.facts, &context.external_lookup, types,
    );
    matches!(selected, crate::call_plan::CallTargetPlan::NativeJavaStatic {
        method: crate::call_plan::NativeJavaStaticMethod::OptionalOf,
    }).then(|| &args[0])
}

fn resolved_call_for_usage(
    receiver: Option<&Expr>,
    resolved: Option<&ResolvedCall>,
    current_super_type: Option<&str>,
) -> Option<ResolvedCall> {
    let mut resolved = resolved.cloned()?;
    if matches!(receiver, Some(Expr::Super))
        && resolved.declaring_type == "super"
        && let Some(super_type) = current_super_type
    {
        // Normal resolved calls already name their lexical declaration, which
        // may be above the direct parent. Never overwrite that identity with
        // a parameterized extends spelling such as `Base<B>`.
        resolved.declaring_type = match crate::parser::parse_hierarchy_type(super_type) {
            JavaType::Named { name, .. } => name,
            _ => super_type.to_string(),
        };
    }
    Some(resolved)
}

fn record_call_arg_use(
    facts: &mut MethodUsageFacts,
    current_type: &str,
    field_names: &HashSet<String>,
    _field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    arg: &Expr,
    call_name: &str,
    receiver_type: Option<JavaType>,
    arg_count: usize,
    arg_index: usize,
    boundary: CallArgumentBoundary,
) {
    let mutates_argument = call_argument_effect_mutates_argument(
        semantic_facts,
        receiver_type.as_ref(),
        call_name,
        arg_count,
        arg_index,
    );
    if let Some(field_name) = trivial_getter_self_field(arg, current_type, semantic_facts) {
        facts.field_uses.push(FieldUse::PassedToCall {
            field_name,
            name: call_name.to_string(),
            receiver_type,
            arg_count,
            arg_index,
            boundary,
        });
        return;
    }
    match arg {
        Expr::This => {
            facts.self_argument_uses.push(SelfArgumentUse {
                name: call_name.to_string(),
                arg_count,
                boundary,
            });
        }
        Expr::Var(name, _) if is_unshadowed_field_name(facts, field_names, name) => {
            if mutates_argument && !facts.field_is_static(name) {
                facts.mutates_self = true;
            }
            facts.field_uses.push(FieldUse::PassedToCall {
                field_name: name.clone(),
                name: call_name.to_string(),
                receiver_type,
                arg_count,
                arg_index,
                boundary,
            });
        }
        Expr::Var(binding, _) => {
            if mutates_argument {
                record_use(facts, binding, BindingUse::Mutated);
            }
            record_use(
                facts,
                binding,
                BindingUse::PassedToCall {
                    name: call_name.to_string(),
                    receiver_type,
                    arg_count,
                    arg_index,
                    boundary,
                },
            );
        }
        Expr::FieldAccess(receiver, field_name, _) if matches!(receiver.as_ref(), Expr::This) => {
            if mutates_argument && !facts.field_is_static(field_name) {
                facts.mutates_self = true;
            }
            facts.field_uses.push(FieldUse::PassedToCall {
                field_name: field_name.clone(),
                name: call_name.to_string(),
                receiver_type,
                arg_count,
                arg_index,
                boundary,
            });
        }
        _ => {}
    }
}

fn record_collection_element_subtype_use(
    facts: &mut MethodUsageFacts,
    current_type: &str,
    receiver: &Expr,
    call_name: &str,
    arg_count: usize,
    arg_index: usize,
    arg: &Expr,
    receiver_type: Option<&JavaType>,
    field_names: &HashSet<String>,
    type_env: &TypeEnv,
    semantic_facts: &UsageAnalysisContext<'_>,
) {
    if !matches!(call_name, "add" | "set" | "put") {
        return;
    }
    let physical =
        native_storage_expr_type(receiver, facts, current_type, type_env, semantic_facts);
    let receiver_type = if crate::stdlib::java_collection_kind_for_type(&physical).is_some() {
        &physical
    } else if let Some(receiver_type) = receiver_type {
        receiver_type
    } else {
        return;
    };
    if crate::effective_facts::EffectiveFacts::new(semantic_facts.facts)
        .parsed_source_controls_native_carrier(receiver_type)
    {
        return;
    }
    let Some(element_type) =
        collection_stored_argument_type(receiver_type, call_name, arg_count, arg_index)
    else {
        return;
    };
    let Some(actual_type) =
        assigned_subtype_local_actual_type(arg, &element_type, type_env, semantic_facts, facts)
    else {
        return;
    };
    let (collection_name, targets_field) = match receiver {
        Expr::Var(name, _) => (name, is_unshadowed_field_name(facts, field_names, name)),
        Expr::FieldAccess(owner, name, _) if matches!(owner.as_ref(), Expr::This) => (name, true),
        _ => {
            // Other owners and returned collection views still consume a
            // subtype as their declared element. Record the value boundary
            // without pretending that their field belongs to this receiver.
            if let Expr::Var(name, _) = arg {
                record_use(
                    facts,
                    name,
                    BindingUse::AssignedSubtypeToCallArgument {
                        target_type: element_type,
                        actual_type,
                    },
                );
            } else {
                facts
                    .field_uses
                    .push(FieldUse::AssignedSubtypeToCallArgument {
                        target_type: element_type,
                        actual_type,
                    });
            }
            return;
        }
    };
    if targets_field {
        facts
            .field_uses
            .push(FieldUse::AssignedSubtypeToCollectionElement {
                field_name: collection_name.clone(),
                element_type,
                actual_type,
            });
        return;
    }
    let collection_binding = facts.visible_binding_id_for_name(collection_name);
    record_use(
        facts,
        collection_name,
        BindingUse::AssignedSubtypeToCollectionElement {
            collection_name: collection_name.clone(),
            collection_binding,
            element_type,
            actual_type,
        },
    );
}

fn record_call_argument_subtype_use(
    facts: &mut MethodUsageFacts,
    arg: &Expr,
    call_name: &str,
    arg_count: usize,
    resolved: Option<&ResolvedCall>,
    arg_index: usize,
    type_env: &TypeEnv,
    semantic_facts: &UsageAnalysisContext<'_>,
) {
    let Some(target_type) = resolved
        .and_then(|resolved| crate::call_plan::resolved_call_arg_target_type(resolved, arg_index))
        .or_else(|| facts.same_type_call_arg_target_type(call_name, arg_count, arg_index))
    else {
        return;
    };
    let local_actual = match arg {
        Expr::Var(binding_name, _) => agreed_binding_java_type(facts, binding_name),
        _ => None,
    };
    let Some(actual_type) = local_actual
        .as_ref()
        .and_then(|actual| {
            assigned_subtype_actual_type(actual, target_type, type_env, semantic_facts)
        })
        .or_else(|| {
            assigned_subtype_local_actual_type(arg, target_type, type_env, semantic_facts, facts)
        })
    else {
        return;
    };
    if let Expr::Var(binding_name, _) = arg {
        record_use(
            facts,
            binding_name,
            BindingUse::AssignedSubtypeToCallArgument {
                target_type: target_type.clone(),
                actual_type,
            },
        );
    } else {
        facts
            .field_uses
            .push(FieldUse::AssignedSubtypeToCallArgument {
                target_type: target_type.clone(),
                actual_type,
            });
    }
}

fn record_constructor_argument_subtype_use(
    facts: &mut MethodUsageFacts,
    arg: &Expr,
    resolved: Option<&ResolvedConstructor>,
    arg_index: usize,
    type_env: &TypeEnv,
    semantic_facts: &UsageAnalysisContext<'_>,
) {
    let Some(target_type) = resolved.and_then(|resolved| {
        resolved
            .params
            .get(arg_index)
            .map(|param| &param.ty)
            .or_else(|| {
                resolved
                    .arg_coercions
                    .iter()
                    .find(|coercion| coercion.arg_index == arg_index)
                    .map(|coercion| &coercion.target)
            })
    }) else {
        return;
    };
    let Some(actual_type) =
        assigned_subtype_local_actual_type(arg, target_type, type_env, semantic_facts, facts)
    else {
        return;
    };

    if let Expr::Var(binding_name, _) = arg {
        record_use(
            facts,
            binding_name,
            BindingUse::AssignedSubtypeToCallArgument {
                target_type: target_type.clone(),
                actual_type,
            },
        );
    } else {
        facts
            .field_uses
            .push(FieldUse::AssignedSubtypeToCallArgument {
                target_type: target_type.clone(),
                actual_type,
            });
    }
}

fn collection_stored_argument_type(
    receiver_type: &JavaType,
    call_name: &str,
    arg_count: usize,
    arg_index: usize,
) -> Option<JavaType> {
    let JavaType::Named { args, .. } = receiver_type else {
        return None;
    };
    let kind = crate::stdlib::java_collection_kind_for_type(receiver_type)?;
    match kind {
        crate::stdlib::JavaCollectionKind::List if call_name == "add" => {
            let element_arg_index = match arg_count {
                1 => 0,
                2 => 1,
                _ => return None,
            };
            (arg_index == element_arg_index)
                .then(|| args.first().cloned())
                .flatten()
        }
        crate::stdlib::JavaCollectionKind::List if call_name == "set" && arg_index == 1 => {
            args.first().cloned()
        }
        kind if kind.is_set_like() && call_name == "add" && arg_index == 0 => args.first().cloned(),
        kind if kind.is_map_like() && call_name == "put" && matches!(arg_index, 0 | 1) => {
            args.get(arg_index).cloned()
        }
        _ => None,
    }
}

fn call_argument_effect_mutates_argument(
    facts: &FactSet,
    receiver_type: Option<&JavaType>,
    call_name: &str,
    arg_count: usize,
    arg_index: usize,
) -> bool {
    if let Some(receiver_key) = receiver_type.and_then(java_type_name_for_usage)
        && !facts.model_fact_applies_to_owner(
            receiver_key,
            crate::facts::FactProvenance::BuiltinExternalModel,
        )
    {
        // A source definition overrides the platform owner, including the
        // legacy unscoped method-name fallback below. Explicit non-built-in
        // argument facts can still describe an intentional source boundary.
        return facts
            .external_api_argument_effect_for_receiver_with_arity(
                Some(receiver_key),
                call_name,
                Some(arg_count),
                arg_index,
            )
            .is_some_and(|effect| {
                effect.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                    && effect.argument_mutability
                        == crate::facts::ReceiverMutabilityFact::MutatesReceiver
            });
    }
    if let Some(receiver_key) = receiver_type.and_then(java_type_name_for_usage)
        && (facts
            .external_api_argument_effect_for_receiver_with_arity(
                Some(receiver_key),
                call_name,
                Some(arg_count),
                arg_index,
            )
            .is_some_and(|effect| {
                effect.argument_mutability == crate::facts::ReceiverMutabilityFact::MutatesReceiver
            })
            || crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                Some(receiver_key),
                call_name,
                Some(arg_count),
                arg_index,
            )
            .is_some_and(|effect| {
                effect.argument_mutability == crate::facts::ReceiverMutabilityFact::MutatesReceiver
            }))
    {
        return true;
    }
    facts
        .external_api_argument_effect_facts
        .iter()
        .any(|effect| {
            effect.method_name == call_name
                && effect.arg_count == Some(arg_count)
                && effect.parameter_index == arg_index
                && effect.argument_mutability
                    == crate::facts::ReceiverMutabilityFact::MutatesReceiver
        })
}

fn call_mut_borrow_arg_targets_self_field(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    usage: &MethodUsageFacts,
    field_names: &HashSet<String>,
    facts: &FactSet,
) -> bool {
    facts
        .facade_abi_facts
        .iter()
        .filter(|abi| abi.key.member_name() == name && abi.key.arity() == args.len())
        .filter(|abi| facade_abi_matches_call_receiver(abi.key.owner_type(), receiver, usage))
        .any(|abi| {
            abi.args.iter().enumerate().any(|(index, slot)| {
                slot.contains_mut_borrow()
                    && args
                        .get(index)
                        .is_some_and(|arg| expr_targets_self_field(arg, usage, field_names))
            })
        })
}

fn facade_abi_matches_call_receiver(
    owner: &str,
    receiver: Option<&Expr>,
    usage: &MethodUsageFacts,
) -> bool {
    let Some(Expr::Var(receiver_name, _)) = receiver else {
        return true;
    };
    if let Some(receiver_ty) = agreed_binding_java_type(usage, receiver_name) {
        let Some(receiver_type_name) = usage_java_type_name(&receiver_ty) else {
            return false;
        };
        return crate::stdlib::canonical_external_receiver_type_key(receiver_type_name)
            == crate::stdlib::canonical_external_receiver_type_key(owner);
    }
    static_owner_receiver_name(receiver_name).is_some_and(|static_owner| {
        crate::stdlib::canonical_external_receiver_type_key(static_owner)
            == crate::stdlib::canonical_external_receiver_type_key(owner)
    })
}

fn expr_targets_self_field(
    expr: &Expr,
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
) -> bool {
    match expr {
        Expr::Var(name, _) => is_unshadowed_field_name(facts, field_names, name),
        Expr::FieldAccess(receiver, _, _) => {
            matches!(receiver.as_ref(), Expr::This | Expr::Super)
        }
        Expr::ArrayAccess(array, _) => expr_targets_self_field(array, facts, field_names),
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if name == "get" && args.len() == 1 => {
            expr_targets_self_field(receiver, facts, field_names)
        }
        _ => false,
    }
}

fn self_field_name<'a>(
    expr: &'a Expr,
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
) -> Option<&'a str> {
    match expr {
        Expr::Var(name, _) if is_unshadowed_field_name(facts, field_names, name) => Some(name),
        Expr::FieldAccess(receiver, field_name, _)
            if matches!(receiver.as_ref(), Expr::This | Expr::Super) =>
        {
            Some(field_name)
        }
        _ => None,
    }
}

fn call_receiver_java_type(receiver: Option<&Expr>, facts: &MethodUsageFacts) -> Option<JavaType> {
    let receiver = receiver?;
    if let Expr::Var(name, _) = receiver {
        return agreed_binding_java_type(facts, name).or_else(|| {
            static_owner_receiver_name(name).map(|owner| JavaType::Unknown(owner.to_string()))
        });
    }
    let owner = crate::stdlib::qualified_static_owner_java_name(receiver)?;
    // A package-shaped expression rooted in a live binding is an instance
    // expression, not a fully qualified static owner.
    let root = owner.split('.').next()?;
    if agreed_binding_java_type(facts, root).is_some() {
        return None;
    }
    Some(JavaType::Unknown(owner))
}

fn agreed_binding_java_type(facts: &MethodUsageFacts, name: &str) -> Option<JavaType> {
    facts
        .visible_binding_java_type_for_name(name)
        .cloned()
        .or_else(|| idless_compatibility_binding_java_type_for_name(facts, name))
}

fn idless_compatibility_binding_java_type_for_name(
    facts: &MethodUsageFacts,
    name: &str,
) -> Option<JavaType> {
    facts
        .idless_compatibility_binding_facts_for_source_name(name)
        .map(|binding| binding.java_ty.clone())
}

fn usage_java_type_name(java_ty: &JavaType) -> Option<&str> {
    match java_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
        JavaType::String => Some("String"),
        _ => None,
    }
}

fn call_receiver_java_type_with_context(
    receiver: Option<&Expr>,
    facts: &MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    match receiver {
        Some(Expr::Var(name, _)) if is_unshadowed_field_name(facts, field_names, name) => {
            source_field_type(current_type, name, field_types, semantic_facts)
        }
        Some(Expr::FieldAccess(inner, field_name, _)) if matches!(inner.as_ref(), Expr::This) => {
            source_field_type(current_type, field_name, field_types, semantic_facts)
        }
        Some(Expr::Super) => current_super_type.map(|name| JavaType::Unknown(name.to_string())),
        _ => call_receiver_java_type(receiver, facts),
    }
}

fn stream_of_forwarded_array_source<'a>(
    expr: &'a Expr,
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    type_env: &TypeEnv,
) -> Option<&'a Expr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    let [source] = args.as_slice() else {
        return None;
    };
    if !matches!(receiver.as_ref(), Expr::Var(owner, _)
        if crate::stdlib::canonical_external_receiver_type_key(owner) == "Stream")
        || name != "of"
        || !matches!(
            returned_expr_type(source, facts, field_names, field_types, type_env),
            Some(JavaType::Array(_))
        )
    {
        return None;
    }
    Some(source)
}

fn sequence_element_preserving_return_source(expr: &Expr) -> Option<&Expr> {
    let Expr::Call {
        receiver: Some(source),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    if matches!(name.as_str(), "iterator" | "spliterator") && args.is_empty() {
        return Some(source);
    }
    if name != "collect" || args.len() != 1 {
        return None;
    }
    let Expr::Call {
        receiver: Some(collector_owner),
        name: collector_name,
        args: collector_args,
        ..
    } = &args[0]
    else {
        return None;
    };
    (collector_args.is_empty()
        && matches!(
            collector_name.as_str(),
            "toList" | "to_list" | "toSet" | "to_set"
        )
        && matches!(collector_owner.as_ref(), Expr::Var(owner, _)
            if crate::stdlib::canonical_external_receiver_type_key(owner) == "Collectors"))
    .then_some(source)
}

fn returned_expr_type(
    expr: &Expr,
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    type_env: &TypeEnv,
) -> Option<JavaType> {
    match expr {
        Expr::Var(name, _) if is_unshadowed_field_name(facts, field_names, name) => {
            declared_field_type(field_types, name).cloned()
        }
        Expr::FieldAccess(receiver, field_name, _) if matches!(receiver.as_ref(), Expr::This) => {
            declared_field_type(field_types, field_name).cloned()
        }
        _ => Some(crate::types::infer_expr_type(expr, type_env)),
    }
}

fn source_field_type(
    current_type: &str,
    field_name: &str,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> Option<JavaType> {
    declared_field_type(field_types, field_name)
        .cloned()
        .or_else(|| {
            semantic_facts
                .external_field_for(current_type, field_name)
                .or_else(|| {
                    semantic_facts
                        .external_field_for(current_type, &crate::parser::to_snake_case(field_name))
                })
                .and_then(|field| field.field_type.clone())
        })
}

fn declared_field_type<'a>(
    field_types: &'a HashMap<String, JavaType>,
    source_name: &str,
) -> Option<&'a JavaType> {
    field_types.get(source_name).or_else(|| {
        let rust_name = crate::parser::to_snake_case(source_name);
        field_types.get(&rust_name)
    })
}

fn static_owner_receiver_name(name: &str) -> Option<&str> {
    let first = name.chars().next()?;
    if first.is_ascii_uppercase() {
        Some(name)
    } else {
        match crate::stdlib::canonical_external_receiver_type_key(name).as_str() {
            "Arrays" => Some("Arrays"),
            "Collections" => Some("Collections"),
            _ => None,
        }
    }
}

fn record_trivial_accessor_call_use(
    facts: &mut MethodUsageFacts,
    current_type: &str,
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    resolved: Option<&ResolvedCall>,
    semantic_facts: &UsageAnalysisContext<'_>,
    result_returned: bool,
) {
    let Some(accessor) =
        trivial_accessor_for_self_call(current_type, receiver, name, resolved, semantic_facts)
    else {
        return;
    };
    match &accessor.kind {
        TrivialAccessorKind::Getter { field } if args.is_empty() && result_returned => {
            facts.field_uses.push(FieldUse::Returned {
                field_name: field.field_name().to_string(),
            });
        }
        TrivialAccessorKind::Setter { field, .. } if args.len() == 1 => {
            facts.mutates_self = true;
            analyze_stored_expr(&args[0], facts, field.field_name());
        }
        _ => {}
    }
}

fn trivial_getter_self_field(
    expr: &Expr,
    current_type: &str,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> Option<String> {
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let accessor = trivial_accessor_for_self_call(
        current_type,
        receiver.as_deref(),
        name,
        resolved.as_ref(),
        semantic_facts,
    )?;
    match &accessor.kind {
        TrivialAccessorKind::Getter { field } => Some(field.field_name().to_string()),
        TrivialAccessorKind::Setter { .. } => None,
    }
}

fn trivial_accessor_for_self_call<'a>(
    current_type: &str,
    receiver: Option<&Expr>,
    name: &str,
    resolved: Option<&ResolvedCall>,
    semantic_facts: &'a FactSet,
) -> Option<&'a crate::facts::TrivialAccessorFact> {
    if !receiver.is_none_or(|receiver| matches!(receiver, Expr::This)) {
        return None;
    }
    if !resolved
        .as_ref()
        .is_none_or(|resolved| resolved.declaring_type == current_type)
    {
        return None;
    }
    semantic_facts.trivial_accessor_for(current_type, name)
}

fn target_is_this_field(expr: &Expr) -> bool {
    matches!(expr, Expr::FieldAccess(receiver, _, _) if matches!(receiver.as_ref(), Expr::This | Expr::Super))
}

fn array_assignment_targets_self_field(
    expr: &Expr,
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
) -> bool {
    let Expr::ArrayAccess(array, _) = expr else {
        return false;
    };
    array_expr_targets_self_field(array, facts, field_names)
}

fn array_expr_targets_self_field(
    expr: &Expr,
    facts: &MethodUsageFacts,
    field_names: &HashSet<String>,
) -> bool {
    match expr {
        Expr::Var(name, _) => {
            is_unshadowed_field_name(facts, field_names, name) && !facts.field_is_static(name)
        }
        Expr::FieldAccess(receiver, field, _) => {
            matches!(receiver.as_ref(), Expr::This | Expr::Super) && !facts.field_is_static(field)
        }
        Expr::ArrayAccess(array, _) => array_expr_targets_self_field(array, facts, field_names),
        _ => false,
    }
}

fn analyze_scoped_statements(
    statements: &[Stmt],
    facts: &mut MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    declared_return_type: Option<&JavaType>,
    internal_methods: &HashSet<String>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
    source_return_nullability: &HashMap<(String, usize), NullabilityState>,
) {
    let saved_bindings = save_direct_var_decl_bindings(facts, statements);
    for stmt in statements {
        analyze_stmt(
            stmt,
            facts,
            current_type,
            current_super_type,
            declared_return_type,
            internal_methods,
            field_names,
            field_types,
            semantic_facts,
            type_env,
            source_return_nullability,
        );
    }
    restore_scoped_binding_uses(facts, saved_bindings);
}

fn save_direct_var_decl_bindings(
    facts: &mut MethodUsageFacts,
    statements: &[Stmt],
) -> Vec<(String, Option<BindingUseFacts>)> {
    let mut saved = Vec::new();
    let mut seen = HashSet::new();
    for stmt in statements {
        if let Stmt::VarDecl { source_name, .. } = stmt
            && seen.insert(source_name.clone())
        {
            saved.push((
                source_name.clone(),
                facts.snapshot_visible_binding_for_scope(source_name),
            ));
        }
    }
    saved
}

fn restore_scoped_binding_uses(
    facts: &mut MethodUsageFacts,
    saved_bindings: Vec<(String, Option<BindingUseFacts>)>,
) {
    for (name, saved) in saved_bindings.into_iter().rev() {
        restore_binding_use_facts(facts, name, saved);
    }
}

#[derive(Debug)]
enum ActiveNonNullBinding {
    Binding(BindingId),
    IdlessName(String),
}

fn activate_branch_non_null_binding(
    facts: &mut MethodUsageFacts,
    condition: &Expr,
    true_branch: bool,
) -> Option<ActiveNonNullBinding> {
    let TernaryNullRefinementPlan::LocalNullTest {
        local_name,
        then_non_null,
        else_non_null,
    } = plan_ternary_null_refinement(condition)
    else {
        return None;
    };
    if !(if true_branch {
        then_non_null
    } else {
        else_non_null
    }) {
        return None;
    }
    if let Some(binding) = facts.visible_binding_id_for_name(local_name) {
        return facts
            .active_non_null_bindings
            .insert(binding.clone())
            .then_some(ActiveNonNullBinding::Binding(binding));
    }
    facts
        .active_non_null_idless_names
        .insert(local_name.to_string())
        .then_some(ActiveNonNullBinding::IdlessName(local_name.to_string()))
}

fn restore_branch_non_null_binding(
    facts: &mut MethodUsageFacts,
    activated: Option<ActiveNonNullBinding>,
) {
    match activated {
        Some(ActiveNonNullBinding::Binding(binding)) => {
            facts.active_non_null_bindings.remove(&binding);
        }
        Some(ActiveNonNullBinding::IdlessName(name)) => {
            facts.active_non_null_idless_names.remove(&name);
        }
        None => {}
    }
}

fn save_true_pattern_bindings(
    facts: &mut MethodUsageFacts,
    expr: &Expr,
) -> Vec<(String, Option<BindingUseFacts>)> {
    let mut saved = Vec::new();
    let mut seen = HashSet::new();
    save_true_pattern_bindings_inner(facts, expr, &mut seen, &mut saved);
    saved
}

fn save_true_pattern_bindings_inner(
    facts: &mut MethodUsageFacts,
    expr: &Expr,
    seen: &mut HashSet<String>,
    saved: &mut Vec<(String, Option<BindingUseFacts>)>,
) {
    match expr {
        Expr::InstanceOf {
            binding: Some(name),
            ty,
            ..
        } => save_pattern_binding(facts, name, ty, seen, saved),
        Expr::Unary {
            op: UnaryOp::Not,
            expr,
        } => save_false_pattern_bindings_inner(facts, expr, seen, saved),
        Expr::Binary {
            op: BinaryOp::And,
            left,
            right,
        } => {
            save_true_pattern_bindings_inner(facts, left, seen, saved);
            save_true_pattern_bindings_inner(facts, right, seen, saved);
        }
        _ => {}
    }
}

fn save_false_pattern_bindings(
    facts: &mut MethodUsageFacts,
    expr: &Expr,
) -> Vec<(String, Option<BindingUseFacts>)> {
    let mut saved = Vec::new();
    let mut seen = HashSet::new();
    save_false_pattern_bindings_inner(facts, expr, &mut seen, &mut saved);
    saved
}

fn save_false_pattern_bindings_inner(
    facts: &mut MethodUsageFacts,
    expr: &Expr,
    seen: &mut HashSet<String>,
    saved: &mut Vec<(String, Option<BindingUseFacts>)>,
) {
    match expr {
        Expr::Unary {
            op: UnaryOp::Not,
            expr,
        } => save_true_pattern_bindings_inner(facts, expr, seen, saved),
        Expr::Binary {
            op: BinaryOp::Or,
            left,
            right,
        } => {
            save_false_pattern_bindings_inner(facts, left, seen, saved);
            save_false_pattern_bindings_inner(facts, right, seen, saved);
        }
        _ => {}
    }
}

fn save_switch_case_pattern_bindings(
    facts: &mut MethodUsageFacts,
    case: &crate::java_ir::SwitchCase,
) -> Vec<(String, Option<BindingUseFacts>)> {
    let mut saved = Vec::new();
    let mut seen = HashSet::new();
    for label in &case.labels {
        if let SwitchLabel::Expr(expr) = label {
            save_true_pattern_bindings_inner(facts, expr, &mut seen, &mut saved);
        }
    }
    saved
}

fn save_switch_expr_case_pattern_bindings(
    facts: &mut MethodUsageFacts,
    case: &crate::java_ir::SwitchExprCase,
) -> Vec<(String, Option<BindingUseFacts>)> {
    let mut saved = Vec::new();
    let mut seen = HashSet::new();
    for label in &case.labels {
        if let SwitchLabel::Expr(expr) = label {
            save_true_pattern_bindings_inner(facts, expr, &mut seen, &mut saved);
        }
    }
    saved
}

fn save_pattern_binding(
    facts: &mut MethodUsageFacts,
    name: &str,
    java_ty: &JavaType,
    seen: &mut HashSet<String>,
    saved: &mut Vec<(String, Option<BindingUseFacts>)>,
) {
    if !seen.insert(name.to_string()) {
        return;
    }
    let saved_binding = facts.snapshot_visible_binding_for_scope(name);
    insert_binding_use_facts(facts, name.to_string(), None, java_ty.clone());
    saved.push((name.to_string(), saved_binding));
}

fn expr_mutates_self_field(
    expr: &Expr,
    facts: &MethodUsageFacts,
    current_type: &str,
    current_super_type: Option<&str>,
    field_names: &HashSet<String>,
    field_types: &HashMap<String, JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> bool {
    // Do not conflate mutation of class storage with mutation of `this`.
    // Keep ordinary field-use recording intact for nullable/static storage.
    let target = match expr {
        Expr::Binary {
            op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
            left,
            ..
        } => Some(left.as_ref()),
        Expr::Unary { expr, .. } => Some(expr.as_ref()),
        Expr::Call {
            receiver: Some(receiver),
            ..
        } => Some(receiver.as_ref()),
        _ => None,
    };
    if target
        .and_then(|target| self_field_name(target, facts, field_names))
        .is_some_and(|name| facts.field_is_static(name))
    {
        return false;
    }
    match expr {
        Expr::Binary {
            op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
            left,
            ..
        } => {
            array_assignment_targets_self_field(left, facts, field_names)
                || match left.as_ref() {
                    Expr::Var(name, _) => is_unshadowed_field_name(facts, field_names, name),
                    target => target_is_this_field(target),
                }
        }
        Expr::Unary { expr, .. } => match expr.as_ref() {
            Expr::Var(name, _) => is_unshadowed_field_name(facts, field_names, name),
            target => {
                target_is_this_field(target)
                    || array_assignment_targets_self_field(target, facts, field_names)
            }
        },
        Expr::Call {
            receiver: Some(receiver),
            name,
            ..
        } if crate::stdlib::native_collection_method_name_mutates_receiver(name)
            && matches!(receiver.as_ref(), Expr::Call { name, args, .. } if name == "get" && args.len() == 1) =>
        {
            expr_targets_self_field(receiver, facts, field_names)
        }
        Expr::Call {
            receiver: Some(receiver),
            name,
            ..
        } if call_receiver_java_type_with_context(
            Some(receiver.as_ref()),
            facts,
            current_type,
            current_super_type,
            field_names,
            field_types,
            semantic_facts,
        )
        .is_some_and(|ty| crate::stdlib::native_collection_receiver_mutates(&ty, name)) =>
        {
            match receiver.as_ref() {
                Expr::Var(name, _) => is_unshadowed_field_name(facts, field_names, name),
                target => {
                    target_is_this_field(target)
                        || expr_targets_self_field(target, facts, field_names)
                }
            }
        }
        Expr::Call {
            receiver,
            name,
            args,
            ..
        } => args.iter().enumerate().any(|(arg_index, arg)| {
            crate::stdlib::static_collection_argument_mutates(
                receiver.as_deref().and_then(static_receiver_name),
                name,
                args.len(),
                arg_index,
            ) && expr_targets_self_field(arg, facts, field_names)
        }),
        _ => false,
    }
}

fn static_receiver_name(receiver: &Expr) -> Option<&str> {
    match receiver {
        Expr::Var(name, _) => Some(name),
        _ => None,
    }
}

fn analyze_stored_expr(expr: &Expr, facts: &mut MethodUsageFacts, field_name: &str) {
    if let Expr::Var(name, _) = expr {
        record_use(
            facts,
            name,
            BindingUse::StoredInField {
                field_name: field_name.to_string(),
            },
        );
    }
}

pub fn call_argument_boundary_policy(
    receiver: Option<&Expr>,
    name: &str,
    internal_methods: &HashSet<String>,
) -> CallArgumentBoundaryPolicy {
    let boundary = if is_content_read_method(name) {
        CallArgumentBoundary::KnownContentRead
    } else if internal_methods.contains(name)
        && receiver.is_none_or(|receiver| matches!(receiver, Expr::This))
    {
        CallArgumentBoundary::InternalSameType
    } else {
        CallArgumentBoundary::Unknown
    };
    CallArgumentBoundaryPolicy {
        name: name.to_string(),
        boundary,
    }
}

fn constructor_result_boundary_policy(
    resolved: Option<&ResolvedConstructor>,
) -> CallArgumentBoundary {
    if resolved.is_some() {
        CallArgumentBoundary::InternalSameType
    } else {
        CallArgumentBoundary::Unknown
    }
}

fn constructor_argument_boundary_policy(
    current_type: &str,
    resolved: Option<&ResolvedConstructor>,
    arg_index: usize,
) -> CallArgumentBoundary {
    let Some(resolved) = resolved else {
        return CallArgumentBoundary::Unknown;
    };
    if resolved.declaring_type == current_type && resolved.params.get(arg_index).is_some() {
        CallArgumentBoundary::InternalSameType
    } else {
        CallArgumentBoundary::Unknown
    }
}

fn constructor_invocation_boundary_policy_for_expr(
    resolved: Option<&ResolvedConstructor>,
) -> CallArgumentBoundary {
    if resolved.is_some() {
        CallArgumentBoundary::InternalSameType
    } else {
        CallArgumentBoundary::Unknown
    }
}

fn resolved_receiver_call_boundary(
    boundary: CallArgumentBoundary,
    receiver: Option<&Expr>,
    resolved: Option<&ResolvedCall>,
) -> CallArgumentBoundary {
    if boundary != CallArgumentBoundary::Unknown {
        return boundary;
    }
    if matches!(receiver, Some(Expr::Super)) {
        return CallArgumentBoundary::InternalSameType;
    }
    let _ = resolved;
    boundary
}

fn modeled_receiver_call_boundary(
    boundary: CallArgumentBoundary,
    receiver_type: Option<&JavaType>,
    name: &str,
    arg_count: usize,
    semantic_facts: &UsageAnalysisContext<'_>,
    type_env: &TypeEnv,
) -> CallArgumentBoundary {
    if boundary != CallArgumentBoundary::Unknown {
        return boundary;
    }
    let Some(receiver_key) = receiver_type.and_then(|receiver_type| {
        crate::stdlib::external_api_receiver_owner_key(receiver_type, type_env)
    }) else {
        return boundary;
    };
    if semantic_facts
        .external_lookup
        .external_api_effect_for_receiver_with_arity(Some(&receiver_key), name, Some(arg_count))
        .is_some_and(|effect| {
            effect.receiver_mutability == crate::facts::ReceiverMutabilityFact::ReadOnly
        })
    {
        return CallArgumentBoundary::KnownContentRead;
    }
    if crate::external_packs::external_api_effect_for_receiver_with_arity(
        Some(&receiver_key),
        name,
        Some(arg_count),
    )
    .is_some_and(|effect| {
        effect.receiver_mutability == crate::facts::ReceiverMutabilityFact::ReadOnly
    }) {
        return CallArgumentBoundary::KnownContentRead;
    }
    let receiver_simple = receiver_key.rsplit('.').next().unwrap_or(&receiver_key);
    if matches!(
        receiver_simple,
        "Math" | "StrictMath" | "Integer" | "Float" | "Double" | "String" | "Objects"
    ) && crate::stdlib::known_external_method_return_type(Some(&receiver_key), name, arg_count)
        .is_some()
    {
        return CallArgumentBoundary::KnownContentRead;
    }
    boundary
}

fn source_receiver_call_boundary(
    boundary: CallArgumentBoundary,
    receiver_type: Option<&JavaType>,
    semantic_facts: &UsageAnalysisContext<'_>,
) -> CallArgumentBoundary {
    if boundary != CallArgumentBoundary::Unknown {
        return boundary;
    };
    let Some(receiver_name) = receiver_type.and_then(usage_java_type_name) else {
        return boundary;
    };
    if semantic_facts
        .type_capability_overrides
        .iter()
        .any(|capability| {
            capability.provenance == crate::facts::FactProvenance::ParsedSource
                && crate::facts::external_type_name_matches(&capability.type_name, receiver_name)
        })
    {
        return CallArgumentBoundary::KnownContentRead;
    }
    boundary
}

pub fn call_argument_use_boundary_policy(
    name: &str,
    arg_index: usize,
    call_boundary: CallArgumentBoundary,
) -> CallArgumentBoundary {
    if crate::stdlib::is_content_read_argument_method(name, arg_index) {
        CallArgumentBoundary::KnownContentRead
    } else {
        call_boundary
    }
}

// Only the value of the enclosing-instance expression escapes, not every
// binding read while evaluating it. Fields already have storage slots, and
// method/new results have their ordinary return/constructor shape contracts.
fn record_retained_enclosing_instance(expr: &Expr, facts: &mut MethodUsageFacts) {
    match expr {
        Expr::Var(name, _) => record_use(facts, name, BindingUse::RetainedByCall),
        Expr::Cast { expr, .. } => record_retained_enclosing_instance(expr, facts),
        Expr::Ternary { then_expr, else_expr, .. } => {
            record_retained_enclosing_instance(then_expr, facts);
            record_retained_enclosing_instance(else_expr, facts);
        }
        Expr::Binary { op: BinaryOp::Assign, left, right } => {
            record_retained_enclosing_instance(left, facts);
            record_retained_enclosing_instance(right, facts);
        }
        _ => {}
    }
}

fn record_use(facts: &mut MethodUsageFacts, name: &str, usage: BindingUse) {
    facts.record_visible_binding_use(name, usage);
}

fn insert_binding_use_facts(
    facts: &mut MethodUsageFacts,
    name: String,
    binding: Option<BindingId>,
    java_ty: JavaType,
) -> Option<BindingUseFacts> {
    facts.insert_visible_binding_for_scope(name, binding, java_ty)
}

fn restore_binding_use_facts(
    facts: &mut MethodUsageFacts,
    name: String,
    saved: Option<BindingUseFacts>,
) {
    facts.restore_visible_binding_for_scope(name, saved);
}

#[cfg(test)]
mod tests {
    mod source_lambda_identity_contracts {
        use super::*;

        fn original_program() -> Program {
            let parsed=crate::parser::parse_java_source(r#"
                class LambdaSites {
                    static java.util.function.IntSupplier held=()->0;
                    static Read sourceheld=()->0;
                    static java.util.function.IntSupplier factoryheld=factory();
                    static java.util.function.IntSupplier factory() {return ()->0;}
                    static java.util.function.IntSupplier make(boolean choose) {
                        if(choose) {int value=1;return ()->value;}
                        else {int value=2;return ()->value;}
                    }
                    static Apply reference() {return java.lang.Math::abs;}
                    static java.util.function.IntSupplier anonymous() {
                        int value=3;
                        return new java.util.function.IntSupplier() { public int getAsInt() { return value; } };
                    }
                }
                interface Read { int read(); }
                interface Apply { int apply(int x); }
            "#);
            assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
            parsed.program
        }
        fn returned_lambda(block:&Block)->&LambdaBody {
            block.statements.iter().find_map(|stmt|match stmt {
                Stmt::Return(Some(Expr::Lambda{body,..}))=>Some(body),_=>None,
            }).expect("actual original lambda return")
        }
        fn consumed_and_deferred_program() -> (Program, crate::facts::FactSet) {
            let parsed=crate::parser::parse_java_source(r#"
                import java.util.stream.IntStream;
                class StreamSites {
                    static class Cell { int value; }
                    static Cell captured;
                    static int consume() { return IntStream.range(0,1).map(x -> captured.value).sum(); }
                    static java.util.function.IntSupplier deferred() { return () -> captured.value; }
                }
            "#);
            assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
            let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
            assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
            let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.extend_from(resolved.facts);
            (resolved.program,facts)
        }
        fn stream_method<'a>(program:&'a Program,name:&str)->(&'a TypeDecl,&'a crate::java_ir::MethodDecl) {
            let owner=program.types.iter().find(|ty|ty.name=="StreamSites").unwrap();
            let method=owner.members.iter().find_map(|member|match member {
                Member::Method(method)if method.name==name=>Some(method),_=>None,
            }).unwrap();(owner,method)
        }
        fn consumed_stream_lambda(method:&crate::java_ir::MethodDecl)->&LambdaBody {
            let Stmt::Return(Some(Expr::Call{receiver:Some(map),..}))=&method.body.as_ref().unwrap().statements[0]
                else{panic!("actual terminal stream call")};
            let Expr::Call{args,..}=map.as_ref()else{panic!("actual map stage")};
            let Expr::Lambda{body,..}=&args[0]else{panic!("actual source map lambda")};body
        }
        fn assert_actual_consumed_stream_source(program:&Program, owner:&TypeDecl, method:&crate::java_ir::MethodDecl, facts:&crate::facts::FactSet) {
            // Reproduce the real call-graph method context from actual declarations.
            let mut env=usage_type_env(owner,&method.type_params,&method.type_param_bounds);
            for(name,ty)in field_types(owner,program){env.insert_field(name,ty);}
            for param in &method.params {
                env.insert_local(param.name.clone(),param.ty.clone());
                env.insert_local(param.source_name.clone(),param.ty.clone());
            }
            for import in &program.imports {
                if !import.is_static && !import.is_wildcard && let Some(leaf)=import.path.rsplit('.').next() {
                    env.insert_static_type_alias(leaf,import.path.clone());
                }
            }
            let Stmt::Return(Some(terminal))=&method.body.as_ref().unwrap().statements[0]else{panic!("actual original stream terminal")};
            let LambdaBody::Expr(original)=consumed_stream_lambda(method)else{panic!("actual original expression map body")};
            let plan=crate::stream::build_stream_plan(terminal,&env,facts).expect("supported imported IntStream.range source plan");
            let mut count=0;
            plan.visit_consumed_callbacks(&mut |callback,input| {
                let crate::stream::StreamLambdaBody::Expr(actual)=callback.body()else{panic!("actual consumed expression callback")};
                assert!(std::ptr::eq(actual,original.as_ref()),"source callback identity precedes graph marker authority");
                assert_eq!(input.java_ty,JavaType::Primitive(crate::java_ir::PrimitiveType::Int));
                count+=1;
            });
            assert_eq!(count,1,"one original source map callback consumed by sum");
        }
        fn anonymous_method(program:&Program)->(&crate::java_ir::MethodDecl,CallableKey) {
            let (owner, creator)=method(program,"anonymous");
            let Stmt::Return(Some(Expr::New {body:Some(members),..}))=&creator.body.as_ref().unwrap().statements[1]
                else {panic!("actual original anonymous creation")};
            let actual=members.iter().find_map(|member|match member {
                Member::Method(method)=>Some(method),_=>None,
            }).expect("original anonymous method declaration");
            (actual,CallableKey::source_method_for_type(owner,creator))
        }
        fn method<'a>(program:&'a Program,name:&str)->(&'a TypeDecl,&'a crate::java_ir::MethodDecl) {
            let owner=program.types.iter().find(|ty|ty.name=="LambdaSites").unwrap();
            let method=owner.members.iter().find_map(|member|match member {
                Member::Method(method)if method.name==name=>Some(method),_=>None,
            }).unwrap();
            (owner,method)
        }

        #[test]
        fn original_lambda_sites_keep_same_text_and_exact_creator_identity() {
            fn send_sync<T:Send+Sync>(){}
            send_sync::<CallGraph>();
            let program=original_program();
            let graph=build_call_graph_with_facts(&program,&crate::stdlib::rust_stdlib_signature_facts());
            let lease=graph.validate_source_lambda_sites(&program).expect("current immutable original frame");
            let(owner,make)=method(&program,"make");
            let key=CallableKey::source_method_for_type(owner,make);
            let Stmt::If{then_block,else_block:Some(else_block),..}=&make.body.as_ref().unwrap().statements[0]else{panic!("actual source branches")};
            let left=returned_lambda(then_block);let right=returned_lambda(else_block);
            assert_eq!(left,right,"identical text is the negative identity premise");
            let left_key=lease.source_lambda_callable(left,&key).expect("first original source creation");
            let right_key=lease.source_lambda_callable(right,&key).expect("second original source creation");
            assert_ne!(left_key,right_key,"same-text captures have distinct actual synthetic keys");
            assert!(graph.nodes().contains(left_key)&&graph.nodes().contains(right_key));
            assert!(!graph.synthetic_callable_bodies().any(|(actual,_,_)|actual==left_key),"native returned lambda keeps its real source key without a typed callback body payload");
            assert!(!graph.synthetic_callable_bodies().any(|(actual,_,_)|actual==right_key),"native returned lambda keeps its real source key without a typed callback body payload");
            let foreign=CallableKey::source_method("Unrelated",make);
            assert!(lease.source_lambda_callable(left,&foreign).is_none());
            let field=owner.members.iter().find_map(|member|match member{
                Member::Field(field)if field.name=="held"=>Some(field),_=>None,
            }).unwrap();
            let Expr::Lambda{body,..}=field.initializer.as_ref().unwrap()else{panic!("actual field lambda")};
            let creator=CallableKey::FieldInitializer{type_name:JavaOwnerKey::source_type(owner),field_name:field.name.clone()};
            assert!(lease.source_lambda_callable(body,&creator).is_some());
            assert!(lease.source_lambda_callable(body,&key).is_none(),"a method creator cannot borrow field-initializer authority");
            let source_field=owner.members.iter().find_map(|member|match member {
                Member::Field(field)if field.name=="sourceheld"=>Some(field),_=>None,
            }).expect("actual source SAM field");
            let Expr::Lambda{body:source_body,..}=source_field.initializer.as_ref().unwrap()else{panic!("original source SAM lambda")};
            let source_creator=CallableKey::FieldInitializer{type_name:JavaOwnerKey::source_type(owner),field_name:source_field.name.clone()};
            let source_key=lease.source_lambda_callable(source_body,&source_creator).expect("source SAM keeps original source association");
            assert_eq!(graph.nodes().iter().filter(|candidate| matches!(candidate,CallableKey::Lambda{owner,..}if owner.as_ref()==&source_creator)).count(),1,"source contract consumed-set prevents duplicate field registration");
            assert!(graph.edges().iter().any(|edge|edge.callee()==source_key && edge.kind()==CallGraphEdgeKind::CallbackContractEquality));
            assert!(graph.synthetic_callable_bodies().any(|(actual,_,_)|actual==source_key),"source SAM contract publishes its actual typed body payload");
            assert!(!graph.edges().iter().any(|edge|edge.caller()==&source_creator && edge.callee()==source_key),"registering source SAM field does not invoke it");
            let factory_field=owner.members.iter().find_map(|member|match member {
                Member::Field(field)if field.name=="factoryheld"=>Some(field),_=>None,
            }).unwrap();
            let factory_creator=CallableKey::FieldInitializer{type_name:JavaOwnerKey::source_type(owner),field_name:factory_field.name.clone()};
            let(_,factory_method)=method(&program,"factory");
            let factory_key=CallableKey::source_method_for_type(owner,factory_method);
            assert!(graph.edges().iter().any(|edge|edge.caller()==&factory_creator && edge.callee()==&factory_key && edge.kind()==CallGraphEdgeKind::DirectMethodCall),"real initializer factory call stays immediate");

            let (anonymous,anonymous_creator)=anonymous_method(&program);
            let anonymous_key=lease.source_anonymous_method_callable(anonymous,&anonymous_creator).expect("original anonymous method is tied to actual creation creator");
            assert!(matches!(anonymous_key,CallableKey::AnonymousMethod{owner,..}if owner.as_ref()==&anonymous_creator));
            assert!(graph.synthetic_callable_bodies().any(|(actual,_,_)|actual==anonymous_key));
            assert!(lease.source_anonymous_method_callable(anonymous,&key).is_none(),"foreign creator cannot claim anonymous source site");
            let cloned=graph.clone();
            assert!(std::sync::Arc::ptr_eq(&graph.source_lambda_frame.as_ref().unwrap().snapshot,&cloned.source_lambda_frame.as_ref().unwrap().snapshot),"graph clone shares the single source snapshot");
            let cloned_lease=cloned.validate_source_lambda_sites(&program).unwrap();
            assert_eq!(cloned_lease.source_lambda_callable(left,&key),Some(left_key));
            assert!(CallGraph::from_nodes(graph.nodes().iter().cloned()).validate_source_lambda_sites(&program).is_none(),"copied nodes do not mint source identity");
            let (stream_program,facts)=consumed_and_deferred_program();
            let stream_graph=build_call_graph_with_facts(&stream_program,&facts);
            let stream_lease=stream_graph.validate_source_lambda_sites(&stream_program).unwrap();
            let (stream_owner,consume)=stream_method(&stream_program,"consume");
            assert_actual_consumed_stream_source(&stream_program,stream_owner,consume,&facts);
            let consume_key=CallableKey::source_method_for_type(stream_owner,consume);
            let consumed=stream_lease.source_lambda_callable(consumed_stream_lambda(consume),&consume_key).expect("actual consumed source callback");
            let (_,deferred)=stream_method(&stream_program,"deferred");
            let deferred_creator=CallableKey::source_method_for_type(stream_owner,deferred);
            let deferred_key=stream_lease.source_lambda_callable(returned_lambda(deferred.body.as_ref().unwrap()),&deferred_creator).expect("actual returned source lambda");
            for (creator,key) in [(&consume_key,consumed),(&deferred_creator,deferred_key)] {
                assert!(matches!(key,CallableKey::Lambda{owner,..}if owner.as_ref()==creator));
                assert!(stream_graph.edges().iter().any(|edge| edge.caller()==creator && edge.callee()==key && edge.kind()==CallGraphEdgeKind::LambdaBody),"both paths really share the owned LambdaBody topology");
            }
            assert!(stream_graph.is_eager_source_callback_body(consumed),"sum consumes the mapped callback");
            assert!(!stream_graph.is_eager_source_callback_body(deferred_key),"returning a lambda is not execution");

        }

        #[test]
        fn source_lambda_lease_rejects_clones_stale_capture_initializers_and_temporary_adapters() {
            let mut program=original_program();
            let graph=build_call_graph_with_facts(&program,&crate::stdlib::rust_stdlib_signature_facts());
            {
                let lease=graph.validate_source_lambda_sites(&program).unwrap();
                let(owner,make)=method(&program,"make");let creator=CallableKey::source_method_for_type(owner,make);
                let Stmt::If{then_block,..}=&make.body.as_ref().unwrap().statements[0]else{panic!("source if")};
                let body=returned_lambda(then_block);let cloned_body=body.clone();
                assert_eq!(body,&cloned_body);
                assert!(lease.source_lambda_callable(&cloned_body,&creator).is_none(),"structurally equal body clone is not an original site");
                let (anonymous,anonymous_creator)=anonymous_method(&program);
                let cloned_anonymous=anonymous.clone();
                assert_eq!(anonymous,&cloned_anonymous);
                assert!(lease.source_anonymous_method_callable(&cloned_anonymous,&anonymous_creator).is_none(),"equal anonymous method clone has no source identity");
                let temporary=anonymous.clone();
                assert!(lease.source_anonymous_method_callable(&temporary,&anonymous_creator).is_none(),"transient synthetic method is not a published original site");
                let cloned_program=program.clone();
                assert!(graph.validate_source_lambda_sites(&cloned_program).is_none(),"an equal cloned source frame is unprivileged");
                let(ref_owner,reference)=method(&program,"reference");let reference_key=CallableKey::source_method_for_type(ref_owner,reference);
                assert!(graph.synthetic_callable_bodies().any(|(key,_,_)|matches!(key,CallableKey::Lambda{owner,..}if owner.as_ref()==&reference_key)),"the real native method-reference adapter is materialized in the graph");
                assert!(!graph.source_lambda_frame.as_ref().unwrap().callables.values().flatten().any(|(creator,_)|creator==&reference_key),"transformed temporary native adapter has no original LambdaBody site");
                let temporary=LambdaBody::Expr(Box::new(Expr::Literal(Literal::Int(7))));
                assert!(lease.source_lambda_callable(&temporary,&creator).is_none());
            }
            // Keep the original body address/allocation but alter the creator's
            // capture initializer: pointer membership alone would be stale.
            let allocation=program.types.as_ptr();
            let make=program.types[0].members.iter_mut().find_map(|member|match member{
                Member::Method(method)if method.name=="make"=>Some(method),_=>None,
            }).unwrap();
            let Stmt::If{then_block,..}=&mut make.body.as_mut().unwrap().statements[0]else{panic!("source if")};
            let Stmt::VarDecl{initializer:Some(initializer),..}=&mut then_block.statements[0]else{panic!("source capture initializer")};
            *initializer=Expr::Literal(Literal::Int(9));
            assert_eq!(allocation,program.types.as_ptr());
            assert!(graph.validate_source_lambda_sites(&program).is_none(),"in-place capture change invalidates the once-validated source frame");
            let (stream_program,facts)=consumed_and_deferred_program();
            let stream_graph=build_call_graph_with_facts(&stream_program,&facts);
            let(stream_owner,consume)=stream_method(&stream_program,"consume");
            assert_actual_consumed_stream_source(&stream_program,stream_owner,consume,&facts);
            let key=stream_graph.eager_source_callback_bodies.iter().next().expect("positive consumed marker premise");
            assert!(stream_graph.is_eager_source_callback_body(key));
            let copied_nodes=CallGraph::from_nodes(stream_graph.nodes().iter().cloned());
            assert!(!copied_nodes.is_eager_source_callback_body(key),"node copying cannot manufacture execution metadata");
            let mut without_node=stream_graph.clone();without_node.nodes.remove(key);
            assert!(!without_node.is_eager_source_callback_body(key),"a stale marker without actual graph node is declined");

        }
    }

    #[test]
    fn generic_stream_supplier_source_generate_keeps_formal_callback_domain() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.function.Supplier;
            class Stream {
                static <T> T generate(Supplier<T> callback) { return callback.get(); }
                static String run() { return Stream.generate(() -> (String) null); }
            }
        "#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program, &facts, &crate::facts::FactSet::default(),
        );
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        }).unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        assert!(usage.nullable_collection_storage_flows().iter().any(|(from, to)| {
            from == to && from.path == [0]
                && matches!(&from.root, super::NativeCollectionStorageRoot::MethodArgument { call, index: 0 }
                    if call.declaring_type == "Stream" && call.rust_name == "generate")
                && crate::types::optional_element_type(&from.ty).is_some()
        }), "a source generate method retains its emitted formal callback contract: {usage:?}");
    }

    #[test]
    fn generic_stream_supplier_cast_null_result_does_not_treat_unboxing_as_null() {
        let reference = Expr::Cast { origin: Default::default(),
            ty: crate::parser::parse_hierarchy_type("Integer"),
            expr: Box::new(Expr::Literal(Literal::Null)),
        };
        assert!(super::expr_is_null_literal(&reference));
        let unboxing = Expr::Cast { origin: Default::default(),
            ty: JavaType::Primitive(PrimitiveType::Int), expr: Box::new(reference),
        };
        assert!(!super::expr_is_null_literal(&unboxing),
            "unboxing can throw but cannot seed a nullable primitive result");
    }

    #[test]
    fn generic_stream_supplier_nested_results_keep_nominal_and_nullable_domains() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/GenericStreamSupplierContractsProbe.java",
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program, &facts, &crate::facts::FactSet::default(),
        );
        let representations = crate::representation::plan_representations(
            &resolved.program, &semantic.facts,
        );
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program, &representations, &semantic.usage, &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let factory = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Type(ty) if ty.name.ends_with("Factory") => Some(ty),
            _ => None,
        }).unwrap();
        let stream = factory.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "stream" => Some(method),
            _ => None,
        }).unwrap();
        let result = signatures.method_signature(factory, stream).unwrap().return_shape().unwrap();
        let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(
            &result.java_ty, &[0],
        ).unwrap();
        assert!(crate::types::optional_element_type(&child).is_some(),
            "generic default source invocation preserves nullable T: {result:?}");
        let run = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        }).unwrap();
        let signature = signatures.method_signature(owner, run).unwrap();
        let local = |name| signature.locals().iter().find(|local| local.name() == name).unwrap();
        for name in ["first", "supplier", "widened", "expected", "bases"] {
            let shape = local(name).shape();
            let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &shape.java_ty, &[0],
            ).unwrap();
            assert!(crate::types::optional_element_type(&child).is_some(),
                "{name} preserves actual nullable result through source/generic covariance: {shape:?}");
        }
        for name in ["options", "optional_values"] {
            let optional = local(name).shape();
            let actual = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &optional.java_ty, &[0],
            ).unwrap();
            let nominal = crate::slot_shape::RustSlotShape::nominal_child_type_at_path(
                optional.nominal_java_type(), &[0],
            ).unwrap();
            assert_eq!(crate::types::optional_element_type(&actual), Some(nominal),
                "{name}: null Optional reference and a present empty Optional need separate layers: {optional:?}");
        }
        let usage = semantic.usage.source_method_usage(owner, run).unwrap();
        assert!(usage.native_collection_reference_transfers().iter().any(|(from, to)| {
            matches!(&from.root, super::NativeCollectionStorageRoot::Binding(id) if id.name() == "outer")
                && from.path == [0]
                && matches!(&to.root, super::NativeCollectionStorageRoot::Binding(id) if id.name() == "nested")
                && to.path == [0]
        }), "nested Supplier result retains the original callback reference: {usage:?}");
    }

    #[test]
    fn generic_stream_supplier_source_result_reaches_return_and_collected_storage() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/GenericStreamSupplierProbe.java",
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program, &facts, &crate::facts::FactSet::default(),
        );
        let representations = crate::representation::plan_representations(
            &resolved.program, &semantic.facts,
        );
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program, &representations, &semantic.usage, &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let source = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Type(ty) if ty.name.ends_with("Source") => Some(ty),
            _ => None,
        }).unwrap();
        let jumps = source.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "jumps" => Some(method),
            _ => None,
        }).unwrap();
        let result = signatures.method_signature(source, jumps).unwrap().return_shape().unwrap();
        let child = result.sequence_element_type().or_else(||
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&result.java_ty, &[0])
        ).unwrap();
        assert!(crate::types::optional_element_type(&child).is_some(),
            "nullable source invocation must qualify the default method's stream result: {result:?}");
        let usage = semantic.usage.source_method_usage(source, jumps).unwrap();
        assert!(usage.nullable_collection_storage_flows().iter().any(|(from, to)| {
            matches!(&from.root, super::NativeCollectionStorageRoot::Origin(
                super::CollectionArgumentOrigin::MethodReturn(call)) if call.rust_name == "jump")
                && matches!(to.root, super::NativeCollectionStorageRoot::Return)
                && to.path == [0]
        }), "factory must connect actual source result to returned child: {usage:?}");
        let run = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        }).unwrap();
        let signature = signatures.method_signature(owner, run).unwrap();
        for name in ["stream", "values", "returned"] {
            let local = signature.locals().iter().find(|local| local.name() == name).unwrap();
            let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &local.shape().java_ty, &[0],
            ).unwrap();
            assert!(crate::types::optional_element_type(&child).is_some(),
                "{name} must preserve nullable produced values: {local:?}");
            let nominal = crate::slot_shape::RustSlotShape::nominal_child_type_at_path(
                local.shape().nominal_java_type(), &[0],
            ).unwrap();
            assert!(crate::types::optional_element_type(&nominal).is_none(),
                "solver nullability must preserve nominal Value: {local:?}");
        }
    }

    #[test]
    fn generic_stream_supplier_result_and_supplier_presence_have_distinct_domains() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.List;
            import java.util.function.Supplier;
            import java.util.stream.Stream;
            import java.util.stream.Collectors;
            class SupplierDomains {
                static String nullable() { return null; }
                static void run() {
                    Supplier<String> supplier = SupplierDomains::nullable;
                    Stream<String> generated = Stream.generate(supplier);
                    List<String> values = generated.limit(2).collect(Collectors.toList());
                    Supplier<String> absent = null;
                    Stream<String> required = Stream.generate(absent);
                    Stream<String> lambda = Stream.generate(() -> (String) null);
                    Stream<String> nestedCast = Stream.generate(() -> (String) (Object) null);
                    List<String> direct = Stream.generate(SupplierDomains::nullable).limit(2).collect(Collectors.toList());
                    Object[] array = Stream.generate(SupplierDomains::nullable).limit(2).toArray();
                    Supplier<java.util.Optional<String>> optional = () -> java.util.Optional.empty();
                    Stream<java.util.Optional<String>> genuine = Stream.generate(optional);
                }
            }
        "#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program, &facts, &crate::facts::FactSet::default(),
        );
        let representations = crate::representation::plan_representations(
            &resolved.program, &semantic.facts,
        );
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program, &representations, &semantic.usage, &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        }).unwrap();
        let signature = signatures.method_signature(owner, method).unwrap();
        let local = |name| signature.locals().iter().find(|local| local.name() == name).unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        for name in ["lambda", "nested_cast"] {
            assert!(usage.nullable_collection_storage_flows().iter().any(|(from, to)| {
                from == to && from.path == [0]
                    && matches!(&from.root, super::NativeCollectionStorageRoot::Binding(id) if id.name() == name)
                    && crate::types::optional_element_type(&from.ty).is_some()
            }), "{name} callback's null seed must belong to produced storage, not an external formal: {usage:?}");
        }
        for name in ["supplier", "generated", "values", "lambda", "nested_cast", "direct", "array"] {
            let shape = local(name).shape();
            let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &shape.java_ty, &[0],
            ).unwrap();
            assert!(crate::types::optional_element_type(&child).is_some(),
                "{name} must carry the nullable produced value: {shape:?}");
        }
        assert!(local("absent").shape().optional_element_type().is_some());
        assert!(local("required").shape().optional_element_type().is_none(),
            "generate checks Supplier presence rather than returning a nullable stream");
        let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(
            &local("required").shape().java_ty, &[0],
        ).unwrap();
        assert!(crate::types::optional_element_type(&child).is_none(),
            "a null Supplier root must not seed its uninvoked result domain: {child:?}");
        let nominal = crate::slot_shape::RustSlotShape::nominal_child_type_at_path(
            local("genuine").shape().nominal_java_type(), &[0],
        ).unwrap();
        assert_eq!(nominal, crate::parser::parse_hierarchy_type("java.util.Optional<String>"),
            "genuine Optional result remains the original nominal instantiation");
        let genuine = crate::slot_shape::RustSlotShape::native_child_type_at_path(
            &local("genuine").shape().java_ty, &[0],
        ).unwrap();
        let mut genuine = crate::slot_shape::RustSlotShape::for_storage(genuine);
        genuine.retain_nominal_java_type(&nominal);
        assert!(!crate::shape_projection::has_synthetic_outer_optional(&genuine),
            "a present Optional.empty result alone must not introduce a nullable reference layer: {genuine:?}");
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        assert!(usage.nullable_collection_storage_flows().iter().any(|(from, to)| {
            matches!(&from.root, super::NativeCollectionStorageRoot::Binding(id) if id.name() == "supplier")
                && from.path == [0]
                && matches!(&to.root, super::NativeCollectionStorageRoot::Binding(id) if id.name() == "generated")
                && to.path == [0]
        }), "stored Supplier result must reach the stream child: {usage:?}");
        assert!(!usage.nullable_collection_storage_flows().iter().any(|(from, to)| {
            matches!(&from.root, super::NativeCollectionStorageRoot::Binding(id) if id.name() == "absent")
                && from.path.is_empty()
                && matches!(&to.root, super::NativeCollectionStorageRoot::Binding(id) if id.name() == "required")
                && to.path == [0]
        }), "Supplier root presence never becomes a produced-value flow");
    }

    #[test]
    fn native_sam_collection_routes_join_nullable_inputs_in_original_storage() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/NativeSamCollectionDescriptorProbe.java",
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program, &facts, &crate::facts::FactSet::default(),
        );
        let representations = crate::representation::plan_representations(
            &resolved.program, &semantic.facts,
        );
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program, &representations, &semantic.usage, &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        }).unwrap();
        let signature = signatures.method_signature(owner, method).unwrap();
        for (name, path) in [
            ("values", vec![0, 1]), ("cursor", vec![0, 1]), ("map", vec![1, 1]),
            ("iterator", vec![0, 1]), ("escaped", vec![1]),
        ] {
            let local = signature.locals().iter().find(|local| local.name() == name).unwrap();
            let input = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &local.shape().java_ty, &path,
            ).unwrap();
            assert!(crate::types::optional_element_type(&input).is_some(),
                "{name}{path:?} must admit null before entering the stored callback: {local:?}");
            let nominal = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                local.shape().nominal_java_type(), &path,
            ).unwrap();
            assert!(crate::types::optional_element_type(&nominal).is_none(),
                "{name}{path:?} must still select the Java Integer descriptor: {local:?}");
            let callback_path = &path[..path.len() - 1];
            let callback = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &local.shape().java_ty, callback_path,
            ).unwrap();
            assert!(crate::types::optional_element_type(&callback).is_none(),
                "nullable callback input must not invent a nullable facade: {local:?}");
        }
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        for (producer, producer_path, consumer) in [
            ("values", vec![0], "cursor"), ("map", vec![1], "iterator"),
        ] {
            assert!(usage.native_collection_reference_transfers().iter().any(|(source, target)| {
                matches!(&source.root, super::NativeCollectionStorageRoot::Binding(id)
                    if id.name() == producer) && source.path == producer_path
                    && matches!(&target.root, super::NativeCollectionStorageRoot::Binding(id)
                        if id.name() == consumer) && target.path == [0]
            }), "canonical callback ABI must join {producer} with {consumer}: {:?}",
                usage.native_collection_reference_transfers());
        }
    }

    #[test]
    fn native_sam_inline_map_value_cursor_reads_keep_backing_domain() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.Map;
            import java.util.HashMap;
            import java.util.function.ToIntFunction;
            class InlineCallbackView {
                static int run() {
                    Map<String, ToIntFunction<Integer>> map = new HashMap<>();
                    map.put("key", value -> value == null ? -100 : value);
                    return map.values().iterator().next().applyAsInt(null);
                }
            }
        "#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program, &facts, &crate::facts::FactSet::default(),
        );
        let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program, &representations, &semantic.usage, &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        }).unwrap();
        let signature = signatures.method_signature(owner, method).unwrap();
        let map = signature.locals().iter().find(|local| local.name() == "map").unwrap();
        let input = crate::slot_shape::RustSlotShape::native_child_type_at_path(
            &map.shape().java_ty, &[1, 0],
        ).unwrap();
        assert!(crate::types::optional_element_type(&input).is_some(),
            "inline cursor invocation must qualify the map-stored lambda input: {map:?}");
    }

    #[test]
    fn source_reference_result_unboxing_respects_qualified_platform_owner_and_source_shadow() {
        let parsed = crate::parser::parse_java_source(
            "class Integer {} class UserResult { static Integer value() { return null; } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let parse = crate::parser::parse_hierarchy_type;
        let target = parse("int");
        let types = crate::types::TypeEnv::new();
        assert!(!super::reference_result_may_unbox(
            &parse("Integer"), Some(&target), &types, &resolved.facts,
        ));
        assert!(super::reference_result_may_unbox(
            &parse("java.lang.Integer"), Some(&target), &types, &resolved.facts,
        ));
        assert!(!super::reference_result_may_unbox(
            &parse("user.Integer"), Some(&target), &types, &crate::facts::FactSet::default(),
        ));
    }

    #[test]
    fn array_view_sync_requirement_flows_from_view_to_backing_only() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/corpus/csv/ArrayViewDomainContracts.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &crate::facts::FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let method = |name| {
            owner
                .members
                .iter()
                .find_map(|member| match member {
                    crate::java_ir::Member::Method(method) if method.name == name => Some(method),
                    _ => None,
                })
                .unwrap()
        };
        let view = signatures
            .method_signature(owner, method("view"))
            .unwrap()
            .return_shape()
            .unwrap();
        assert!(
            !view.native_allocation.sync(),
            "local view must not inherit backing domain: {view:?}"
        );
        let consume = signatures
            .method_signature(owner, method("consume"))
            .unwrap();
        assert!(
            !consume.params()[0].shape().native_allocation.sync(),
            "{consume:?}"
        );
        assert!(
            signatures
                .required_field_shape("ArrayViewDomainContracts", "data")
                .native_allocation
                .sync()
        );
        assert!(
            signatures
                .required_field_shape("ArrayViewDomainContracts", "kept")
                .native_allocation
                .sync()
        );
        let keep = signatures.method_signature(owner, method("keep")).unwrap();
        assert!(
            keep.params()[0].shape().native_allocation.sync(),
            "retained synchronized view requires synchronized backing: {keep:?}"
        );
    }
    #[test]
    fn erased_array_list_factory_keeps_native_obligations_off_object_storage() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/corpus/csv/ErasedArrayListViewContracts.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &crate::facts::FactSet::default(),
        );
        let owner = resolved
            .program
            .types
            .iter()
            .find(|owner| owner.name == "ErasedArrayListViewContracts")
            .unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) if method.name == "view" => Some(method),
                _ => None,
            })
            .unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        assert!(
            usage
                .native_collection_retention_requirements()
                .iter()
                .all(|requirement| !requirement.path.is_empty()
                    || !crate::shape_projection::java_type_is_erased_object_storage(
                        &requirement.ty
                    )),
            "{usage:#?}"
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let signature = signatures.method_signature(owner, method).unwrap();
        // Object owns a synchronized erased header, not an array payload
        // allocation. Keep the collection-retention separation above, and
        // verify the complete physical ABI rather than rejecting header-domain
        // metadata. The unchanged JVM/Rust list callback fixture exercises
        // aliasing and reentry through this exact parameter.
        let parameter = signature.params()[0].shape();
        assert!(parameter.native_allocation.sync(), "{parameter:#?}");
        assert!(!parameter.native_allocation.interior_mutable(), "{parameter:#?}");
        assert!(parameter.nested_native_allocations.is_empty(), "{parameter:#?}");
        let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            parameter, &semantic.facts, &representations,
        );
        assert_eq!(crate::emit::emit_type(&rendered), "Option<JavaSyncErasedReference>");
        let result = signature.return_shape().unwrap();
        let child =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&result.java_ty, &[0])
                .unwrap();
        assert!(
            crate::types::optional_element_type(&child).is_some(),
            "{result:#?}"
        );
    }

    #[test]
    fn inline_array_list_iterator_retains_its_nullable_element_contract() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/corpus/csv/ErasedIterableCastContracts.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &crate::facts::FactSet::default(),
        );
        let owner = resolved.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Type(ty) if ty.name.ends_with("Rows") => Some(ty),
                _ => None,
            })
            .unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) if method.name == "iterator" => Some(method),
                _ => None,
            })
            .unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        assert!(
            !usage.nullable_collection_storage_flows.is_empty(),
            "{usage:#?}"
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let shape = signatures
            .method_signature(owner, method)
            .unwrap()
            .return_shape()
            .unwrap();
        let child =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&shape.java_ty, &[0])
                .unwrap();
        assert!(
            crate::types::optional_element_type(&child).is_some(),
            "{shape:#?}; flows={:#?}",
            usage.nullable_collection_storage_flows
        );
    }
    #[test]
    fn exact_method_inventory_and_lookup_keep_overloaded_bodies_distinct() {
        let parsed = crate::parser::parse_java_source(
            "class Overloaded { int state; int value() { return state; } int value(int x) { state = x; return state; } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = super::analyze_usage_with_facts(&resolved.program, &resolved.facts);
        assert_eq!(usage.method_entries().count(), 2);
        assert_eq!(usage.method_usages().count(), 2);
        assert!(
            !usage
                .current_rust_method_usage("Overloaded", "value")
                .unwrap()
                .mutates_self()
        );
        assert!(
            usage
                .method_entries()
                .any(|(key, body)| key.method_name() != "value" && body.mutates_self())
        );
    }

    #[test]
    fn anonymous_sibling_calls_keep_identity_and_exception_edges() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/corpus/numbers/AnonymousHelperCallProbe.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let graph = super::build_call_graph_with_facts(&resolved.program, &resolved.facts);
        let helper = graph
            .anonymous_methods()
            .iter()
            .find(|(_, method)| method.name == "helper")
            .unwrap()
            .0;
        let getter = graph
            .anonymous_methods()
            .iter()
            .find(|(_, method)| method.name == "get")
            .unwrap()
            .0;
        assert!(
            graph
                .edges()
                .iter()
                .any(|edge| edge.caller() == getter && edge.callee() == helper),
            "{:?}",
            graph.edges()
        );
        let plan = crate::exception_plan::plan_program_fallibility(
            &resolved.program,
            &graph,
            &resolved.facts,
        );
        assert!(plan.returns_result(helper));
        assert!(plan.returns_result(getter));
        assert!(!plan.returns_result(&super::CallableKey::method_identity(
            "AnonymousHelperCallProbe",
            "make"
        )));
    }

    #[test]
    fn source_function_varargs_edges_take_precedence_over_the_native_sam() {
        let base = crate::parser::parse_java_source(
            "package functions; public abstract class Function { public abstract double apply(double... values); }",
        );
        let caller = crate::parser::parse_java_source(r#"
            package calls;
            import functions.Function;
            class Caller {
                static double applyNull(Function function) { return function.apply((double[]) null); }
                static double applyEmpty(Function function) { return function.apply(); }
                static String stock(java.util.function.Function<String, String> function) {
                    return function.apply("stock");
                }
            }
            class Concrete extends Function {
                public double apply(double... values) { return values[0]; }
            }
        "#);
        assert!(!base.diagnostics.has_errors() && !caller.diagnostics.has_errors());
        let mut program = caller.program;
        crate::merge_program_context(&mut program, base.program);
        let resolved = crate::resolve::resolve_program(&program, caller.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let program = &resolved.program;
        let caller = program.types.iter().find(|ty| ty.name == "Caller").unwrap();
        let source_method = |name| {
            caller.members.iter().find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            }).unwrap()
        };
        let graph = build_call_graph_with_facts(program, &resolved.facts);
        let plan = crate::exception_plan::plan_program_fallibility(program, &graph, &resolved.facts);
        let declaration = program.types.iter().find(|ty| ty.name == "Function").unwrap();
        let apply = declaration.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "apply" => Some(method),
            _ => None,
        }).unwrap();
        let selected = CallableKey::source_method_for_type(declaration, apply);
        for name in ["applyNull", "applyEmpty"] {
            let method = source_method(name);
            let [Stmt::Return(Some(Expr::Call { resolved: Some(call), .. }))] = method.body.as_ref().unwrap().statements.as_slice() else {
                panic!("{name} requires a resolved call");
            };
            assert!(crate::java_signature::resolved_source_method_decl(program, &caller.name, call)
                .is_some_and(|(owner, method)| CallableKey::source_method_for_type(owner, method) == selected));
            let caller = CallableKey::source_method_for_type(caller, method);
            assert!(graph.edges().iter().any(|edge| {
                edge.caller() == &caller && edge.callee() == &selected
                    && edge.kind() == CallGraphEdgeKind::DirectMethodCall
            }), "{name}: {:?}", graph.edges());
            assert!(plan.returns_result(&caller), "{name}");
        }
        let stock = CallableKey::source_method_for_type(caller, source_method("stock"));
        assert!(graph.edges().iter().any(|edge| {
            edge.caller() == &stock
                && edge.callee().external_method_parts().is_some_and(|(owner, method, arity)| {
                    owner == Some("java.util.function.Function") && method == "apply_result" && arity == 1
                })
        }), "{:?}", graph.edges());
    }

    #[test]
    fn constructed_mapped_receiver_retains_external_callee_identity() {
        let packs = crate::external_packs::parse_external_pack_manifest(
            "external-pack dep.value dep.Value rust-crate-mapping mapped target=value_runtime\nexternal-pack-constructor dep.value dep.Value 1 mapped rust-type=Value rust=new\nexternal-pack-api dep.value dep.Value read mapped getter read-only definitely-non-null args=0 return=int rust=read rust-result=true\n",
        );
        assert!(!packs.diagnostics().has_errors());
        let parsed = crate::parser::parse_java_source(
            "import dep.Value; class Probe { static int run() { return new Value(1).read(); } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = resolved.facts.clone();
        facts.extend_from(packs.facts().clone());
        let graph = super::build_call_graph_with_facts(&resolved.program, &facts);
        assert!(
            graph
                .edges()
                .iter()
                .any(|edge| edge.callee().external_method_parts().is_some_and(
                    |(owner, name, arity)| owner
                        .is_some_and(|owner| owner == "dep.Value" || owner == "Value")
                        && name == "read"
                        && arity == 0
                )),
            "{:?}",
            graph.edges()
        );
    }

    use super::*;
    use crate::binding_id::BindingKind;
    use crate::facts::{
        BorrowSource, BorrowedReturnRecovery, CallableKey as FactCallableKey, FacadeAbiFact,
        FacadeSlot, FactProvenance, ReceiverAbi, ResultAbi, Staticness,
    };
    use crate::java_ir::{PrimitiveType, TypeKind};

    #[test]
    fn native_bifunction_nullable_result_survives_other_callback_scopes() {
        let parsed = crate::parser::parse_java_source(include_str!("../tests/corpus/commons-sweep/NativeNullableSamProbe.java"));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut builtins = crate::stdlib::rust_stdlib_signature_facts();
        builtins.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &builtins, &FactSet::default());
        let integer = crate::parser::parse_hierarchy_type("Integer");
        let abi = semantic.facts.facade_abi_for_external_call("CharSequence", "subSequence", 2, &[integer.clone(), integer.clone()]).unwrap();
        assert!(matches!(abi.return_slot, crate::facts::FacadeSlot::Optional(_)), "{abi:?}");
        let mut types = TypeEnv::new();
        types.insert_local("chars", crate::parser::parse_hierarchy_type("CharSequence"));
        let symbols = crate::resolve::source_symbols_from_program(&resolved.program);
        let adapter = crate::resolve::native_method_reference_lambda_with_receiver(
            "chars", None, "subSequence", &[integer.clone(), integer], &symbols, &types,
            &semantic.facts, &semantic.facts.external_lookup_index(),
        );
        assert!(adapter.is_some(), "selected native ABI was dropped before building its typed invocation: {abi:?}");
        let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(&resolved.program, &representations, &semantic.usage, &semantic.facts);
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method), _ => None,
        }).unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        let signature = signatures.method_signature(owner, method).unwrap();
        let slice = signature.locals().iter().find(|local| local.name() == "slice").unwrap();
        let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(&slice.shape().java_ty, &[2]).unwrap();
        let flows: Vec<_> = usage.nullable_collection_storage_flows.iter().filter(|(a,b)| [a,b].iter().any(|s|
            matches!(&s.root, NativeCollectionStorageRoot::Binding(id) if id.name() == "slice"))).collect();
        assert!(crate::types::optional_element_type(&child).is_some(), "{slice:?}\n{flows:?}\narg0={:?}\narg1={:?}",
            usage.current_visible_binding_facts_for_name("__java_reference_arg_0"),
            usage.current_visible_binding_facts_for_name("__java_reference_arg_1"));
    }

    #[test]
    fn native_method_reference_nullable_result_qualifies_sam_child() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.function.Supplier;
            class Callback {
                static Supplier<String> text(Appendable value) { return value::toString; }
            }
        "#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut builtins = crate::stdlib::rust_stdlib_signature_facts();
        builtins.extend_from(resolved.facts.clone());
        let usage = analyze_usage_with_facts(&resolved.program, &builtins);
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "text" => Some(method), _ => None,
        }).unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert!(facts.nullable_collection_storage_flows.iter().any(|(source, target)| {
            matches!(source.root, NativeCollectionStorageRoot::Return)
                && source.path == [0] && target.path == [0]
                && crate::types::optional_element_type(&source.ty).is_some()
        }), "{:?}", facts.nullable_collection_storage_flows);
    }

    #[test]
    fn escaping_native_method_reference_keeps_nullable_result_in_local_signature() {
        let parsed = crate::parser::parse_java_source(include_str!("../tests/corpus/commons-sweep/AppendableNullableCallbackProbe.java"));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut builtins = crate::stdlib::rust_stdlib_signature_facts();
        builtins.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &builtins, &FactSet::default());
        let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(&resolved.program, &representations, &semantic.usage, &semantic.facts);
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method), _ => None,
        }).unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        let signature = signatures.method_signature(owner, method).unwrap();
        let later = signature.locals().iter().find(|local| local.name() == "later").unwrap();
        let child = crate::slot_shape::RustSlotShape::native_child_type_at_path(&later.shape().java_ty, &[0]).unwrap();
        assert!(crate::types::optional_element_type(&child).is_some(), "{later:?}\n{:?}", usage.nullable_collection_storage_flows);
    }

    #[test]
    fn native_retained_inputs_do_not_alias_nullability_or_source_shadowing() {
        for source_shadow in [false, true] {
            let declaration = if source_shadow {
                "static class Pattern { static Pattern compile(String text) { return new Pattern(); } Matcher matcher(CharSequence input) { return null; } }"
            } else { "" };
            let source = format!("import java.util.regex.*; class Audit {{ {declaration} static Matcher retain(CharSequence input) {{ Matcher result = Pattern.compile(\".\").matcher(input); return result; }} }}");
            let parsed = crate::parser::parse_java_source(&source);
            let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
            let mut builtins = crate::stdlib::rust_stdlib_signature_facts();
            builtins.extend_from(resolved.facts.clone());
            let usage = analyze_usage_with_facts(&resolved.program, &builtins);
            let owner = &resolved.program.types[0];
            let method = owner.members.iter().find_map(|member| match member {
                Member::Method(method) if method.name == "retain" => Some(method), _ => None,
            }).unwrap();
            let facts = usage.source_method_usage(owner, method).unwrap();
            assert_eq!(facts.native_retained_input_domains.len(), usize::from(!source_shadow));
            if source_shadow { continue; }
            let (input, result, input_native, result_native) = &facts.native_retained_input_domains[0];
            assert!(*input_native && *result_native);
            assert!(matches!(&input.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "input"));
            assert!(matches!(&result.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "result"));
            assert!(!facts.nullable_collection_storage_flows.iter().any(|(a,b)| (a == input && b == result) || (a == result && b == input)));
            assert!(!facts.native_collection_storage_flows.iter().any(|(a,b)| (a == input && b == result) || (a == result && b == input)));
        }
    }

    #[test]
    fn direct_native_append_parameters_require_original_sequence_owners() {
        let parsed = crate::parser::parse_java_source(include_str!("../tests/corpus/commons-sweep/SequenceAppendOracle.java"));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method), _ => None,
        }).unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        assert!(usage.native_value_allocation_requirements.iter().any(|(slot, placement)| {
            matches!(&slot.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "value") && placement.shared()
        }), "{:?}", usage.native_value_allocation_requirements);
    }

    #[test]
    fn native_retained_inputs_keep_nominal_source_placement_distinct() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.regex.*;
            class Audit {
                static class CharSequence implements java.lang.CharSequence {
                    String value;
                    CharSequence(String text) { value = text; }
                    public int length() { return value.length(); }
                    public char charAt(int index) { return value.charAt(index); }
                    public java.lang.CharSequence subSequence(int a, int b) { return value.subSequence(a, b); }
                }
                static Matcher keep(CharSequence input) { return Pattern.compile(".").matcher(input); }
            }
        "#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut builtins = crate::stdlib::rust_stdlib_signature_facts();
        builtins.extend_from(resolved.facts.clone());
        let usage = analyze_usage_with_facts(&resolved.program, &builtins);
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "keep" => Some(method), _ => None,
        }).unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert_eq!(facts.native_retained_input_domains.len(), 1);
        let (_, _, input_native, result_native) = &facts.native_retained_input_domains[0];
        assert!(!input_native && *result_native, "{:?}", facts.native_retained_input_domains);
    }

    #[test]
    fn unmodifiable_native_views_retain_policy_without_other_alias_requirements() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.*;
            class Views {
                static void run() {
                    List<String> source = new ArrayList<String>();
                    List<String> view = Collections.unmodifiableList(source);
                }
            }
            "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        for name in ["source", "view"] {
            assert!(facts.native_collection_retention_requirements().iter().any(|slot|
                slot.path.is_empty()
                    && matches!(&slot.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == name)
            ), "{name}");
        }
        assert!(facts.native_collection_storage_flows().iter().any(|(source, target)|
            matches!(&source.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "source")
                && matches!(&target.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "view")
        ));
    }

    #[test]
    fn nested_assignment_rows_retain_exact_original_storage_prefixes() {
        let source=r#"class SelectedRows {
            static int[][] field;
            static int[][] supply(){return field;}
            static int compound(int[][] matrix,int i,int j,int value){return matrix[i][j]+=value;}
            static int plain(int[][] matrix,int i,int j,int value){return matrix[i][j]=value;}
            static int deeper(int[][][] matrix,int i,int j,int k,int value){return matrix[i][j][k]+=value;}
            static int fieldUse(){return field[0][0]+=1;}
            static int returnUse(){return supply()[0][0]+=1;}
            static int cell(int[] matrix,int i,int value){return matrix[i]+=value;}
            static int erased(Object value){return ((int[][])value)[0][0]+=1;}
            static int erasedArray(Object[] value){return ((int[][])value)[0][0]+=1;}
            static <T> int generic(T value){return ((int[][])value)[0][0]+=1;}
        }"#;
        let parsed=crate::parser::parse_java_source(source);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let usage=analyze_usage_with_facts(&resolved.program,&resolved.facts);
        let owner=&resolved.program.types[0];
        for method in owner.members.iter().filter_map(|member|if let Member::Method(method) =member{Some(method)}else{None}) {
            let facts=usage.source_method_usage(owner,method).unwrap();
            let rows=facts.native_collection_retention_requirements();
            match method.name.as_str() {
                "compound"|"plain"|"deeper"=>{
                    let binding=facts.binding_facts_for_param(&method.params[0]).unwrap().binding().unwrap();
                    assert!(rows.iter().any(|slot|slot.path==[0] && matches!(&slot.root,NativeCollectionStorageRoot::Binding(actual) if actual==binding)
                        && matches!(&slot.ty,JavaType::Array(_))),"actual selected row binding/path: {rows:?}");
                    if method.name=="deeper" {assert!(rows.iter().any(|slot|slot.path==[0,0] && matches!(&slot.root,NativeCollectionStorageRoot::Binding(actual) if actual==binding)),"all original selected row prefixes: {rows:?}");}
                    assert!(rows.iter().all(|slot|!slot.path.is_empty()),"no gratuitous outer-root demand: {rows:?}");
                }
                "fieldUse"=>assert!(rows.iter().any(|slot|slot.path==[0] && matches!(&slot.root,NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field{owner:actual,name}) if actual==&owner.name && name=="field"))),
                "returnUse"=>assert!(rows.iter().any(|slot|slot.path==[0] && matches!(&slot.root,NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call)) if call.rust_name=="supply" && call.declaring_type==owner.name))),
                "cell"=>assert!(rows.is_empty(),"a primitive cell is not a selected Java row: {rows:?}"),
                "erased"|"erasedArray"|"generic"=>assert!(rows.iter().all(|slot|slot.path.is_empty()),"an operation-view cast must not manufacture structural row paths beneath Object/T: {rows:?}"),
                _=>{}
            }
        }
    }

    #[test]
    fn native_container_queries_require_carriers_without_alias_or_value_flow() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.*;
            class Queries {
                static boolean probe(List<Set<String>> values, Set<String> needle) {
                    return values.contains(needle);
                }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(m) => Some(m),
                _ => None,
            })
            .unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert!(facts.native_collection_storage_flows().is_empty());
        assert!(facts.nullable_collection_storage_flows().is_empty());
        assert!(facts.native_collection_reference_transfers().is_empty());
        assert!(
            facts
                .native_collection_retention_requirements()
                .iter()
                .any(|slot| slot.path == [0])
        );
        assert!(
            facts
                .native_collection_retention_requirements()
                .iter()
                .any(|slot| slot.path.is_empty())
        );
    }

    #[test]
    fn native_container_boundary_flow_does_not_capture_a_source_set() {
        let parsed = crate::parser::parse_java_source(
            r#"
            class Set<T> {}
            class SourceTransfers {
                static Set<String> pass(Set<String> value) { return value; }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "SourceTransfers")
            .unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(m) => Some(m),
                _ => None,
            })
            .unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert!(facts.native_collection_storage_flows().is_empty());
        assert!(facts.native_collection_retention_requirements().is_empty());
        assert!(facts.native_collection_reference_transfers().is_empty());
    }

    #[test]
    fn source_functional_array_domains_connect_parameters_and_returns() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/corpus/statistics/FunctionalArrayDomainProbe.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "retain" => Some(method),
                _ => None,
            })
            .unwrap();
        let facts = usage.source_method_usage(owner, method).unwrap();
        assert!(
            facts
                .native_collection_storage_flows()
                .iter()
                .any(|(source, target)| {
                    source.path == [0]
                        && matches!(
                            target.root,
                            NativeCollectionStorageRoot::MethodArgument { index: 0, .. }
                        )
                }),
            "{facts:#?}"
        );
        assert!(
            facts
                .native_collection_storage_flows()
                .iter()
                .any(|(source, target)| {
                    target.path == [1]
                        && matches!(
                            source.root,
                            NativeCollectionStorageRoot::Origin(
                                CollectionArgumentOrigin::MethodReturn(_)
                            )
                        )
                }),
            "{facts:#?}"
        );
    }

    #[test]
    fn native_container_references_transfer_across_children_and_source_boundaries() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.*;
            class Receiver { Receiver(Set<String> values) {} }
            class Transfers {
                static Set<String> pass(Set<String> value) { return value; }
                static void send(Map<String, Set<String>> values) {
                    Set<String> child = values.get("key");
                    new Receiver(child);
                    pass(child);
                }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Transfers")
            .unwrap();
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            let facts = usage.source_method_usage(owner, method).unwrap();
            let flows = facts.native_collection_storage_flows();
            let transfers = facts.native_collection_reference_transfers();
            if method.name == "pass" {
                assert!(
                    transfers.iter().any(|(_, target)| matches!(
                        target.root,
                        NativeCollectionStorageRoot::Return
                    ))
                );
            } else {
                assert!(
                    flows
                        .iter()
                        .any(|(source, target)| source.path == [1] && target.path.is_empty())
                );
                assert!(transfers.iter().any(|(_, target)| matches!(
                    target.root,
                    NativeCollectionStorageRoot::ConstructorArgument { index: 0, .. }
                )));
                assert!(transfers.iter().any(|(_, target)| matches!(
                    target.root,
                    NativeCollectionStorageRoot::MethodArgument { index: 0, .. }
                )));
            }
        }
    }

    #[test]
    fn native_entry_storage_projects_backing_children_but_not_unknown_or_rebound_entries() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.*;
            class EntryFlows {
                static void read(Map<String, List<String>> map) {
                    for (Map.Entry<String, List<String>> entry : map.entrySet()) {
                        List<String> alias = entry.getValue(); Iterable<String> retained = alias;
                    }
                }
                static void unknown(Map.Entry<String, List<String>> entry) {
                    List<String> alias = entry.getValue(); Iterable<String> retained = alias;
                }
                static void rebound(Map<String, List<String>> map, Map.Entry<String, List<String>> replacement) {
                    for (Map.Entry<String, List<String>> entry : map.entrySet()) {
                        entry = replacement;
                        List<String> alias = entry.getValue(); Iterable<String> retained = alias;
                    }
                }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let owner = &resolved.program.types[0];
        for method in owner.members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        }) {
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            if method.name == "read" {
                assert_eq!(usage.native_map_entry_backing_storage.len(), 1);
                assert!(usage.native_collection_storage_flows.iter().any(|(source, target)|
                    source.path == vec![1] && target.path.is_empty()
                    && matches!(&source.root, NativeCollectionStorageRoot::Binding(id) if id.name() == "map")
                    && matches!(&target.root, NativeCollectionStorageRoot::Binding(id) if id.name() == "alias")));
            } else {
                assert!(
                    usage.native_map_entry_backing_storage.is_empty(),
                    "{}",
                    method.name
                );
            }
        }
    }

    #[test]
    fn stored_native_values_link_checked_effects_only_at_callback_invocation() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.IntSupplier;
class InlineValues {
    static IntSupplier stored;
    static int invoke(IntSupplier callback) { return callback.getAsInt(); }
    static int unused(IntSupplier callback) { return 1; }
    static int run() { return unused(stored) + invoke(stored); }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let callbacks =
            crate::source_callbacks::SourceCallbackPlan::build(&resolved.program, &resolved.facts);
        let graph =
            build_call_graph_with_source_callbacks(&resolved.program, &resolved.facts, &callbacks);
        let owner = &resolved.program.types[0];
        let method_key = |name: &str| {
            let method = owner
                .members
                .iter()
                .find_map(|member| match member {
                    Member::Method(method) if method.name == name => Some(method),
                    _ => None,
                })
                .unwrap();
            CallableKey::source_method_for_type(owner, method)
        };
        let formal = CallableKey::CallbackParameter {
            owner: Box::new(method_key("invoke")),
            index: 0,
        };
        assert!(
            graph.edges().iter().any(|edge| {
                edge.caller() == &formal
                    && edge
                        .callee()
                        .external_method_parts()
                        .is_some_and(|(_, method, arity)| method == "getAsInt_result" && arity == 0)
            }),
            "{graph:#?}"
        );
        assert!(
            graph
                .edges()
                .iter()
                .any(|edge| { edge.caller() == &method_key("invoke") && edge.callee() == &formal }),
            "{graph:#?}"
        );
        assert!(
            !graph.edges().iter().any(|edge| {
                edge.caller() == &method_key("unused")
                    && matches!(edge.callee(), CallableKey::CallbackParameter { .. })
            }),
            "{graph:#?}"
        );
    }

    #[test]
    fn try_resource_implicit_close_has_selected_source_effect_edge() {
        let parsed = crate::parser::parse_java_source(r#"
class Resource implements AutoCloseable {
    public void close() { throw new IllegalStateException("close"); }
}
class Cleanup {
    static void close() {}
    static void release(Resource input) { try (Resource value = input) {} }
}
"#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let graph = build_call_graph_with_facts(&resolved.program, &resolved.facts);
        let release = CallableKey::method_identity("Cleanup", "release");
        let resource_close = CallableKey::method_identity("Resource", "close");
        assert!(graph.edges().iter().any(|edge| edge.caller() == &release && edge.callee() == &resource_close), "{graph:#?}");
        assert!(!graph.edges().iter().any(|edge| edge.caller() == &release && edge.callee() == &CallableKey::method_identity("Cleanup", "close")), "{graph:#?}");
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let release_usage = usage.current_rust_method_usage("Cleanup", "release").unwrap();
        assert!(release_usage.call_sites().iter().any(|call| call.name == "close" && call.receiver_type.as_ref().is_some_and(|ty| crate::types::without_nullable(ty) == &JavaType::Named { name: "Resource".into(), args: Vec::new() })), "{release_usage:#?}");
    }

    #[test]
    fn native_callback_fields_retain_the_checked_runtime_call_graph_entry() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.IntSupplier;
class Holder {
    private IntSupplier callback;
    static int invoke(Holder holder) { return holder.callback.getAsInt(); }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let graph = build_call_graph_with_facts(&resolved.program, &FactSet::default());
        assert!(
            graph.edges().iter().any(|edge| {
                edge.callee()
                    .external_method_parts()
                    .is_some_and(|(owner, method, arity)| {
                        owner.is_some_and(|owner| owner.rsplit('.').next() == Some("IntSupplier"))
                            && method == "getAsInt_result"
                            && arity == 0
                    })
            }),
            "{graph:#?}"
        );
    }

    #[test]
    fn collector_reference_domains_are_directional_and_stop_at_non_null_filters() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.*;
import java.util.stream.Collectors;
class CollectorDomains {
    static Set<String> copy(List<String> source) {
        return source.stream().collect(Collectors.toSet());
    }
    static Set<String> nonNull(List<String> source) {
        return source.stream().filter(Objects::nonNull).collect(Collectors.toSet());
    }
    static Set<String> nullableCopy(List<String> source) {
        Set<String> result = source.stream().collect(Collectors.toSet());
        Iterable<String> retained = result;
        result.add(null);
        return result;
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        for method in owner.members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        }) {
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            let signature = signatures.method_signature(owner, method).unwrap();
            assert_eq!(
                signature.params()[0].shape().sequence_element_type(),
                Some(JavaType::String),
                "{}",
                method.name
            );
            if method.name == "copy" {
                let flows = usage.nullable_collection_storage_flows();
                assert_eq!(flows.len(), 1, "{flows:?}");
                assert_eq!(flows[0].0.path, vec![0]);
                assert_eq!(flows[0].1.path, vec![0]);
                assert!(matches!(
                    flows[0].1.root,
                    NativeCollectionStorageRoot::Return
                ));
                assert!(usage.native_collection_storage_flows().is_empty());
            } else if method.name == "nonNull" {
                assert!(usage.nullable_collection_storage_flows().is_empty());
            } else {
                assert!(
                    signature
                        .return_shape()
                        .unwrap()
                        .sequence_element_type()
                        .is_some_and(|element| crate::types::optional_element_type(&element)
                            == Some(JavaType::String))
                );
            }
        }
    }

    #[test]
    fn list_view_cast_nullability_does_not_equate_outer_storage_contracts() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.List;
class CastContracts {
    static <T> List<T> cast(Iterable<T> source) { return (List<T>) source; }
    static List<String> identity(List<String> source) {
        List<String> alias = source;
        return alias;
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let owner = &resolved.program.types[0];
        for method in owner.members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        }) {
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            if method.name == "cast" {
                assert!(
                    !usage
                        .all_binding_facts()
                        .into_iter()
                        .any(|binding| binding.uses().contains(&BindingUse::Returned))
                );
                let flows = usage.nullable_collection_storage_flows();
                assert_eq!(flows.len(), 3, "{flows:?}");
                assert!(flows.iter().any(|(source, target)| source.path.is_empty()
                    && target.path.is_empty()
                    && matches!(target.root, NativeCollectionStorageRoot::Return)));
                assert!(!flows.iter().any(|(source, target)| source.path.is_empty()
                    && target.path.is_empty()
                    && matches!(source.root, NativeCollectionStorageRoot::Return)));
            } else {
                let flows = usage.nullable_collection_storage_flows();
                assert_eq!(flows.len(), 2, "{flows:?}");
                assert!(flows.iter().all(|(source, target)| source.path.is_empty()
                    && target.path.is_empty()
                    && !matches!(source.root, NativeCollectionStorageRoot::Return)));
                assert!(
                    flows.iter().any(|(_, target)| matches!(
                        target.root,
                        NativeCollectionStorageRoot::Return
                    ))
                );
            }
        }
    }

    #[test]
    fn stored_sam_result_flows_use_canonical_destination_slots() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/stored_nullable_callback_results.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let owner = &resolved.program.types[1];
        let mut checked = 0;
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            if !matches!(
                method.name.as_str(),
                "construct" | "local" | "assigned" | "forwarded" | "stored" | "function"
            ) {
                continue;
            }
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            let all_flows = usage.nullable_collection_storage_flows();
            let null_seeds = all_flows
                .iter()
                .filter(|(source, target)| {
                    source == target
                        && source.path.is_empty()
                        && crate::types::optional_element_type(&source.ty).is_some()
                })
                .collect::<Vec<_>>();
            assert_eq!(
                null_seeds.len(),
                usize::from(matches!(method.name.as_str(), "assigned" | "stored"))
            );
            let mut callback_params = Vec::new();
            crate::semantic_analysis::walk_block_exprs(
                method.body.as_ref().unwrap(),
                &mut |expr| {
                    if let Expr::Lambda { params, .. } = expr {
                        callback_params
                            .extend(params.iter().filter_map(|param| param.binding.clone()));
                    }
                },
            );
            let callback_param = |slot: &NativeCollectionStorageSlot| matches!(&slot.root, NativeCollectionStorageRoot::Binding(id) if callback_params.contains(id));
            let formal_flows = all_flows
                .iter()
                .filter(|(source, target)| callback_param(source) || callback_param(target))
                .collect::<Vec<_>>();
            assert_eq!(formal_flows.len(), 2 * callback_params.len());
            for id in &callback_params {
                let incoming = formal_flows.iter().find(|(_, target)| matches!(&target.root, NativeCollectionStorageRoot::Binding(binding) if binding == id)).unwrap();
                assert!(incoming.1.path.is_empty());
                assert_eq!(incoming.0.path, [0]);
                assert_eq!(incoming.0.ty, JavaType::String);
                assert_eq!(incoming.1.ty, JavaType::String);
                assert!(
                    formal_flows
                        .iter()
                        .any(|(source, target)| source == &incoming.1 && target == &incoming.0)
                );
            }
            let returns_callback =
                matches!(method.name.as_str(), "local" | "assigned" | "function");
            // Source-object returns now have ordinary directional presence
            // edges too. The rows object is not itself a native callback.
            let returns_rows = matches!(method.name.as_str(), "stored" | "forwarded");
            let callback_roots = all_flows
                .iter()
                .filter(|(source, target)| {
                    source.path.is_empty() && target.path.is_empty() && source != target
                })
                .collect::<Vec<_>>();
            assert_eq!(
                callback_roots.len(),
                usize::from(returns_callback || returns_rows)
            );
            if returns_callback || returns_rows {
                let (source, target) = callback_roots[0];
                if method.name == "forwarded" {
                    assert!(
                        matches!(&source.root, NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call)) if call.rust_name == "wrap")
                    );
                } else {
                    assert!(matches!(
                        source.root,
                        NativeCollectionStorageRoot::Binding(_)
                    ));
                }
                assert!(matches!(target.root, NativeCollectionStorageRoot::Return));
                assert_eq!(
                    usage
                        .native_collection_reference_transfers()
                        .contains(&(source.clone(), target.clone())),
                    returns_callback
                );
                if method.name == "stored" {
                    assert!(
                        matches!(&source.root, NativeCollectionStorageRoot::Binding(id) if id.name() == "rows")
                    );
                }
            }
            // Function also forwards its input domain from the returned view
            // into the stored callback. Suppliers have no input to forward.
            let input_flows = all_flows
                .iter()
                .filter(|(source, _)| matches!(source.root, NativeCollectionStorageRoot::Return))
                .collect::<Vec<_>>();
            assert_eq!(input_flows.len(), usize::from(method.name == "function"));
            if let Some((source, target)) = input_flows.first() {
                assert_eq!(source.path, [0]);
                assert_eq!(target.path, [0]);
                assert_eq!(source.ty, JavaType::String);
                assert_eq!(target.ty, JavaType::String);
                assert!(matches!(
                    target.root,
                    NativeCollectionStorageRoot::Binding(_)
                ));
            }
            // Check the original result-domain edges separately from the
            // callback allocation reference and contravariant input flow.
            let flows = all_flows
                .iter()
                .filter(|(source, target)| !callback_param(source) && !callback_param(target))
                .filter(|(source, target)| !source.path.is_empty() || !target.path.is_empty())
                .filter(|(source, _)| !matches!(source.root, NativeCollectionStorageRoot::Return))
                .collect::<Vec<_>>();
            assert_eq!(
                flows.len(),
                3 + usize::from(returns_callback),
                "{}: {flows:?}",
                method.name
            );
            if returns_callback {
                let (source, target) = &flows[3];
                assert!(matches!(
                    source.root,
                    NativeCollectionStorageRoot::Binding(_)
                ));
                assert!(matches!(target.root, NativeCollectionStorageRoot::Return));
                let path = vec![usize::from(method.name == "function")];
                assert_eq!(source.path, path);
                assert_eq!(target.path, path);
            }
            let (source, target) = &flows[0];
            // The outer result flows forward; only the shared Iterable's
            // descendant element storage domain is joined in both directions.
            assert_eq!(flows[1].0, flows[2].1);
            assert_eq!(flows[1].1, flows[2].0);
            assert_eq!(flows[1].0.root, source.root);
            assert_eq!(flows[1].1.root, target.root);
            assert_eq!(flows[1].0.path, vec![0]);
            assert_eq!(
                flows[1].1.path,
                vec![usize::from(method.name == "function"), 0]
            );
            assert!(matches!(
                source.root,
                NativeCollectionStorageRoot::Binding(_)
            ));
            assert!(source.path.is_empty());
            assert_eq!(target.path, vec![usize::from(method.name == "function")]);
            assert!(
                match method.name.as_str() {
                    "construct" => matches!(
                        target.root,
                        NativeCollectionStorageRoot::ConstructorArgument { index: 0, .. }
                    ),
                    "forwarded" => matches!(
                        target.root,
                        NativeCollectionStorageRoot::MethodArgument { index: 0, .. }
                    ),
                    "stored" => matches!(
                        target.root,
                        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { .. })
                    ),
                    _ => matches!(target.root, NativeCollectionStorageRoot::Binding(_)),
                },
                "{}: {target:?}",
                method.name
            );
            checked += 1;
        }
        assert_eq!(checked, 6);
    }

    #[test]
    fn generic_composition_storage_preserves_hidden_values_and_nullable_local_boundaries() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.*;
class CompositionStorage {
    static Function<String, String> after(Function<String, int[]> parse, Function<int[], String> format) {
        return parse.andThen(format);
    }
    static Function<String, String> before(Function<String, int[]> parse, Function<int[], String> format) {
        return format.compose(parse);
    }
    static BiFunction<String, String, String> binary(BiFunction<String, String, int[]> parse, Function<int[], String> format) {
        return parse.andThen(format);
    }
    static Function<String, int[]> nested(Function<String, Supplier<int[]>> source, Function<Supplier<int[]>, int[]> read) {
        return source.andThen(read);
    }
    static Function<String, String> rebound(Function<String, int[]> parse) {
        return parse.andThen(value -> { int[] saved = value; value = null; return String.valueOf(saved[0]); });
    }
    static Function<String, Supplier<int[]>> delayed(Function<String, int[]> parse) {
        return parse.andThen(value -> () -> value);
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let binding_named = |slot: &NativeCollectionStorageSlot, name: &str, path: &[usize]| {
            matches!(&slot.root, NativeCollectionStorageRoot::Binding(id) if id.name() == name)
                && slot.path == path
        };
        for method in owner.members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        }) {
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            let flows = usage.native_collection_storage_flows();
            if method.name == "nested" {
                assert!(
                    usage
                        .native_collection_reference_transfers()
                        .iter()
                        .any(|(source, target)| binding_named(source, "source", &[1])
                            && binding_named(target, "read", &[0])),
                    "nested SAM invocation values retain their own facade ABI"
                );
            } else if matches!(method.name.as_str(), "after" | "before" | "binary") {
                let result_index = if method.name == "binary" { 2 } else { 1 };
                assert!(
                    flows.iter().any(|(source, target)| binding_named(
                        source,
                        "parse",
                        &[result_index]
                    ) && binding_named(target, "format", &[0])),
                    "{}: {flows:#?}",
                    method.name
                );
                assert_eq!(usage.native_callback_environment_domains().len(), 2);
                assert!(
                    usage
                        .native_collection_reference_transfers()
                        .iter()
                        .all(|(source, target)| !(source.path.is_empty()
                            && matches!(target.root, NativeCollectionStorageRoot::Return))),
                    "factory results are fresh objects"
                );
                if method.name == "binary" {
                    for index in [0, 1] {
                        assert!(usage.nullable_collection_storage_flows().iter().any(
                            |(source, target)| matches!(
                                source.root,
                                NativeCollectionStorageRoot::Return
                            ) && source.path == [index]
                                && binding_named(target, "parse", &[index])
                        ));
                    }
                }
            } else {
                assert!(
                    flows
                        .iter()
                        .any(|(source, target)| binding_named(source, "parse", &[1])
                            && binding_named(target, "value", &[])),
                    "{}: {flows:#?}",
                    method.name
                );
                assert!(
                    !usage
                        .nullable_collection_storage_flows()
                        .iter()
                        .any(|(source, target)| binding_named(source, "value", &[])
                            && binding_named(target, "parse", &[1])),
                    "consumer local rebinding must not widen its producer"
                );
                let signature = signatures.method_signature(owner, method).unwrap();
                let producer_result = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                    &signature.params()[0].shape().java_ty,
                    &[1],
                )
                .unwrap();
                assert!(
                    crate::types::optional_element_type(&producer_result).is_none(),
                    "producer: {signature:#?}"
                );
                let parameter = signature
                    .locals()
                    .iter()
                    .find(|local| local.name() == "value")
                    .unwrap();
                assert_eq!(
                    parameter.shape().optional_element_type().is_some(),
                    method.name == "rebound",
                    "consumer: {signature:#?}"
                );
                if method.name == "delayed" {
                    assert!(
                        flows
                            .iter()
                            .any(|(source, target)| binding_named(source, "value", &[])
                                && matches!(target.root, NativeCollectionStorageRoot::Return)
                                && target.path == [1, 0]),
                        "{flows:#?}"
                    );
                }
            }
        }
    }

    #[test]
    fn native_sam_result_qualifiers_use_result_argument_paths_and_capture_identities() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.*;
import java.util.function.*;
class Captures<T> {
    List<T> values = new ArrayList<>();
    static <T> Supplier<Iterable<T>> supplier(List<T> values) {
        values.add(null); return () -> values;
    }
    static <T> Function<String, Iterable<T>> function(List<T> values) {
        values.add(null); return ignored -> values;
    }
    Function<List<String>, Iterable<String>> shadow() {
        values.add(null); return values -> values;
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        for method in owner.members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        }) {
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            let signature = signatures.method_signature(owner, method).unwrap();
            if method.name == "shadow" {
                // The lambda now has its own input and result domains. None
                // of those edges may resolve its parameter to the outer field.
                let flows = usage.nullable_collection_storage_flows();
                assert_eq!(flows.len(), 5, "{flows:?}");
                assert!(
                    flows.iter().all(|(source, target)| {
                        [&source.root, &target.root].iter().all(|root| {
                            !matches!(
                                root,
                                NativeCollectionStorageRoot::Origin(
                                    CollectionArgumentOrigin::Field { .. }
                                )
                            )
                        })
                    }),
                    "{flows:?}"
                );
                assert!(flows.iter().any(|(source, target)| {
                    matches!(&source.root, NativeCollectionStorageRoot::Binding(id) if id.kind() == crate::binding_id::BindingKind::Local && id.name() == "values")
                        && source.path.is_empty() && target.path == [1]
                }));
                continue;
            }
            assert_eq!(
                usage.nullable_collection_storage_flows().len(),
                if method.name == "supplier" { 3 } else { 5 }
            );
            let result_index = if method.name == "supplier" { 0 } else { 1 };
            let shape = signature.return_shape().unwrap();
            let ty = crate::types::optional_element_type(&shape.java_ty)
                .unwrap_or_else(|| shape.java_ty.clone());
            let JavaType::Named { args, .. } = ty else {
                panic!("{shape:?}");
            };
            let JavaType::Named {
                args: iterable_args,
                ..
            } = &args[result_index]
            else {
                panic!("{shape:?}");
            };
            assert!(
                crate::types::optional_element_type(&iterable_args[0]).is_some(),
                "{}: {shape:?}",
                method.name
            );
        }
    }

    #[test]
    fn checked_sam_field_transfers_preserve_nullable_results_not_outer_allocations() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/deferred_source_views.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let shape = signatures.required_field_shape("CheckedDeferred", "source");
        let facade_owner = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "DeferredSourceViews")
            .unwrap();
        let forwarded = facade_owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "forwarded" => Some(method),
                _ => None,
            })
            .unwrap();
        let forwarded_usage = semantic
            .usage
            .source_method_usage(facade_owner, forwarded)
            .unwrap();
        let binding = forwarded_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name() == "values")
            .unwrap();
        assert!(
            binding.uses().contains(&BindingUse::RetainedByCall),
            "{binding:?}"
        );
        assert!(!shape.native_allocation.shared(), "{shape:?}");
        let result =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&shape.java_ty, &[0])
                .expect("Supplier result child");
        assert!(
            crate::types::optional_element_type(&result).is_some(),
            "{shape:?}"
        );
        let owner = &resolved.program.types[0];
        let iterator = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "iterator" => Some(method),
                _ => None,
            })
            .unwrap();
        let result = signatures
            .method_signature(owner, iterator)
            .unwrap()
            .return_shape()
            .unwrap();
        let element =
            crate::slot_shape::RustSlotShape::native_child_type_at_path(&result.java_ty, &[0])
                .unwrap();
        assert!(
            crate::types::optional_element_type(&element).is_some(),
            "{result:?}"
        );
    }

    #[test]
    fn nullable_stream_destinations_do_not_widen_source_element_domains() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.*;
class DirectedTransfers {
    static void copy(List<String> source, List<String> target) {
        target.add(null);
        source.stream().forEach(target::add);
    }
    static void bulk(List<String> source, List<String> target) {
        target.add(null);
        target.addAll(source);
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let ty = &resolved.program.types[0];
        for method in ty.members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        }) {
            let signature = signatures.method_signature(ty, method).unwrap();
            assert_eq!(
                signature.params()[0].shape().sequence_element_type(),
                Some(JavaType::String),
                "{}: {:?}",
                method.name,
                signature.params()[0].shape()
            );
            assert!(
                matches!(signature.params()[1].shape().sequence_element_type(), Some(JavaType::Nullable(inner)) if *inner == JavaType::String),
                "{}: {:?}",
                method.name,
                signature.params()[1].shape()
            );
        }
    }

    #[test]
    fn stream_reference_transfers_keep_nullable_elements_in_destination_storage() {
        let parsed = crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/stream_generic_values.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let ty = &resolved.program.types[0];
        let method = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "copyAll" => Some(method),
                _ => None,
            })
            .unwrap();
        let facts = semantic.usage.source_method_usage(ty, method).unwrap();
        assert_eq!(
            facts.nullable_collection_storage_flows().len(),
            1,
            "{:?}",
            method.body
        );
        let non_null = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "copyNonNull" => Some(method),
                _ => None,
            })
            .unwrap();
        assert!(
            semantic
                .usage
                .source_method_usage(ty, non_null)
                .unwrap()
                .nullable_collection_storage_flows()
                .is_empty()
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let signature = signatures.method_signature(ty, method).unwrap();
        assert_eq!(
            signature.params()[0].shape().sequence_element_type(),
            Some(crate::types::nullable_java_type(JavaType::Named {
                name: "T".to_string(),
                args: Vec::new(),
            })),
            "{:?}",
            signature.params()[0].shape()
        );
    }

    #[test]
    fn nullable_callback_input_flows_to_source_calls_but_not_past_non_null_filter() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.Arrays;
            import java.util.Iterator;
            import java.util.Objects;
            class Contracts {
                static boolean accepts(String value) { return true; }
                static boolean accepts(int value) { return false; }
                static boolean reference(String[] values) {
                    return Arrays.stream(values).anyMatch(Contracts::accepts);
                }
                static boolean lambda(String[] values) {
                    return Arrays.stream(values).anyMatch(value -> accepts(value));
                }
                static boolean block(String[] values) {
                    return Arrays.stream(values).anyMatch(value -> { return accepts(value); });
                }
                static Iterator<Boolean> deferred(String[] values) {
                    return Arrays.stream(values).map(Contracts::accepts).iterator();
                }
                static boolean filtered(String[] values) {
                    return Arrays.stream(values).filter(Objects::nonNull).anyMatch(Contracts::accepts);
                }
            }
        "#,
        );
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            if method.name == "accepts" {
                continue;
            }
            let calls = usage
                .source_method_usage(owner, method)
                .unwrap()
                .call_sites();
            let nullable_calls = calls
                .iter()
                .filter(|call| {
                    call.nullable_source_call_arg_indices() == [0]
                        && call
                            .resolved
                            .as_ref()
                            .is_some_and(|resolved| resolved.arg_target_types == [JavaType::String])
                })
                .count();
            assert_eq!(
                nullable_calls > 0,
                method.name != "filtered",
                "{}: {calls:#?}",
                method.name
            );
        }
    }

    #[test]
    fn qualified_collection_static_owner_preserves_argument_effects_without_binding_shadowing() {
        let receiver = Expr::FieldAccess(
            Box::new(Expr::FieldAccess(
                Box::new(Expr::Var("java".to_string(), Default::default())),
                "util".to_string(), Default::default(),
            )),
            "Collections".to_string(), Default::default(),
        );
        let mut usage = MethodUsageFacts::default();
        let owner = call_receiver_java_type(Some(&receiver), &usage);
        assert_eq!(
            owner,
            Some(JavaType::Unknown("java.util.Collections".to_string()))
        );
        let platform_facts = FactSet {
            external_api_argument_effect_facts:
                crate::external_packs::java_platform_api_argument_effect_facts(),
            ..FactSet::default()
        };
        assert!(call_argument_effect_mutates_argument(
            &platform_facts,
            owner.as_ref(),
            "reverse",
            1,
            0,
        ));
        let parsed = crate::parser::parse_java_source("class Collections {}");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut source_facts = resolved.facts;
        source_facts
            .external_api_argument_effect_facts
            .extend(platform_facts.external_api_argument_effect_facts.clone());
        assert!(
            !call_argument_effect_mutates_argument(
                &source_facts,
                Some(&JavaType::Named {
                    name: "Collections".to_string(),
                    args: Vec::new()
                }),
                "sort",
                2,
                0,
            ),
            "parsed source must not inherit platform mutation effects"
        );
        insert_binding_use_facts(
            &mut usage,
            "java".to_string(),
            None,
            JavaType::Unknown("PackageLikeObject".to_string()),
        );
        assert!(call_receiver_java_type(Some(&receiver), &usage).is_none());
    }

    #[test]
    fn package_prefixed_summary_owner_matches_emitted_owner_but_peer_packages_do_not() {
        assert!(!usage_distinct_qualified_type_owners(
            "org.example.Outer.Inner",
            "Outer.Inner"
        ));
        assert!(usage_distinct_qualified_type_owners("a.Item", "b.Item"));
    }

    #[test]
    fn exact_callable_mutability_crosses_only_package_prefix_owner_aliases() {
        let parsed = crate::parser::parse_java_source(
            "class Outer { class Inner { void touch(int value) {} } }",
        );
        let outer = &parsed.program.types[0];
        let inner = outer
            .members
            .iter()
            .find_map(|member| match member {
                Member::Type(inner) => Some(inner),
                _ => None,
            })
            .expect("nested type");
        let method = inner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .expect("nested method");

        let mut usage = UsageFacts::default();
        let mut mutating = MethodUsageFacts::default();
        mutating.mutates_self = true;
        usage.methods_by_java_key.insert(
            JavaCallableKey::source_method_for_owner(
                JavaOwnerKey::resolved_source("org.example.Outer.Inner"),
                method,
            ),
            mutating,
        );

        assert!(usage.source_method_or_alias_mutates(inner, method));

        let mut flattened = inner.clone();
        flattened.name = "Outer_Inner".to_string();
        assert!(usage.source_method_or_alias_mutates(&flattened, method));

        let mut peer = inner.clone();
        peer.name = "other.Outer.Inner".to_string();
        assert!(!usage.source_method_or_alias_mutates(&peer, method));
    }

    fn binding_fact(name: &str, binding: Option<BindingId>) -> BindingUseFacts {
        BindingUseFacts {
            name: name.to_string(),
            binding,
            java_ty: JavaType::String,
            uses: Vec::new(),
        }
    }

    fn resolved_instance_call(declaring_type: &str) -> ResolvedCall {
        ResolvedCall {
            invocation: None,
            type_args: Vec::new(),
            declaring_type: declaring_type.to_string(),
            rust_name: "read".to_string(),
            kind: crate::java_ir::CallKind::Instance,
            return_type: JavaType::Void,
            arg_target_types: Vec::new(),
            arg_coercions: Vec::new(),
        }
    }

    fn receiver_call_count(binding: &BindingUseFacts, names: &[&str]) -> usize {
        binding
            .uses
            .iter()
            .filter(|usage| {
                matches!(
                    usage,
                    BindingUse::ReceiverForCall { name, .. } if names.contains(&name.as_str())
                )
            })
            .count()
    }

    #[test]
    fn usage_source_key_constructors_name_canonical_and_legacy_paths() {
        let parsed = crate::parser::parse_java_source(
            r#"
class KeyOwner {
    KeyOwner(int value) {}

    void camelCase() {}
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let ty = &resolved.program.types[0];
        let constructor = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(constructor) => Some(constructor),
                _ => None,
            })
            .expect("constructor");
        let method = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "camelCase" => Some(method),
                _ => None,
            })
            .expect("method");

        assert_eq!(
            UsageMethodKey::source_method(ty, method),
            UsageMethodKey::current_rust_method_name("KeyOwner", "camel_case")
        );
        assert_eq!(
            UsageMethodKey::legacy_java_name_source_method(ty, method),
            UsageMethodKey::current_rust_method_name("KeyOwner", "camelCase")
        );
        assert_eq!(
            UsageMethodKey::current_rust_method_name("KeyOwner", "camel_case"),
            UsageMethodKey::current_rust_method_name("KeyOwner", "camel_case")
        );
        assert_eq!(
            UsageConstructorKey::source_constructor(ty, constructor),
            UsageConstructorKey::current_rust_constructor_name("KeyOwner", "new")
        );
        assert_eq!(
            UsageConstructorKey::current_rust_constructor_name("KeyOwner", "new"),
            UsageConstructorKey::current_rust_constructor_name("KeyOwner", "new")
        );
    }

    #[test]
    fn local_initialized_from_known_subtype_records_subtype_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Use {
    void run() {
        Account a = new Savings();
        a.label();
    }
}
class Account {
    String label() { return "account"; }
}
class Savings extends Account {
    String label() { return "savings"; }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "run");
        let binding = usage
            .method_usage_by_key(&method)
            .and_then(|method| method.current_visible_binding_facts_for_name("a"))
            .expect("local binding");

        assert!(binding.uses().iter().any(|use_site| {
            matches!(
                use_site,
                BindingUse::AssignedSubtypeToLocal {
                    local_name,
                    actual_type: JavaType::Named { name, .. },
                    ..
                } if local_name == "a" && name == "Savings"
            )
        }));
    }

    #[test]
    fn collection_add_known_subtype_records_element_subtype_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Use {
    void run() {
        java.util.ArrayList<Account> accounts = new java.util.ArrayList<Account>();
        accounts.add(new Savings());
    }
}
class Account {
    String label() { return "account"; }
}
class Savings extends Account {
    String label() { return "savings"; }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "run");
        let binding = usage
            .method_usage_by_key(&method)
            .and_then(|method| method.current_visible_binding_facts_for_name("accounts"))
            .expect("collection binding");

        assert!(binding.uses().iter().any(|use_site| {
            matches!(
                use_site,
                BindingUse::AssignedSubtypeToCollectionElement {
                    collection_name,
                    element_type: JavaType::Named { name: element_name, .. },
                    actual_type: JavaType::Named { name: actual_name, .. },
                    ..
                } if collection_name == "accounts"
                    && element_name == "Account"
                    && actual_name == "Savings"
            )
        }));
    }

    #[test]
    fn collection_field_add_bound_subtype_records_field_element_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Base {}
class Mid extends Base {}
class Standards<T extends Mid> {
    java.util.List<Base> lines = new java.util.ArrayList<Base>();

    void add(T line) {
        this.lines.add(line);
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Standards", "add");
        let method_usage = usage
            .method_usage_by_key(&method)
            .expect("method usage facts");

        assert!(method_usage.field_uses().iter().any(|use_site| {
            matches!(
                use_site,
                FieldUse::AssignedSubtypeToCollectionElement {
                    field_name,
                    element_type: JavaType::Named { name: element_name, .. },
                    actual_type: JavaType::Named { name: actual_name, .. },
                } if field_name == "lines" && element_name == "Base" && actual_name == "Mid"
            )
        }));
    }

    #[test]
    fn static_storage_updates_do_not_mutate_instance_receiver() {
        let parsed = crate::parser::parse_java_source(
            r#"
class StaticUsageBase { static int inheritedCount; }
class StaticUsage extends StaticUsageBase {
    static int totalCount;
    int value;
    int unary() { totalCount++; inheritedCount++; return value; }
    void assign() { totalCount = 3; this.totalCount = 4; }
    void instance() { value++; }
    int shadowed() { int totalCount = 0; totalCount++; return totalCount; }
}
class HidesStatic extends StaticUsageBase {
    int inheritedCount;
    void instance() { inheritedCount++; }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        for name in ["unary", "assign", "shadowed"] {
            let key = UsageMethodKey::current_rust_method_name("StaticUsage", name);
            assert!(
                !usage.method_usage_by_key(&key).unwrap().mutates_self(),
                "{name}"
            );
        }
        for owner in ["StaticUsage", "HidesStatic"] {
            let key = UsageMethodKey::current_rust_method_name(owner, "instance");
            assert!(
                usage.method_usage_by_key(&key).unwrap().mutates_self(),
                "{owner}"
            );
        }
    }

    #[test]
    fn inherited_collection_field_mutation_marks_subclass_method_mutating() {
        let parsed = crate::parser::parse_java_source(
            r#"
class CacheBase {
    java.util.Map<String, String> cache = new java.util.HashMap<String, String>();
}
class CacheChild extends CacheBase {
    void store(String key, String value) {
        cache.put(key, value);
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("CacheChild", "store");
        let method_usage = usage
            .method_usage_by_key(&method)
            .expect("subclass method usage facts");

        assert!(method_usage.mutates_self);
    }

    #[test]
    fn source_method_known_subtype_argument_records_target_subtype_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Base {
    int id;
}
class Sub extends Base {
}
class Use {
    Base keep(Base value) {
        return value;
    }
    void run(Sub value) {
        keep(value);
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "run");
        let binding = usage
            .method_usage_by_key(&method)
            .and_then(|method| method.current_visible_binding_facts_for_name("value"))
            .expect("argument binding");

        assert!(binding.uses().iter().any(|use_site| {
            matches!(
                use_site,
                BindingUse::AssignedSubtypeToCallArgument {
                    target_type: JavaType::Named { name: target_name, .. },
                    actual_type: JavaType::Named { name: actual_name, .. },
                } if target_name == "Base" && actual_name == "Sub"
            )
        }));
    }

    #[test]
    fn erased_downcast_local_passed_to_source_supertype_records_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class HeaderLine {}
class CompoundLine extends HeaderLine {}
class FormatLine extends CompoundLine {}
class Use {
    static void accept(CompoundLine line) {}
    static void run() {
        Object erased = new FormatLine();
        FormatLine format = (FormatLine) erased;
        accept(format);
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "run");
        let binding = usage
            .method_usage_by_key(&method)
            .and_then(|method| method.current_visible_binding_facts_for_name("format"))
            .expect("downcast local binding");

        assert!(
            binding.uses().iter().any(|use_site| {
                matches!(
                    use_site,
                    BindingUse::AssignedSubtypeToCallArgument {
                        target_type: JavaType::Named { name: target_name, .. },
                        actual_type: JavaType::Named { name: actual_name, .. },
                    } if target_name == "CompoundLine" && actual_name == "FormatLine"
                )
            }),
            "uses={:?}",
            binding.uses()
        );
    }

    #[test]
    fn fresh_source_subtype_argument_records_target_subtype_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Base {
    int id;
}
class Sub extends Base {
}
class Use {
    Base keep(Base value) {
        return value;
    }
    void run() {
        keep(new Sub());
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "run");
        let usage = usage
            .method_usage_by_key(&method)
            .expect("method usage facts");

        assert!(usage.field_uses().iter().any(|use_site| {
            matches!(
                use_site,
                FieldUse::AssignedSubtypeToCallArgument {
                    target_type: JavaType::Named { name: target_name, .. },
                    actual_type: JavaType::Named { name: actual_name, .. },
                } if target_name == "Base" && actual_name == "Sub"
            )
        }));
    }

    #[test]
    fn type_param_bound_supertype_assignment_records_bound_subtype_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class HeaderLine {
    String id;
}
class CompoundLine extends HeaderLine {
}
class Standards<T extends CompoundLine> {
    void accept(HeaderLine line) {
    }
    void run(T line) {
        accept(line);
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Standards", "run");
        let binding = usage
            .method_usage_by_key(&method)
            .and_then(|method| method.current_visible_binding_facts_for_name("line"))
            .expect("argument binding");

        assert!(binding.uses().iter().any(|use_site| {
            matches!(
                use_site,
                BindingUse::AssignedSubtypeToCallArgument {
                    target_type: JavaType::Named { name: target_name, .. },
                    actual_type: JavaType::Named { name: actual_name, .. },
                    ..
                } if target_name == "HeaderLine" && actual_name == "CompoundLine"
            )
        }));
    }

    #[test]
    fn erased_object_cast_records_target_type_on_source_binding() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Use {
    void run(Object value) {
        Base base = (Base) value;
    }
}
class Base {
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "run");
        let binding = usage
            .method_usage_by_key(&method)
            .and_then(|method| method.current_visible_binding_facts_for_name("value"))
            .expect("erased binding");

        assert!(binding.uses().iter().any(|use_site| {
            matches!(
                use_site,
                BindingUse::CastTarget {
                    target_ty: JavaType::Named { name, .. },
                } if name == "Base"
            )
        }));
    }

    #[test]
    fn source_constructor_direct_known_subtype_argument_records_target_subtype_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Base {
    int id;
}
class Sub extends Base {
}
class Holder {
    Base value;
    Holder(Base value) {
        this.value = value;
    }
}
class Use {
    Holder make() {
        return new Holder(new Sub());
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "make");
        let method_usage = usage
            .method_usage_by_key(&method)
            .expect("method usage should be recorded");

        assert!(method_usage.field_uses().iter().any(|use_site| {
            matches!(
                use_site,
                FieldUse::AssignedSubtypeToCallArgument {
                    target_type: JavaType::Named { name: target_name, .. },
                    actual_type: JavaType::Named { name: actual_name, .. },
                } if target_name == "Base" && actual_name == "Sub"
            )
        }));
    }

    #[test]
    fn native_optional_return_payload_subtype_ignores_source_factory_name() {
        let parsed = crate::parser::parse_java_source(r#"
            class Base {} class Sub extends Base {}
            class Optional<T> {
                static Optional<Base> of(Sub value) { return new Optional<Base>(); }
            }
            class Use { Optional<Base> make() { return Optional.of(new Sub()); } }
        "#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = usage.method_usage_by_key(&UsageMethodKey::current_rust_method_name("Use", "make")).unwrap();
        assert!(!method.field_uses().iter().any(|site| matches!(site,
            FieldUse::AssignedSubtypeToReturn { target_type: JavaType::Named { name, .. }, .. }
                if name == "Base"
        )), "source Optional.of does not project its argument as a native container payload: {:?}", method.field_uses());
    }

    #[test]
    fn optional_return_known_subtype_records_target_subtype_dispatch_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.Optional;
class Base {
    int id;
}
class Sub extends Base {
}
class Use {
    Optional<Base> make() {
        return Optional.of(new Sub());
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method = UsageMethodKey::current_rust_method_name("Use", "make");
        let method_usage = usage
            .method_usage_by_key(&method)
            .expect("method usage should be recorded");

        assert!(
            method_usage.field_uses().iter().any(|use_site| {
                matches!(
                    use_site,
                    FieldUse::AssignedSubtypeToReturn {
                        target_type: JavaType::Named { name: target_name, .. },
                        actual_type: JavaType::Named { name: actual_name, .. },
                    } if target_name == "Base" && actual_name == "Sub"
                )
            }),
            "field_uses={:?}",
            method_usage.field_uses()
        );
    }

    #[test]
    fn resolved_receiver_boundary_does_not_turn_source_instance_calls_into_content_reads() {
        let resolved = resolved_instance_call("a.Item");

        assert_eq!(
            resolved_receiver_call_boundary(CallArgumentBoundary::Unknown, None, Some(&resolved)),
            CallArgumentBoundary::Unknown
        );
    }

    #[test]
    fn all_binding_facts_includes_id_facts_and_legacy_name_only_facts_once() {
        let first = BindingId::new(BindingKind::Local, "value", 0);
        let second = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts
            .bindings_by_id
            .insert(first.clone(), binding_fact("value", Some(first.clone())));
        facts
            .bindings_by_id
            .insert(second.clone(), binding_fact("value", Some(second.clone())));
        facts
            .bindings
            .insert("value".to_string(), binding_fact("value", Some(second)));
        facts
            .bindings
            .insert("legacy".to_string(), binding_fact("legacy", None));

        let mut seen = facts
            .all_binding_facts()
            .into_iter()
            .map(|binding| {
                (
                    binding.name.clone(),
                    binding.binding.as_ref().map(|binding| binding.occurrence()),
                )
            })
            .collect::<Vec<_>>();
        seen.sort();

        assert_eq!(
            seen,
            vec![
                ("legacy".to_string(), None),
                ("value".to_string(), Some(0)),
                ("value".to_string(), Some(1)),
            ]
        );
    }

    #[test]
    fn binding_fact_constructors_separate_exact_and_idless_surfaces() {
        let binding = BindingId::new(BindingKind::Local, "value", 0);
        let bound = binding_fact("value", Some(binding.clone()));
        let idless = binding_fact("legacy", None);

        let exact = MethodUsageFacts::from_exact_binding_facts([bound.clone(), idless.clone()]);
        assert!(exact.binding_facts_for_id(&binding).is_some());
        assert!(
            exact
                .idless_compatibility_binding_facts_for_source_name("legacy")
                .is_none()
        );
        assert!(exact.visible_binding_id_for_name("value").is_none());

        let compatibility =
            MethodUsageFacts::from_idless_compatibility_facts([bound.clone(), idless.clone()]);
        assert!(compatibility.binding_facts_for_id(&binding).is_none());
        assert!(
            compatibility
                .idless_compatibility_binding_facts_for_source_name("legacy")
                .is_some()
        );
        assert!(compatibility.visible_binding_id_for_name("value").is_none());

        let visible = MethodUsageFacts::from_visible_binding_fixture_facts([bound]);
        assert!(visible.binding_facts_for_id(&binding).is_some());
        assert_eq!(visible.visible_binding_id_for_name("value"), Some(binding));
    }

    #[test]
    fn all_binding_facts_deduplicates_by_binding_id_key() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            binding.clone(),
            BindingUseFacts {
                binding: None,
                ..binding_fact("value", None)
            },
        );
        facts
            .bindings
            .insert("value".to_string(), binding_fact("value", Some(binding)));

        let all = facts.all_binding_facts();

        assert_eq!(
            all.iter().filter(|fact| fact.name == "value").count(),
            1,
            "{all:?}"
        );
        assert_eq!(all[0].binding, None);
    }

    #[test]
    fn binding_facts_for_declaration_id_does_not_fall_back_by_name() {
        let first = BindingId::new(BindingKind::Local, "value", 0);
        let second = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts
            .bindings_by_id
            .insert(first.clone(), binding_fact("value", Some(first)));
        facts.bindings.insert(
            "value".to_string(),
            binding_fact("value", Some(second.clone())),
        );

        assert!(
            facts.binding_facts_for_declaration_id(&second).is_none(),
            "a resolver-assigned declaration id must not silently rejoin by name"
        );
        assert!(
            facts
                .idless_compatibility_binding_facts_for_source_name("value")
                .is_none(),
            "id-less compatibility callers must reject stale name facts that point at a missing binding id"
        );
    }

    #[test]
    fn id_less_name_fallback_rejects_same_name_bound_history() {
        let bound = BindingId::new(BindingKind::Local, "value", 0);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            bound.clone(),
            BindingUseFacts {
                java_ty: JavaType::String,
                ..binding_fact("value", Some(bound))
            },
        );
        facts.bindings.insert(
            "value".to_string(),
            BindingUseFacts {
                binding: None,
                java_ty: JavaType::Primitive(PrimitiveType::Int),
                ..binding_fact("value", None)
            },
        );

        assert!(
            facts
                .idless_compatibility_binding_facts_for_source_name("value")
                .is_none(),
            "id-less fallback cannot prove which same-name declaration it represents"
        );
        assert_eq!(
            call_receiver_java_type(Some(&Expr::Var("value".to_string(), Default::default())), &facts),
            None,
            "call receiver type must fail closed instead of using an id-less stale name fact"
        );
    }

    #[test]
    fn ambiguous_id_less_name_map_entry_is_not_current_or_aggregated() {
        let bound = BindingId::new(BindingKind::Local, "value", 0);
        let mut facts = MethodUsageFacts::default();
        facts
            .bindings_by_id
            .insert(bound.clone(), binding_fact("value", Some(bound)));
        facts
            .bindings
            .insert("value".to_string(), binding_fact("value", None));

        assert!(!facts.name_binding_is_current("value"));
        assert_eq!(
            facts.all_binding_facts().len(),
            1,
            "ambiguous id-less name-map facts must not leak through aggregate readers"
        );
        assert!(
            is_unshadowed_field_name(&facts, &HashSet::from(["value".to_string()]), "value"),
            "an ambiguous id-less local cannot shadow a same-name field"
        );

        record_use(&mut facts, "value", BindingUse::Returned);

        assert!(
            facts
                .bindings
                .get("value")
                .is_some_and(|binding| binding.uses.is_empty()),
            "ambiguous id-less name-map facts must not collect new uses"
        );
        assert_eq!(
            facts
                .bindings_by_id
                .values()
                .flat_map(|binding| binding.uses.iter())
                .count(),
            0,
            "without a visible binding id, record_use must fail closed"
        );
    }

    #[test]
    fn visible_binding_id_for_name_centralizes_compatibility_lookup() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings.insert(
            "value".to_string(),
            binding_fact("value", Some(binding.clone())),
        );
        facts.bindings_by_id.insert(
            binding.clone(),
            binding_fact("value", Some(binding.clone())),
        );

        assert_eq!(facts.visible_binding_id_for_name("value"), Some(binding));
        assert_eq!(
            facts.visible_binding_java_type_for_name("value"),
            Some(&JavaType::String)
        );
        assert_eq!(
            facts.receiver_handle_java_type("value"),
            Some(&JavaType::String)
        );
        assert_eq!(facts.visible_binding_id_for_name("missing"), None);
        assert_eq!(facts.visible_binding_java_type_for_name("missing"), None);

        let compatibility =
            MethodUsageFacts::from_idless_compatibility_facts([binding_fact("legacy", None)]);
        assert!(
            compatibility
                .idless_compatibility_binding_facts_for_source_name("legacy")
                .is_some()
        );
        assert_eq!(compatibility.visible_binding_id_for_name("legacy"), None);
        assert_eq!(compatibility.receiver_handle_java_type("legacy"), None);
    }

    #[test]
    fn visible_binding_id_for_name_rejects_stale_name_map_binding() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts
            .bindings
            .insert("value".to_string(), binding_fact("value", Some(binding)));

        assert_eq!(facts.visible_binding_id_for_name("value"), None);
        assert!(!facts.name_binding_is_current("value"));
        assert!(
            facts
                .idless_compatibility_binding_facts_for_source_name("value")
                .is_none()
        );
        assert!(facts.all_binding_facts().is_empty());
    }

    #[test]
    fn binding_name_fallback_returns_authoritative_live_id_fact() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            binding.clone(),
            BindingUseFacts {
                java_ty: JavaType::String,
                uses: vec![BindingUse::Returned],
                ..binding_fact("value", Some(binding.clone()))
            },
        );
        facts.bindings.insert(
            "value".to_string(),
            BindingUseFacts {
                java_ty: JavaType::Primitive(PrimitiveType::Int),
                uses: Vec::new(),
                ..binding_fact("value", Some(binding))
            },
        );

        let selected = facts
            .idless_compatibility_binding_facts_for_source_name("value")
            .expect("live binding-id fallback should resolve through bindings_by_id");

        assert_eq!(selected.java_ty, JavaType::String);
        assert_eq!(selected.uses, vec![BindingUse::Returned]);
    }

    #[test]
    fn binding_facts_for_param_uses_source_name_and_binding_id() {
        let bound = BindingId::new(BindingKind::Local, "type", 1);
        let shadow = BindingId::new(BindingKind::Local, "type", 2);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            bound.clone(),
            BindingUseFacts {
                java_ty: JavaType::String,
                uses: vec![BindingUse::Returned],
                ..binding_fact("type", Some(bound.clone()))
            },
        );
        facts.bindings_by_id.insert(
            shadow.clone(),
            BindingUseFacts {
                java_ty: JavaType::Primitive(PrimitiveType::Int),
                uses: Vec::new(),
                ..binding_fact("type", Some(shadow.clone()))
            },
        );
        facts.bindings.insert(
            "type".to_string(),
            BindingUseFacts {
                java_ty: JavaType::Primitive(PrimitiveType::Long),
                uses: Vec::new(),
                ..binding_fact("type", Some(shadow))
            },
        );

        let bound_param = Param {
            name: "type_".to_string(),
            source_name: "type".to_string(),
            ty: JavaType::String,
            is_varargs: false,
            binding: Some(bound),
        };
        let idless_param = Param {
            name: "type_".to_string(),
            source_name: "type".to_string(),
            ty: JavaType::Primitive(PrimitiveType::Long),
            is_varargs: false,
            binding: None,
        };

        assert_eq!(
            facts
                .binding_facts_for_param(&bound_param)
                .map(|binding| (&binding.java_ty, &binding.uses)),
            Some((&JavaType::String, &vec![BindingUse::Returned])),
            "bound parameters must use the resolver binding id instead of the legacy name slot"
        );
        assert_eq!(
            facts
                .binding_facts_for_param(&idless_param)
                .map(|binding| &binding.java_ty),
            Some(&JavaType::Primitive(PrimitiveType::Int)),
            "id-less compatibility parameters fall back through the source-name policy"
        );
    }

    #[test]
    fn record_use_records_live_binding_id_once() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings.insert(
            "value".to_string(),
            binding_fact("value", Some(binding.clone())),
        );
        facts.bindings_by_id.insert(
            binding.clone(),
            binding_fact("value", Some(binding.clone())),
        );

        record_use(&mut facts, "value", BindingUse::Returned);

        assert_eq!(
            facts
                .bindings_by_id
                .get(&binding)
                .expect("live binding should collect the use")
                .uses,
            vec![BindingUse::Returned]
        );
        assert!(
            facts
                .bindings
                .get("value")
                .expect("compatibility name entry remains present")
                .uses
                .is_empty(),
            "live binding-id use recording should not duplicate through the name map"
        );
    }

    #[test]
    fn keyword_renamed_bound_local_records_uses_by_source_binding() {
        let binding = BindingId::new(BindingKind::Local, "self", 0);
        let stmt = Stmt::VarDecl {
                original_span: Default::default(),
            ty: JavaType::String,
            name: "self__".to_string(),
            source_name: "self".to_string(),
            initializer: Some(Expr::Var("input".to_string(), Default::default())),
            binding: Some(binding.clone()),
            is_final: false,
        };
        let mut facts = MethodUsageFacts::default();
        insert_binding_use_facts(
            &mut facts,
            "input".to_string(),
            Some(BindingId::new(BindingKind::Param, "input", 0)),
            JavaType::String,
        );
        let semantic_facts = FactSet::default();
        let semantic_context = UsageAnalysisContext::new(&semantic_facts);

        analyze_stmt(
            &stmt,
            &mut facts,
            "Owner",
            None,
            None,
            &HashSet::new(),
            &HashSet::new(),
            &HashMap::new(),
            &semantic_context,
            &TypeEnv::new(),
            &HashMap::new(),
        );
        record_use(&mut facts, "self", BindingUse::Returned);

        assert_eq!(
            facts.visible_binding_id_for_name("self"),
            Some(binding.clone())
        );
        assert_eq!(facts.visible_binding_id_for_name("self__"), None);
        assert_eq!(
            facts
                .bindings_by_id
                .get(&binding)
                .expect("source binding id should be visible")
                .uses,
            vec![BindingUse::Returned]
        );
    }

    #[test]
    fn name_map_binding_id_must_match_the_queried_name() {
        let other = BindingId::new(BindingKind::Local, "other", 1);
        let mut facts = MethodUsageFacts::default();
        facts
            .bindings_by_id
            .insert(other.clone(), binding_fact("other", Some(other.clone())));
        facts
            .bindings
            .insert("value".to_string(), binding_fact("value", Some(other)));

        assert_eq!(facts.visible_binding_id_for_name("value"), None);
        assert!(!facts.name_binding_is_current("value"));
        assert!(
            facts
                .idless_compatibility_binding_facts_for_source_name("value")
                .is_none(),
            "name-map compatibility must not rejoin value to an unrelated live binding id"
        );
        assert!(
            facts.snapshot_visible_binding_for_scope("value").is_none(),
            "scope snapshots must not preserve a name entry whose binding id belongs to another name"
        );
    }

    #[test]
    fn name_map_payload_name_must_match_the_lookup_key() {
        let mut facts = MethodUsageFacts::default();
        facts.bindings.insert(
            "value".to_string(),
            BindingUseFacts {
                name: "other".to_string(),
                binding: None,
                java_ty: JavaType::String,
                uses: Vec::new(),
            },
        );

        assert!(!facts.name_binding_is_current("value"));
        assert!(
            facts
                .idless_compatibility_binding_facts_for_source_name("value")
                .is_none(),
            "id-less compatibility must not accept a stale payload stored under another name"
        );
        assert!(
            facts.snapshot_visible_binding_for_scope("value").is_none(),
            "scope snapshots must not preserve mismatched name-map payloads"
        );
        assert!(
            facts.all_binding_facts().is_empty(),
            "aggregate readers must not expose mismatched name-map payloads"
        );

        record_use(&mut facts, "value", BindingUse::Returned);
        assert!(
            facts
                .bindings
                .get("value")
                .is_some_and(|binding| binding.uses.is_empty()),
            "stale id-less payloads must not collect uses by lookup key"
        );
    }

    #[test]
    fn bound_name_map_payload_name_must_match_the_lookup_key() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            binding.clone(),
            binding_fact("value", Some(binding.clone())),
        );
        facts.bindings.insert(
            "value".to_string(),
            BindingUseFacts {
                name: "other".to_string(),
                binding: Some(binding.clone()),
                java_ty: JavaType::String,
                uses: Vec::new(),
            },
        );

        assert_eq!(facts.visible_binding_id_for_name("value"), None);
        assert!(
            facts
                .idless_compatibility_binding_facts_for_source_name("value")
                .is_none(),
            "binding-id recovery must ignore a name-map payload whose stored name drifted"
        );
        assert!(!facts.name_binding_is_current("value"));
        assert!(
            facts.snapshot_visible_binding_for_scope("value").is_none(),
            "scope snapshots must not preserve bound payloads whose stored name drifted"
        );
        assert_eq!(
            facts
                .all_binding_facts()
                .iter()
                .filter(|fact| fact.name == "value")
                .count(),
            1,
            "aggregate readers should expose only the authoritative binding-id fact"
        );
    }

    #[test]
    fn binding_id_payload_name_must_match_the_binding_key() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            binding.clone(),
            BindingUseFacts {
                name: "other".to_string(),
                binding: Some(binding.clone()),
                java_ty: JavaType::String,
                uses: Vec::new(),
            },
        );
        facts.bindings.insert(
            "value".to_string(),
            binding_fact("value", Some(binding.clone())),
        );

        assert_eq!(facts.visible_binding_id_for_name("value"), None);
        assert!(
            facts.binding_facts_for_declaration_id(&binding).is_none(),
            "binding-id lookup must reject a payload whose stored name drifted"
        );
        assert!(
            facts.all_binding_facts().is_empty(),
            "aggregate readers must not expose a binding-id payload whose name disagrees with its key"
        );
    }

    #[test]
    fn binding_facts_for_id_rejects_stale_payload_name() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            binding.clone(),
            BindingUseFacts {
                name: "other".to_string(),
                binding: Some(binding.clone()),
                java_ty: JavaType::String,
                uses: Vec::new(),
            },
        );

        assert_eq!(facts.binding_facts_for_id(&binding), None);
    }

    #[test]
    fn record_use_rejects_stale_name_map_binding() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings.insert(
            "value".to_string(),
            binding_fact("value", Some(binding.clone())),
        );

        record_use(&mut facts, "value", BindingUse::Returned);

        assert!(
            facts
                .bindings
                .get("value")
                .expect("stale compatibility name entry remains stored")
                .uses
                .is_empty()
        );
        assert!(facts.bindings_by_id.get(&binding).is_none());
    }

    #[test]
    fn restore_binding_use_facts_rejects_stale_saved_binding_id() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();

        restore_binding_use_facts(
            &mut facts,
            "value".to_string(),
            Some(binding_fact("value", Some(binding.clone()))),
        );

        assert!(facts.bindings.get("value").is_none());
        assert!(facts.bindings_by_id.get(&binding).is_none());
    }

    #[test]
    fn restore_binding_use_facts_keeps_legacy_idless_binding() {
        let mut facts = MethodUsageFacts::default();

        restore_binding_use_facts(
            &mut facts,
            "value".to_string(),
            Some(binding_fact("value", None)),
        );

        assert!(facts.bindings.get("value").is_some());
    }

    #[test]
    fn visible_binding_scope_helpers_reject_stale_saved_binding_id() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings.insert(
            "value".to_string(),
            binding_fact("value", Some(binding.clone())),
        );

        let saved = facts.hide_visible_binding_for_scope("value");

        assert_eq!(saved, None);
        assert!(facts.bindings.get("value").is_none());
        facts.restore_visible_binding_for_scope(
            "value".to_string(),
            Some(binding_fact("value", Some(binding.clone()))),
        );
        assert!(facts.bindings.get("value").is_none());
        assert!(facts.bindings_by_id.get(&binding).is_none());
    }

    #[test]
    fn restore_visible_binding_rejects_mismatched_saved_payload_name() {
        let mut facts = MethodUsageFacts::default();

        facts.restore_visible_binding_for_scope(
            "value".to_string(),
            Some(binding_fact("other", None)),
        );

        assert!(facts.bindings.get("value").is_none());
        assert!(facts.bindings.get("other").is_none());
    }

    #[test]
    fn stale_name_map_binding_does_not_shadow_field() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts
            .bindings
            .insert("value".to_string(), binding_fact("value", Some(binding)));
        let fields = HashSet::from(["value".to_string()]);

        assert!(is_unshadowed_field_name(&facts, &fields, "value"));
    }

    #[test]
    fn usage_name_binding_id_recovery_goes_through_visible_binding_helper() {
        let source = include_str!("usage.rs");
        let analyze_stmt_source = source
            .split("fn analyze_stmt")
            .nth(1)
            .and_then(|tail| tail.split("fn analyze_expr").next())
            .expect("analyze_stmt source should be discoverable");
        let record_use_source = source
            .split("fn record_use")
            .nth(1)
            .and_then(|tail| tail.split("fn insert_binding_use_facts").next())
            .expect("record_use source should be discoverable");
        let unshadowed_field_source = source
            .split("fn is_unshadowed_field_name")
            .nth(1)
            .and_then(|tail| {
                tail.split("fn call_result_boundary_policy_with_context")
                    .next()
            })
            .expect("is_unshadowed_field_name source should be discoverable");

        assert!(analyze_stmt_source.contains("facts.visible_binding_id_for_name(name)"));
        assert!(record_use_source.contains("facts.record_visible_binding_use(name, usage)"));
        assert!(!record_use_source.contains("facts.visible_binding_id_for_name(name)"));
        assert!(unshadowed_field_source.contains("!facts.name_binding_is_current(name)"));
        assert!(!unshadowed_field_source.contains("!facts.bindings.contains_key(name)"));
        assert!(
            !analyze_stmt_source.contains(".bindings\n                            .get(name)"),
            "assignment aliasing should not recover target binding ids by open-coded map lookup"
        );
        assert!(
            !record_use_source.contains(".bindings\n        .get(name)"),
            "record_use should not recover binding ids by open-coded map lookup"
        );
    }

    #[test]
    fn usage_scope_shadowing_goes_through_visible_binding_helpers() {
        let source = include_str!("usage.rs");
        let production_source = source
            .split("\n#[cfg(test)]\nmod tests")
            .next()
            .expect("production usage source should be discoverable");
        let analyze_stmt_source = production_source
            .split("fn analyze_stmt")
            .nth(1)
            .and_then(|tail| tail.split("fn analyze_expr").next())
            .expect("analyze_stmt source should be discoverable");
        let analyze_lambda_source = production_source
            .split("fn analyze_lambda_body")
            .nth(1)
            .and_then(|tail| tail.split("fn analyze_scoped_statements").next())
            .expect("analyze_lambda_body source should be discoverable");
        let save_direct_source = production_source
            .split("fn save_direct_var_decl_bindings")
            .nth(1)
            .and_then(|tail| tail.split("fn restore_scoped_binding_uses").next())
            .expect("save_direct_var_decl_bindings source should be discoverable");

        assert!(
            analyze_stmt_source.contains("facts.hide_visible_binding_for_scope(source_var_name)")
        );
        assert!(
            analyze_stmt_source
                .contains("facts.hide_visible_binding_for_scope(&catch.source_name)")
        );
        assert!(
            analyze_lambda_source
                .contains("facts.hide_visible_binding_for_scope(&param.source_name)")
        );
        assert!(
            save_direct_source.contains("facts.snapshot_visible_binding_for_scope(source_name)")
        );
        assert!(
            !analyze_stmt_source.contains("facts.bindings.remove")
                && !analyze_lambda_source.contains("facts.bindings.remove")
                && !save_direct_source.contains("facts.bindings.get"),
            "scope shadowing should use MethodUsageFacts visible-binding helpers"
        );
    }

    #[test]
    fn block_scoped_local_does_not_shadow_field_after_scope() {
        let parsed = crate::parser::parse_java_source(
            r#"
class ScopedFieldReturn {
    int value;

    int f(boolean b) {
        if (b) {
            int value = 1;
        }
        return value;
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "ScopedFieldReturn",
                "f",
            ))
            .expect("method usage should be recorded");

        assert!(
            method_usage.field_uses().iter().any(|use_fact| matches!(
                use_fact,
                FieldUse::Returned { field_name } if field_name == "value"
            )),
            "{method_usage:?}"
        );
        assert!(
            !method_usage
                .all_binding_facts()
                .iter()
                .any(|binding| binding
                    .uses
                    .iter()
                    .any(|use_fact| matches!(use_fact, BindingUse::Returned))),
            "the out-of-scope local must not receive the return use: {method_usage:?}"
        );
    }

    #[test]
    fn instanceof_pattern_binding_read_does_not_use_outer_same_name_binding() {
        let parsed = crate::parser::parse_java_source(
            r#"
class InstanceofPatternUsageScope {
    void f(Object o, String s) {
        if (o instanceof String s) {
            s.toString();
        }
        s.toString();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "InstanceofPatternUsageScope",
                "f",
            ))
            .expect("method usage should be recorded");
        let outer = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "s" && binding.binding.is_some())
            .expect("outer parameter binding should be recorded");
        let receiver_calls = outer
            .uses
            .iter()
            .filter(|usage| {
                matches!(
                    usage,
                    BindingUse::ReceiverForCall { name, .. } if name == "toString"
                )
            })
            .count();

        assert_eq!(
            receiver_calls, 1,
            "pattern variable reads must not be charged to the outer same-name parameter: {outer:?}"
        );
    }

    #[test]
    fn negated_instanceof_else_pattern_binding_read_does_not_use_outer_same_name_binding() {
        let parsed = crate::parser::parse_java_source(
            r#"
class NegatedInstanceofPatternUsageScope {
    void f(Object o, String s) {
        if (!(o instanceof String s)) {
            s.toString();
        } else {
            s.toString();
        }
        s.toString();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "NegatedInstanceofPatternUsageScope",
                "f",
            ))
            .expect("method usage should be recorded");
        let outer = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "s" && binding.binding.is_some())
            .expect("outer parameter binding should be recorded");
        let receiver_calls = outer
            .uses
            .iter()
            .filter(|usage| {
                matches!(
                    usage,
                    BindingUse::ReceiverForCall { name, .. } if name == "toString"
                )
            })
            .count();

        assert_eq!(
            receiver_calls, 2,
            "only the condition-false branch should hide the outer same-name parameter: {outer:?}"
        );
    }

    #[test]
    fn and_pattern_binding_read_does_not_use_outer_same_name_binding() {
        let parsed = crate::parser::parse_java_source(
            r#"
class AndPatternUsageScope {
    void f(Object o, String s) {
        boolean b = o instanceof String s && s.isEmpty();
        s.toString();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "AndPatternUsageScope",
                "f",
            ))
            .expect("method usage should be recorded");
        let outer = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "s" && binding.binding.is_some())
            .expect("outer parameter binding should be recorded");
        let receiver_calls = outer
            .uses
            .iter()
            .filter(|usage| {
                matches!(
                    usage,
                    BindingUse::ReceiverForCall { name, .. } if name == "toString" || name == "isEmpty"
                )
            })
            .count();

        assert_eq!(
            receiver_calls, 1,
            "short-circuit pattern variable reads must not be charged to the outer same-name parameter: {outer:?}"
        );
    }

    #[test]
    fn or_negated_pattern_binding_read_does_not_use_outer_same_name_binding() {
        let parsed = crate::parser::parse_java_source(
            r#"
class OrNegatedPatternUsageScope {
    void f(Object o, String s) {
        boolean b = !(o instanceof String s) || s.isEmpty();
        s.toString();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "OrNegatedPatternUsageScope",
                "f",
            ))
            .expect("method usage should be recorded");
        let outer = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "s" && binding.binding.is_some())
            .expect("outer parameter binding should be recorded");
        let receiver_calls = outer
            .uses
            .iter()
            .filter(|usage| {
                matches!(
                    usage,
                    BindingUse::ReceiverForCall { name, .. } if name == "toString" || name == "isEmpty"
                )
            })
            .count();

        assert_eq!(
            receiver_calls, 1,
            "negated short-circuit pattern variable reads must not be charged to the outer same-name parameter: {outer:?}"
        );
    }

    #[test]
    fn ternary_pattern_binding_read_does_not_use_outer_same_name_binding() {
        let parsed = crate::parser::parse_java_source(
            r#"
class TernaryPatternUsageScope {
    void f(Object o, String s) {
        int n = (o instanceof String s) ? s.length() : 0;
        s.toString();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "TernaryPatternUsageScope",
                "f",
            ))
            .expect("method usage should be recorded");
        let outer = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "s" && binding.binding.is_some())
            .expect("outer parameter binding should be recorded");
        let receiver_calls = outer
            .uses
            .iter()
            .filter(|usage| {
                matches!(
                    usage,
                    BindingUse::ReceiverForCall { name, .. } if name == "toString" || name == "length"
                )
            })
            .count();

        assert_eq!(
            receiver_calls, 1,
            "ternary pattern variable reads must not be charged to the outer same-name parameter: {outer:?}"
        );
    }

    #[test]
    fn switch_expression_pattern_binding_read_does_not_use_outer_same_name_binding() {
        let s_binding = BindingId::new(BindingKind::Param, "s", 0);
        let o_binding = BindingId::new(BindingKind::Param, "o", 0);
        let method = crate::java_ir::MethodDecl {
            original_type_context: None,
            name: "f".to_string(),
            rust_name: None,
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            return_type: JavaType::Void,
            throws: Vec::new(),
            params: vec![
                crate::java_ir::Param {
                    name: "o".to_string(),
                    source_name: "o".to_string(),
                    ty: JavaType::Unknown("Object".to_string()),
                    is_varargs: false,
                    binding: Some(o_binding),
                },
                crate::java_ir::Param {
                    name: "s".to_string(),
                    source_name: "s".to_string(),
                    ty: JavaType::String,
                    is_varargs: false,
                    binding: Some(s_binding),
                },
            ],
            modifiers: Vec::new(),
            body: Some(Block {
                statements: vec![
                    Stmt::VarDecl {
                original_span: Default::default(),
                        is_final: false,
                        ty: JavaType::String,
                        name: "x".to_string(),
                        source_name: "x".to_string(),
                        initializer: Some(Expr::Switch {
                            selector: Box::new(Expr::Var("o".to_string(), Default::default())),
                            cases: vec![
                                crate::java_ir::SwitchExprCase {
                                    labels: vec![SwitchLabel::Expr(Expr::InstanceOf { origin: Default::default(),
                                        expr: Box::new(Expr::Var("o".to_string(), Default::default())),
                                        ty: JavaType::String,
                                        binding: Some("s".to_string()),
                                    })],
                                    value: Expr::Call { origin: Default::default(),
                                        type_args: Vec::new(),
                                        receiver: Some(Box::new(Expr::Var("s".to_string(), Default::default()))),
                                        name: "trim".to_string(),
                                        args: Vec::new(),
                                        resolved: None,
                                    },
                                },
                                crate::java_ir::SwitchExprCase {
                                    labels: vec![SwitchLabel::Default],
                                    value: Expr::Literal(crate::java_ir::Literal::String(
                                        String::new(),
                                    )),
                                },
                            ],
                        }),
                        binding: None,
                    },
                    Stmt::Expr(Expr::Call { origin: Default::default(),
                        type_args: Vec::new(),
                        receiver: Some(Box::new(Expr::Var("s".to_string(), Default::default()))),
                        name: "toString".to_string(),
                        args: Vec::new(),
                        resolved: None,
                    }),
                ],
            }),
            span: crate::diagnostics::Span::default(),
        };
        let ty = TypeDecl {
            source_names: None,
            original_declaration: None,
            compiler_anonymous_origin: None,
            kind: TypeKind::Class,
            name: "SwitchExpressionPatternUsageScope".to_string(),
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            modifiers: Vec::new(),
            extends: None,
            implements: Vec::new(),
            permits: Vec::new(),
            members: vec![Member::Method(method)],
            static_init_blocks: Vec::new(),
            span: crate::diagnostics::Span::default(),
        };
        let usage = analyze_usage(&Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![ty],
        });
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "SwitchExpressionPatternUsageScope",
                "f",
            ))
            .expect("method usage should be recorded");
        let outer = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "s" && binding.binding.is_some())
            .expect("outer parameter binding should be recorded");

        assert_eq!(
            receiver_call_count(outer, &["toString", "trim"]),
            1,
            "switch expression pattern variable reads must not be charged to the outer same-name parameter: {outer:?}"
        );
    }

    #[test]
    fn content_read_method_receiver_also_records_receiver_call_use() {
        let parsed = crate::parser::parse_java_source(
            r#"
class ContentReadReceiverUse {
    String f(String value) {
        return value.toString();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "ContentReadReceiverUse",
                "f",
            ))
            .expect("method usage should be recorded");
        let value = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "value")
            .expect("value binding should be recorded");

        assert!(
            value
                .uses
                .iter()
                .any(|usage| matches!(usage, BindingUse::ContentRead)),
            "{value:?}"
        );
        assert!(
            value.uses.iter().any(|usage| matches!(
                usage,
                BindingUse::ReceiverForCall { name, .. } if name == "toString"
            )),
            "{value:?}"
        );
    }

    #[test]
    fn lambda_keyword_param_scope_uses_source_name() {
        let parsed = crate::parser::parse_java_source(
            r#"
class LambdaKeywordParamScope {
    void f(String self) {
        java.util.function.Function<String, String> mapper = self -> self.toString();
        self.toString();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage
            .methods
            .get(&UsageMethodKey::current_rust_method_name(
                "LambdaKeywordParamScope",
                "f",
            ))
            .expect("method usage should be recorded");
        let method_param = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name == "self" && binding.binding.is_some())
            .expect("source-named method parameter should be recorded");
        let receiver_calls = method_param
            .uses
            .iter()
            .filter(|usage| {
                matches!(
                    usage,
                    BindingUse::ReceiverForCall { name, .. } if name == "toString"
                )
            })
            .count();

        assert_eq!(
            receiver_calls, 1,
            "lambda parameter source name must shadow the outer parameter inside the lambda body"
        );
    }

    #[test]
    fn call_receiver_type_uses_current_visible_binding_before_same_name_history() {
        let first = BindingId::new(BindingKind::Local, "value", 0);
        let second = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            first.clone(),
            BindingUseFacts {
                java_ty: JavaType::String,
                ..binding_fact("value", Some(first))
            },
        );
        facts.bindings_by_id.insert(
            second.clone(),
            BindingUseFacts {
                java_ty: JavaType::Primitive(PrimitiveType::Int),
                ..binding_fact("value", Some(second.clone()))
            },
        );
        facts.bindings.insert(
            "value".to_string(),
            BindingUseFacts {
                java_ty: JavaType::Primitive(PrimitiveType::Int),
                ..binding_fact("value", Some(second))
            },
        );

        assert_eq!(
            call_receiver_java_type(Some(&Expr::Var("value".to_string(), Default::default())), &facts),
            Some(JavaType::Primitive(PrimitiveType::Int))
        );
        assert_eq!(
            call_result_receiver_type(&Expr::Var("value".to_string(), Default::default()), &facts),
            Some(JavaType::Primitive(PrimitiveType::Int))
        );
    }

    #[test]
    fn call_receiver_type_reads_authoritative_binding_id_fact() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            binding.clone(),
            BindingUseFacts {
                java_ty: JavaType::Primitive(PrimitiveType::Int),
                ..binding_fact("value", Some(binding.clone()))
            },
        );
        facts.bindings.insert(
            "value".to_string(),
            BindingUseFacts {
                java_ty: JavaType::String,
                ..binding_fact("value", Some(binding))
            },
        );

        assert_eq!(
            call_receiver_java_type(Some(&Expr::Var("value".to_string(), Default::default())), &facts),
            Some(JavaType::Primitive(PrimitiveType::Int))
        );
        assert_eq!(
            call_result_receiver_type(&Expr::Var("value".to_string(), Default::default()), &facts),
            Some(JavaType::Primitive(PrimitiveType::Int))
        );
    }

    #[test]
    fn call_receiver_type_rejects_stale_visible_name_binding() {
        let binding = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings.insert(
            "value".to_string(),
            BindingUseFacts {
                java_ty: JavaType::Primitive(PrimitiveType::Int),
                ..binding_fact("value", Some(binding))
            },
        );

        assert_eq!(
            call_receiver_java_type(Some(&Expr::Var("value".to_string(), Default::default())), &facts),
            None
        );
        assert_eq!(
            call_result_receiver_type(&Expr::Var("value".to_string(), Default::default()), &facts),
            None
        );
    }

    #[test]
    fn call_receiver_type_uses_legacy_name_when_unambiguous() {
        let mut facts = MethodUsageFacts::default();
        facts
            .bindings
            .insert("value".to_string(), binding_fact("value", None));

        assert_eq!(
            call_receiver_java_type(Some(&Expr::Var("value".to_string(), Default::default())), &facts),
            Some(JavaType::String)
        );
        assert_eq!(
            call_result_receiver_type(&Expr::Var("value".to_string(), Default::default()), &facts),
            Some(JavaType::String)
        );
    }

    #[test]
    fn call_receiver_type_rejects_same_name_history_without_visible_binding_even_when_types_agree()
    {
        let first = BindingId::new(BindingKind::Local, "value", 0);
        let second = BindingId::new(BindingKind::Local, "value", 1);
        let mut facts = MethodUsageFacts::default();
        facts.bindings_by_id.insert(
            first.clone(),
            BindingUseFacts {
                java_ty: JavaType::String,
                ..binding_fact("value", Some(first))
            },
        );
        facts.bindings_by_id.insert(
            second.clone(),
            BindingUseFacts {
                java_ty: JavaType::String,
                ..binding_fact("value", Some(second))
            },
        );

        assert_eq!(
            call_receiver_java_type(Some(&Expr::Var("value".to_string(), Default::default())), &facts),
            None
        );
        assert_eq!(
            call_result_receiver_type(&Expr::Var("value".to_string(), Default::default()), &facts),
            None
        );
    }

    fn mut_borrow_abi(owner: &str) -> FacadeAbiFact {
        FacadeAbiFact {
            key: FactCallableKey::method(owner, "copyInto", Staticness::Instance, 1),
            rust_path: "copy_into".to_string(),
            receiver: ReceiverAbi::BorrowedSelf,
            args: vec![FacadeSlot::MutBorrowed],
            return_slot: FacadeSlot::Owned,
            result: ResultAbi::Plain,
            borrow_source: None::<BorrowSource>,
            borrowed_return_recovery: None::<BorrowedReturnRecovery>,
            provenance: FactProvenance::UserOverride,
        }
    }

    #[test]
    fn facade_abi_receiver_match_rejects_wrong_local_receiver_type() {
        let binding_id = BindingId::new(BindingKind::Local, "helper", 0);
        let mut usage = MethodUsageFacts::default();
        let helper = BindingUseFacts {
            java_ty: JavaType::Named {
                name: "OtherHelper".to_string(),
                args: Vec::new(),
            },
            ..binding_fact("helper", Some(binding_id.clone()))
        };
        usage.bindings_by_id.insert(binding_id, helper.clone());
        usage.bindings.insert("helper".to_string(), helper);

        let mut facts = FactSet::default();
        facts.facade_abi_facts.push(mut_borrow_abi("CopyHelper"));
        let fields = HashSet::from(["out".to_string()]);

        assert!(
            !call_mut_borrow_arg_targets_self_field(
                Some(&Expr::Var("helper".to_string(), Default::default())),
                "copyInto",
                &[Expr::Var("out".to_string(), Default::default())],
                &usage,
                &fields,
                &facts,
            ),
            "a local receiver of a different Java type must not claim CopyHelper's mut-borrow ABI"
        );
    }

    #[test]
    fn facade_abi_receiver_match_accepts_matching_local_receiver_type() {
        let binding_id = BindingId::new(BindingKind::Local, "helper", 0);
        let mut usage = MethodUsageFacts::default();
        let helper = BindingUseFacts {
            java_ty: JavaType::Named {
                name: "CopyHelper".to_string(),
                args: Vec::new(),
            },
            ..binding_fact("helper", Some(binding_id.clone()))
        };
        usage.bindings_by_id.insert(binding_id, helper.clone());
        usage.bindings.insert("helper".to_string(), helper);

        let mut facts = FactSet::default();
        facts.facade_abi_facts.push(mut_borrow_abi("CopyHelper"));
        let fields = HashSet::from(["out".to_string()]);

        assert!(call_mut_borrow_arg_targets_self_field(
            Some(&Expr::Var("helper".to_string(), Default::default())),
            "copyInto",
            &[Expr::Var("out".to_string(), Default::default())],
            &usage,
            &fields,
            &facts,
        ));
    }

    #[test]
    fn facade_abi_receiver_match_rejects_same_name_history_without_visible_binding() {
        let first = BindingId::new(BindingKind::Local, "helper", 0);
        let second = BindingId::new(BindingKind::Local, "helper", 1);
        let mut usage = MethodUsageFacts::default();
        for binding in [first, second] {
            usage.bindings_by_id.insert(
                binding.clone(),
                BindingUseFacts {
                    java_ty: JavaType::Named {
                        name: "CopyHelper".to_string(),
                        args: Vec::new(),
                    },
                    ..binding_fact("helper", Some(binding))
                },
            );
        }

        let mut facts = FactSet::default();
        facts.facade_abi_facts.push(mut_borrow_abi("CopyHelper"));
        let fields = HashSet::from(["out".to_string()]);

        assert!(
            !call_mut_borrow_arg_targets_self_field(
                Some(&Expr::Var("helper".to_string(), Default::default())),
                "copyInto",
                &[Expr::Var("out".to_string(), Default::default())],
                &usage,
                &fields,
                &facts,
            ),
            "receiver ABI matching must not recover a type from non-visible same-name history"
        );
    }

    #[test]
    fn facade_abi_receiver_match_restricts_idless_fallback_to_static_owners() {
        let usage = MethodUsageFacts::default();

        assert!(
            !facade_abi_matches_call_receiver(
                "StringUtils",
                Some(&Expr::Var("string_utils".to_string(), Default::default())),
                &usage,
            ),
            "id-less facade ABI matching must not promote arbitrary local-looking names to owners"
        );
        assert!(
            facade_abi_matches_call_receiver(
                "StringUtils",
                Some(&Expr::Var("StringUtils".to_string(), Default::default())),
                &usage,
            ),
            "explicit static-owner pseudo receivers remain valid id-less compatibility input"
        );
    }

    #[test]
    fn resolved_camel_case_field_receiver_retains_declared_collection_type() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.ArrayList;
            import java.util.List;
            class Values {
                private final List<String> recordList = new ArrayList<>();
                String maybeValue(String input) { return input.isEmpty() ? null : input; }
                void addValue(String input) { this.recordList.add(maybeValue(input)); }
            }
            "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let ty = &resolved.program.types[0];
        let method = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "addValue" => Some(method),
                _ => None,
            })
            .expect("addValue");
        let usage = analyze_usage(&resolved.program);
        let method_usage = usage.source_method_usage(ty, method).expect("method usage");
        assert!(
            method_usage.field_uses().iter().any(|usage| matches!(
                usage,
                FieldUse::ReceiverForCall {
                    field_name,
                    receiver_type: Some(JavaType::Named { name, args }),
                    name: method_name,
                    nullable_source_call_arg_indices,
                    ..
                } if field_name == "recordList"
                    && name == "List"
                    && args == &[JavaType::String]
                    && method_name == "add"
                    && nullable_source_call_arg_indices == &[0]
            )),
            "{:#?}",
            method_usage.field_uses()
        );
    }

    #[test]
    fn direct_collection_add_sees_typed_nullable_source_call_return() {
        let parsed = crate::parser::parse_java_source(
            r#"
            import java.util.ArrayList;
            import java.util.List;
            class Values {
                String first(List<String> values) { return values.get(0); }
                void copyFirst(List<String> values) {
                    List<String> copied = new ArrayList<String>();
                    copied.add(first(values));
                }
            }
            "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let ty = &resolved.program.types[0];
        let method = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "copyFirst" => Some(method),
                _ => None,
            })
            .expect("copyFirst");
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let method_usage = usage.source_method_usage(ty, method).expect("method usage");
        let copied = method_usage
            .all_binding_facts()
            .into_iter()
            .find(|binding| binding.name() == "copied")
            .expect("copied binding");
        assert!(
            copied.uses().iter().any(|usage| matches!(
                usage,
                BindingUse::ReceiverForCall {
                    name,
                    nullable_source_call_arg_indices,
                    ..
                } if name == "add" && nullable_source_call_arg_indices == &[0]
            )),
            "{:#?}",
            copied.uses()
        );

        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let copied_shape = signatures
            .method_signature(ty, method)
            .expect("copyFirst signature")
            .locals()
            .iter()
            .find(|local| local.name() == "copied")
            .expect("copied local")
            .shape();
        assert!(
            copied_shape
                .sequence_element_type()
                .and_then(|element| crate::types::optional_element_type(&element))
                .is_some(),
            "{copied_shape:#?}"
        );
    }
}

/// A selected native StreamSupport boundary retaining an actual source value.
/// This is value flow, not a generic qualifier/subtyping relation.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct SourceSpliteratorRetentionUse {
    pub caller_owner:String,
    pub caller:Option<JavaCallableKey>,
    pub body_kind:String,
    pub ordinal:usize,
    pub factory:String,
    pub source_type:JavaType,
}

/// Read canonical resolved call identities; never rebuild static imports from
/// the merged context. Unknown/unselected or source-owned StreamSupport does
/// not create a provider demand. Raw/interface-typed origins without a concrete
/// source producer remain absent, not guessed to be one parsed implementation.
pub(crate) fn source_spliterator_retention_uses(program:&Program,facts:&FactSet)->Vec<SourceSpliteratorRetentionUse> {
    fn declarations<'a>(types:&'a[TypeDecl],out:&mut Vec<&'a TypeDecl>) {
        for ty in types {out.push(ty);for member in &ty.members {if let Member::Type(n)=member {declarations(std::slice::from_ref(n),out)}}}
    }
    let mut all=Vec::new();declarations(&program.types,&mut all);
    let symbols=crate::resolve::source_symbols_from_canonical_program(program);
    let platform="java.util.stream.StreamSupport";
    if symbols.has_source_type(platform) {return Vec::new();}
    let mut base=TypeEnv::new();
    for owner in &all {
        for inherited in crate::inherited_members::inherited_instance_field_refs_for_type_in_programs(owner,&[program]) {
            base.insert_type_field(&owner.name,&inherited.field().name,inherited.field().ty.clone());
            if let Some(names)=&owner.source_names {base.insert_type_field(&names.canonical,&inherited.field().name,inherited.field().ty.clone());}
        }
        for member in &owner.members {if let Member::Field(field)=member {
            base.insert_type_field(&owner.name,&field.name,field.ty.clone());
            if let Some(names)=&owner.source_names {base.insert_type_field(&names.canonical,&field.name,field.ty.clone());}
        }}
    }
    let mut result=Vec::new();
    for owner in all {
        let mut owner_env=base.clone();owner_env.bind_this_type(owner);
        for inherited in crate::inherited_members::inherited_instance_field_refs_for_type_in_programs(owner,&[program]) {
            owner_env.insert_field(&inherited.field().name,inherited.field().ty.clone());
        }
        // Own fields shadow inherited fields, including their source type.
        for member in &owner.members {if let Member::Field(field)=member {owner_env.insert_field(&field.name,field.ty.clone());}}
        let mut scan=|body:&Block,params:&[Param],caller:Option<JavaCallableKey>,body_kind:String| {
            let mut env=owner_env.clone();for param in params {env.insert_param(&param.name,param.ty.clone());env.insert_param(&param.source_name,param.ty.clone());}
            let allowed=source_spliterator_callable_expr_addresses(body);
            let mut ordinal=0usize;
            crate::semantic_analysis::walk_block_exprs_with_types(body,&env,&mut |expr,types| {
                if !allowed.contains(&(expr as *const Expr as usize)) {return;}
                let Expr::Call {resolved:Some(selected),name,args,..}=expr else {return;};
                let index=ordinal;ordinal+=1;
                if selected.kind!=crate::java_ir::CallKind::Static || selected.declaring_type!=platform || args.len()!=2
                    || !matches!(name.as_str(),"stream"|"intStream"|"longStream"|"doubleStream") {return;}
                let source_type=match &args[0] {
                    Expr::New {resolved,ty,body:None,..}=>resolved.as_ref().map(|r|r.constructed_type.clone()).unwrap_or_else(||ty.clone()),
                    Expr::New {body:Some(_),..}=>return,
                    Expr::Call {resolved:Some(call),..}=>call.return_type.clone(),
                    source=>crate::types::infer_expr_type(source,types),
                };
                result.push(SourceSpliteratorRetentionUse {caller_owner:owner.name.clone(),caller:caller.clone(),body_kind:body_kind.clone(),ordinal:index,factory:name.clone(),source_type});
            });
        };
        for member in &owner.members {
            match member {
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })=>{if let Some(body)=&method.body {scan(body,&method.params,Some(JavaCallableKey::source_method_for_type(owner,method)),"method".into());}},
                Member::Constructor(ctor)=>{if let Some(body)=&ctor.body {scan(body,&ctor.params,None,"constructor".into());}},
                Member::Field(field)=>{if let Some(value)=&field.initializer {scan(&Block{statements:vec![Stmt::Expr(value.clone())]},&[],None,format!("field:{}",field.name));}},
                _=>{},
            }
        }
        for (index,block) in owner.static_init_blocks.iter().enumerate() {scan(&block.block,&[],None,format!("static:{index}"));}
    }
    // The fact parameter is intentionally retained in the API: only positively
    // resolved native owners are eligible today; no implicit domain upgrade.
    let _=facts;
    result
}

// Session-local pointer membership only, never persisted as a source identity.
// The general typed walker enters anonymous/local bodies with enclosing this
// metadata; exclude those scopes here until they have their own owner proof.
fn source_spliterator_callable_expr_addresses(body:&Block)->HashSet<usize> {
    fn expression(expr:&Expr,out:&mut HashSet<usize>) {
        crate::semantic_analysis::walk_expr_outside_lambdas(expr,&mut |value| {
            out.insert(value as *const Expr as usize);
            if let Expr::Lambda{body,..}=value {match body {
                LambdaBody::Expr(expr)=>expression(expr,out),
                LambdaBody::Block(block)=>block_expressions(block,out),
            }}
        });
    }
    fn block_expressions(body:&Block,out:&mut HashSet<usize>) {
        crate::semantic_analysis::walk_block_stmts(body,&mut |stmt|match stmt {
            Stmt::VarDecl{initializer:Some(value),..}|Stmt::Expr(value)|Stmt::Throw(value)|Stmt::Return(Some(value))=>expression(value,out),
            Stmt::Assign{target,value}=>{expression(target,out);expression(value,out);},
            Stmt::If{condition,..}|Stmt::While{condition,..}|Stmt::DoWhile{condition,..}=>expression(condition,out),
            Stmt::For{condition,update,..}=>{if let Some(condition)=condition {expression(condition,out);} for value in update {expression(value,out);}},
            Stmt::EnhancedFor{iterable,..}=>expression(iterable,out),
            Stmt::Switch{selector,cases,..}=>{expression(selector,out);for case in cases {for label in &case.labels {if let SwitchLabel::Expr(value)=label {expression(value,out);}}}},
            Stmt::ConstructorInvocation{args,..}=>{for arg in args {expression(arg,out);}},
            _=>{},
        });
    }
    let mut out=HashSet::new();block_expressions(body,&mut out);out
}

fn physical_raw_storage_destination(mut slot:NativeCollectionStorageSlot,facts:&MethodUsageFacts,context:&UsageAnalysisContext<'_>)->NativeCollectionStorageSlot {
    let physical=match &slot.root {
        NativeCollectionStorageRoot::Binding(binding)=>facts.raw_binding_types.get(binding).cloned(),
        NativeCollectionStorageRoot::Return=>facts.raw_return_type.clone(),
        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field{owner,name})=>context.raw_storage.field(owner,name),
        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call))=>context.raw_storage.result(call),
        NativeCollectionStorageRoot::MethodArgument{call,index}=>context.raw_storage.param(&call.declaring_type,&call.rust_name,*index),
        NativeCollectionStorageRoot::ConstructorArgument{call,index}=>context.raw_storage.constructor_param(&call.declaring_type,&call.rust_name,*index),
    };
    if let Some(mut physical)=physical {
        if crate::types::nullable_element_type(&slot.root_ty).is_some(){physical=crate::types::nullable_java_type(physical);}
        if let Some(child)=crate::slot_shape::RustSlotShape::native_child_type_at_path(&physical,&slot.path){slot.root_ty=physical;slot.ty=child;}
    }
    slot
}

#[cfg(test)]
mod value_field_receiver_contracts {
    use super::*;
    #[test]fn value_field_receiver_effects_follow_real_value_declarations(){
        let source="class Owner{static class OptionComparator{}int optionComparator;static class Slot{}static int slot;void set(int value){this.optionComparator=value;}void setImplicit(int value){optionComparator=value;}void update(int value){this.slot=value;}}";
        let parsed=crate::parser::parse_java_source(source);let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.extend_from(resolved.facts);
        let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&facts,&FactSet::default());let owner=&resolved.program.types[0];
        for member in &owner.members {if let Member::Method(method) =member {
            let expected=method.name!="update";
            assert_eq!(semantic.usage.source_method_usage(owner,method).unwrap().mutates_self(),expected,"{}",method.name);
            let effect=semantic.facts.method_receiver_mutability_for(&owner.name,&method.name);
            assert_eq!(effect,Some(if expected{crate::facts::ReceiverMutabilityFact::MutatesReceiver}else{crate::facts::ReceiverMutabilityFact::ReadOnly}),"{}",method.name);
        }}
    }
}

#[cfg(test)]
mod qualified_new_usage_contracts {
    use super::*;
    #[test]
    fn qualifier_reads_assignments_and_calls_precede_constructor_arguments() {
        let source = r#"
class Outer { class Inner { Inner(int value) {} } }
class QualifiedUse {
    static Outer next() { return null; }
    static int mark() { return 1; }
    static Outer.Inner read(Outer outer) { return outer.new Inner(mark()) {}; }
    static Outer.Inner assigned(Outer outer) { return (outer=next()).new Inner(mark()) {}; }
    static Outer.Inner aliased(Outer outer, Outer other) { return (outer=other).new Inner(mark()) {}; }
}
"#;
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let usage=analyze_usage_with_facts(&resolved.program,&resolved.facts);
        let owner=resolved.program.types.iter().find(|ty|ty.name=="QualifiedUse").unwrap();
        for member in &owner.members {
            let Member::Method(method) =member else{continue};
            if !matches!(method.name.as_str(),"read"|"assigned"){continue;}
            let body=usage.source_method_usage(owner,method).unwrap();
            let binding=body.binding_facts_for_param(&method.params[0]).unwrap();
            let Stmt::Return(Some(Expr::New{qualifier:Some(_),body:Some(_),resolved:constructor,..}))=&method.body.as_ref().unwrap().statements[0]
                else{panic!("actual qualified anonymous creation is required")};
            assert!(constructor.is_none(),"this traversal contract explicitly lacks selected source-constructor proof");
            let calls=body.call_sites().iter().map(CallSiteUse::name).collect::<Vec<_>>();
            // This cross-owner syntax exercises child traversal even when
            // resolution has no selected constructor. Positive retention
            // admission is covered separately with a real selected source
            // owner and capture, not inferred from the name Inner.
            if method.name=="read" {
                assert!(binding.uses().contains(&BindingUse::ContentRead),"qualifier is read even without an outer-field use");
                assert_eq!(calls,vec!["mark"]);
            } else {
                assert_eq!(calls,vec!["next","mark"],"qualifier evaluation precedes argument side effects");
                assert!(binding.uses().contains(&BindingUse::Mutated),"qualifier assignment writes its live parameter");
                assert_eq!(body.assigned_call_results().iter().filter(|assigned|
                    Some(&assigned.binding)==binding.binding() && assigned.call.name()=="next").count(),1,
                    "assignment inside qualifier records its exact call-result binding once");
            }
            assert_eq!(body.constructor_call_sites().len(),1);
        }
        let alias=owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name=="aliased"=>Some(method),_=>None,
        }).unwrap();
        let body=usage.source_method_usage(owner,alias).unwrap();
        let target=body.binding_facts_for_param(&alias.params[0]).unwrap();
        let source=body.binding_facts_for_param(&alias.params[1]).unwrap();
        assert!(target.uses().contains(&BindingUse::Mutated));
        assert!(source.uses().iter().any(|usage|matches!(usage,
            BindingUse::AssignedToLocal{local_name,local_binding}
                if local_name=="outer" && local_binding.as_ref()==target.binding())),
            "the qualifier assignment preserves the source-to-live-target alias edge");
        assert!(body.assigned_call_results().is_empty(),"a Var RHS must not fabricate a call-result row");
        assert_eq!(body.call_sites().iter().map(CallSiteUse::name).collect::<Vec<_>>(),vec!["mark"]);
    }
    #[test]
    fn stored_source_outer_retention_reaches_the_existing_storage_parameter_abi() {
        let parsed=crate::parser::parse_java_source(include_str!(
            "../tests/fixtures/AnonymousSourceConstructorProtocolProbe.java"));
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let owner=resolved.program.types.iter().find(|ty|
            ty.name=="AnonymousSourceConstructorProtocolProbe").unwrap();
        let method=owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name=="retained"=>Some(method),_=>None,
        }).unwrap();
        let Stmt::Return(Some(Expr::New{qualifier:Some(qualifier),resolved:Some(call),..}))=
            &method.body.as_ref().unwrap().statements[0] else{panic!("actual qualified selected source constructor")};
        assert!(matches!(qualifier.as_ref(),Expr::Var(name, _) if name=="value"));
        assert!(resolved.facts.captures.outer_this_capture_for_type(&call.declaring_type).is_some(),
            "the selected actual inner class, not anonymous spelling, owns the outer association");
        let semantic=crate::semantic_analysis::analyze_program(
            &resolved.program,&resolved.facts,&FactSet::default());
        let body=semantic.usage.source_method_usage(owner,method).unwrap();
        let binding=body.binding_facts_for_param(&method.params[0]).unwrap();
        assert!(binding.uses().contains(&BindingUse::RetainedByCall),"{binding:?}");
        assert_eq!(crate::signature::binding_boundary_policy(binding).kind(),
            Some(crate::signature::SignatureBoundaryKind::EscapingStorage));
        let reps=crate::representation::plan_representations(&resolved.program,&semantic.facts);
        let signatures=crate::signature::solve_signatures_with_facts(
            &resolved.program,&reps,&semantic.usage,&semantic.facts);
        let shape=signatures.method_signature(owner,method).unwrap().params()[0].shape();
        assert_eq!(shape.ownership,crate::slot_shape::OwnershipShape::Owned,
            "the retained inner must observe later mutations of the original outer: {shape:?}");
        let mut missing_capture=resolved.facts.clone();
        missing_capture.captures.owners.clear();
        let unproven=analyze_usage_with_facts(&resolved.program,&missing_capture);
        assert!(!unproven.source_method_usage(owner,method).unwrap()
            .binding_facts_for_param(&method.params[0]).unwrap().uses().contains(&BindingUse::RetainedByCall),
            "a source spelling without the actual capture fact cannot mint retention");
    }
}

#[cfg(test)]
mod stream_iterator_value_domain_contracts {
    use super::*;

    #[test]
    fn stream_iterator_transfers_item_domains_without_aliasing_protocol_roots() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.Iterator;
            import java.util.stream.Stream;
            class StreamCursorDomains {
                static Iterator<Object[]> retained(Stream<Object[]> values) {
                    Iterator<Object[]> cursor = values.limit(1).iterator();
                    return cursor;
                }
            }"#);
        assert!(!parsed.diagnostics.has_errors());
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut external = crate::stdlib::rust_stdlib_signature_facts();
        external.extend_from(resolved.facts.clone());
        for replaced in [false, true] {
            let mut facts = external.clone();
            if replaced {
                facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                    type_name: "java.util.stream.Stream".into(), rust_type_name: "JavaStream".into(),
                    reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
                });
            }
            let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
            let owner = &resolved.program.types[0];
            let method = owner.members.iter().find_map(|member| match member {
                Member::Method(method) if method.name == "retained" => Some(method), _ => None,
            }).unwrap();
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            let between = |source: &NativeCollectionStorageSlot, target: &NativeCollectionStorageSlot| {
                matches!(&source.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "values")
                    && matches!(&target.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "cursor")
            };
            assert_eq!(usage.native_collection_storage_flows().iter().any(|(source, target)|
                between(source, target) && source.path == [0] && target.path == [0]), !replaced,
                "only the selected default iterator transfers its actual Item: {:?}", usage.native_collection_storage_flows());
            assert!(!usage.native_collection_storage_flows().iter().any(|(source, target)|
                between(source, target) && source.path.is_empty() && target.path.is_empty()),
                "Stream and Iterator are distinct protocol objects");
        }
    }
}

#[cfg(test)]
mod retained_primitive_stream_backing_contracts {
    use super::*;

    #[test]
    fn primitive_stored_stages_retain_array_roots_without_protocol_payload_aliases() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.Arrays;
            import java.util.stream.LongStream;
            import java.util.stream.DoubleStream;
            class ArrayStreamRoots {
                static void direct() { long[] values={1,2}; LongStream stream=Arrays.stream(values); }
                static void distinct() { long[] values={1,2}; LongStream stream=Arrays.stream(values).distinct(); }
                static void mapped() { long[] values={1,2}; LongStream stream=Arrays.stream(values).map(value->value+1).filter(value->value>0).distinct(); }
                static void limited() { long[] values={1,2}; LongStream stream=Arrays.stream(values).limit(1).sequential(); }
                static void converted() { double[] values={1,2}; LongStream stream=Arrays.stream(values).mapToLong(value->(long)value).distinct(); }
            }"#);
        assert!(!parsed.diagnostics.has_errors());
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut external = crate::stdlib::rust_stdlib_signature_facts();
        external.extend_from(resolved.facts.clone());
        let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &external, &FactSet::default());
        let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(&resolved.program, &representations, &semantic.usage, &semantic.facts);
        let owner=&resolved.program.types[0];
        for method in owner.members.iter().filter_map(|member| match member { Member::Method(method)=>Some(method),_=>None }) {
            let usage=semantic.usage.source_method_usage(owner,method).unwrap();
            let retained=usage.native_collection_retention_requirements();
            assert!(retained.iter().any(|slot| slot.path.is_empty() && matches!(&slot.root,
                NativeCollectionStorageRoot::Binding(binding) if binding.name()=="values")),"{}: {retained:?}",method.name);
            assert!(!usage.native_collection_storage_flows().iter().any(|(source,target)| source.path.is_empty() && target.path.is_empty()
                && matches!(&source.root,NativeCollectionStorageRoot::Binding(binding) if binding.name()=="values")
                && matches!(&target.root,NativeCollectionStorageRoot::Binding(binding) if binding.name()=="stream")),
                "an array root is not the stream protocol root");
            let signature=signatures.method_signature(owner,method).unwrap();
            let values=signature.locals().iter().find(|local|local.name()=="values").unwrap();
            assert!(values.shape().native_allocation.shared(),"{} must retain the actual array header: {:?}",method.name,values.shape());
            let stream=signature.locals().iter().find(|local|local.name()=="stream").unwrap();
            assert!(crate::slot_shape::RustSlotShape::native_child_type_at_path(&stream.shape().java_ty, &[0]).is_none(),"no invented primitive stream child path");
        }
    }

    #[test]
    fn primitive_callback_captures_are_retained_independently_of_scalar_payloads() {
        let parsed=crate::parser::parse_java_source(r#"
            import java.util.Arrays; import java.util.stream.LongStream;
            class ArrayStreamCaptures {
                static LongStream run() {
                    long[] values={1,2}; long[] captured={3};
                    return Arrays.stream(values).map(value->value+captured[0]).distinct();
                }
            }"#);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let mut external=crate::stdlib::rust_stdlib_signature_facts();external.extend_from(resolved.facts.clone());
        let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&external,&FactSet::default());
        let owner=&resolved.program.types[0];
        let method=owner.members.iter().find_map(|member|match member{Member::Method(method)=>Some(method),_=>None}).unwrap();
        let usage=semantic.usage.source_method_usage(owner,method).unwrap();
        for name in ["values","captured"] {
            assert!(usage.native_collection_retention_requirements().iter().any(|slot|slot.path.is_empty()
                && matches!(&slot.root,NativeCollectionStorageRoot::Binding(binding) if binding.name()==name)),"{name}: {usage:?}");
        }
        assert!(usage.native_callback_environment_domains().iter().any(|(source,target)| source.path.is_empty() && target.path.is_empty()
            && matches!(&source.root,NativeCollectionStorageRoot::Binding(binding) if binding.name()=="captured")),
            "callback environment retention is distinct from scalar yielded-value storage");
    }
}

#[cfg(test)]
mod unary_binding_write_contracts {
    use super::*;

    fn resolve(source: &str) -> crate::resolve::ResolvedProgram {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        resolved
    }

    fn event_count(binding: &BindingUseFacts, event: BindingUse) -> usize {
        binding.uses().iter().filter(|actual| **actual == event).count()
    }

    #[test]
    fn do_condition_updates_write_exact_local_and_solve_mutable_binding() {
        for (update, condition, mutated) in [
            ("++c", "< 3", true), ("c++", "< 3", true),
            ("--c", "> 0", true), ("c--", "> 0", true),
            ("-c", "< 3", false), ("+c", "< 3", false),
            ("~c", "< 3", false),
        ] {
            let resolved = resolve(&format!(
                "class UpdateSite {{ static int run() {{ int c=1; do {{}} while ({update} {condition}); return c; }} }}"
            ));
            let semantic = crate::semantic_analysis::analyze_program(
                &resolved.program, &resolved.facts, &FactSet::default(),
            );
            let owner = &resolved.program.types[0];
            let method = owner.members.iter().find_map(|member| match member {
                Member::Method(method) if method.name == "run" => Some(method), _ => None,
            }).unwrap();
            let body = method.body.as_ref().unwrap();
            let Stmt::VarDecl { binding: Some(id), .. } = &body.statements[0] else {
                panic!("resolved local declaration identity");
            };
            let usage = semantic.usage.source_method_usage(owner, method).unwrap();
            let binding = usage.binding_facts_for_declaration_id(id).unwrap();
            assert_eq!(binding.binding(), Some(id));
            assert_eq!(event_count(binding, BindingUse::Mutated), usize::from(mutated), "{update}: {binding:?}");
            assert_eq!(event_count(binding, BindingUse::ContentRead), 2, "condition and return each read once: {update}");
            let representations = crate::representation::plan_representations(&resolved.program, &semantic.facts);
            let signatures = crate::signature::solve_signatures_with_facts(
                &resolved.program, &representations, &semantic.usage, &semantic.facts,
            );
            let local = signatures.method_signature(owner, method).unwrap().locals().iter()
                .find(|local| local.binding() == id).unwrap();
            assert_eq!(local.binding_mutable(), mutated, "{update}: {local:?}");
        }
    }

    #[test]
    fn nested_and_statement_updates_record_one_write_and_one_operand_read() {
        let resolved = resolve(r#"
            class UpdateEvents {
                static int id(int value) { return value; }
                static int statement(int c) { c++; return 0; }
                static int returned(int c) { return --c; }
                static int initialized(int c) { int result=++c; return result; }
                static int argument(int c) { return id(c--); }
                static int observed(int c) { return -c; }
            }
        "#);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        for method in owner.members.iter().filter_map(|member| match member {
            Member::Method(method) if method.name != "id" => Some(method), _ => None,
        }) {
            let facts = usage.source_method_usage(owner, method).unwrap();
            let binding = facts.binding_facts_for_param(&method.params[0]).unwrap();
            assert_eq!(binding.binding(), method.params[0].binding.as_ref());
            assert_eq!(event_count(binding, BindingUse::Mutated), usize::from(method.name != "observed"), "{}: {binding:?}", method.name);
            assert_eq!(event_count(binding, BindingUse::ContentRead), 1, "{}: {binding:?}", method.name);
        }
    }

    #[test]
    fn scoped_updates_distinguish_declarations_fields_and_array_contents() {
        let resolved = resolve(r#"
            class ScopedUpdates {
                int c;
                static void siblings() {
                    { int c=0; int observed=c; }
                    { int c=0; do {} while (++c<3); }
                }
                int fieldCondition() { do { int c=0; c++; } while (++c<3); return c; }
                static int arrayElement(int[] values) { return values[0]++; }
            }
        "#);
        let usage = analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        let method = |name: &str| owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method), _ => None,
        }).unwrap();
        let siblings = method("siblings");
        let mut declarations = Vec::new();
        crate::semantic_analysis::walk_block_stmts(siblings.body.as_ref().unwrap(), &mut |stmt| {
            if let Stmt::VarDecl { source_name, binding: Some(id), .. } = stmt
                && source_name == "c"
            {
                declarations.push(id.clone());
            }
        });
        assert_eq!(declarations.len(), 2);
        assert_ne!(declarations[0], declarations[1]);
        let facts = usage.source_method_usage(owner, siblings).unwrap();
        for (id, writes) in declarations.iter().zip([0, 1]) {
            let binding = facts.binding_facts_for_declaration_id(id).unwrap();
            assert_eq!(event_count(binding, BindingUse::Mutated), writes, "{binding:?}");
            assert_eq!(event_count(binding, BindingUse::ContentRead), 1, "{binding:?}");
        }
        assert!(!facts.mutates_self(), "both local declarations shadow the field");
        let field = usage.source_method_usage(owner, method("fieldCondition")).unwrap();
        assert!(field.mutates_self(), "the do body local is out of scope in the field update condition");
        let Stmt::DoWhile { body, .. } = &method("fieldCondition").body.as_ref().unwrap().statements[0] else {
            panic!("actual do-while statement");
        };
        let Stmt::VarDecl { binding: Some(local_id), .. } = &body.statements[0] else {
            panic!("actual body-local declaration");
        };
        let local = field.binding_facts_for_declaration_id(local_id).unwrap();
        assert_eq!(event_count(local, BindingUse::Mutated), 1, "the field update must not write the expired local again");
        let array_method = method("arrayElement");
        let array = usage.source_method_usage(owner, array_method).unwrap()
            .binding_facts_for_param(&array_method.params[0]).unwrap();
        assert_eq!(event_count(array, BindingUse::Mutated), 0, "updating an array element does not rebind its header");
        assert_eq!(event_count(array, BindingUse::ContentRead), 1);
    }
}

#[cfg(test)]
mod constructor_effect_closure_contracts {
    use super::*;
    fn check(source: &str, names: &[&str]) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let graph = build_call_graph_with_facts(&resolved.program, &resolved.facts);
        let plan = crate::exception_plan::plan_program_fallibility(&resolved.program, &graph, &resolved.facts);
        for name in names {
            let owner = resolved.program.types.iter().find(|ty| ty.name == *name).unwrap();
            let ctor = owner.members.iter().find_map(|member| match member { Member::Constructor(ctor) => Some(ctor), _ => None });
            let key = ctor.map_or_else(|| CallableKey::constructor_identity(owner.name.clone(), "new"), |ctor| CallableKey::source_constructor_for_type(owner, ctor));
            assert!(plan.returns_result(&key), "missing constructor effect closure for {name}: {:?}", graph.edges());
        }
        let owner = resolved.program.types.iter().find(|ty| ty.name == "Probe").unwrap();
        let make = owner.members.iter().find_map(|member| match member { Member::Method(method) if method.name == "make" => Some(method), _ => None }).unwrap();
        assert!(plan.returns_result(&CallableKey::source_method_for_type(owner, make)), "factory must propagate actual constructor effects");
    }
    #[test]
    fn external_default_super_result_reaches_factory_without_borrowing_same_leaf() {
        for declaration in ["class Child extends Base {}","class Child extends Base {Child(){}}"] {
            let mut parsed=crate::parser::parse_java_source(&format!("import dep.Base; {declaration} class Probe {{static Child make(){{return new Child();}}}}"));
            let foreign=crate::parser::parse_java_source("package q;class Base {Base(){}}");parsed.program.types.extend(foreign.program.types);
            let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
            assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
            let mut facts=resolved.facts.clone();facts.external_constructor_rust_result_facts.push(crate::facts::ExternalConstructorRustResultFact{type_name:"dep.Base".into(),arg_count:0,returns_result:true,provenance:crate::facts::FactProvenance::UserOverride});
            let graph=build_call_graph_with_facts(&resolved.program,&facts);
            let plan=crate::exception_plan::plan_program_fallibility(&resolved.program,&graph,&facts);
            let child=resolved.program.types.iter().find(|ty|ty.name=="Child").unwrap();
            let key=child.members.iter().find_map(|m|match m{Member::Constructor(c)=>Some(CallableKey::source_constructor_for_type(child,c)),_=>None}).unwrap_or_else(||CallableKey::constructor_identity(child.name.clone(),"new"));
            assert!(graph.edges().iter().any(|e|e.caller()==&key&&e.callee()==&CallableKey::external_constructor("dep.Base",0)));
            assert!(plan.returns_result(&key));
            let probe=resolved.program.types.iter().find(|ty|ty.name=="Probe").unwrap();
            let method=probe.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="make"=>Some(m),_=>None}).unwrap();
            assert!(plan.returns_result(&CallableKey::source_method_for_type(probe,method)));
        }
    }
    #[test]
    fn implicit_default_super_effect_reaches_factory_method() {
        check("class Parent { Parent(){throw new IllegalStateException();} } class Child extends Parent {} class Probe { static Child make(){return new Child();} }", &["Parent", "Child"]);
    }
    #[test]
    fn explicit_unwritten_super_effect_reaches_factory_method() {
        check("class Parent { Parent(){throw new IllegalStateException();} } class Child extends Parent { Child(){} } class Probe { static Child make(){return new Child();} }", &["Parent", "Child"]);
    }
    #[test]
    fn written_this_delegation_effect_reaches_factory_method() {
        check("class Parent { Parent(){throw new IllegalStateException();} } class Child extends Parent { Child(){this(1);} Child(int n){} } class Probe { static Child make(){return new Child();} }", &["Parent", "Child"]);
    }
}

#[cfg(test)]
mod comparator_stream_effect_contracts {
    use super::*;
    #[test]
    fn comparator_body_is_invoked_by_terminal_and_keeps_original_site() {
        let parsed = crate::parser::parse_java_source(r#"
            import java.util.stream.Stream;
            class ExtremaEffects {
                static int compare(Integer a, Integer b) { return a.compareTo(b); }
                static java.util.Optional<Integer> run(Stream<Integer> values) {
                    return values.max((a,b) -> compare(a,b));
                }
            }
        "#);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let graph = build_call_graph_with_facts(&resolved.program, &resolved.facts);
        let owner = &resolved.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method), _ => None,
        }).unwrap();
        let Expr::Call { args, .. } = method.body.as_ref().unwrap().statements.iter().find_map(|stmt| match stmt {
            Stmt::Return(Some(expr)) => Some(expr), _ => None,
        }).unwrap() else { panic!("original terminal call"); };
        let Expr::Lambda { body, .. } = &args[0] else { panic!("original binary lambda"); };
        let sites = graph.validate_source_lambda_sites(&resolved.program).unwrap();
        let creator = CallableKey::source_method_for_type(owner, method);
        let callback = sites.source_lambda_callable(body, &creator).expect("actual original comparator body");
        assert!(graph.is_eager_source_callback_body(callback), "max consumes the comparator; creation alone does not");
    }
}

#[cfg(test)]
#[path = "usage_query_receiver_retention_contracts.rs"]
mod query_receiver_retention_contracts;

#[cfg(test)]
#[path = "usage_map_default_tests.rs"]
mod map_default_receiver_contracts;

#[cfg(test)]
#[path = "list_existing_binding_domain_tests.rs"]
mod list_existing_binding_domain_contracts;

#[cfg(test)]
#[path = "usage_stored_source_callback_tests.rs"]
mod stored_source_callback_contracts;

#[cfg(test)]
#[path = "usage_source_composition_contracts.rs"]
mod source_composition_contracts;
