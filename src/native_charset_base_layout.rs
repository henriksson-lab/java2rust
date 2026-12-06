//! Owned SOURCE Charset base layout only. This publishes neither constructor
//! execution/access, native initialization, owning upcasts nor factory dispatch.
use crate::{
    execution_world::WorldPlan,
    facts::{FactProvenance, FactSet},
    java_ir::{JavaType, Member, Modifier, Program, SourceTypeNames, TypeDecl, TypeKind},
    original_java_authority::{OriginalDeclarationId, OriginalHierarchySelectedOwner},
    original_string_type_binding::PreparedOriginalTypeReplay,
    slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};
use std::collections::BTreeSet;

const OWNER: &str = "java.nio.charset.Charset";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Header {
    names: SourceTypeNames,
    wire: String,
    kind: TypeKind,
    parameters: Vec<String>,
    bounds: Vec<Option<JavaType>>,
    modifiers: Vec<Modifier>,
    extends: Option<String>,
    implements: Vec<String>,
    permits: Vec<String>,
}
impl Header {
    fn of(ty: &TypeDecl) -> Option<Self> {
        let names = ty.source_names.as_ref()?;
        if !names.original_declaration.as_ref()?.matches_type_declaration(ty) { return None; }
        Some(Self { names: names.clone(), wire: ty.name.clone(), kind: ty.kind,
            parameters: ty.type_params.clone(), bounds: ty.type_param_bounds.clone(),
            modifiers: ty.modifiers.clone(), extends: ty.extends.clone(),
            implements: ty.implements.clone(), permits: ty.permits.clone() })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Declaration {
    wire: String,
    header: Option<Header>,
    field_collision: bool,
    layout: Option<LayoutWitness>,
    reason: String,
}

/// A finite capture of the actual packet, including plain/rejected owners.
/// Its publication validates the owned environment once. Consumers must keep
/// that packet frozen or republish after changes; lookup does not refresh files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayoutCatalog {
    declarations: Vec<Declaration>,
    blocked: BTreeSet<String>,
}

/// Private ancestry/header proof plus the final SOURCE owner's physical domain.
/// It is an embedded value schema, never an ordinary Charset reference recipe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutWitness {
    chain: Vec<Header>,
    sync: bool,
}
impl LayoutWitness {
    pub(crate) fn owner(&self) -> &str { &self.chain[0].wire }
    pub(crate) fn original_owner(&self) -> &OriginalDeclarationId {
        self.chain[0].names.original_declaration.as_ref().expect("minted original owner")
    }
    pub(crate) fn with_sync(&self, sync: bool) -> Self {
        Self { chain: self.chain.clone(), sync }
    }
    pub(crate) fn sync(&self) -> bool { self.sync }
    pub(crate) fn physical_name(&self, sync: bool) -> &'static str {
        if sync { "JavaSyncCharsetBaseState" } else { "JavaLocalCharsetBaseState" }
    }
    pub(crate) fn current(&self, ty: &TypeDecl, facts: &FactSet) -> bool {
        facts.native_charset_base_layouts.lookup(ty, facts)
            .is_some_and(|selected| selected.chain == self.chain)
    }
}

fn declarations<'a>(program: &'a Program) -> Vec<&'a TypeDecl> {
    fn visit<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
        out.push(ty);
        for member in &ty.members { if let Member::Type(child) = member { visit(child, out); } }
    }
    let mut out = Vec::new(); for ty in &program.types { visit(ty, &mut out); } out
}
fn original(ty: &TypeDecl) -> Option<&OriginalDeclarationId> {
    ty.source_names.as_ref()?.original_declaration.as_ref()
}
fn unique<'a>(types: &[&'a TypeDecl], id: &OriginalDeclarationId) -> Option<&'a TypeDecl> {
    let mut found = types.iter().copied().filter(|ty| original(ty) == Some(id));
    let first = found.next()?; found.next().is_none().then_some(first)
}
fn field_collision(ty: &TypeDecl) -> bool {
    ty.members.iter().any(|member| matches!(member, Member::Field(field)
        if field.name == "__java_super" || crate::parser::to_snake_case_unescaped(&field.name) == "__java_super"))
}

/// Current backend dependencies of the layout, not execution/access proof.
pub(crate) fn backend_current(facts: &FactSet) -> bool {
    fn replaces(p: FactProvenance) -> bool {
        !matches!(p, FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback)
    }
    fn controls(candidate: &str, owner: &str, p: FactProvenance) -> bool {
        if p == FactProvenance::ParsedSource { candidate == owner }
        else { crate::facts::external_type_name_matches(candidate, owner) }
    }
    crate::native_charset_original_provider::selected(OWNER, facts).is_some()
        && crate::effective_facts::EffectiveFacts::new(facts).native_jdk_string_owner(&JavaType::String).is_some()
        && [OWNER, "java.lang.String", "java.lang.Object", "java.lang.String[]", "String[]"].into_iter().all(|owner| {
            crate::native_operation_backend::default_owner(owner, facts)
                && !facts.external_constructor_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
                && !facts.external_constructor_argument_effect_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
                && !facts.external_constructor_rust_result_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
                && !facts.unsupported_external_constructor_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
        })
        && crate::native_operation_backend::default_member("java.lang.String", "length", 0, &[], facts)
        && crate::native_operation_backend::default_member("java.lang.String", "charAt", 1,
            &[JavaType::Primitive(crate::java_ir::PrimitiveType::Int)], facts)
}

pub(crate) fn collect(program: &Program, prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet, world: &WorldPlan) -> Result<LayoutCatalog, String>
{
    let actual = declarations(program);
    let mut catalog = LayoutCatalog { declarations: actual.iter().map(|ty| Declaration {
        wire: ty.name.clone(), header: Header::of(ty), field_collision: field_collision(ty),
        layout: None, reason: "no owned native Charset layout".into(),
    }).collect(), blocked: BTreeSet::new() };
    // Keep duplicate original origins even when their bodies/headers differ;
    // none of the copies can borrow the other one's native base field.
    for ty in &actual {
        if actual.iter().filter(|other| other.name == ty.name).count() != 1
            || original(ty).is_some_and(|id| actual.iter().filter(|other| original(other) == Some(id)).count() != 1)
        { catalog.blocked.insert(ty.name.clone()); }
    }
    if world.is_jvm() {
        for row in &mut catalog.declarations { row.reason = "native Charset base layout is not a JVM layout".into(); }
        return Ok(catalog);
    }
    if !backend_current(facts) {
        for row in &mut catalog.declarations { row.reason = "native Charset base layout requires the actual current default backend facts".into(); }
        return Ok(catalog);
    }
    let Some(prepared) = prepared else { return Ok(catalog); };
    // Raw compatibility preparation has syntax receipts, but no owned javac
    // hierarchy. Its absence is no permission for a native base and no error
    // for unrelated raw programs. Present owned authority still fails closed
    // on validation errors below; it never retries spelling-based inference.
    if !prepared.has_owned_hierarchy_authority() {
        for row in &mut catalog.declarations {
            row.reason = "native Charset base requires owned original hierarchy authority".into();
        }
        return Ok(catalog);
    }
    prepared.validate_owned_hierarchy_environment()?;
    if !prepared.matches_current_declaration_census(program) {
        return Err("Charset base layout differs from the owned declaration census".into());
    }
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(prepared.namespace(), prepared.clone())?;
    let replay = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        prepared.namespace(), crate::diagnostics::DiagnosticBag::new(), &symbols, facts);
    if replay.diagnostics.has_errors() { return Err("Charset base layout hierarchy replay failed".into()); }
    let expected = declarations(&replay.program);
    for (index, candidate) in actual.iter().enumerate() {
        let Some(mut id) = original(candidate).cloned() else { continue; };
        let mut seen = Vec::new(); let mut chain = Vec::new();
        let selected = loop {
            if seen.contains(&id) { break false; } seen.push(id.clone());
            let (Some(ty), Some(saved)) = (unique(&actual, &id), unique(&expected, &id)) else { break false; };
            let (Some(header), Some(saved_header)) = (Header::of(ty), Header::of(saved)) else { break false; };
            if header != saved_header || ty.kind != TypeKind::Class || field_collision(ty)
                || catalog.blocked.contains(&ty.name) { break false; }
            let count = usize::from(ty.extends.is_some()) + ty.implements.len();
            let parent = prepared.original_selected_superclass_owner(&header.names, count);
            chain.push(header);
            match parent {
                Some(OriginalHierarchySelectedOwner::Source { canonical, binary, declaration }) => {
                    let Some(parent) = unique(&actual, declaration) else { break false; };
                    if parent.source_names.as_ref().is_none_or(|names| names.canonical != *canonical || names.binary != *binary) { break false; }
                    id = declaration.clone();
                }
                Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module }) => {
                    break canonical == OWNER && binary == OWNER && module == "java.base";
                }
                None => break false,
            }
        };
        if selected {
            catalog.declarations[index].layout = Some(LayoutWitness { chain, sync: false });
            catalog.declarations[index].reason = "owned Charset base layout only; execution and owning export unproved".into();
        } else if field_collision(candidate) {
            catalog.declarations[index].reason = "SOURCE field collides with reserved embedded base storage __java_super".into();
        }
    }
    Ok(catalog)
}

impl LayoutCatalog {
    pub(crate) fn has_layouts(&self) -> bool {
        self.declarations.iter().any(|row| row.layout.is_some() && !self.blocked.contains(&row.wire))
    }

    pub(crate) fn lookup(&self, ty: &TypeDecl, facts: &FactSet) -> Option<LayoutWitness> {
        if self.declarations.is_empty() || self.blocked.contains(&ty.name) { return None; }
        let mut rows = self.declarations.iter().filter(|row| row.wire == ty.name);
        let row = rows.next()?; if rows.next().is_some() || row.header != Header::of(ty) { return None; }
        let layout = row.layout.as_ref()?;
        if field_collision(ty) || !backend_current(facts) { return None; }
        for header in &layout.chain {
            let mut rows = self.declarations.iter().filter(|row| row.header.as_ref() == Some(header));
            let current = rows.next()?;
            if rows.next().is_some() || current.field_collision || self.blocked.contains(&header.wire) { return None; }
        }
        Some(layout.clone())
    }
    pub(crate) fn matches_current_program(&self, program: &Program) -> bool {
        let current = declarations(program);
        current.len() == self.declarations.len() && current.iter().zip(&self.declarations)
            .all(|(ty, row)| ty.name == row.wire && Header::of(ty) == row.header && field_collision(ty) == row.field_collision)
    }
    pub(crate) fn extend_from(&mut self, other: Self) {
        if other.declarations.is_empty() { return; }
        if self.declarations.is_empty() { *self = other; return; }
        if *self == other { return; }
        self.blocked.extend(other.blocked);
        for mut row in other.declarations {
            self.blocked.insert(row.wire.clone()); row.layout = None;
            row.reason = "conflicting owned Charset layout packets".into();
            if !self.declarations.contains(&row) { self.declarations.push(row); }
        }
        for row in &mut self.declarations {
            self.blocked.insert(row.wire.clone()); row.layout = None;
            row.reason = "conflicting owned Charset layout packets".into();
        }
    }
    pub(crate) fn rejections(&self) -> impl Iterator<Item = (&str, &str)> {
        self.declarations.iter().filter(|row| row.layout.is_none()).map(|row| (row.wire.as_str(), row.reason.as_str()))
    }
    fn contains(&self, witness: &LayoutWitness) -> bool {
        !self.blocked.contains(witness.owner()) && self.declarations.iter()
            .filter(|row| row.layout.as_ref().is_some_and(|layout| layout.chain == witness.chain)).count() == 1
    }
}

pub(crate) fn slot_rust_type(shape: &RustSlotShape, facts: &FactSet) -> Option<crate::rust_ir::RustType> {
    let ViewShape::NativeCharsetBase(witness) = &shape.view else { return None; };
    let valid = facts.native_charset_base_layouts.contains(witness) && backend_current(facts)
        && shape.java_ty == (JavaType::Named { name: OWNER.into(), args: vec![] })
        && shape.nominal_java_ty.as_ref().is_none_or(|ty| ty == &shape.java_ty)
        && shape.ownership == OwnershipShape::Owned && shape.dispatch == DispatchShape::Concrete
        && shape.native_allocation == Default::default() && shape.nested_native_allocations.is_empty()
        && shape.nested_collection_views.is_empty() && shape.erased_reference_storage.paths().next().is_none();
    Some(crate::rust_ir::RustType::Named(if valid { witness.physical_name(witness.sync).into() }
        else { "compile_error!(\"unproved native Charset embedded base layout\")".into() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole,
        OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    use std::{path::PathBuf, sync::Arc};
    struct Case { root: PathBuf, program: Program, prepared: PreparedOriginalTypeReplay, facts: FactSet }
    impl Drop for Case { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }
    fn owned(source: &str) -> Case {
        let root = std::env::temp_dir().join(format!("native-charset-layout-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap(); let file = root.join("P.java"); std::fs::write(&file, source).unwrap();
        let mut parsed = crate::parser::parse_java_source(source); assert!(!parsed.diagnostics.has_errors());
        let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA_HOME").map(Into::into).unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files: vec![file.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
        }).unwrap());
        let context = environment.type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
        let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut[(&mut parsed.program, source)], Some(OriginalTypeContextBinding { context: &context,
                units: &[(Some(file.as_path()), OriginalTypeUnitRole::Primary)] })).unwrap();
        assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let prepared = receipt.seal_prepared(&parsed.program, &[&parsed.program], PreparedNamespaceMerge::PrimaryInput).unwrap();
        let symbols = crate::resolve::source_symbols_from_prepared_original_types(prepared.namespace(), prepared.clone()).unwrap();
        let mut facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
        facts.java_string_identity_representation = true;
        let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            prepared.namespace(), crate::diagnostics::DiagnosticBag::new(), &symbols, &facts);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        // ResolvedProgram.facts contains SOURCE declaration/capture products,
        // not the external backend universe used to resolve those declarations.
        // Match the real semantic entry boundary: retain the effective native
        // facts and add the actual current SOURCE facts before requesting a
        // physical native layout. Never infer a backend from its Rust spelling.
        facts.extend_from(resolved.facts);
        Case { root, program: resolved.program, prepared, facts }
    }
    const SOURCE: &str = "import java.nio.charset.*; abstract class P extends Charset {\n\
        P(String n,String[] a){super(n,a);}\n\
        } abstract class Child extends P {Child(){super(\"custom\",null);}} class Plain {}";

    #[test]
    fn raw_preparation_declines_native_layout_without_rejecting_unrelated_translation() {
        let source = "abstract class Raw extends java.nio.charset.Charset {Raw(){super(\"custom\",null);}}";
        let mut parsed = crate::parser::parse_java_source(source);
        let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program, source)],
        ).unwrap();
        assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let prepared = receipt.seal_prepared(&parsed.program, &[&parsed.program], PreparedNamespaceMerge::PrimaryInput).unwrap();
        assert!(!prepared.has_owned_hierarchy_authority());
        let facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
        let catalog = collect(prepared.namespace(), Some(&prepared), &facts, &WorldPlan::default()).unwrap();
        assert!(catalog.matches_current_program(prepared.namespace()));
        assert!(!catalog.has_layouts(), "a Charset spelling never grants an embedded native base");
        assert!(catalog.lookup(&prepared.namespace().types[0], &facts).is_none());
        assert!(catalog.rejections().all(|(_, reason)| reason.contains("requires owned original hierarchy")));
        let healthy = crate::translate_source("class Healthy {static int run(){return 1;}}");
        assert!(!healthy.diagnostics.has_errors(), "{:?}", healthy.diagnostics);
        assert!(!healthy.rust.is_empty());
    }

    #[test]
    fn owned_charset_layout_reaches_signatures_and_fields_without_reference_exports() {
        let case = owned(SOURCE); let mut facts = case.facts.clone();
        assert!(backend_current(&facts), "owned layout fixture needs the actual native backend, not declaration-only resolver facts");
        facts.native_charset_base_layouts = collect(&case.program, Some(&case.prepared), &facts, &WorldPlan::default()).unwrap();
        assert!(facts.native_charset_base_layouts.matches_current_program(&case.program));
        assert!(facts.native_charset_base_layouts.rejections().any(|(name, _)| name == "Plain"));
        for owner in &case.program.types[..2] {
            let layout = facts.native_charset_base_layouts.lookup(owner, &facts).expect("owned direct/transitive native base");
            assert_eq!(layout.owner(), owner.name);
            assert_eq!(layout.original_owner(), original(owner).unwrap());
            assert!(layout.current(owner, &facts));
            assert!(crate::inherited_members::embedded_external_super_name_for_type(owner, &facts).is_none(),
                "the generic payload-only conversion channel remains closed");
            let fields = crate::inherited_members::external_inherited_instance_fields_for_type(owner, &facts);
            let bases = fields.iter().filter(|field| field.rust_name() == "__java_super").collect::<Vec<_>>();
            assert_eq!(bases.len(), 1); assert!(bases[0].charset_base_layout().is_some());
        }
        let reps = crate::representation::plan_representations(&case.program, &facts);
        let signatures = crate::signature::solve_signatures_with_facts(&case.program, &reps,
            &crate::usage::UsageFacts::default(), &facts);
        assert!(signatures.uses_retained_native_collection_storage(&facts),
            "the base's cached Set needs collection support without a Java Set signature");
        for owner in &case.program.types[..2] {
            let shape = signatures.required_field_shape(&owner.name, "__java_super");
            assert!(matches!(shape.view, ViewShape::NativeCharsetBase(_)));
            let crate::rust_ir::RustItem::Struct(item) = crate::item_assembly::struct_item_for_type_with_facts_representations_and_support_context(
                owner, &signatures, &facts, &reps, &case.program) else { panic!("actual source struct"); };
            let physical = item.fields.iter().find(|field| field.name == "__java_super").unwrap();
            assert_eq!(physical.ty, crate::rust_ir::RustType::Named("JavaLocalCharsetBaseState".into()));
            let layout = facts.native_charset_base_layouts.lookup(owner, &facts).unwrap();
            for sync in [false, true] {
                let mut shape = shape.clone(); shape.view = ViewShape::NativeCharsetBase(Box::new(layout.with_sync(sync)));
                assert_eq!(slot_rust_type(&shape, &facts), Some(crate::rust_ir::RustType::Named(layout.physical_name(sync).into())));
                shape.java_ty = JavaType::Named { name: "foreign.Charset".into(), args: vec![] };
                assert!(crate::emit::emit_type(&slot_rust_type(&shape, &facts).unwrap()).contains("compile_error!"));
            }
        }
        assert!(!crate::external_packs::external_superclass_uses_embedded_carrier(OWNER));
    }

    #[test]
    fn owned_charset_layout_rejects_changed_shadowed_collision_and_backend_frames() {
        let case = owned(SOURCE); let mut facts = case.facts.clone();
        let catalog = collect(&case.program, Some(&case.prepared), &facts, &WorldPlan::default()).unwrap();
        facts.native_charset_base_layouts = catalog.clone();
        let mut changed = case.program.clone(); changed.types[0].extends = Some("java.lang.Object".into());
        assert!(catalog.lookup(&changed.types[0], &facts).is_none());
        assert!(!catalog.matches_current_program(&changed));
        assert!(collect(&changed, Some(&case.prepared), &facts, &WorldPlan::default())
            .map_or(true, |catalog| catalog.lookup(&changed.types[0], &facts).is_none()));
        let mut copied = case.program.clone(); copied.types.push(copied.types[0].clone());
        assert!(collect(&copied, Some(&case.prepared), &facts, &WorldPlan::default()).is_err());
        let shadow = owned("class Charset {Charset(String n,String[] a){}} class P extends Charset {P(){super(\"custom\",null);}}");
        assert!(!backend_current(&shadow.facts), "a SOURCE Charset declaration masks the native backend");
        let shadow_catalog = collect(&shadow.program, Some(&shadow.prepared), &shadow.facts, &WorldPlan::default()).unwrap();
        assert!(shadow.program.types.iter().all(|owner| shadow_catalog.lookup(owner, &shadow.facts).is_none()));
        let collision = owned("import java.nio.charset.*; abstract class P extends Charset {int __java_super; P(){super(\"custom\",null);}} abstract class Child extends P {} ");
        let blocked = collect(&collision.program, Some(&collision.prepared), &collision.facts, &WorldPlan::default()).unwrap();
        assert!(collision.program.types.iter().all(|owner| blocked.lookup(owner, &collision.facts).is_none()));
        assert!(blocked.rejections().any(|(_, reason)| reason.contains("collides")));
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: OWNER.into(), rust_type_name: "JavaNioCharsetCharset".into(), reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
        assert!(catalog.lookup(&case.program.types[0], &facts).is_none());
        let raw = crate::parser::parse_java_source(SOURCE);
        let jvm = WorldPlan::for_raw_units(crate::execution_world::ExecutionWorld::Jvm, &[(&raw.program, SOURCE)]).unwrap();
        let disabled = collect(&case.program, Some(&case.prepared), &case.facts, &jvm).unwrap();
        assert!(disabled.lookup(&case.program.types[0], &case.facts).is_none());
        std::fs::write(case.root.join("P.java"), format!("{SOURCE}\n// stale\n")).unwrap();
        assert!(collect(&case.program, Some(&case.prepared), &case.facts, &WorldPlan::default()).is_err());
    }

    #[test]
    fn charset_layout_merge_keeps_plain_rows_and_rejects_conflicting_packets() {
        let case = owned(SOURCE);
        let original = collect(&case.program, Some(&case.prepared), &case.facts, &WorldPlan::default()).unwrap();
        let mut catalog = original.clone(); catalog.extend_from(LayoutCatalog::default());
        assert_eq!(catalog, original);
        catalog.extend_from(original.clone()); assert_eq!(catalog, original);
        let other = owned("class Different {}");
        catalog.extend_from(collect(&other.program, Some(&other.prepared), &other.facts, &WorldPlan::default()).unwrap());
        assert!(catalog.lookup(&case.program.types[0], &case.facts).is_none());
        assert!(catalog.rejections().any(|(name, _)| name == "Different"));
        assert!(catalog.rejections().any(|(name, reason)| name == "P" && reason.contains("conflicting")));
    }
}
