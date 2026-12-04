//! Declaration ConstantValue authority, independent from TYPE and executable FIELD uses.
//! Every explicit original field is retained. Unsupported owner/declaration joins
//! decline the complete requested product rather than reclassifying missing rows.
use super::*;
use crate::{
    diagnostics::Span,
    java_ir::{FieldDecl, Member, Program, TypeDecl},
};
use executable_selection::{path, span};

const PROOF: &str = "PUBLIC_JAVAC_DECLARED_FIELD_CONSTANT_V1";
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedDeclaredFieldConstant {
    source: PathBuf,
    owner_span: Span,
    owner_binary: String,
    owner_canonical: String,
    nesting: String,
    owner_kind: String,
    field_span: Span,
    java_name: String,
    descriptor: String,
    modifiers: Vec<String>,
    element_kind: String,
    source_kind: String,
    initializer_span: Option<Span>,
    value: Option<FieldConstantValue>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DeclaredFieldConstantEpoch {
    rows: Vec<OwnedDeclaredFieldConstant>,
    counts: BTreeMap<PathBuf, usize>,
}

fn parse_row(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
) -> Result<OwnedDeclaredFieldConstant, String> {
    if f.len() != 22 || f[21] != PROOF {
        return Err("invalid declaration ConstantValue schema/provenance".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let owner_span = span(text, f, 1)?;
    let field_span = span(text, f, 8)?;
    if field_span.start() < owner_span.start()
        || field_span.end() > owner_span.end()
        || f[4].is_empty()
        || f[11].is_empty()
        || !executable_selection::descriptor(&f[12], false, false)
        || !matches!(
            f[6].as_str(),
            "TOP_LEVEL" | "MEMBER" | "LOCAL" | "ANONYMOUS"
        )
        || !matches!(
            f[7].as_str(),
            "CLASS" | "INTERFACE" | "ENUM" | "RECORD" | "ANNOTATION_TYPE"
        )
        || !matches!(f[14].as_str(), "FIELD" | "ENUM_CONSTANT")
        || !matches!(
            f[15].as_str(),
            "EXPLICIT_FIELD" | "ENUM_CONSTANT" | "RECORD_COMPONENT_FIELD"
        )
        || (f[14] == "ENUM_CONSTANT") != (f[15] == "ENUM_CONSTANT")
        || f[15] == "RECORD_COMPONENT_FIELD" && f[7] != "RECORD"
        || f[15] == "ENUM_CONSTANT"
            && (f[7] != "ENUM"
                || f[12] != format!("L{};", f[4].replace('.', "/"))
                || f[13] != "FINAL,PUBLIC,STATIC"
                || f[19] != "NONE")
        || matches!(f[6].as_str(), "TOP_LEVEL" | "MEMBER") && f[5].is_empty()
    {
        return Err("invalid declaration ConstantValue owner/field identity".into());
    }
    let modifiers = if f[13].is_empty() {
        vec![]
    } else {
        f[13].split(',').map(str::to_owned).collect::<Vec<_>>()
    };
    if !modifiers.windows(2).all(|pair| pair[0] < pair[1])
        || modifiers.iter().any(|flag| {
            !matches!(
                flag.as_str(),
                "PUBLIC" | "PRIVATE" | "PROTECTED" | "STATIC" | "FINAL" | "VOLATILE" | "TRANSIENT"
            )
        })
        || modifiers
            .iter()
            .filter(|flag| matches!(flag.as_str(), "PUBLIC" | "PRIVATE" | "PROTECTED"))
            .count()
            > 1
        || modifiers.iter().any(|flag| flag == "FINAL")
            && modifiers.iter().any(|flag| flag == "VOLATILE")
    {
        return Err("invalid declaration ConstantValue modifiers".into());
    }
    let initializer_span = if f[16..19].iter().all(String::is_empty) {
        None
    } else {
        let value = span(text, f, 16)?;
        if value.start() < field_span.start() || value.end() > field_span.end() {
            return Err("declaration initializer outside exact field".into());
        }
        Some(value)
    };
    let value = field_selection::constant(
        &f[19],
        &f[20],
        &f[12],
        modifiers.iter().any(|flag| flag == "FINAL"),
    )?;
    if value.is_some() && initializer_span.is_none() {
        return Err("ConstantValue without original initializer".into());
    }
    Ok(OwnedDeclaredFieldConstant {
        source,
        owner_span,
        owner_binary: f[4].clone(),
        owner_canonical: f[5].clone(),
        nesting: f[6].clone(),
        owner_kind: f[7].clone(),
        field_span,
        java_name: f[11].clone(),
        descriptor: f[12].clone(),
        modifiers,
        element_kind: f[14].clone(),
        source_kind: f[15].clone(),
        initializer_span,
        value,
    })
}

pub(super) fn parse_epoch(
    observations: &str,
    sources: &BTreeMap<PathBuf, String>,
) -> Result<Option<DeclaredFieldConstantEpoch>, String> {
    let mut rows = Vec::new();
    let mut epoch = None;
    let mut seen = std::collections::BTreeSet::new();
    for line in observations.lines() {
        let mut columns = line.split('\t');
        let kind = columns.next().unwrap_or("");
        if !matches!(
            kind,
            "DECLARED_FIELD_CONSTANT_V1" | "DECLARED_FIELD_CONSTANT_EPOCH_V1"
        ) {
            continue;
        }
        let fields = columns.map(decode64).collect::<Result<Vec<_>, _>>()?;
        if kind == "DECLARED_FIELD_CONSTANT_EPOCH_V1" {
            if epoch.is_some() || fields.len() != 5 || fields[2] != "0" || fields[4] != PROOF {
                return Err("invalid/duplicate declaration ConstantValue epoch".into());
            }
            epoch = Some(fields);
            continue;
        }
        if epoch.is_some() {
            return Err("declaration ConstantValue after completed epoch".into());
        }
        let row = parse_row(&fields, sources)?;
        if !seen.insert((
            row.source.clone(),
            row.owner_span.start(),
            row.owner_span.end(),
            row.field_span.start(),
            row.field_span.end(),
            row.java_name.clone(),
        )) {
            return Err("duplicate declaration ConstantValue field".into());
        }
        rows.push(row);
    }
    let Some(epoch) = epoch else {
        return if rows.is_empty() {
            Ok(None)
        } else {
            Err("declaration ConstantValue epoch missing".into())
        };
    };
    if epoch[0].parse::<usize>().ok() != Some(sources.len())
        || epoch[1].parse::<usize>().ok() != Some(rows.len())
    {
        return Err("declaration ConstantValue epoch count mismatch".into());
    }
    let mut counts = BTreeMap::new();
    for entry in epoch[3].lines() {
        let (uri, count) = entry
            .split_once('\t')
            .ok_or("invalid declaration ConstantValue source census")?;
        let source = path(uri, sources)?;
        let count = count
            .parse::<usize>()
            .map_err(|_| "invalid declaration ConstantValue source count")?;
        if counts.insert(source, count).is_some() {
            return Err("duplicate declaration ConstantValue source census".into());
        }
    }
    if counts.len() != sources.len()
        || sources.keys().any(|source| !counts.contains_key(source))
        || counts.iter().any(|(source, count)| {
            rows.iter().filter(|row| &row.source == source).count() != *count
        })
    {
        return Err("incomplete declaration ConstantValue source census".into());
    }
    Ok(Some(DeclaredFieldConstantEpoch { rows, counts }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceConstantValue {
    Constant(FieldConstantValue),
    NotConstant,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VerifiedSourceFieldConstant {
    declaration: OriginalDeclarationId,
    owner: OriginalDeclarationId,
    original: FieldDecl,
    owner_binary: String,
    descriptor: String,
    modifiers: Vec<String>,
    initializer_span: Option<Span>,
    // Semantic enum construction is anchored to the genuine enum_constant
    // declaration, not a fabricated written `new` expression span.
    enum_initialization_anchor: Option<Span>,
    value: SourceConstantValue,
}
impl VerifiedSourceFieldConstant {
    pub(crate) fn declaration(&self) -> &OriginalDeclarationId {
        &self.declaration
    }
    pub(crate) fn owner(&self) -> &OriginalDeclarationId {
        &self.owner
    }
    pub(crate) fn original(&self) -> &FieldDecl {
        &self.original
    }
    pub(crate) fn owner_binary(&self) -> &str {
        &self.owner_binary
    }
    pub(crate) fn declared_descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn is_static(&self) -> bool {
        self.modifiers.iter().any(|flag| flag == "STATIC")
    }
    pub(crate) fn is_final(&self) -> bool {
        self.modifiers.iter().any(|flag| flag == "FINAL")
    }
    pub(crate) fn initializer_span(&self) -> Option<Span> {
        self.initializer_span
    }
    pub(crate) fn enum_initialization_anchor(&self) -> Option<Span> {
        self.enum_initialization_anchor
    }
    pub(crate) fn is_enum_constant(&self) -> bool {
        self.enum_initialization_anchor.is_some()
    }
    pub(crate) fn value(&self) -> &SourceConstantValue {
        &self.value
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceConstantUnit {
    path: PathBuf,
    role: OriginalTypeUnitRole,
    source: String,
    program: Program,
    fields: Vec<VerifiedSourceFieldConstant>,
}
impl SourceConstantUnit {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
    pub(crate) fn role(&self) -> OriginalTypeUnitRole {
        self.role
    }
    pub(crate) fn source(&self) -> &str {
        &self.source
    }
    pub(crate) fn program(&self) -> &Program {
        &self.program
    }
    pub(crate) fn fields(&self) -> &[VerifiedSourceFieldConstant] {
        &self.fields
    }
}
/// A completed separate declaration census. It grants no executable FIELD use,
/// storage, active-use/class-init decision, or permission for transformed trees.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VerifiedSourceConstantCensus {
    environment: Arc<VerifiedOriginalEnvironment>,
    units: Vec<SourceConstantUnit>,
}
impl VerifiedSourceConstantCensus {
    pub(crate) fn units(&self) -> &[SourceConstantUnit] {
        &self.units
    }
    pub(crate) fn validate_unchanged(&self) -> Result<(), String> {
        self.environment.validate_unchanged()
    }
    pub(crate) fn same_universe(&self, other: &Self) -> bool {
        self.environment.execution == other.environment.execution
            && self.environment == other.environment
    }
    pub(super) fn matches_environment(&self, environment: &VerifiedOriginalEnvironment) -> bool {
        self.environment.execution == environment.execution
            && self.environment.as_ref() == environment
    }
}

fn named_fields<'a>(types: &'a [TypeDecl], out: &mut Vec<(&'a TypeDecl, &'a FieldDecl)>) {
    for owner in types {
        for member in &owner.members {
            match member {
                Member::Field(field) => out.push((owner, field)),
                Member::Type(child) => named_fields(std::slice::from_ref(child), out),
                _ => {}
            }
        }
    }
}
impl OriginalTypeSelectionCensus<'_> {
    pub(crate) fn source_constants(&self) -> Result<Arc<VerifiedSourceConstantCensus>, String> {
        let environment = &self.context.environment;
        environment.validate_unchanged()?;
        let outcome = (|| {
            let epoch = environment
                .source_constants
                .as_ref()
                .ok_or("owned declaration ConstantValue epoch unavailable")?;
            if self.association.len() != environment.sources.len() {
                return Err("source constants require the complete owned raw unit census".into());
            }
            let mut seen = std::collections::BTreeSet::new();
            let mut units = Vec::new();
            for index in &self.association {
                let snapshot = &self.context.units[*index];
                if !seen.insert(snapshot.path.clone())
                    || environment.sources.get(&snapshot.path) != Some(&snapshot.source)
                {
                    return Err("source constant raw unit association mismatch".into());
                }
                let parsed = if snapshot.captures_value_origins {
                    crate::parser::parse_java_source_for_jvm(&snapshot.source)
                } else {
                    crate::parser::parse_java_source(&snapshot.source)
                };
                if parsed.diagnostics.has_errors() || parsed.program != snapshot.program {
                    return Err("source constants require exact unchanged raw programs".into());
                }
                let mut originals = Vec::new();
                named_fields(&parsed.program.types, &mut originals);
                let mut fields = Vec::new();
                let mut declarations = Vec::new();
                for row in epoch.rows.iter().filter(|row| row.source == snapshot.path) {
                    if !matches!(row.nesting.as_str(), "TOP_LEVEL" | "MEMBER")
                        || !matches!(row.source_kind.as_str(), "EXPLICIT_FIELD" | "ENUM_CONSTANT")
                    {
                        return Err(format!(
                            "source constant declaration join requires repair: {} {} {}.{}",
                            row.nesting, row.source_kind, row.owner_binary, row.java_name
                        ));
                    }
                    let owner = field_selection::original_owner(
                        &parsed,
                        row.owner_span,
                        &row.owner_binary,
                    )?
                    .ok_or("source constant owner has no exact original declaration")?;
                    let declaration = field_selection::original_field(
                        &parsed,
                        &owner,
                        row.field_span,
                        &row.java_name,
                        row.source_kind == "ENUM_CONSTANT",
                    )?
                    .ok_or("source constant field has no exact original declaration")?;
                    let matches = originals
                        .iter()
                        .filter(|(candidate, field)| {
                            candidate
                                .source_names
                                .as_ref()
                                .and_then(|names| names.original_declaration.as_ref())
                                == Some(&owner)
                                && declaration.matches_declaration_span(field.span)
                                && if row.source_kind == "ENUM_CONSTANT" {
                                    candidate.kind == crate::java_ir::TypeKind::Enum
                                        && declaration.kind == "enum_constant"
                                        && field.is_enum_constant()
                                        && field.original_type_use.is_none()
                                        && field_selection::logical_name(&field.name)
                                            == row.java_name
                                        && field.modifiers.len() == 4
                                        && [
                                            crate::java_ir::Modifier::Public,
                                            crate::java_ir::Modifier::Static,
                                            crate::java_ir::Modifier::Final,
                                            crate::java_ir::Modifier::EnumConstant,
                                        ]
                                        .iter()
                                        .all(|flag| field.modifiers.contains(flag))
                                } else {
                                    !field.is_enum_constant()
                                        && field
                                            .original_type_use
                                            .as_ref()
                                            .is_some_and(|id| id.declaration() == &declaration)
                                }
                        })
                        .collect::<Vec<_>>();
                    if matches.len() != 1 || declarations.contains(&declaration) {
                        return Err("source constant original field join missing/duplicate".into());
                    }
                    let (original_owner, original) = *matches[0];
                    let enum_constant = row.source_kind == "ENUM_CONSTANT";
                    if enum_constant {
                        let enum_type = crate::java_ir::JavaType::Named {
                            name: original_owner.name.clone(),
                            args: Vec::new(),
                        };
                        if original.ty != enum_type
                            || row.value.is_some()
                            || !matches!(&original.initializer, Some(crate::java_ir::Expr::New {
                                ty, qualifier: None, resolved: None, infer_type_arguments: false, ..
                            }) if ty == &enum_type)
                        {
                            return Err("source constant enum construction/type mismatch".into());
                        }
                    } else if original.initializer.is_some() != row.initializer_span.is_some() {
                        return Err("source constant original initializer topology mismatch".into());
                    }
                    if row.initializer_span.is_some_and(|span| {
                        span.start() < declaration.start || span.end() > declaration.end
                    }) {
                        return Err("source constant original initializer span mismatch".into());
                    }
                    declarations.push(declaration.clone());
                    fields.push(VerifiedSourceFieldConstant {
                        declaration,
                        owner,
                        original: original.clone(),
                        owner_binary: row.owner_binary.clone(),
                        descriptor: row.descriptor.clone(),
                        modifiers: row.modifiers.clone(),
                        initializer_span: row.initializer_span,
                        enum_initialization_anchor: enum_constant.then_some(original.span),
                        value: row
                            .value
                            .clone()
                            .map(SourceConstantValue::Constant)
                            .unwrap_or(SourceConstantValue::NotConstant),
                    });
                }
                if fields.len() != originals.len()
                    || epoch.counts.get(&snapshot.path) != Some(&fields.len())
                {
                    return Err("source constant declaration census incomplete; unsupported source scope cannot be dropped".into());
                }
                units.push(SourceConstantUnit {
                    path: snapshot.path.clone(),
                    role: snapshot.role,
                    source: snapshot.source.clone(),
                    program: snapshot.program.clone(),
                    fields,
                });
            }
            Ok(Arc::new(VerifiedSourceConstantCensus {
                environment: environment.clone(),
                units,
            }))
        })();
        let bookend = environment.validate_unchanged();
        match (outcome, bookend) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), Ok(())) => Err(error),
            (_, Err(error)) => Err(format!("source constant postbookend failed: {error}")),
        }
    }
}

#[cfg(test)]
#[path = "source_constants_tests.rs"]
mod tests;
