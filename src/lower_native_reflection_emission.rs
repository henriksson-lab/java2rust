//! SOURCE executable catalogue emission. Allocation calls the ordinary solved
//! constructor tail; it never fabricates a Java invocation or boxes a payload.
use super::*;
use crate::native_executable_classes::{
    JavaAccess, PublicRuntimeNoarg, SourceClassRow, ValidatedSourceConstructorTarget,
};

fn bridge_name(ty: &TypeDecl, base: &str, ctx: LowerCtx) -> String {
    source_java_canonical_reference_factory_name(ty, ctx.support_local_type_program, base)
}
fn initialize_name(ty: &TypeDecl, ctx: LowerCtx) -> String {
    bridge_name(ty, "__java_native_reflection_initialize", ctx)
}
fn allocate_name(ty: &TypeDecl, ctx: LowerCtx) -> String {
    bridge_name(ty, "__java_native_reflection_allocate", ctx)
}
fn noarg_name(ty: &TypeDecl, ctx: LowerCtx) -> String {
    bridge_name(ty, "__java_native_reflection_public_noarg", ctx)
}

fn static_owner(ty: &TypeDecl, ctx: LowerCtx) -> Result<String, &'static str> {
    if ty.kind != TypeKind::Interface
        && !ty.type_params.is_empty()
        && ctx
            .representations
            .raw_generic_arguments_for(&ty.name)
            .is_none_or(|arguments| arguments.len() != ty.type_params.len())
    {
        return Err("generic SOURCE reflection requires its solved raw static owner");
    }
    Ok(source_static_owner_use_name(ty, ctx))
}

enum Initialization {
    SharedEnsure,
    ProvenEmpty,
    Unsupported(String),
}
fn initialization(ty: &TypeDecl, ctx: LowerCtx) -> Initialization {
    if let Some(reason) = ctx
        .call_graph
        .class_initialization_unresolved()
        .get(&ty.name)
    {
        return Initialization::Unsupported(format!("unproved SOURCE initialization: {reason}"));
    }
    if ctx.call_graph.class_initialization_required(&ty.name) {
        if ctx
            .call_graph
            .class_initialization_ensure_for(&ty.name)
            .is_none()
        {
            return Initialization::Unsupported(
                "missing ordinary SOURCE initialization callable".into(),
            );
        }
        if let Err(reason) = static_owner(ty, ctx) {
            return Initialization::Unsupported(reason.into());
        }
        return Initialization::SharedEnsure;
    }
    if crate::class_initialization::requires_initialization(ty)
        || ctx
            .call_graph
            .class_initialization_dependencies(&ty.name)
            .iter()
            .any(|owner| ctx.call_graph.class_initialization_required(owner))
    {
        return Initialization::Unsupported(
            "SOURCE initialization obligations lack their ordinary shared ensure".into(),
        );
    }
    // The complete ordinary graph has no own body, unresolved prerequisite or
    // required dependency. This is a real empty initializer, not a facade.
    Initialization::ProvenEmpty
}

fn allocation(
    target: &ValidatedSourceConstructorTarget,
    publication_emitted: bool,
    ctx: LowerCtx,
) -> Result<RustExpr, String> {
    let (owner, constructor) = target
        .resolve(ctx.support_local_type_program)
        .ok_or("reflective SOURCE constructor no longer matches its declaration snapshot")?;
    if !owner.type_params.is_empty() {
        return Err("generic SOURCE reflective allocation requires a solved erased constructor/publication receipt".into());
    }
    if !publication_emitted {
        return Err(
            "SOURCE constructor has no emitted canonical Object publication operation".into(),
        );
    }
    if !source_java_canonical_equals_factory_eligible(owner, ctx) {
        return Err(
            "SOURCE constructor canonical Object operation inventory is not admitted".into(),
        );
    }
    let header =
        crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
            owner,
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
            ctx.facts,
            ctx.representations, ctx.signatures)
        .ok_or("SOURCE reflective allocation has no current canonical original-header receipt")?;
    let (rust_name, returns_result) = match constructor {
        Some(constructor) => {
            let signature = ctx
                .signatures
                .constructor_signature(owner, constructor)
                .ok_or("SOURCE reflective constructor has no solved signature")?;
            if !constructor.params.is_empty() || !signature.params().is_empty() {
                return Err(
                    "SOURCE public runtime noarg target has nonempty solved constructor parameters"
                        .into(),
                );
            }
            (
                constructor.rust_name.as_deref().unwrap_or("new"),
                source_constructor_returns_result(owner, constructor, ctx),
            )
        }
        None => (
            "new",
            implicit_source_constructor_returns_result(owner, 0, "new", ctx)
                .ok_or("SOURCE implicit reflective constructor lacks its ordinary result ABI")?,
        ),
    };
    let constructed = JavaType::Named {
        name: owner.name.clone(),
        args: Vec::new(),
    };
    let mut actual = value_shape_for_java_type(ctx.representations, constructed.clone());
    actual.ownership = OwnershipShape::Owned;
    actual.native_allocation = header.placement;
    if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &actual,
        ctx.facts,
        ctx.representations,
    )) != header.physical_header
    {
        return Err(
            "SOURCE reflective allocation shape differs from the canonical original header".into(),
        );
    }
    let slot = argument_slot(actual);
    let env = shape_env_for_type(owner, ctx.signatures);
    let value = lower_selected_source_constructor_for_concrete_slot(
        owner,
        &constructed,
        rust_name,
        Vec::new(),
        returns_result,
        &slot,
        &env,
        LowerCtx {
            result_propagation_mode: ResultPropagationMode::Propagate,
            ..ctx
        },
    )
    .ok_or("ordinary SOURCE post-selection allocation could not satisfy its canonical slot")?;
    let factory = source_java_canonical_equals_factory_name(owner, ctx.support_local_type_program);
    let original = function_call_projection(
        owner_associated_path_projection(&rust_use_name_for_source_type(owner), &factory),
        vec![value],
    );
    Ok(crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::ErasedObjectCore,
    )
    .preserve(original))
}

fn seed_error(ctx: LowerCtx, reason: &str) -> RustItem {
    let message = format!("{}: {reason}", crate::native_class_loading::CODE);
    ctx.native_capability_refusals
        .borrow_mut()
        .insert(message.clone());
    RustItem::Raw(compile_error_item_text(&message))
}

/// Use on non-allocating/early-return declaration paths. A concrete public
/// constructor remains known but unsupported until its actual publication is
/// emitted; callers must not treat eligibility as that emission receipt.
pub(super) fn source_items(ty: &TypeDecl, ctx: LowerCtx) -> Vec<RustItem> {
    source_items_with_publication(ty, ctx, false)
}

/// Call once for this declaration, after the ordinary canonical factory push.
/// The descriptor const records the actual emitted allocation/publication
/// product; the global catalogue reads it rather than guessing from names.
pub(super) fn source_items_with_publication(
    ty: &TypeDecl,
    ctx: LowerCtx,
    publication_emitted: bool,
) -> Vec<RustItem> {
    let Some(seed) = ctx.source_emission.native_executable_seed() else {
        return Vec::new();
    };
    let seed = match seed {
        Ok(seed) => seed,
        Err(reason) => return vec![seed_error(ctx, reason)],
    };
    let Some(row) = seed.rows().iter().find(|row| {
        ty.source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref())
            == Some(row.owner_id())
    }) else {
        return Vec::new();
    };
    let Some(owner) = row.owner(ctx.support_local_type_program) else {
        return vec![seed_error(
            ctx,
            "SOURCE catalogue owner no longer matches its declaration snapshot",
        )];
    };
    let mut body = String::new();
    if matches!(initialization(owner, ctx), Initialization::SharedEnsure) {
        body.push_str(&format!(
            "    pub(crate) fn {}() -> Result<(), JavaException> {{ Self::{}() }}\n",
            initialize_name(owner, ctx),
            CLASS_INIT_NAME
        ));
    }
    let runtime = crate::runtime_support::FragmentBuilder::new(ctx.runtime_frame);
    if !row.is_abstract()
        && owner.type_params.is_empty()
        && let PublicRuntimeNoarg::KnownPublicNoarg(target) = row.public_runtime_noarg()
    {
        let descriptor = match allocation(target, publication_emitted, ctx) {
            Ok(original) => {
                let value = runtime.render_expr(&original);
                body.push_str(&format!("    pub(crate) fn {}() -> Result<Box<dyn std::any::Any>, JavaException> {{\n        let original = {value};\n        Ok(Box::new(original) as Box<dyn std::any::Any>)\n    }}\n", allocate_name(owner, ctx)));
                format!(
                    "JavaNativePublicNoarg::Allocate(Self::{})",
                    allocate_name(owner, ctx)
                )
            }
            Err(reason) => format!("JavaNativePublicNoarg::Unsupported({reason:?})"),
        };
        body.push_str(&format!(
            "    pub(crate) const {}: JavaNativePublicNoarg = {descriptor};\n",
            noarg_name(owner, ctx)
        ));
    }
    if body.is_empty() {
        return Vec::new();
    }
    let owner_name = match static_owner(owner, ctx) {
        Ok(owner) => owner,
        Err(reason) => return vec![seed_error(ctx, reason)],
    };
    // The static namespace of a selected generic interface has no type
    // parameters. Other generic owners are specialized only by a solved raw
    // static-owner plan, never by a guessed Rust `()` instantiation.
    runtime.finish(vec![RustItem::Raw(format!(
        "impl {owner_name} {{\n{body}}}\n"
    ))])
}

fn initialize_projection(row: &SourceClassRow, owner: &TypeDecl, ctx: LowerCtx) -> String {
    match initialization(owner, ctx) {
        Initialization::SharedEnsure => format!(
            "<{}>::{}",
            static_owner(owner, ctx).unwrap(),
            initialize_name(owner, ctx)
        ),
        Initialization::ProvenEmpty => "|| Ok(())".into(),
        Initialization::Unsupported(reason) => format!(
            "|| panic!({:?})",
            format!(
                "unsupported native initialization for {}: {reason}",
                row.binary_name()
            )
        ),
    }
}

fn native_date_entry(ctx: LowerCtx) -> Option<(String, String)> {
    // A Date spelling or metadata row does not admit an intrinsic allocator.
    // Require the current complete retained native provider and its actually
    // emitted canonical publication operation, including override conflicts.
    let date = JavaType::Named {
        name: "java.util.Date".into(),
        args: Vec::new(),
    };
    let recipe = crate::external_original_reference_provider::selected(
        &date,
        &crate::types::TypeEnv::new(),
        ctx.facts,
    )?;
    if !recipe.is_default_native_date() {
        return None;
    }
    let factory =
        crate::external_original_reference_runtime::factory_path(recipe, ctx.facts, false)?;
    let definitions = format!(
        r#"    fn init_date() -> Result<(), JavaException> {{
        static DATE_INITIALIZATION: JavaClassInitializationState =
            JavaClassInitializationState::new("java.util.Date");
        // Intrinsic Date initialization discharge, not an empty facade:
        // pinned JDK19 Date.<clinit> and its transitive Gregorian holder only
        // materialize private Gregorian/constant lookup storage and assertion
        // metadata. The finite native Date implementation owns those immutable
        // algorithms/data intrinsically. Authenticated original audits A973
        // date-init r1/r2 establish no clock, timezone, Locale or property read.
        // Do not call java_date_process here: it would eagerly capture Locale.
        DATE_INITIALIZATION.ensure_initialized_result(
            || Ok(()), java_class_initialization_current_thread_name)
    }}
    fn allocate_date() -> Result<Box<dyn std::any::Any>, JavaException> {{
        let original = JavaUtilDate::new_now();
        let header = {factory}(original);
        Ok(Box::new(header) as Box<dyn std::any::Any>)
    }}
    static DATE_ENTRY: JavaNativeExecutableClass = JavaNativeExecutableClass {{
        binary: "java.util.Date", package: "java.util", nest: "java.util.Date",
        is_public: true, is_abstract: false, initialize: init_date,
        public_noarg: JavaNativePublicNoarg::Allocate(allocate_date),
    }};
"#
    );
    let units = "java.util.Date"
        .encode_utf16()
        .map(|unit| unit.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let lookup = format!("    if binary == &[{units}] {{ return &DATE_ENTRY; }}\n");
    Some((definitions, lookup))
}

pub(super) fn catalogue_item(ctx: LowerCtx) -> Option<RustItem> {
    let seed = match ctx.source_emission.native_executable_seed()? {
        Ok(seed) => seed,
        Err(reason) => return Some(seed_error(ctx, reason)),
    };
    let mut statics = String::new();
    let mut cases = String::new();
    if let Some((definitions, lookup)) = native_date_entry(ctx) {
        if seed
            .rows()
            .iter()
            .any(|row| row.binary_name() == "java.util.Date")
        {
            return Some(seed_error(
                ctx,
                "emitted SOURCE definition conflicts with the selected intrinsic java.util.Date executable entry",
            ));
        }
        statics.push_str(&definitions);
        cases.push_str(&lookup);
    }
    for (index, row) in seed.rows().iter().enumerate() {
        let Some(owner) = row.owner(ctx.support_local_type_program) else {
            return Some(seed_error(
                ctx,
                "SOURCE catalogue owner no longer matches its declaration snapshot",
            ));
        };
        let public_noarg = match row.public_runtime_noarg() {
            PublicRuntimeNoarg::ProvedNoPublicRuntimeNoarg => "JavaNativePublicNoarg::Absent".into(),
            PublicRuntimeNoarg::UnsupportedRuntimeConstructorModel(reason) => format!("JavaNativePublicNoarg::UnprovedLookup({reason:?})"),
            PublicRuntimeNoarg::KnownPublicNoarg(_) if row.is_abstract() =>
                "JavaNativePublicNoarg::NonInstantiable".into(),
            PublicRuntimeNoarg::KnownPublicNoarg(_) if !owner.type_params.is_empty() =>
                "JavaNativePublicNoarg::Unsupported(\"generic SOURCE reflective allocation requires a solved erased constructor/publication receipt\")".into(),
            PublicRuntimeNoarg::KnownPublicNoarg(_) => match static_owner(owner, ctx) {
                Ok(name) => format!("{name}::{}", noarg_name(owner, ctx)),
                Err(reason) => format!("JavaNativePublicNoarg::Unsupported({reason:?})"),
            },
        };
        statics.push_str(&format!("    static ENTRY_{index}: JavaNativeExecutableClass = JavaNativeExecutableClass {{ binary: {:?}, package: {:?}, nest: {:?}, is_public: {}, is_abstract: {}, initialize: {}, public_noarg: {public_noarg} }};\n",
            row.binary_name(), row.package(), row.nest_host(), row.access() == JavaAccess::Public,
            row.is_abstract(), initialize_projection(row, owner, ctx)));
        let units = row
            .binary_name()
            .encode_utf16()
            .map(|unit| unit.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        cases.push_str(&format!(
            "    if binary == &[{units}] {{ return &ENTRY_{index}; }}\n"
        ));
    }
    Some(RustItem::Raw(format!(
        "// java2rust-runtime-component: native-executable-class-catalogue\nfn java_native_executable_class_lookup(binary: &[u16]) -> &'static JavaNativeExecutableClass {{\n{statics}{cases}    panic!(\"unsupported native class lookup for UTF16 name {{:?}}: no verified native executable catalogue entry is available; this does not prove Java class absence; later untranslated Java code and missing native class implementations cannot execute through a Java fallback\", binary)\n}}\n"
    )))
}
