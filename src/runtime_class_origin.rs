//! Finite origin metadata for an explicitly selected native deployment.
//! These names authorize diagnostic formatting only, never class loading,
//! initialization, reflective access, construction or executable dispatch.
use crate::{facts::FactSet, java_ir::JavaType};

pub(crate) fn support(
    membership: &crate::source_origin_membership::SourceOriginMembership,
    facts: &FactSet,
) -> String {
    render_support(membership.binary_names_for_facts(facts), facts)
}

// Fixed original JDK19 class-literal metadata for these nine classes and
// their reference arrays is recorded in the boxed-origin preparation receipt.
// This finite selection follows the existing native boxed/Number contracts;
// it does not extend arbitrary java.lang or provider-name patterns.
fn boxed_origin_selected(owner: &str, facts: &FactSet) -> bool {
    use crate::facts::FactProvenance;
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let ty = JavaType::Named {
        name: owner.into(),
        args: vec![],
    };
    if !effective.allows_platform_hierarchy_fallback(owner)
        || crate::native_jdk_string::replacement_backend_selected(owner, &effective)
        || facts.hierarchy_overrides.iter().any(|row| {
            row.type_name == owner && row.provenance != FactProvenance::BuiltinExternalModel
        })
    {
        return false;
    }
    let capabilities = effective
        .type_capability_overrides_for(&ty)
        // External models accept leaf aliases; SOURCE ownership does not.
        // A default-package Integer/Number cannot replace java.lang's class.
        .filter(|row| {
            row.provenance != FactProvenance::ParsedSource
                || row.type_name == owner
                || crate::java_naming::rust_name_for_java_named_type(&row.type_name) == owner
        })
        .collect::<Vec<_>>();
    if capabilities.iter().any(|row| {
        !matches!(
            row.provenance,
            FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback
        )
    }) {
        return false;
    }
    match owner {
        "java.lang.Number" => effective.native_number_reference_carrier(&ty),
        "java.lang.Character" => effective.native_boxed_character(&ty),
        "java.lang.Boolean" | "java.lang.Byte" | "java.lang.Short" | "java.lang.Integer"
        | "java.lang.Long" | "java.lang.Float" | "java.lang.Double" => {
            capabilities.iter().any(|row| {
                row.provenance == FactProvenance::BuiltinExternalModel
                    && row.clone == Some(true)
                    && row.final_type == Some(true)
            }) && (effective.native_boxed_boolean(&ty)
                || effective.native_boxed_number_primitive(&ty).is_some())
        }
        _ => false,
    }
}

const BOXED_ORIGIN_CLASSES: &[&str] = &[
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
    "java.lang.Character",
    "java.lang.Number",
];

fn render_support<'a>(names: impl Iterator<Item = &'a str>, facts: &FactSet) -> String {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let object_type = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    let object_selected = effective.native_erased_object_carrier(&object_type)
        && !crate::native_jdk_string::replacement_backend_selected("java.lang.Object", &effective)
        && !facts.hierarchy_overrides.iter().any(|row| {
            row.type_name == "java.lang.Object"
                && row.provenance != crate::facts::FactProvenance::BuiltinExternalModel
        });
    let string_selected = crate::native_jdk_string::owner(&JavaType::String, &effective).is_some()
        && !facts.hierarchy_overrides.iter().any(|row| {
            row.type_name == "java.lang.String"
                && row.provenance != crate::facts::FactProvenance::BuiltinExternalModel
        });
    let names = names.collect::<std::collections::BTreeSet<_>>();
    // An ordinary app ClassLoader cannot define java.* classes. Exact SOURCE
    // membership does not turn a prohibited package into bootstrap origin.
    // Check this before the finite native arms, even with incomplete facts.
    let blocked = names
        .iter()
        .filter(|name| name.starts_with("java."))
        .map(|name| format!("        {name:?} => true,"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut arms = names
        .iter()
        .filter(|name| !name.starts_with("java."))
        .map(|name| format!("        {name:?} => Some(JavaRuntimeClassOrigin::Jdk19UnnamedApp),"))
        .collect::<Vec<_>>();
    let mut native = vec![
        "boolean", "byte", "short", "char", "int", "long", "float", "double",
    ];
    if object_selected {
        native.push("java.lang.Object");
    }
    if string_selected {
        native.push("java.lang.String");
    }
    native.extend(
        BOXED_ORIGIN_CLASSES
            .iter()
            .copied()
            .filter(|owner| boxed_origin_selected(owner, facts)),
    );
    // Real native state selects these concrete classes. The fixed JDK19
    // buffer-origin receipt verifies their module/loader roles; no ancestry,
    // loading, construction or original-reference provider follows from it.
    if crate::native_byte_buffer_class_evidence::selected(facts) {
        native.extend([
            "java.nio.HeapByteBuffer",
            "java.nio.HeapByteBufferR",
            "java.nio.DirectByteBuffer",
            "java.nio.DirectByteBufferR",
        ]);
    }
    arms.extend(native.into_iter().map(|name| {
        format!("        {name:?} => Some(JavaRuntimeClassOrigin::Jdk19JavaBaseBootstrap),")
    }));
    // Metadata rows are original JDK19 observations. They grant diagnostic
    // origin only when the corresponding native carrier/provider is current.
    for row in crate::native_charset_class_metadata::throwable_rows() {
        let ty = JavaType::Named { name: row.actual_class.into(), args: vec![] };
        if effective.native_throwable_reference_carrier(&ty)
            && crate::native_operation_backend::default_owner(row.actual_class, facts)
        {
            if let Some(role) = observed_native_origin_role(row.module, row.loader) {
                arms.push(format!("        {:?} => Some(JavaRuntimeClassOrigin::{}),", row.actual_class, role));
            }
        }
    }
    let providers = crate::external_original_reference_runtime::inventory(facts);
    for kind in crate::native_coder_value_provider::Kind::ALL {
        if crate::native_coder_value_provider::selected(kind.owner(), facts).is_some() {
            let row = crate::native_charset_class_metadata::coder_value_rows().iter()
                .find(|row| row.canonical_name == kind.owner())
                .expect("observed native coder value metadata");
            if let Some(role) = observed_native_origin_role(row.module, row.loader) {
                arms.push(format!("        {:?} => Some(JavaRuntimeClassOrigin::{}),", row.actual_class, role));
            }
        }
    }
    // Only the exact finite native coder recipes select these observed class
    // origins. This supplies diagnostic metadata, never factory/TYPE authority.
    for row in crate::native_charset_class_metadata::builtin_coder_rows() {
        let owner = if row.actual_class.ends_with("Encoder") {
            "java.nio.charset.CharsetEncoder"
        } else {
            "java.nio.charset.CharsetDecoder"
        };
        if crate::native_charset_coder_provider::selected(owner, facts).is_some() {
            if let Some(role) = observed_native_origin_role(row.module, row.loader) {
                arms.push(format!("        {:?} => Some(JavaRuntimeClassOrigin::{}),", row.actual_class, role));
            }
        }
    }
    if providers.iter().any(|recipe| recipe.is_default_native_date()) {
        let row = crate::native_charset_class_metadata::date_row();
        if let Some(role) = observed_native_origin_role(row.module, row.loader) {
            arms.push(format!("        {:?} => Some(JavaRuntimeClassOrigin::{}),", row.actual_class, role));
        }
    }
    if providers.iter().any(|recipe| recipe.is_default_native_charset()) {
        for row in crate::native_charset_class_metadata::charset_rows() {
            if let Some(role) = observed_native_origin_role(row.module, row.loader) {
                arms.push(format!("        {:?} => Some(JavaRuntimeClassOrigin::{}),", row.actual_class, role));
            }
        }
    }
    RUNTIME
        .replace("/* BLOCKED_SOURCE_ORIGIN_ARMS */", &blocked)
        .replace("/* KNOWN_CLASS_ORIGIN_ARMS */", &arms.join("\n"))
}

fn observed_native_origin_role(module: &str, loader: &str) -> Option<&'static str> {
    match (module, loader) {
        ("java.base", "bootstrap") => Some("Jdk19JavaBaseBootstrap"),
        ("jdk.charsets", "platform") => Some("Jdk19JdkCharsetsPlatform"),
        _ => None,
    }
}

const RUNTIME: &str = r#"
/// Diagnostic origin roles under the explicitly selected JDK19 deployment.
/// Bootstrap is the enhanced-CCE formatting role, not ClassLoader.getName().
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaRuntimeClassOrigin {
    Jdk19JavaBaseBootstrap,
    Jdk19JdkCharsetsPlatform,
    Jdk19UnnamedApp,
}

/// A native deployment/metadata failure, deliberately outside Java exceptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JavaNativeClassOriginError {
    StartupProfileNotSelected,
    UnknownClassOrigin(String),
    InvalidArrayDescriptor(String),
}

impl std::fmt::Display for JavaNativeClassOriginError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StartupProfileNotSelected => out.write_str(
                "native class-origin deployment profile has not been selected"),
            Self::UnknownClassOrigin(name) => write!(out,
                "native class-origin metadata is unavailable for {name:?}"),
            Self::InvalidArrayDescriptor(name) => write!(out,
                "invalid native class-origin array descriptor {name:?}"),
        }
    }
}
impl std::error::Error for JavaNativeClassOriginError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaNativeClassOriginProfile { Jdk19OrdinaryClasspath }

static JAVA_NATIVE_CLASS_ORIGIN_PROFILE:
    std::sync::OnceLock<JavaNativeClassOriginProfile> = std::sync::OnceLock::new();

/// Select the JDK19 ordinary java -cp deployment assumptions for this native
/// packet. Exact emitted SOURCE members use the app loader's unnamed module;
/// finite native rows use their authenticated java.base/bootstrap or
/// jdk.charsets/platform role. Other modules, custom loaders and future
/// untranslated classes are not admitted by this receipt.
/// This does not install process properties or grant executable capabilities.
impl JavaNativeClassOriginProfile {
    // Keep the externally selected startup operation with its retained profile
    // type. Crate assembly closes free-function dependencies from translated
    // Java bodies; those bodies deliberately never install their deployment.
    pub fn install(self) -> Result<(), JavaNativeClassOriginError> {
        JAVA_NATIVE_CLASS_ORIGIN_PROFILE.get_or_init(|| self);
        Ok(())
    }
}

fn java_runtime_class_origin_named(name: &str) -> Option<JavaRuntimeClassOrigin> {
    if match name {
/* BLOCKED_SOURCE_ORIGIN_ARMS */
        _ => false,
    } { return None; }
    match name {
/* KNOWN_CLASS_ORIGIN_ARMS */
        _ => None,
    }
}

/// Lookup accepts exact Class.getName binary names, never leaf aliases.
/// Array origins follow their validated component, not their spelling alone.
pub fn java_runtime_class_origin(name: &str)
    -> Result<JavaRuntimeClassOrigin, JavaNativeClassOriginError>
{
    if JAVA_NATIVE_CLASS_ORIGIN_PROFILE.get().is_none() {
        return Err(JavaNativeClassOriginError::StartupProfileNotSelected);
    }
    let rank = name.bytes().take_while(|byte| *byte == b'[').count();
    if rank == 0 {
        return java_runtime_class_origin_named(name)
            .ok_or_else(|| JavaNativeClassOriginError::UnknownClassOrigin(name.to_string()));
    }
    if rank > 255 {
        return Err(JavaNativeClassOriginError::InvalidArrayDescriptor(name.to_string()));
    }
    let component = &name[rank..];
    let primitive = match component {
        "Z" => Some("boolean"), "B" => Some("byte"), "S" => Some("short"),
        "C" => Some("char"), "I" => Some("int"), "J" => Some("long"),
        "F" => Some("float"), "D" => Some("double"), _ => None,
    };
    if let Some(component) = primitive {
        return java_runtime_class_origin_named(component)
            .ok_or_else(|| JavaNativeClassOriginError::UnknownClassOrigin(name.to_string()));
    }
    let Some(component) = component.strip_prefix('L').and_then(|value| value.strip_suffix(';'))
    else { return Err(JavaNativeClassOriginError::InvalidArrayDescriptor(name.to_string())); };
    // A reference descriptor must name an exact nonprimitive class. Empty,
    // nested-descriptor, slash and primitive spellings cannot acquire origin.
    if component.is_empty() || component.contains(['[', ';', '/'])
        || matches!(component, "boolean" | "byte" | "short" | "char" | "int"
            | "long" | "float" | "double" | "void")
    {
        return Err(JavaNativeClassOriginError::InvalidArrayDescriptor(name.to_string()));
    }
    java_runtime_class_origin_named(component)
        .ok_or_else(|| JavaNativeClassOriginError::UnknownClassOrigin(component.to_string()))
}

impl JavaRuntimeClassOrigin {
    fn implicit_cast_clause(self) -> &'static str {
        match self {
            Self::Jdk19JavaBaseBootstrap => "module java.base of loader 'bootstrap'",
            Self::Jdk19JdkCharsetsPlatform => "module jdk.charsets of loader 'platform'",
            Self::Jdk19UnnamedApp => "unnamed module of loader 'app'",
        }
    }
}

/// Format a separately proved failed implicit cast. This function proves no
/// assignability result and never constructs a Java ClassCastException itself.
pub fn java_implicit_class_cast_message(actual: &str, target: &str)
    -> Result<String, JavaNativeClassOriginError>
{
    let actual_origin = java_runtime_class_origin(actual)?;
    let target_origin = java_runtime_class_origin(target)?;
    let origin = if actual_origin == target_origin {
        format!("{actual} and {target} are in {}", actual_origin.implicit_cast_clause())
    } else {
        format!("{actual} is in {}; {target} is in {}",
            actual_origin.implicit_cast_clause(), target_origin.implicit_cast_clause())
    };
    Ok(format!("class {actual} cannot be cast to class {target} ({origin})"))
}
"#;

#[cfg(test)]
mod contracts {
    use super::*;

    #[test]
    fn finite_native_origin_rows_require_current_native_backend_authority() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let native = support(&Default::default(), &facts);
        for name in [
            "boolean",
            "byte",
            "short",
            "char",
            "int",
            "long",
            "float",
            "double",
            "java.lang.String",
            "java.lang.Object",
            "java.lang.Boolean",
            "java.lang.Byte",
            "java.lang.Short",
            "java.lang.Integer",
            "java.lang.Long",
            "java.lang.Float",
            "java.lang.Double",
            "java.lang.Character",
            "java.lang.Number",
        ] {
            assert!(
                native.contains(&format!(
                    "{name:?} => Some(JavaRuntimeClassOrigin::Jdk19JavaBaseBootstrap),"
                )),
                "{name}"
            );
        }
        for name in [
            "String",
            "Object",
            "foreign.String",
            "java.lang.ClassLoader",
        ] {
            assert!(
                !native.contains(&format!("{name:?} => Some(JavaRuntimeClassOrigin::")),
                "{name}"
            );
        }
        for owner in [
            "java.lang.String",
            "java.lang.Object",
            "java.lang.Integer",
            "java.lang.Character",
            "java.lang.Number",
        ] {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: "ForeignHeader".into(),
                    reference_identity_method: None,
                    provenance: crate::facts::FactProvenance::UserOverride,
                },
            );
            let refused = support(&Default::default(), &changed);
            assert!(!refused.contains(&format!(
                "{owner:?} => Some(JavaRuntimeClassOrigin::Jdk19JavaBaseBootstrap),"
            )));
            assert!(
                refused
                    .contains("\"int\" => Some(JavaRuntimeClassOrigin::Jdk19JavaBaseBootstrap),")
            );
        }
    }

    #[test]
    fn boxed_origin_rows_require_builtin_descriptors_and_reject_source_owner_replacement() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        for owner in BOXED_ORIGIN_CLASSES {
            assert!(boxed_origin_selected(owner, &facts), "{owner}");
            // Raw declaration facts use the current short owner. Replay the
            // ordinary preparation namespace so this is a real qualified
            // SOURCE replacement, distinct from an unrelated same-leaf type.
            let leaf = owner.rsplit('.').next().unwrap();
            let native_source = format!("package java.lang; class {leaf} {{}}");
            let peer_source = format!("package foreign; class {leaf} {{}}");
            let mut native = crate::parser::parse_java_source(&native_source);
            let mut peer = crate::parser::parse_java_source(&peer_source);
            assert!(!native.diagnostics.has_errors() && !peer.diagnostics.has_errors());
            let _receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [
                (&mut native.program, native_source.as_str()),
                (&mut peer.program, peer_source.as_str()),
            ])
            .expect("actual original declaration binding");
            crate::prepare_program_after_parse(&mut native.program, &native_source);
            crate::prepare_program_after_parse(&mut peer.program, &peer_source);
            crate::qualify_duplicate_program_type_names(&mut [
                &mut native.program,
                &mut peer.program,
            ]);
            assert_eq!(native.program.types[0].name, *owner);
            let declarations = crate::resolve::declaration_facts_from_program(&native.program);
            assert!(
                declarations
                    .type_capability_overrides
                    .iter()
                    .any(
                        |row| row.provenance == crate::facts::FactProvenance::ParsedSource
                            && row.type_name == *owner
                    ),
                "qualified SOURCE fact for {owner}"
            );
            let mut source = facts.clone();
            source.extend_from(declarations);
            assert!(!boxed_origin_selected(owner, &source), "SOURCE {owner}");
        }
        // Even incomplete/default facts cannot reclassify exact java.*
        // SOURCE membership as bootstrap or app under this deployment.
        let blocked = render_support(BOXED_ORIGIN_CLASSES.iter().copied(), &facts);
        for owner in BOXED_ORIGIN_CLASSES {
            let refusal = blocked.find(&format!("{owner:?} => true,")).unwrap();
            let fallback = blocked
                .find(&format!(
                    "{owner:?} => Some(JavaRuntimeClassOrigin::Jdk19JavaBaseBootstrap),"
                ))
                .unwrap();
            assert!(
                refusal < fallback,
                "SOURCE block before native fallback: {owner}"
            );
            assert!(!blocked.contains(&format!(
                "{owner:?} => Some(JavaRuntimeClassOrigin::Jdk19UnnamedApp),"
            )));
        }
        for owner in ["java.lang.Integer", "java.lang.Number"] {
            let parsed = crate::parser::parse_java_source(&format!(
                "class {} {{}}",
                owner.rsplit('.').next().unwrap()
            ));
            let mut unrelated = facts.clone();
            unrelated.extend_from(crate::resolve::declaration_facts_from_program(
                &parsed.program,
            ));
            assert!(
                boxed_origin_selected(owner, &unrelated),
                "unrelated SOURCE leaf: {owner}"
            );
        }
        let mut missing = facts.clone();
        missing
            .type_capability_overrides
            .retain(|row| row.type_name != "Integer");
        assert!(!boxed_origin_selected("java.lang.Integer", &missing));
        assert!(boxed_origin_selected("java.lang.Long", &missing));
        for owner in ["Integer", "foreign.Integer", "java.lang.ClassLoader"] {
            assert!(!boxed_origin_selected(owner, &facts), "{owner}");
        }
    }

    #[test]
    fn exact_source_origin_rendering_never_grants_prohibited_package_bootstrap_fallback() {
        // Renderer-only adversarial names: positive SOURCE membership receipt
        // construction is tested by source_origin_membership, independently.
        let runtime = render_support(
            [
                "source.Probe$WrongInput",
                "other.Probe",
                "java.lang.String",
                "java.foreign.Source",
            ]
            .into_iter(),
            &crate::stdlib::rust_stdlib_signature_facts(),
        );
        for name in ["source.Probe$WrongInput", "other.Probe"] {
            assert!(runtime.contains(&format!(
                "{name:?} => Some(JavaRuntimeClassOrigin::Jdk19UnnamedApp),"
            )));
        }
        for name in ["java.lang.String", "java.foreign.Source"] {
            assert!(runtime.contains(&format!("{name:?} => true,")));
            assert!(!runtime.contains(&format!(
                "{name:?} => Some(JavaRuntimeClassOrigin::Jdk19UnnamedApp),"
            )));
        }
        let blocked = runtime.find("\"java.lang.String\" => true,").unwrap();
        let native = runtime
            .find("\"java.lang.String\" => Some(JavaRuntimeClassOrigin::Jdk19JavaBaseBootstrap),")
            .unwrap();
        assert!(
            blocked < native,
            "prohibited SOURCE selection must precede finite native fallback"
        );
    }
}

#[cfg(test)]
mod native_value_contracts {
    use super::*;

    #[test]
    fn observed_native_value_origins_require_current_carriers_and_providers() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        // Date's complete original text ABI requires the lossless String
        // profile, as used by the full Hex packet.
        facts.java_string_identity_representation = true;
        let native = support(&Default::default(), &facts);
        let charset = crate::native_charset_class_metadata::charset_rows().iter()
            .find(|row| row.module == "jdk.charsets").unwrap();
        for (name, role) in [
            ("java.lang.IllegalArgumentException", "Jdk19JavaBaseBootstrap"),
            ("java.util.Date", "Jdk19JavaBaseBootstrap"),
            ("sun.nio.cs.UTF_8", "Jdk19JavaBaseBootstrap"),
            ("sun.nio.cs.UTF_8$Encoder", "Jdk19JavaBaseBootstrap"),
            ("sun.nio.cs.UTF_16LE$Decoder", "Jdk19JavaBaseBootstrap"),
            ("java.nio.charset.CoderMalfunctionError", "Jdk19JavaBaseBootstrap"),
            (charset.actual_class, "Jdk19JdkCharsetsPlatform"),
        ] {
            assert!(native.contains(&format!("{name:?} => Some(JavaRuntimeClassOrigin::{role}),")), "{name}");
        }
        for (owner, refused_class) in [
            ("java.lang.IllegalArgumentException", "java.lang.IllegalArgumentException"),
            ("java.util.Date", "java.util.Date"),
            ("java.nio.charset.Charset", "sun.nio.cs.UTF_8"),
            ("java.nio.charset.CharsetEncoder", "sun.nio.cs.UTF_8$Encoder"),
            ("java.nio.charset.CharsetDecoder", "sun.nio.cs.UTF_16LE$Decoder"),
        ] {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: owner.into(), rust_type_name: "ForeignHeader".into(),
                reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
            });
            let refused = support(&Default::default(), &changed);
            assert!(!refused.contains(&format!("{refused_class:?} => Some(JavaRuntimeClassOrigin::")), "{owner}");
        }
    }

    #[test]
    fn observed_roles_do_not_infer_unrecorded_module_or_loader_origins() {
        assert_eq!(observed_native_origin_role("java.base", "bootstrap"), Some("Jdk19JavaBaseBootstrap"));
        assert_eq!(observed_native_origin_role("jdk.charsets", "platform"), Some("Jdk19JdkCharsetsPlatform"));
        for (module, loader) in [("java.base", "platform"), ("jdk.charsets", "bootstrap"), ("custom.module", "app")] {
            assert_eq!(observed_native_origin_role(module, loader), None);
        }
    }
}
