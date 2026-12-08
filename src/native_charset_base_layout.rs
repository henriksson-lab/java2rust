//! Owned SOURCE Charset and coder base layout. This publishes neither constructor
//! execution/access, native initialization, owning upcasts nor factory dispatch.
use crate::{
    execution_world::WorldPlan,
    facts::{FactProvenance, FactSet},
    java_ir::{JavaType, Member, MethodDecl, Modifier, Program, SourceTypeNames, TypeDecl, TypeKind},
    lower::{SourceCoderCallbackDemand, SourceCoderCallbackSignature, prepare_source_coder_callback_demands},
    original_java_authority::{OriginalDeclarationId, OriginalHierarchySelectedOwner},
    original_string_type_binding::PreparedOriginalTypeReplay,
    slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};
use std::collections::BTreeSet;

const OWNER: &str = "java.nio.charset.Charset";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BaseKind {
    Charset,
    Coder(crate::native_charset_coder_provider::Kind),
}

impl BaseKind {
    fn for_owner(name: &str) -> Option<Self> {
        if name == OWNER {
            return Some(Self::Charset);
        }
        crate::native_charset_coder_provider::Kind::ALL.into_iter()
            .find(|kind| kind.owner() == name)
            .map(Self::Coder)
    }

    fn owner(self) -> &'static str {
        match self {
            Self::Charset => OWNER,
            Self::Coder(kind) => kind.owner(),
        }
    }

    fn backend_current(self, facts: &FactSet) -> bool {
        match self {
            Self::Charset => backend_current(facts),
            Self::Coder(kind) => crate::native_charset_coder_provider::selected_logical_schema(kind.owner(), facts).is_some()
                && default_constructor_backend(kind.owner(), facts),
        }
    }
}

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
    callbacks: Vec<SourceCoderCallbackDemand>,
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
    base: BaseKind,
    sync: bool,
}
impl LayoutWitness {
    pub(crate) fn owner(&self) -> &str { &self.chain[0].wire }
    pub(crate) fn original_owner(&self) -> &OriginalDeclarationId {
        self.chain[0].names.original_declaration.as_ref().expect("minted original owner")
    }
    pub(crate) fn with_sync(&self, sync: bool) -> Self {
        Self { chain: self.chain.clone(), base: self.base, sync }
    }
    pub(crate) fn sync(&self) -> bool { self.sync }
    pub(crate) fn base_owner(&self) -> &'static str { self.base.owner() }
    pub(crate) fn coder_kind(&self) -> Option<crate::native_charset_coder_provider::Kind> {
        match self.base {
            BaseKind::Charset => None,
            BaseKind::Coder(kind) => Some(kind),
        }
    }
    pub(crate) fn coder_parent_names(&self) -> Vec<&str> {
        self.chain.iter().skip(1).map(|header| header.names.binary.as_str())
            .chain([self.base_owner(), "java.lang.Object"]).collect()
    }
    pub(crate) fn physical_name(&self, sync: bool) -> &'static str {
        use crate::native_charset_coder_provider::Kind::{Decoder, Encoder};
        match (self.base, sync) {
            (BaseKind::Charset, false) => "JavaLocalCharsetBaseState",
            (BaseKind::Charset, true) => "JavaSyncCharsetBaseState",
            (BaseKind::Coder(Encoder), false) => "JavaLocalCharsetEncoderBase",
            (BaseKind::Coder(Encoder), true) => "JavaSyncCharsetEncoderBase",
            (BaseKind::Coder(Decoder), false) => "JavaLocalCharsetDecoderBase",
            (BaseKind::Coder(Decoder), true) => "JavaSyncCharsetDecoderBase",
        }
    }
    pub(crate) fn current(&self, ty: &TypeDecl, facts: &FactSet) -> bool {
        facts.native_charset_base_layouts.lookup_embedded(ty, facts)
            .is_some_and(|selected| selected.base == self.base && selected.chain == self.chain)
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

pub(crate) fn default_constructor_backend(owner: &str, facts: &FactSet) -> bool {
    fn replaces(p: FactProvenance) -> bool {
        !matches!(p, FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback)
    }
    fn controls(candidate: &str, owner: &str, p: FactProvenance) -> bool {
        if p == FactProvenance::ParsedSource { candidate == owner }
        else { crate::facts::external_type_name_matches(candidate, owner) }
    }
    crate::native_operation_backend::default_owner(owner, facts)
        && !facts.external_constructor_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
        && !facts.external_constructor_argument_effect_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
        && !facts.external_constructor_rust_result_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
        && !facts.unsupported_external_constructor_facts.iter().any(|r| replaces(r.provenance) && controls(&r.type_name, owner, r.provenance))
}

/// Current backend dependencies of the Charset layout, not execution/access proof.
pub(crate) fn backend_current(facts: &FactSet) -> bool {
    crate::native_charset_original_provider::selected(OWNER, facts).is_some()
        && crate::effective_facts::EffectiveFacts::new(facts).native_jdk_string_owner(&JavaType::String).is_some()
        && [OWNER, "java.lang.String", "java.lang.Object", "java.lang.String[]", "String[]"].into_iter()
            .all(|owner| default_constructor_backend(owner, facts))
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
        layout: None, callbacks: Vec::new(), reason: "no owned native Charset layout".into(),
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
    let enabled_bases = [BaseKind::Charset,
        BaseKind::Coder(crate::native_charset_coder_provider::Kind::Encoder),
        BaseKind::Coder(crate::native_charset_coder_provider::Kind::Decoder)]
        .map(|base| (base, base.backend_current(facts)));
    if !enabled_bases.iter().any(|(_, enabled)| *enabled) {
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
    // The symbol table may qualify a CLASS atom without changing the actual
    // source declaration's imported spelling. Carry the original declared
    // slot selection to signature solving separately from both projections.
    let saved = declarations(prepared.namespace());
    let mut member_scope = None;
    for (index, candidate) in actual.iter().enumerate() {
        let Some(mut id) = original(candidate).cloned() else { continue; };
        let mut seen = Vec::new(); let mut chain = Vec::new();
        let selected = loop {
            if seen.contains(&id) { break None; } seen.push(id.clone());
            let (Some(ty), Some(saved)) = (unique(&actual, &id), unique(&expected, &id)) else { break None; };
            let (Some(header), Some(saved_header)) = (Header::of(ty), Header::of(saved)) else { break None; };
            if header != saved_header || ty.kind != TypeKind::Class || field_collision(ty)
                || catalog.blocked.contains(&ty.name) { break None; }
            let count = usize::from(ty.extends.is_some()) + ty.implements.len();
            let parent = prepared.original_selected_superclass_owner(&header.names, count);
            chain.push(header);
            match parent {
                Some(OriginalHierarchySelectedOwner::Source { canonical, binary, declaration }) => {
                    let Some(parent) = unique(&actual, declaration) else { break None; };
                    if parent.source_names.as_ref().is_none_or(|names| names.canonical != *canonical || names.binary != *binary) { break None; }
                    id = declaration.clone();
                }
                Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module }) => {
                    break BaseKind::for_owner(canonical).filter(|base| {
                        binary == base.owner() && module == "java.base"
                            && enabled_bases.contains(&(*base, true))
                    });
                }
                None => break None,
            }
        };
        if let Some(base) = selected {
            if let BaseKind::Coder(kind) = base {
                let scope = member_scope.get_or_insert_with(||
                    prepared.member_type_transport_scope(prepared.namespace()));
                if let Some(scope) = scope.as_ref()
                    && let Some(input) = original(candidate).and_then(|id| unique(&saved, id))
                {
                    catalog.declarations[index].callbacks =
                        prepare_source_coder_callback_demands(kind, input, candidate, scope);
                }
            }
            catalog.declarations[index].layout = Some(LayoutWitness { chain, base, sync: false });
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
        self.lookup_embedded(ty, facts).filter(|layout| layout.base == BaseKind::Charset)
    }

    // Slot solving only sees the SOURCE owner key, rather than a TypeDecl.
    // Use this for conservative early-null storage, never for a runtime grant.
    pub(crate) fn coder_constructor_needs_null_storage(&self, owner: &str) -> bool {
        !self.blocked.contains(owner) && self.declarations.iter().any(|row| {
            row.wire == owner && row.layout.as_ref().is_some_and(|layout| layout.coder_kind().is_some())
        })
    }

    pub(crate) fn lookup_coder(&self, ty: &TypeDecl, facts: &FactSet) -> Option<LayoutWitness> {
        self.lookup_embedded(ty, facts).filter(|layout| layout.coder_kind().is_some())
    }

    pub(crate) fn coder_callback_signature(
        &self, kind: crate::native_charset_coder_provider::Kind, ty: &TypeDecl, method: &MethodDecl,
        facts: &FactSet,
    ) -> Option<SourceCoderCallbackSignature> {
        if self.lookup_coder(ty, facts)?.coder_kind()? != kind { return None; }
        let row = self.declarations.iter().find(|row| row.wire == ty.name)?;
        let mut selected = row.callbacks.iter().filter_map(|callback|
            callback.current_signature(ty, method));
        let signature = selected.next()?;
        selected.next().is_none().then_some(signature)
    }

    // The initial storage plan runs on SOURCE declaration facts. An owned
    // layout header can demand a mutable birth without granting native calls.
    pub(crate) fn requires_canonical_coder_birth(&self, ty: &TypeDecl) -> bool {
        self.current_layout_header(ty)
            .is_some_and(|layout| layout.coder_kind().is_some())
    }

    pub(crate) fn lookup_embedded(&self, ty: &TypeDecl, facts: &FactSet) -> Option<LayoutWitness> {
        let layout = self.current_layout_header(ty)?;
        layout.base.backend_current(facts).then(|| layout.clone())
    }

    fn current_layout_header(&self, ty: &TypeDecl) -> Option<&LayoutWitness> {
        if self.declarations.is_empty() || self.blocked.contains(&ty.name) { return None; }
        let mut rows = self.declarations.iter().filter(|row| row.wire == ty.name);
        let row = rows.next()?; if rows.next().is_some() || row.header != Header::of(ty) { return None; }
        let layout = row.layout.as_ref()?;
        if field_collision(ty) { return None; }
        for header in &layout.chain {
            let mut rows = self.declarations.iter().filter(|row| row.header.as_ref() == Some(header));
            let current = rows.next()?;
            if rows.next().is_some() || current.field_collision || self.blocked.contains(&header.wire) { return None; }
        }
        Some(layout)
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
            row.callbacks.clear();
            row.reason = "conflicting owned Charset layout packets".into();
            if !self.declarations.contains(&row) { self.declarations.push(row); }
        }
        for row in &mut self.declarations {
            self.blocked.insert(row.wire.clone()); row.layout = None;
            row.callbacks.clear();
            row.reason = "conflicting owned Charset layout packets".into();
        }
    }
    pub(crate) fn rejections(&self) -> impl Iterator<Item = (&str, &str)> {
        self.declarations.iter().filter(|row| row.layout.is_none()).map(|row| (row.wire.as_str(), row.reason.as_str()))
    }
    fn contains(&self, witness: &LayoutWitness) -> bool {
        !self.blocked.contains(witness.owner()) && self.declarations.iter()
            .filter(|row| row.layout.as_ref().is_some_and(|layout| layout.base == witness.base && layout.chain == witness.chain)).count() == 1
    }
}

pub(crate) fn slot_rust_type(shape: &RustSlotShape, facts: &FactSet) -> Option<crate::rust_ir::RustType> {
    let ViewShape::NativeCharsetBase(witness) = &shape.view else { return None; };
    let valid = facts.native_charset_base_layouts.contains(witness) && witness.base.backend_current(facts)
        && (witness.coder_kind().is_none() || facts.java_string_identity_representation)
        && shape.java_ty == (JavaType::Named { name: witness.base_owner().into(), args: vec![] })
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
        OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment, VerifiedOriginalTypeSelectionContext};
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    use std::{path::PathBuf, sync::Arc};
    struct Case {
        root: PathBuf,
        program: Program,
        prepared: PreparedOriginalTypeReplay,
        facts: FactSet,
        context: VerifiedOriginalTypeSelectionContext,
    }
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
        Case { root, program: resolved.program, prepared, facts, context }
    }
    const SOURCE: &str = "import java.nio.charset.*; abstract class P extends Charset {\n\
        P(String n,String[] a){super(n,a);}\n\
        } abstract class Child extends P {Child(){super(\"custom\",null);}} class Plain {}";

    #[test]
    fn coder_layout_requires_owned_hierarchy_and_preserves_a_distinct_physical_base() {
        let case = owned("import java.nio.charset.*; \
            abstract class Enc extends java.nio.charset.CharsetEncoder { String marker = \"ready\"; Enc(){super(null,1,1);} } \
            abstract class Dec extends CharsetDecoder { Dec(){super(null,1,1);} } \
            class CharsetEncoder { CharsetEncoder(){} } class Shadow extends CharsetEncoder {}");
        let mut facts = case.facts.clone();
        facts.java_string_identity_representation = false;
        facts.native_charset_base_layouts =
            collect(&case.program, Some(&case.prepared), &facts, &WorldPlan::default()).unwrap();
        assert!(facts.native_charset_base_layouts.has_layouts());
        facts.java_string_identity_representation = true;
        for (owner, expected) in [(&case.program.types[0], "JavaLocalCharsetEncoderBase"),
                                  (&case.program.types[1], "JavaLocalCharsetDecoderBase")] {
            let layout = facts.native_charset_base_layouts.lookup_coder(owner, &facts).unwrap();
            assert!(facts.native_charset_base_layouts.lookup(owner, &facts).is_none());
            assert_eq!(layout.physical_name(false), expected);
            let fields = crate::inherited_members::external_inherited_instance_fields_for_type(owner, &facts);
            let field = fields.iter().find(|field| field.rust_name() == "__java_super").unwrap();
            let mut slot = RustSlotShape::for_storage(field.field_type().clone());
            slot.view = ViewShape::NativeCharsetBase(Box::new(layout));
            let physical = crate::slot_render::rust_type_for_slot_with_facts(&slot, &facts);
            assert_eq!(physical, crate::rust_ir::RustType::Named(expected.into()));
        }
        assert!(case.program.types[2..].iter().all(|owner|
            facts.native_charset_base_layouts.lookup_coder(owner, &facts).is_none()));
    }

    #[test]
    fn owned_imported_coder_callbacks_seed_nullable_owning_companions() {
        use crate::native_charset_coder_provider::Kind::{Decoder, Encoder};
        const SOURCE: &str = r#"
            import java.nio.*;
            import java.nio.charset.*;
            class E extends CharsetEncoder {
                E() { super(StandardCharsets.US_ASCII, 1, 1); }
                protected CoderResult encodeLoop(CharBuffer input, ByteBuffer output) {
                    if (input.hasRemaining()) output.put((byte) input.get());
                    return CoderResult.UNDERFLOW;
                }
            }
            class D extends CharsetDecoder {
                D() { super(StandardCharsets.US_ASCII, 1, 1); }
                protected CoderResult decodeLoop(ByteBuffer input, CharBuffer output) {
                    if (input.hasRemaining()) output.put((char) input.get());
                    return CoderResult.UNDERFLOW;
                }
            }
        "#;
        const SHADOW: &str = r#"
            import java.nio.*;
            import java.nio.charset.*;
            abstract class ForeignEncoder extends CharsetEncoder {
                static class CharBuffer {}
                ForeignEncoder() { super(StandardCharsets.US_ASCII, 1, 1); }
                protected CoderResult encodeLoop(CharBuffer input, ByteBuffer output) {
                    return CoderResult.UNDERFLOW;
                }
            }
        "#;
        let case = owned(SOURCE);
        let mut facts = case.facts.clone();
        facts.native_charset_base_layouts =
            collect(&case.program, Some(&case.prepared), &facts, &WorldPlan::default()).unwrap();

        for (index, kind, name, input) in [
            (0, Encoder, "encodeLoop", "CharBuffer"),
            (1, Decoder, "decodeLoop", "ByteBuffer"),
        ] {
            let owner = &case.program.types[index];
            let method = owner.members.iter().find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            }).unwrap();
            assert!(matches!(&method.params[0].ty, JavaType::Named { name, args }
                if name == input && args.is_empty()), "must exercise the unqualified actual declaration");
            let demand = crate::lower::source_coder_callback_signature(kind, owner, method, &facts)
                .expect("exact owned native CLASS atoms seed the actual imported declaration");
            assert!(!demand.retained_byte_array(0));
            let mut changed = method.clone();
            changed.params[0].ty = JavaType::Named { name: format!("foreign.{input}"), args: vec![] };
            assert!(crate::lower::source_coder_callback_signature(kind, owner, &changed, &facts).is_none());
            changed.params[0].ty = JavaType::Named { name: format!("java.nio.{input}"), args: vec![] };
            assert!(crate::lower::source_coder_callback_signature(kind, owner, &changed, &facts).is_some());
        }
        let shadow = owned(SHADOW);
        let mut shadow_facts = shadow.facts.clone();
        shadow_facts.native_charset_base_layouts =
            collect(&shadow.program, Some(&shadow.prepared), &shadow_facts, &WorldPlan::default()).unwrap();
        let foreign = &shadow.program.types[0];
        let lookalike = foreign.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "encodeLoop" => Some(method),
            _ => None,
        }).unwrap();
        assert!(shadow_facts.native_charset_base_layouts.lookup_coder(foreign, &shadow_facts).is_some());
        assert!(crate::lower::source_coder_callback_signature(Encoder, foreign, lookalike, &shadow_facts).is_none());

        let path = case.root.join("P.java");
        let translated = crate::translate_source_with_facts_and_original_type_context(
            SOURCE, &FactSet::default(), crate::OriginalTypeSelectionBinding {
                context: &case.context, units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
            },
        );
        for (owner, companion, protocol, input, output) in [
            ("E", "encode_loop_with_outer", "JavaCharsetEncoderCallbacks",
                "input: Option<CharBuffer>", "output: Option<JavaNioByteBuffer>"),
            ("D", "decode_loop_with_outer", "JavaCharsetDecoderCallbacks",
                "input: Option<JavaNioByteBuffer>", "output: Option<CharBuffer>"),
        ] {
            let owner_body = translated.rust.split(&format!("impl {owner} {{"))
                .skip(1).find(|block| block.contains(&format!("fn {companion}(")))
                .unwrap_or_else(|| panic!("missing actual {owner} companion: {:?}", translated.diagnostics));
            let header = owner_body.lines().find(|line| line.contains(&format!("fn {companion}("))).unwrap();
            assert!(header.contains(input) && header.contains(output), "{header}");
            assert!(translated.rust.contains(&format!(
                "impl {protocol} for std::rc::Rc<std::cell::RefCell<{owner}>>"
            )), "missing actual {owner} callback implementation: {:?}", translated.diagnostics);
        }
    }

    #[test]
    fn coder_birth_uses_mutable_sync_header_and_sync_static_root() {
        const SOURCE: &str = r#"
            import java.nio.*;
            import java.nio.charset.*;
            class P {
                static Leaf escaped;
                static CharsetEncoder root;
                static String initial() { return "ready"; }
                static class Leaf extends CharsetEncoder {
                    String initialized = initial();
                    Leaf() { super(StandardCharsets.UTF_8, 1, 1); }
                    public boolean isLegalReplacement(byte[] input) {
                        escaped = this;
                        root = this;
                        return initialized == null;
                    }
                    protected CoderResult encodeLoop(CharBuffer input, ByteBuffer output) {
                        return CoderResult.UNDERFLOW;
                    }
                }
            }
        "#;
        let case = owned(SOURCE);
        let leaf = declarations(&case.program)
            .into_iter()
            .find(|ty| {
                ty.source_names.as_ref().is_some_and(|names| names.binary == "P$Leaf")
            })
            .expect("current owned Leaf");
        let declaration_only = FactSet {
            native_charset_base_layouts: collect(
                &case.program,
                Some(&case.prepared),
                &case.facts,
                &WorldPlan::default(),
            )
            .unwrap(),
            ..FactSet::default()
        };
        let layout = &declaration_only.native_charset_base_layouts;
        assert!(layout.requires_canonical_coder_birth(leaf));
        assert!(layout.lookup_coder(leaf, &declaration_only).is_none());

        let path = case.root.join("P.java");
        let translated = crate::translate_source_with_facts_and_original_type_context(
            SOURCE,
            &FactSet::default(),
            crate::OriginalTypeSelectionBinding {
                context: &case.context,
                units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
            },
        );
        let name = crate::item_assembly::rust_use_name_for_source_type(leaf);
        let constructor = translated.rust
            .split(&format!("impl {name} {{\n"))
            .skip(1)
            .filter_map(|implementation| implementation.split_once("\n}\n").map(|(body, _)| body))
            .find_map(|body| body.split_once("    pub fn new()").map(|(_, rest)| rest))
            .and_then(|rest| rest.split_once("\n    }").map(|(body, _)| body))
            .expect("actual SOURCE Leaf constructor");
        assert!(
            constructor.contains(&format!("Result<std::sync::Arc<std::sync::Mutex<{name}>>, JavaException>")),
            "{constructor}"
        );
        let reserve = constructor.find("JavaSyncCharsetEncoderBase::reserve()").expect("reserved native base");
        let allocation = constructor
            .find("std::sync::Arc::new(std::sync::Mutex::new(")
            .expect("canonical SOURCE birth");
        let default = constructor.find("initialized: None").expect("Java default before super");
        let super_call = constructor.find(".initialize_super_factory_ready(").expect("checked native super phase");
        let initializer = constructor.find("::initial()").expect("SOURCE initializer phase");
        assert_eq!(constructor.matches("JavaSyncCharsetEncoderBase::reserve()").count(), 1);
        assert_eq!(constructor.matches("std::sync::Arc::new(std::sync::Mutex::new(").count(), 1);
        assert!(
            reserve < allocation && allocation < default && default < super_call && super_call < initializer,
            "{constructor}"
        );
        assert!(constructor[super_call..initializer].contains("&__java_self"), "{constructor}");
        assert!(!constructor.contains("compile_error!"), "{constructor}");
        let accessors = translated.rust.lines().filter(|line|
            line.contains("pub fn __static_root(") || line.contains("pub fn __set_static_root(")
        ).collect::<Vec<_>>();
        assert_eq!(accessors.len(), 2, "{accessors:?}");
        assert!(accessors.iter().all(|line| line.contains("Option<JavaSyncCharsetEncoder>")),
            "{accessors:?}");
        assert!(translated.rust.contains(&format!(
            "impl JavaCharsetEncoderCallbacks for std::sync::Arc<std::sync::Mutex<{name}>>"
        )));
    }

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
