//! Possible validation effects of one authenticated original Charset super edge.
//! This grants no constructor execution, protected-access capability, base layout,
//! native initialization readiness, reference conversion or provider dispatch.
use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    java_ir::{JavaType, PrimitiveType},
    native_charset_base_layout::default_constructor_backend,
    native_charset_coder_provider::{self, Kind},
    original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin},
    original_string_type_binding::PreparedCurrentConstructorSelection,
};

const OWNER: &str = "java.nio.charset.Charset";
const DESCRIPTOR: &str = "(Ljava/lang/String;[Ljava/lang/String;)V";
const THROWN: &[&str] = &[
    "java.lang.NullPointerException",
    "java.nio.charset.IllegalCharsetNameException",
];

#[derive(Debug)]
pub(crate) struct NativeCharsetConstructorEffects<'a> {
    _current: &'a PreparedCurrentConstructorSelection<'a>,
    _facts: &'a FactSet,
    _world: &'a WorldPlan,
}
impl NativeCharsetConstructorEffects<'_> {
    pub(crate) fn thrown(&self) -> &'static [&'static str] {
        THROWN
    }
}

/// Consumers must mint `current` through a fresh constructor_body_scope query.
/// Its borrowed immutable program/body proof is not an independent filesystem
/// refresh after a caller subsequently changes the original source or JDK.
/// This is deliberately an effects-only summary. Retained constructor flags
/// and layout metadata do not turn it into an execution or access grant.
pub(crate) fn select<'a>(
    current: &'a PreparedCurrentConstructorSelection<'a>,
    facts: &'a FactSet,
    world: &'a WorldPlan,
) -> Option<NativeCharsetConstructorEffects<'a>> {
    let original = current.original_selection();
    if world.is_jvm()
        || original.kind() != ConstructorEdgeKind::Super
        || original.target_origin() != ConstructorTargetOrigin::Class
        || original.target_module() != "java.base"
        || original.target_binary_owner() != OWNER
        || original.declared_erasure_descriptor() != DESCRIPTOR
        || original.target_source_declaration().is_some()
        || original.target_source_owner().is_some()
        || crate::native_charset_original_provider::selected(OWNER, facts).is_none()
        || crate::effective_facts::EffectiveFacts::new(facts)
            .native_jdk_string_owner(&JavaType::String)
            .is_none()
        || [
            OWNER,
            "java.lang.String",
            "java.lang.Object",
            "java.lang.String[]",
            "String[]",
        ]
        .into_iter()
        .any(|owner| !default_constructor_backend(owner, facts))
        || !crate::native_operation_backend::default_member(
            "java.lang.String",
            "length",
            0,
            &[],
            facts,
        )
        || !crate::native_operation_backend::default_member(
            "java.lang.String",
            "charAt",
            1,
            &[JavaType::Primitive(PrimitiveType::Int)],
            facts,
        )
    {
        return None;
    }
    Some(NativeCharsetConstructorEffects {
        _current: current,
        _facts: facts,
        _world: world,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CoderSuper {
    Encoder,
    EncoderWithReplacement,
    Decoder,
}

/// Validation and virtual replacement callbacks make all three protected
/// constructors fallible. Private decoder construction has no SOURCE edge.
pub(crate) fn select_coder(
    current: &PreparedCurrentConstructorSelection<'_>,
    facts: &FactSet,
    world: &WorldPlan,
) -> Option<CoderSuper> {
    let original = current.original_selection();
    let owner = original.target_binary_owner();
    let kind = Kind::ALL.into_iter().find(|kind| kind.owner() == owner)?;
    if world.is_jvm()
        || original.kind() != ConstructorEdgeKind::Super
        || original.target_origin() != ConstructorTargetOrigin::Class
        || original.target_module() != "java.base"
        || original.target_source_declaration().is_some()
        || original.target_source_owner().is_some()
        || !original.modifiers().iter().any(|flag| flag == "PROTECTED")
        || !original.owner_modifiers().iter().any(|flag| flag == "ABSTRACT")
        || native_charset_coder_provider::selected_logical_schema(owner, facts).is_none()
        || !default_constructor_backend(owner, facts)
    {
        return None;
    }
    match (kind, original.declared_erasure_descriptor()) {
        (Kind::Encoder, "(Ljava/nio/charset/Charset;FF)V") => Some(CoderSuper::Encoder),
        (Kind::Encoder, "(Ljava/nio/charset/Charset;FF[B)V") => Some(CoderSuper::EncoderWithReplacement),
        (Kind::Decoder, "(Ljava/nio/charset/Charset;FF)V") => Some(CoderSuper::Decoder),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        facts::FactProvenance,
        java_ir::{Member, Program},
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
        replay: PreparedOriginalTypeReplay,
    }
    impl Drop for Case {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
    fn owned(source: &str) -> Case {
        let root = std::env::temp_dir().join(format!(
            "native-charset-effect-{}-{}",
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
            replay,
        }
    }
    const SOURCE: &str = "import java.nio.charset.*; abstract class Probe extends Charset {\n\
        Probe(String name, String[] aliases) { super(name, aliases); }\n\
        Probe() { this(\"UTF-8\", null); }\n\
    } class Wrong { Wrong() { super(); } }";
    fn constructor(case: &Case, arity: usize) -> &crate::java_ir::ConstructorDecl {
        case.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(ctor) if ctor.params.len() == arity => Some(ctor),
                _ => None,
            })
            .unwrap()
    }
    fn caller(
        ctor: &crate::java_ir::ConstructorDecl,
    ) -> crate::original_java_authority::OriginalDeclarationId {
        ctor.original_type_context
            .as_ref()
            .unwrap()
            .named_declaration_at(ctor.span, "constructor_declaration")
            .unwrap()
            .clone()
    }

    #[test]
    fn owned_charset_super_selection_publishes_only_possible_validation_effects() {
        let case = owned(SOURCE);
        let scope = case
            .replay
            .constructor_body_scope(&case.program)
            .unwrap()
            .unwrap();
        let ctor = constructor(&case, 2);
        let checked = scope
            .chain_selection(&caller(ctor), ctor, ConstructorEdgeKind::Super)
            .unwrap()
            .unwrap();
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let world = WorldPlan::default();
        assert!(checked.original_selection().modifiers().iter().any(|flag| flag == "PROTECTED"));
        assert_eq!(checked.original_selection().caller_owner(), case.program.types[0].source_names.as_ref().and_then(|names| names.original_declaration.as_ref()));
        assert_eq!(select(&checked, &facts, &world).unwrap().thrown(), THROWN);
        let delegated = constructor(&case, 0);
        let this = scope
            .chain_selection(&caller(delegated), delegated, ConstructorEdgeKind::This)
            .unwrap()
            .unwrap();
        assert!(select(&this, &facts, &world).is_none());
        assert!(
            scope
                .chain_selection(&caller(delegated), delegated, ConstructorEdgeKind::Super)
                .unwrap()
                .is_none()
        );
        let wrong_ctor = case.program.types[1]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        let wrong = scope
            .chain_selection(&caller(wrong_ctor), wrong_ctor, ConstructorEdgeKind::Super)
            .unwrap()
            .unwrap();
        assert!(select(&wrong, &facts, &world).is_none());
        for owner in [OWNER, "java.lang.String", "java.lang.String[]"] {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: "JavaNioCharsetCharset".into(),
                    reference_identity_method: None,
                    provenance: FactProvenance::UserOverride,
                },
            );
            assert!(select(&checked, &changed, &world).is_none(), "{owner}");
        }
        let mut same_rust = facts.clone();
        same_rust.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.lang.String".into(),
                rust_type_name: "JavaString".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            },
        );
        assert!(select(&checked, &same_rust, &world).is_none());
        let raw = crate::parser::parse_java_source(SOURCE);
        let jvm = WorldPlan::for_raw_units(
            crate::execution_world::ExecutionWorld::Jvm,
            &[(&raw.program, SOURCE)],
        )
        .unwrap();
        assert!(select(&checked, &facts, &jvm).is_none());
    }

    #[test]
    fn charset_effect_requires_fresh_unchanged_owned_constructor_body_and_header() {
        let case = owned(SOURCE);
        let mut changed = case.program.clone();
        let Member::Constructor(ctor) = changed.types[0]
            .members
            .iter_mut()
            .find(|member| matches!(member, Member::Constructor(ctor) if ctor.params.len() == 2))
            .unwrap()
        else {
            unreachable!()
        };
        ctor.body.as_mut().unwrap().statements.clear();
        assert!(
            case.replay
                .constructor_body_scope(&changed)
                .unwrap()
                .is_none()
        );
        let mut header = case.program.clone();
        header.types[0].extends = Some("java.lang.Object".into());
        assert!(
            case.replay
                .constructor_body_scope(&header)
                .unwrap()
                .is_none()
        );
        let mut copied = case.program.clone();
        copied.types.push(copied.types[0].clone());
        assert!(
            case.replay
                .constructor_body_scope(&copied)
                .unwrap()
                .is_none()
        );
        std::fs::write(
            case.root.join("Probe.java"),
            format!("{SOURCE}\n// changed original\n"),
        )
        .unwrap();
        assert!(case.replay.constructor_body_scope(&case.program).is_err());
    }

    #[test]
    fn source_charset_shadow_and_new_expression_cannot_borrow_native_super_effects() {
        let case = owned(
            "class Charset { Charset(String name, String[] aliases) {} }\n\
            class Probe extends Charset { Probe(){super(\"UTF-8\",null);}\n\
            static Object make(){return new Charset(\"UTF-8\",null);} }",
        );
        let owner = &case.program.types[1];
        let ctor = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        let scope = case
            .replay
            .constructor_body_scope(&case.program)
            .unwrap()
            .unwrap();
        let checked = scope
            .chain_selection(&caller(ctor), ctor, ConstructorEdgeKind::Super)
            .unwrap()
            .unwrap();
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let world = WorldPlan::default();
        assert!(select(&checked, &facts, &world).is_none());
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let mut creation = None;
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
            if matches!(expr, crate::java_ir::Expr::New { .. }) {
                creation = Some(expr.clone());
            }
        });
        let new = scope
            .new_selection_for_type(owner, &creation.unwrap())
            .unwrap()
            .unwrap();
        assert!(select(&new, &facts, &world).is_none());
    }
}
