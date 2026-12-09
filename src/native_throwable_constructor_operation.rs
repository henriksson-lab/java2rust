//! Selected message/cause state operations of a bounded native constructor set.
//!
//! An original selected declaration, a checked current body and the current
//! native backend establish this STATE contract only. They do not establish
//! complete constructor execution, allocation, stack state or checked virtual
//! SOURCE endpoints. In particular Throwable constructors invoke virtual
//! fillInStackTrace before their message/cause operations. A known SOURCE
//! override needs implementation; it must not be bypassed by a state helper.
use crate::{
    execution_world::WorldPlan,
    facts::{ExternalLibraryMode, FactProvenance, FactSet},
    java_ir::{Member, Modifier, Program, TypeDecl},
    original_java_authority::{
        ConstructorEdgeKind, ConstructorTargetOrigin, OriginalExecutableContext,
    },
    original_string_type_binding::PreparedCurrentConstructorSelection,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConstructorStateRole {
    DefaultOpenCause,
    MessageOpenCause,
    /// AssertionError(Object) specialized only after an independently proved
    /// final native String operand. Null String becomes the literal "null";
    /// a String can never supply Throwable cause state.
    AssertionStringDetailOpenCause,
    /// String.valueOf(Object) supplies detailMessage, while the nullable raw
    /// input is separately retained by IllegalCharsetNameException.
    IllegalCharsetNameOpenCause,
    VirtualCauseTextInitializedCause,
    ExplicitMessageInitializedCause,
}

pub(crate) struct NativeThrowableConstructorStateOperation<'a> {
    native_owner: &'static str,
    descriptor: &'static str,
    role: ConstructorStateRole,
    // Keep the actual body/backend/world proofs borrowed for the plan's use.
    _current: &'a PreparedCurrentConstructorSelection<'a>,
    _facts: &'a FactSet,
    _world: &'a WorldPlan,
}
impl std::fmt::Debug for NativeThrowableConstructorStateOperation<'_> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("NativeThrowableConstructorStateOperation")
            .field("native_owner", &self.native_owner)
            .field("descriptor", &self.descriptor)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}
impl NativeThrowableConstructorStateOperation<'_> {
    pub(crate) fn native_owner(&self) -> &'static str {
        self.native_owner
    }
    pub(crate) fn declared_descriptor(&self) -> &'static str {
        self.descriptor
    }
    pub(crate) fn role(&self) -> ConstructorStateRole {
        self.role
    }
    pub(crate) fn requires_virtual_cause_text(&self) -> bool {
        self.role == ConstructorStateRole::VirtualCauseTextInitializedCause
    }
    /// State helper only. A Result helper still needs checked SOURCE endpoint
    /// certification and an enclosing Java effect/propagation policy.
    pub(crate) fn runtime_helper(&self) -> &'static str {
        match self.role {
            ConstructorStateRole::DefaultOpenCause | ConstructorStateRole::MessageOpenCause
                | ConstructorStateRole::AssertionStringDetailOpenCause => {
                "JavaException::from_open_cause_constructor"
            }
            ConstructorStateRole::IllegalCharsetNameOpenCause => {
                "JavaException::from_nullable_illegal_charset_name"
            }
            ConstructorStateRole::VirtualCauseTextInitializedCause => {
                "JavaException::from_cause_constructor_result"
            }
            ConstructorStateRole::ExplicitMessageInitializedCause => {
                "JavaException::from_initialized_cause_constructor"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeThrowableConstructorStateRepair {
    AssertionObjectDetail {
        descriptor: String,
    },
    UnimplementedStateOverload {
        native_owner: &'static str,
        descriptor: String,
    },
    SourceFillInStackTraceOverride {
        native_owner: &'static str,
        source_owner: String,
        original_override: bool,
        current_override: bool,
    },
    SourceReceiverNotProved {
        native_owner: &'static str,
    },
    AnonymousFillInStackTraceOverride {
        native_owner: &'static str,
        source_base: String,
        source_site: Option<crate::diagnostics::Span>,
    },
}
#[derive(Debug)]
pub(crate) enum NativeThrowableConstructorStateSelection<'a> {
    Operation(NativeThrowableConstructorStateOperation<'a>),
    NeedsRepair(NativeThrowableConstructorStateRepair),
    NotSelected,
}

pub(crate) fn native_owner(owner: &str) -> Option<&'static str> {
    // These are independently bounded state contracts. The broad transparent
    // message-constructor predicate does not admit arbitrary subclass overloads.
    match owner {
        "java.lang.Throwable" => Some("java.lang.Throwable"),
        "java.lang.Exception" => Some("java.lang.Exception"),
        "java.lang.RuntimeException" => Some("java.lang.RuntimeException"),
        "java.lang.Error" => Some("java.lang.Error"),
        "java.lang.IllegalStateException" => Some("java.lang.IllegalStateException"),
        "java.lang.AssertionError" => Some("java.lang.AssertionError"),
        "java.nio.charset.IllegalCharsetNameException" => Some("java.nio.charset.IllegalCharsetNameException"),
        _ => None,
    }
}
fn replaces(provenance: FactProvenance) -> bool {
    !matches!(
        provenance,
        FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback
    )
}
fn controls(owner: &str, candidate: &str, provenance: FactProvenance) -> bool {
    candidate == owner
        || (provenance != FactProvenance::ParsedSource
            && owner.rsplit('.').next() == Some(candidate))
}
fn types<'a>(program: &'a Program) -> Vec<&'a TypeDecl> {
    fn block<'a>(body: &'a crate::java_ir::Block, out: &mut Vec<&'a TypeDecl>) {
        fn statement<'a>(stmt: &'a crate::java_ir::Stmt, out: &mut Vec<&'a TypeDecl>) {
            use crate::java_ir::Stmt;
            match stmt {
                Stmt::LocalType(ty) => visit(ty, out),
                Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => block(body, out),
                Stmt::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    block(then_block, out);
                    if let Some(body) = else_block {
                        block(body, out);
                    }
                }
                Stmt::While { body, .. }
                | Stmt::DoWhile { body, .. }
                | Stmt::For { body, .. }
                | Stmt::EnhancedFor { body, .. } => block(body, out),
                Stmt::Try {
                    body,
                    catches,
                    finally_block,
                    ..
                } => {
                    block(body, out);
                    for catch in catches {
                        block(&catch.body, out);
                    }
                    if let Some(body) = finally_block {
                        block(body, out);
                    }
                }
                Stmt::Switch { cases, .. } => {
                    for case in cases {
                        for stmt in &case.statements {
                            statement(stmt, out);
                        }
                    }
                }
                _ => {}
            }
        }
        for stmt in &body.statements {
            statement(stmt, out);
        }
    }
    fn visit<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
        out.push(ty);
        for member in &ty.members {
            match member {
                Member::Type(child) => visit(child, out),
                Member::Method(method) => {
                    if let Some(body) = &method.body {
                        block(body, out);
                    }
                }
                Member::Constructor(ctor) => {
                    if let Some(body) = &ctor.body {
                        block(body, out);
                    }
                }
                Member::InstanceInitializer(initializer) => {
                    if let Some(body) = &initializer.frame.body {
                        block(body, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for ty in &program.types {
        visit(ty, &mut out);
    }
    out
}
fn source_controls(owner: &str, program: &Program) -> bool {
    types(program).into_iter().any(|ty| {
        ty.name == owner
            || ty
                .source_names
                .as_ref()
                .is_some_and(|names| names.binary == owner || names.canonical == owner)
    })
}

fn current_native_backend(owner: &str, program: &Program, facts: &FactSet) -> bool {
    if source_controls(owner, program) {
        return false;
    }
    let owns = |name: &str, p| controls(owner, name, p);
    !facts.external_library_packs.iter().any(|row| {
        row.mode == ExternalLibraryMode::RustCrateMapping
            && (row.package_prefix == owner
                || owner
                    .strip_prefix(row.package_prefix.as_str())
                    .is_some_and(|tail| tail.starts_with('.')))
    }) && !facts
        .external_crate_type_mapping_facts
        .iter()
        .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .hierarchy_overrides
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .type_capability_overrides
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .external_original_reference_provider_facts
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .external_constructor_facts
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .external_constructor_argument_effect_facts
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .external_constructor_rust_result_facts
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .external_crate_constructor_mapping_facts
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .unsupported_external_constructor_facts
            .iter()
            .any(|row| owns(&row.type_name, row.provenance) && replaces(row.provenance))
        && !facts
            .facade_abi_facts
            .iter()
            .any(|row| owns(row.key.owner_type(), row.provenance) && replaces(row.provenance))
        && !facts.external_api_effect_facts.iter().any(|row| {
            row.receiver_type
                .as_deref()
                .is_some_and(|name| owns(name, row.provenance))
                && replaces(row.provenance)
        })
        && !facts.external_api_argument_effect_facts.iter().any(|row| {
            row.receiver_type
                .as_deref()
                .is_some_and(|name| owns(name, row.provenance))
                && replaces(row.provenance)
        })
        && !facts.external_rust_return_type_facts.iter().any(|row| {
            row.receiver_type
                .as_deref()
                .is_some_and(|name| owns(name, row.provenance))
                && replaces(row.provenance)
        })
        && !facts.external_rust_result_facts.iter().any(|row| {
            row.receiver_type
                .as_deref()
                .is_some_and(|name| owns(name, row.provenance))
                && replaces(row.provenance)
        })
        && !facts
            .external_crate_api_mapping_facts
            .iter()
            .any(|row| owns(&row.receiver_type, row.provenance) && replaces(row.provenance))
}

fn has_fill_override(owner: &TypeDecl) -> bool {
    owner.members.iter().any(|member| {
        matches!(member, Member::Method(method)
        if method.name == "fillInStackTrace" && method.params.is_empty()
            && !method.modifiers.contains(&Modifier::Static))
    })
}
fn original_fill_override(current: &TypeDecl) -> Option<bool> {
    let declaration = current
        .source_names
        .as_ref()?
        .original_declaration
        .as_ref()?;
    let original = crate::parser::parse_java_source(&declaration.original_source_arc());
    if original.diagnostics.has_errors() {
        return None;
    }
    let mut matches = types(&original.program).into_iter().filter(|ty| {
        ty.source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref())
            == Some(declaration)
    });
    let selected = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(has_fill_override(selected))
}
fn source_receiver_repair(
    current: &PreparedCurrentConstructorSelection<'_>,
    owner: &'static str,
) -> Option<NativeThrowableConstructorStateRepair> {
    let selected = current.original_selection();
    if selected.kind() == ConstructorEdgeKind::New {
        return None;
    }
    let OriginalExecutableContext::NamedCallable(caller) = selected.context() else {
        return Some(
            NativeThrowableConstructorStateRepair::SourceReceiverNotProved {
                native_owner: owner,
            },
        );
    };
    let declarations = types(current.current_program());
    let mut receivers = declarations.iter().copied().filter(|ty| {
        ty.source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref())
            .is_some_and(|declaration| caller.is_direct_constructor_of(declaration))
    });
    let Some(receiver) = receivers.next() else {
        return Some(
            NativeThrowableConstructorStateRepair::SourceReceiverNotProved {
                native_owner: owner,
            },
        );
    };
    if receivers.next().is_some() {
        return Some(
            NativeThrowableConstructorStateRepair::SourceReceiverNotProved {
                native_owner: owner,
            },
        );
    }
    let mut anonymous = None;
    crate::semantic_analysis::walk_program_exprs(current.current_program(), &mut |expr| {
        let crate::java_ir::Expr::New {
            ty: crate::java_ir::JavaType::Named { name, .. },
            body: Some(members),
            origin,
            ..
        } = expr
        else {
            return;
        };
        if !members.iter().any(|member| {
            matches!(member, Member::Method(method)
            if method.name == "fillInStackTrace" && method.params.is_empty()
                && !method.modifiers.contains(&Modifier::Static))
        }) {
            return;
        }
        let Some(base) = crate::inherited_members::find_type_decl_for_owner_context(
            current.current_program(),
            &receiver.name,
            name,
        ) else {
            return;
        };
        if crate::inherited_members::source_class_ancestor_type_arguments(
            current.current_program(),
            base,
            receiver,
        )
        .is_some()
        {
            anonymous = Some(
                NativeThrowableConstructorStateRepair::AnonymousFillInStackTraceOverride {
                    native_owner: owner,
                    source_base: base.name.clone(),
                    source_site: origin.source_span(),
                },
            );
        }
    });
    if anonymous.is_some() {
        return anonymous;
    }
    for candidate in declarations {
        // A native super call runs on the most-derived SOURCE receiver. Known
        // descendants can override fillInStackTrace even when this owner does not.
        if crate::inherited_members::source_class_ancestor_type_arguments(
            current.current_program(),
            candidate,
            receiver,
        )
        .is_none()
        {
            continue;
        }
        let current_override = has_fill_override(candidate);
        let Some(original_override) = original_fill_override(candidate) else {
            return Some(
                NativeThrowableConstructorStateRepair::SourceReceiverNotProved {
                    native_owner: owner,
                },
            );
        };
        if current_override || original_override {
            return Some(
                NativeThrowableConstructorStateRepair::SourceFillInStackTraceOverride {
                    native_owner: owner,
                    source_owner: candidate.name.clone(),
                    original_override,
                    current_override,
                },
            );
        }
    }
    None
}

/// A refinement of the same selected constructor STATE contract, not an
/// Object-detail implementation. The caller must additionally prove that this
/// exact current operand has the selected physical native String header. The
/// opaque String owner cannot substitute for that physical/lexical proof.
pub(crate) fn select_string_assertion_detail<'a>(
    current: &'a PreparedCurrentConstructorSelection<'a>,
    facts: &'a FactSet,
    world: &'a WorldPlan,
    _string_owner: crate::native_jdk_string::NativeJdkStringOwner,
) -> NativeThrowableConstructorStateSelection<'a> {
    match select(current, facts, world) {
        NativeThrowableConstructorStateSelection::NeedsRepair(
            NativeThrowableConstructorStateRepair::AssertionObjectDetail { descriptor },
        ) if descriptor == "(Ljava/lang/Object;)V" => {
            NativeThrowableConstructorStateSelection::Operation(
                NativeThrowableConstructorStateOperation {
                    native_owner: "java.lang.AssertionError",
                    descriptor: "(Ljava/lang/Object;)V",
                    role: ConstructorStateRole::AssertionStringDetailOpenCause,
                    _current: current,
                    _facts: facts,
                    _world: world,
                },
            )
        }
        other => other,
    }
}

pub(crate) fn select<'a>(
    current: &'a PreparedCurrentConstructorSelection<'a>,
    facts: &'a FactSet,
    world: &'a WorldPlan,
) -> NativeThrowableConstructorStateSelection<'a> {
    use NativeThrowableConstructorStateSelection::*;
    let selected = current.original_selection();
    if world.is_jvm()
        || selected.target_origin() != ConstructorTargetOrigin::Class
        || selected.target_module() != "java.base"
    {
        return NotSelected;
    }
    let Some(owner) = native_owner(selected.target_binary_owner()) else {
        return NotSelected;
    };
    // The Throwable and String state machinery is shared by every bounded row.
    // An explicitly replaced dependency cannot borrow this native ABI either.
    let parents: &[&str] = match owner {
        "java.lang.RuntimeException" => &["java.lang.Exception"],
        "java.lang.IllegalStateException" => &["java.lang.RuntimeException", "java.lang.Exception"],
        "java.lang.AssertionError" => &["java.lang.Error"],
        "java.nio.charset.IllegalCharsetNameException" => &[
            "java.lang.IllegalArgumentException", "java.lang.RuntimeException", "java.lang.Exception",
        ],
        _ => &[],
    };
    if [owner, "java.lang.Throwable", "java.lang.String"]
        .into_iter()
        .chain(parents.iter().copied())
        .any(|owner| !current_native_backend(owner, current.current_program(), facts))
    {
        return NotSelected;
    }
    if let Some(repair) = source_receiver_repair(current, owner) {
        return NeedsRepair(repair);
    }
    if owner == "java.nio.charset.IllegalCharsetNameException" {
        // This is deliberately not the transparent Throwable(String) role:
        // null becomes the message literal "null" but remains a null payload.
        // The shared current receiver audit above still refuses a skipped
        // known SOURCE fillInStackTrace callback before publishing this state.
        if selected.declared_erasure_descriptor() != "(Ljava/lang/String;)V" {
            return NeedsRepair(NativeThrowableConstructorStateRepair::UnimplementedStateOverload {
                native_owner: owner, descriptor: selected.declared_erasure_descriptor().into(),
            });
        }
        return Operation(NativeThrowableConstructorStateOperation {
            native_owner: owner,
            descriptor: "(Ljava/lang/String;)V",
            role: ConstructorStateRole::IllegalCharsetNameOpenCause,
            _current: current, _facts: facts, _world: world,
        });
    }
    if owner == "java.lang.AssertionError" {
        // OpenJDK's public int overload delegates with String.valueOf(int).
        // The existing primitive detail transport supplies that message and
        // leaves Throwable's cause available for one initCause call.
        if selected.declared_erasure_descriptor() == "(I)V" {
            return Operation(NativeThrowableConstructorStateOperation {
                native_owner: owner,
                descriptor: "(I)V",
                role: ConstructorStateRole::MessageOpenCause,
                _current: current, _facts: facts, _world: world,
            });
        }
        // The current runtime has no correct Object-detail helper. A Throwable
        // actual argument does not change this selected Object descriptor into
        // Throwable(Throwable), including null/cause-initialization semantics.
        return NeedsRepair(
            if selected.declared_erasure_descriptor() == "(Ljava/lang/Object;)V" {
                NativeThrowableConstructorStateRepair::AssertionObjectDetail {
                    descriptor: selected.declared_erasure_descriptor().into(),
                }
            } else {
                NativeThrowableConstructorStateRepair::UnimplementedStateOverload {
                    native_owner: owner,
                    descriptor: selected.declared_erasure_descriptor().into(),
                }
            },
        );
    }
    debug_assert!(crate::stdlib::native_exception_message_constructor_is_transparent(owner));
    let (descriptor, role) = match selected.declared_erasure_descriptor() {
        "()V" => ("()V", ConstructorStateRole::DefaultOpenCause),
        "(Ljava/lang/String;)V" => (
            "(Ljava/lang/String;)V",
            ConstructorStateRole::MessageOpenCause,
        ),
        "(Ljava/lang/Throwable;)V" => (
            "(Ljava/lang/Throwable;)V",
            ConstructorStateRole::VirtualCauseTextInitializedCause,
        ),
        "(Ljava/lang/String;Ljava/lang/Throwable;)V" => (
            "(Ljava/lang/String;Ljava/lang/Throwable;)V",
            ConstructorStateRole::ExplicitMessageInitializedCause,
        ),
        descriptor => {
            return NeedsRepair(
                NativeThrowableConstructorStateRepair::UnimplementedStateOverload {
                    native_owner: owner,
                    descriptor: descriptor.into(),
                },
            );
        }
    };
    Operation(NativeThrowableConstructorStateOperation {
        native_owner: owner,
        descriptor,
        role,
        _current: current,
        _facts: facts,
        _world: world,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        java_ir::{Expr, Program},
        original_java_authority::{
            OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
            VerifiedOriginalEnvironment,
        },
        original_string_type_binding::{
            OriginalTypeContextBinding, PreparedNamespaceMerge, PreparedOriginalTypeReplay,
        },
    };
    use std::{path::PathBuf, sync::Arc};

    struct Case {
        root: PathBuf,
        program: Program,
        parsed: crate::parser::ParsedProgram,
        replay: PreparedOriginalTypeReplay,
    }
    impl Drop for Case {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
    fn owned(source: &str) -> Case {
        let root = std::env::temp_dir().join(format!(
            "native-constructor-state-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("Probe.java");
        std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let environment = Arc::new(
            VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: std::env::var_os("JAVA_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
                source_files: vec![path.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: root.join("analysis"),
            })
            .unwrap(),
        );
        let context = environment
            .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
            .unwrap();
        let mut program = parsed.program.clone();
        let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut program, source)], Some(OriginalTypeContextBinding {
                context: &context, units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
            })).unwrap();
        let replay = receipt
            .seal_prepared(&program, &[&program], PreparedNamespaceMerge::PrimaryInput)
            .unwrap();
        Case {
            root,
            program,
            parsed,
            replay,
        }
    }
    fn creations(case: &Case) -> Vec<(&TypeDecl, Expr)> {
        let mut found = Vec::new();
        for owner in types(&case.program) {
            let mut visit = |expr: &Expr| {
                if matches!(expr, Expr::New { .. }) { found.push((owner, expr.clone())); }
            };
            for member in &owner.members {
                match member {
                    Member::Method(method) => if let Some(body) = &method.body {
                        crate::semantic_analysis::walk_block_exprs(body, &mut visit);
                    },
                    Member::Constructor(ctor) => if let Some(body) = &ctor.body {
                        crate::semantic_analysis::walk_block_exprs(body, &mut visit);
                    },
                    Member::Field(field) => if let Some(expr) = &field.initializer {
                        crate::semantic_analysis::walk_expr(expr, &mut visit);
                    },
                    Member::InstanceInitializer(init) => crate::semantic_analysis::walk_block_exprs(init.body(), &mut visit),
                    _ => {},
                }
            }
            for block in &owner.static_init_blocks {
                crate::semantic_analysis::walk_block_exprs(&block.block, &mut visit);
            }
        }
        found
    }

    #[test]
    fn exact_original_native_descriptors_select_four_distinct_state_roles() {
        let mut source = String::from("class Probe {\n");
        for (index, owner) in [
            "Throwable",
            "Exception",
            "RuntimeException",
            "Error",
            "IllegalStateException",
        ]
        .iter()
        .enumerate()
        {
            for (variant, args) in [
                "",
                "(String)null",
                "(Throwable)null",
                "(String)null,(Throwable)null",
            ]
            .iter()
            .enumerate()
            {
                source.push_str(&format!("static Object make{index}_{variant}() {{ return new java.lang.{owner}({args}); }}\n"));
            }
        }
        source.push_str("}\n");
        let case = owned(&source);
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let world = WorldPlan::default();
        let scope = case
            .replay
            .constructor_body_scope(&case.program)
            .unwrap()
            .unwrap();
        let sites = creations(&case);
        assert_eq!(sites.len(), 20);
        let mut roles = [0; 4];
        for (context, expr) in &sites {
            let checked = scope.new_selection_for_type(context, expr).unwrap().unwrap();
            let NativeThrowableConstructorStateSelection::Operation(operation) =
                select(&checked, &facts, &world)
            else {
                panic!("selected exact native constructor state role");
            };
            let index = match operation.role() {
                ConstructorStateRole::DefaultOpenCause => 0,
                ConstructorStateRole::MessageOpenCause => 1,
                ConstructorStateRole::VirtualCauseTextInitializedCause => 2,
                ConstructorStateRole::ExplicitMessageInitializedCause => 3,
                ConstructorStateRole::IllegalCharsetNameOpenCause | ConstructorStateRole::AssertionStringDetailOpenCause => {
                    panic!("the four transparent-role fixture contains no specialized constructor")
                }
            };
            roles[index] += 1;
            assert_eq!(
                operation.declared_descriptor(),
                checked.original_selection().declared_erasure_descriptor()
            );
            assert_eq!(
                operation.native_owner(),
                checked.original_selection().target_binary_owner()
            );
            assert_eq!(operation.requires_virtual_cause_text(), index == 2);
            assert!(operation.runtime_helper().starts_with("JavaException::"));
        }
        assert_eq!(roles, [5; 4]);
    }

    #[test]
    fn current_backend_replacements_and_jvm_world_cannot_borrow_native_state_roles() {
        let case = owned(
            "class Probe { static Object make() { return new java.lang.Exception((Throwable)null); } }",
        );
        let (context, expr) = creations(&case).pop().unwrap();
        let scope = case
            .replay
            .constructor_body_scope(&case.program)
            .unwrap()
            .unwrap();
        let checked = scope.new_selection_for_type(context, &expr).unwrap().unwrap();
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let world = WorldPlan::default();
        for owner in [
            "Exception",
            "java.lang.Exception",
            "Throwable",
            "java.lang.Throwable",
            "java.lang.String",
        ] {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: "JavaException".into(),
                    reference_identity_method: None,
                    provenance: FactProvenance::UserOverride,
                },
            );
            assert!(
                matches!(
                    select(&checked, &changed, &world),
                    NativeThrowableConstructorStateSelection::NotSelected
                ),
                "{owner}"
            );
        }
        let mut changed = facts.clone();
        changed.external_constructor_rust_result_facts.push(
            crate::facts::ExternalConstructorRustResultFact {
                type_name: "java.lang.Exception".into(),
                arg_count: 1,
                returns_result: false,
                provenance: FactProvenance::UserOverride,
            },
        );
        assert!(matches!(
            select(&checked, &changed, &world),
            NativeThrowableConstructorStateSelection::NotSelected
        ));
        let mut foreign = facts.clone();
        foreign.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "foreign.Exception".into(),
                rust_type_name: "Foreign".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            },
        );
        assert!(matches!(
            select(&checked, &foreign, &world),
            NativeThrowableConstructorStateSelection::Operation(_)
        ));
        let jvm = WorldPlan::for_raw_units(
            crate::execution_world::ExecutionWorld::Jvm,
            &[(
                &case.parsed.program,
                case.parsed.original_syntax.original_source_text(),
            )],
        )
        .unwrap();
        assert!(matches!(
            select(&checked, &facts, &jvm),
            NativeThrowableConstructorStateSelection::NotSelected
        ));
    }

    #[test]
    fn source_targets_and_assertion_object_detail_do_not_become_cause_state_operations() {
        let case = owned(
            "class Exception { Exception(Throwable value) {} } class Probe { static Object source(Throwable value) { return new Exception(value); } static Object nativeValue(Throwable value) { return new java.lang.Exception(value); } static Object assertion(Throwable value) { return new AssertionError(value); } }",
        );
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.extend_from(crate::resolve::declaration_facts_from_program(
            &case.program,
        ));
        let world = WorldPlan::default();
        let scope = case
            .replay
            .constructor_body_scope(&case.program)
            .unwrap()
            .unwrap();
        for (context, expr) in creations(&case) {
            let checked = scope.new_selection_for_type(context, &expr).unwrap().unwrap();
            match checked.original_selection().target_binary_owner() {
                "Exception" => assert!(matches!(
                    select(&checked, &facts, &world),
                    NativeThrowableConstructorStateSelection::NotSelected
                )),
                "java.lang.Exception" => assert!(matches!(
                    select(&checked, &facts, &world),
                    NativeThrowableConstructorStateSelection::Operation(_)
                )),
                "java.lang.AssertionError" => {
                    assert_eq!(
                        checked.original_selection().declared_erasure_descriptor(),
                        "(Ljava/lang/Object;)V"
                    );
                    assert!(matches!(
                        select(&checked, &facts, &world),
                        NativeThrowableConstructorStateSelection::NeedsRepair(
                            NativeThrowableConstructorStateRepair::AssertionObjectDetail { .. }
                        )
                    ));
                }
                owner => panic!("unexpected original selected owner {owner}"),
            }
        }
    }

    #[test]
    fn native_icne_constructor_keeps_nullable_name_role_and_current_backend_dependencies() {
        let case = owned("class Probe { static Object make() { return new java.nio.charset.IllegalCharsetNameException((String)null); } }");
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let world = WorldPlan::default();
        let scope = case.replay.constructor_body_scope(&case.program).unwrap().unwrap();
        let (owner, expr) = creations(&case).pop().unwrap();
        let checked = scope.new_selection_for_type(owner, &expr).unwrap().unwrap();
        let NativeThrowableConstructorStateSelection::Operation(operation) = select(&checked, &facts, &world) else {
            panic!("actual original ICNE(String) selection");
        };
        assert_eq!(operation.role(), ConstructorStateRole::IllegalCharsetNameOpenCause);
        assert_eq!(operation.declared_descriptor(), "(Ljava/lang/String;)V");
        assert_eq!(operation.runtime_helper(), "JavaException::from_nullable_illegal_charset_name");
        assert!(!operation.requires_virtual_cause_text());
        assert!(!crate::stdlib::native_exception_message_constructor_is_transparent(operation.native_owner()));
        for owner in ["java.nio.charset.IllegalCharsetNameException", "java.lang.IllegalArgumentException",
            "java.lang.RuntimeException", "java.lang.Exception", "java.lang.Throwable", "java.lang.String"]
        {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: owner.into(), rust_type_name: "JavaException".into(),
                reference_identity_method: None, provenance: FactProvenance::UserOverride,
            });
            assert!(matches!(select(&checked, &changed, &world),
                NativeThrowableConstructorStateSelection::NotSelected), "replaced dependency {owner}");
        }
    }

    #[test]
    fn native_icne_source_super_refuses_known_fill_in_stack_trace_overrides_and_stale_bodies() {
        let case = owned(r#"
            class Plain extends java.nio.charset.IllegalCharsetNameException {
                Plain(String name) { super(name); }
            }
            class HookBase extends java.nio.charset.IllegalCharsetNameException {
                HookBase(String name) { super(name); }
            }
            class HookChild extends HookBase {
                HookChild(String name) { super(name); }
                @Override public Throwable fillInStackTrace() { return this; }
            }
        "#);
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let world = WorldPlan::default();
        let scope = case.replay.constructor_body_scope(&case.program).unwrap().unwrap();
        for owner in case.program.types.iter().take(2) {
            let ctor = owner.members.iter().find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor), _ => None,
            }).unwrap();
            let caller = ctor.original_type_context.as_ref().unwrap()
                .named_declaration_at(ctor.span, "constructor_declaration").unwrap();
            let checked = scope.chain_selection(caller, ctor, ConstructorEdgeKind::Super).unwrap().unwrap();
            match (owner.name.as_str(), select(&checked, &facts, &world)) {
                ("Plain", NativeThrowableConstructorStateSelection::Operation(operation)) => {
                    assert_eq!(operation.role(), ConstructorStateRole::IllegalCharsetNameOpenCause);
                }
                ("HookBase", NativeThrowableConstructorStateSelection::NeedsRepair(
                    NativeThrowableConstructorStateRepair::SourceFillInStackTraceOverride {
                        source_owner, original_override: true, current_override: true, ..
                    })) => assert_eq!(source_owner, "HookChild"),
                (name, selected) => panic!("wrong actual super-constructor admission for {name}: {selected:?}"),
            }
        }
        let mut changed = case.program.clone();
        {
            let Member::Constructor(ctor) = &mut changed.types[0].members[0] else { panic!("Plain constructor"); };
            ctor.body.as_mut().unwrap().statements.push(crate::java_ir::Stmt::Return(None));
        }
        let Member::Constructor(ctor) = &changed.types[0].members[0] else { panic!("Plain constructor"); };
        let caller = ctor.original_type_context.as_ref().unwrap()
            .named_declaration_at(ctor.span, "constructor_declaration").unwrap();
        if let Ok(Some(scope)) = case.replay.constructor_body_scope(&changed) {
            assert!(!matches!(scope.chain_selection(caller, ctor, ConstructorEdgeKind::Super), Ok(Some(_))),
                "changed body cannot borrow the original ICNE constructor operation");
        }
    }

    #[test]
    fn source_super_constructor_state_checks_override_sensitive_receiver_paths() {
        let case = owned(
            "class Plain extends Exception { Plain(Throwable cause) { super(cause); } } class TraceBase extends Exception { TraceBase(Throwable cause) { super(cause); } } class TraceChild extends TraceBase { TraceChild(Throwable cause) { super(cause); } @Override public Throwable fillInStackTrace() { return this; } } class Four extends Throwable { Four(String message, Throwable cause) { super(message,cause,true,true); } }",
        );
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let world = WorldPlan::default();
        let scope = case
            .replay
            .constructor_body_scope(&case.program)
            .unwrap()
            .unwrap();
        for owner in &case.program.types {
            let ctor = owner
                .members
                .iter()
                .find_map(|member| {
                    if let Member::Constructor(ctor) = member {
                        Some(ctor)
                    } else {
                        None
                    }
                })
                .unwrap();
            let caller = ctor
                .original_type_context
                .as_ref()
                .unwrap()
                .named_declaration_at(ctor.span, "constructor_declaration")
                .unwrap();
            let checked = scope
                .chain_selection(caller, ctor, ConstructorEdgeKind::Super)
                .unwrap()
                .unwrap();
            match owner.name.as_str() {
                "Plain" => assert!(matches!(
                    select(&checked, &facts, &world),
                    NativeThrowableConstructorStateSelection::Operation(_)
                )),
                "TraceBase" => assert!(matches!(
                    select(&checked, &facts, &world),
                    NativeThrowableConstructorStateSelection::NeedsRepair(
                        NativeThrowableConstructorStateRepair::SourceFillInStackTraceOverride {
                            original_override: true,
                            current_override: true,
                            ..
                        }
                    )
                )),
                "TraceChild" => assert!(matches!(
                    select(&checked, &facts, &world),
                    NativeThrowableConstructorStateSelection::NotSelected
                )),
                "Four" => assert!(matches!(
                    select(&checked, &facts, &world),
                    NativeThrowableConstructorStateSelection::NeedsRepair(
                        NativeThrowableConstructorStateRepair::UnimplementedStateOverload { .. }
                    )
                )),
                owner => panic!("unexpected owner {owner}"),
            }
        }
    }
}
