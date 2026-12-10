//! Declaration ConstantValue authority, independent from TYPE and executable FIELD uses.
//! Every explicit original field is retained. Unsupported owner/declaration joins
//! decline the complete requested product rather than reclassifying missing rows.
use super::*;
use crate::{
    diagnostics::Span,
    java_ir::{Expr, FieldDecl, Member, Program, TypeDecl},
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
#[derive(Clone, Debug, PartialEq, Eq)]
enum SourceConstantOwner {
    Named(OriginalDeclarationId),
    Anonymous(OriginalAnonymousClassId),
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VerifiedSourceFieldConstant {
    declaration: OriginalDeclarationId,
    owner: SourceConstantOwner,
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
    pub(crate) fn named_owner(&self) -> Option<&OriginalDeclarationId> {
        match &self.owner {
            SourceConstantOwner::Named(owner) => Some(owner),
            SourceConstantOwner::Anonymous(_) => None,
        }
    }
    pub(crate) fn anonymous_owner(&self) -> Option<&OriginalAnonymousClassId> {
        match &self.owner {
            SourceConstantOwner::Anonymous(owner) => Some(owner),
            SourceConstantOwner::Named(_) => None,
        }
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

    fn from_row(row: &OwnedDeclaredFieldConstant, owner: SourceConstantOwner,
        declaration: OriginalDeclarationId, original: &FieldDecl,
    ) -> Self {
        Self {
            declaration,
            owner,
            original: original.clone(),
            owner_binary: row.owner_binary.clone(),
            descriptor: row.descriptor.clone(),
            modifiers: row.modifiers.clone(),
            initializer_span: row.initializer_span,
            enum_initialization_anchor: (row.source_kind == "ENUM_CONSTANT").then_some(original.span),
            value: row.value.clone().map(SourceConstantValue::Constant)
                .unwrap_or(SourceConstantValue::NotConstant),
        }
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

#[derive(Clone, Copy)]
enum LocalRegion<'a> {
    Method(&'a crate::java_ir::MethodDecl),
    Constructor(&'a crate::java_ir::ConstructorDecl),
    Instance(&'a crate::java_ir::InstanceInitializerDecl),
    Static(usize, &'a crate::java_ir::StaticInitBlock),
    Field(&'a FieldDecl),
}
#[derive(Clone)]
struct LocalPlacement<'a> { parent: &'a TypeDecl, region: LocalRegion<'a>, lambdas: Vec<Option<&'a OriginalFunctionalSiteId>> }
type RawField<'a> = (&'a TypeDecl, &'a FieldDecl, Option<LocalPlacement<'a>>);

/// Declaration occurrences, including lexical local classes. The bool marks
/// the actual Stmt::LocalType occurrence, not an emitted/capture-derived copy.
pub(in crate::original_java_authority) fn declared_fields(program: &Program) -> Vec<(&TypeDecl, &FieldDecl, bool)> {
    raw_fields(program).into_iter().map(|(owner,field,local)|(owner,field,local.is_some())).collect()
}
pub(in crate::original_java_authority) fn declared_type_fields(ty: &TypeDecl) -> Vec<(&TypeDecl, &FieldDecl, bool)> {
    raw_type_fields(std::slice::from_ref(ty)).into_iter().map(|(owner,field,local)|(owner,field,local.is_some())).collect()
}
pub(in crate::original_java_authority) fn visit_anonymous_fields(
    program: &Program,
    mut visit: impl FnMut(&Expr, Option<&OriginalAnonymousClassId>, &FieldDecl),
) {
    crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
        let Expr::New { origin, body: Some(members), .. } = expr else { return; };
        let owner = origin.anonymous_class().filter(|owner| {
            origin.source_span().is_some_and(|span| {
                span.start() == owner.construction_start && span.end() == owner.construction_end
            })
        });
        for member in members {
            if let Member::Field(field) = member {
                visit(expr, owner, field);
            }
        }
    });
}

pub(in crate::original_java_authority) fn anonymous_field_declaration<'a>(
    owner: &OriginalAnonymousClassId, field: &'a FieldDecl,
) -> Option<&'a OriginalDeclarationId> {
    let declaration = field.original_type_use.as_ref()?.declaration();
    let frame = format!("anonymous_class@{}", owner.construction_start);
    let direct = declaration.lexical_owners.split_last()
        .is_some_and(|(last, prefix)| last == &frame && prefix == owner.lexical_owners.as_slice());
    (declaration.kind == "variable_declarator"
        && declaration.unit == owner.unit
        && owner.body_start < declaration.start && declaration.end < owner.body_end
        && declaration.matches_declaration_span(field.span)
        && !field.is_enum_constant() && direct)
        .then_some(declaration)
}

fn raw_fields(program: &Program) -> Vec<RawField<'_>> { raw_type_fields(&program.types) }
fn raw_type_fields(types: &[TypeDecl]) -> Vec<RawField<'_>> {
    fn owner<'a>(ty: &'a TypeDecl, local: Option<LocalPlacement<'a>>, out: &mut Vec<RawField<'a>>) {
        use crate::java_ir::*;
        for member in &ty.members {
            match member {
                Member::Field(field) => {
                    out.push((ty,field,local.clone()));
                    if let Some(value) = &field.initializer { expr(value,&LocalPlacement {parent:ty,region:LocalRegion::Field(field),lambdas:Vec::new()},out); }
                }
                Member::Type(child) => owner(child,None,out),
                Member::Method(method) => if let Some(body) = &method.body { block(body,&LocalPlacement {parent:ty,region:LocalRegion::Method(method),lambdas:Vec::new()},out); },
                Member::Constructor(ctor) => if let Some(body) = &ctor.body { block(body,&LocalPlacement {parent:ty,region:LocalRegion::Constructor(ctor),lambdas:Vec::new()},out); },
                Member::InstanceInitializer(init) => block(init.body(),&LocalPlacement {parent:ty,region:LocalRegion::Instance(init),lambdas:Vec::new()},out),
                Member::Unsupported {..} => {},
            }
        }
        for (index,init) in ty.static_init_blocks.iter().enumerate() {
            block(&init.block,&LocalPlacement {parent:ty,region:LocalRegion::Static(index,init),lambdas:Vec::new()},out);
        }
    }
    fn block<'a>(body: &'a crate::java_ir::Block, place: &LocalPlacement<'a>, out: &mut Vec<RawField<'a>>) {
        for value in &body.statements { stmt(value,place,out); }
    }
    fn stmt<'a>(value: &'a crate::java_ir::Stmt, place: &LocalPlacement<'a>, out: &mut Vec<RawField<'a>>) {
        use crate::java_ir::*;
        match value {
            Stmt::LocalType(ty) => owner(ty,Some(place.clone()),out),
            Stmt::VarDecl {initializer,..} | Stmt::Return(initializer) => if let Some(value)=initializer {expr(value,place,out);},
            Stmt::Assign {target,value} => {expr(target,place,out);expr(value,place,out);},
            Stmt::Expr(value) | Stmt::Throw(value) => expr(value,place,out),
            Stmt::If {condition,then_block,else_block} => {expr(condition,place,out);block(then_block,place,out);if let Some(value)=else_block {block(value,place,out);}},
            Stmt::While {condition,body,..} | Stmt::DoWhile {condition,body,..} => {expr(condition,place,out);block(body,place,out);},
            Stmt::For {init,condition,update,body,..} => {for value in init {stmt(value,place,out);}if let Some(value)=condition {expr(value,place,out);}for value in update {expr(value,place,out);}block(body,place,out);},
            Stmt::EnhancedFor {iterable,body,..} => {expr(iterable,place,out);block(body,place,out);},
            Stmt::Switch {selector,cases} => {expr(selector,place,out);for case in cases {for label in &case.labels {if let SwitchLabel::Expr(value)=label {expr(value,place,out);}}for value in &case.statements {stmt(value,place,out);}}},
            Stmt::Try {resources,body,catches,finally_block} => {for value in resources {stmt(value,place,out);}block(body,place,out);for catch in catches {block(&catch.body,place,out);}if let Some(value)=finally_block {block(value,place,out);}},
            Stmt::ConstructorInvocation {args,..} => for value in args {expr(value,place,out);},
            Stmt::Block(value) | Stmt::LabeledBlock {body:value,..} => block(value,place,out),
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {},
        }
    }
    fn expr<'a>(value: &'a crate::java_ir::Expr, place: &LocalPlacement<'a>, out: &mut Vec<RawField<'a>>) {
        use crate::java_ir::*;
        match value {
            Expr::FieldAccess(value,_,_) | Expr::Unary {expr:value,..} | Expr::Cast {expr:value,..} | Expr::InstanceOf {expr:value,..} => expr(value,place,out),
            Expr::ArrayAccess(a,b) | Expr::Binary {left:a,right:b,..} => {expr(a,place,out);expr(b,place,out);},
            Expr::ArrayCreation {dimensions,initializer,..} => {for value in dimensions {expr(value,place,out);}if let Some(values)=initializer {for value in values {expr(value,place,out);}}},
            Expr::ArrayInitializer(values) => for value in values {expr(value,place,out);},
            Expr::Ternary {condition,then_expr,else_expr,..} => {expr(condition,place,out);expr(then_expr,place,out);expr(else_expr,place,out);},
            Expr::Switch {selector,cases} => {expr(selector,place,out);for case in cases {for label in &case.labels {if let SwitchLabel::Expr(value)=label {expr(value,place,out);}}expr(&case.value,place,out);}},
            Expr::Call {receiver,args,..} => {if let Some(value)=receiver {expr(value,place,out);}for value in args {expr(value,place,out);}},
            Expr::New {qualifier,args,..} => {if let Some(value)=qualifier {expr(value,place,out);}for value in args {expr(value,place,out);}},
            Expr::Lambda {origin,body,..} => {
                let mut nested=place.clone();nested.lambdas.push(origin.original_site());
                match body {LambdaBody::Expr(value)=>expr(value,&nested,out),LambdaBody::Block(value)=>block(value,&nested,out)}
            },
            Expr::MethodReference {receiver,..} => if let Some(value)=receiver {expr(value,place,out);},
            Expr::Literal(_) | Expr::Var(_,_) | Expr::This | Expr::Super | Expr::ClassLiteral(_,_) | Expr::Raw(_) | Expr::Unsupported {..} => {},
        }
    }
    let mut result=Vec::new();for ty in types {owner(ty,None,&mut result);}result
}

fn local_owner(parsed: &crate::parser::ParsedProgram, row: &OwnedDeclaredFieldConstant,
    originals: &[RawField<'_>]) -> Result<OriginalDeclarationId,String> {
    let mut owners = originals.iter().filter_map(|(owner,_,place)|
        (owner.span == row.owner_span).then_some((*owner,place.as_ref())));
    let (owner,place) = owners.next().ok_or("local constant owner is outside the actual raw declaration traversal")?;
    if owners.any(|(other,_)| !std::ptr::eq(other,owner)) {
        return Err("local constant owner syntax is duplicated".into());
    }
    let place = place.ok_or("LOCAL constant row does not name an actual lexical local type")?;
    let id = owner.original_declaration.as_ref().ok_or("local constant owner lacks its original declaration")?;
    let parent = place.parent.original_declaration.as_ref().ok_or("local constant owner lacks its original enclosing type")?;
    if row.owner_kind != "CLASS" || row.source_kind != "EXPLICIT_FIELD"
        || !(row.owner_canonical.is_empty() || row.owner_canonical == field_selection::logical_name(id.original_name()))
        || owner.kind != crate::java_ir::TypeKind::Class || !id.matches_type_declaration(owner)
        || parsed.original_syntax.named_type_declaration_at(row.owner_span) != Some(id)
    { return Err("local constant owner is not its exact original explicit class syntax".into()); }
    // Named type declaration ancestry includes a frame for every enclosing
    // lambda. Consume only sites reached through the actual raw Expr::Lambda
    // bodies, rejoined to the same immutable syntax index. Other intervening
    // scopes still fail the original direct-child checks below.
    let prefix=parent.lexical_owners.len()+usize::from(matches!(place.region,LocalRegion::Method(_) | LocalRegion::Constructor(_)));
    let mut without_lambdas=id.clone();
    for (offset,site) in place.lambdas.iter().enumerate() {
        let site=site.ok_or("local constant lambda placement lacks its original syntax site")?;
        let at=site.source_span();
        if site.kind()!=FunctionalSiteKind::Lambda
            || parsed.original_syntax.functional_site_at(at,FunctionalSiteKind::Lambda)!=Some(site)
            || site.original_source()!=id.unit.as_ref() || at.start()>id.start || id.end>at.end()
            || id.lexical_owners.get(prefix+offset)!=Some(&format!("lambda_expression@{}",at.start()))
        {return Err(format!("local constant owner {} has a stale or foreign enclosing lambda frame",row.owner_binary));}
    }
    if !place.lambdas.is_empty() {without_lambdas.lexical_owners.drain(prefix..prefix+place.lambdas.len());}
    let mut contexts = parsed.original_syntax.executable_contexts().iter().filter(|context| {
        let at=context.source_span();
        if at.start()>id.start || id.end>at.end() {return false;}
        match (place.region,*context) {
            (LocalRegion::Method(method),OriginalExecutableContext::NamedCallable(call)) =>
                call.matches_declaration_span(method.span) && call.is_direct_method_of(parent)
                    && without_lambdas.is_callable_type_child_of(parent,(call.start,call.end)),
            (LocalRegion::Constructor(ctor),OriginalExecutableContext::NamedCallable(call)) =>
                call.matches_declaration_span(ctor.span) && call.is_direct_constructor_of(parent)
                    && without_lambdas.is_callable_type_child_of(parent,(call.start,call.end)),
            (LocalRegion::Field(field),OriginalExecutableContext::FieldInitializer {field:declared,..}) =>
                field.original_type_use.as_ref().map(|use_|use_.declaration()) == Some(declared)
                    && declared.is_direct_field_of(parent) && without_lambdas.is_direct_type_child_of(parent),
            (LocalRegion::Instance(init),OriginalExecutableContext::InitializerBlock {owner,span,is_static:false,..}) =>
                owner == parent && *span == init.span() && without_lambdas.is_direct_type_child_of(parent),
            (LocalRegion::Static(index,init),OriginalExecutableContext::InitializerBlock {owner,ordinal,is_static:true,..}) => {
                let before=place.parent.members[..init.member_index.min(place.parent.members.len())].iter()
                    .filter(|member|matches!(member,Member::InstanceInitializer(_))).count();
                owner == parent && *ordinal == index+before && without_lambdas.is_direct_type_child_of(parent)
            },
            _ => false,
        }
    });
    if contexts.next().is_none() || contexts.next().is_some() {
        return Err(format!("local constant owner {} ({}, {:?}) has no unique actual enclosing executable syntax; parent={}, lambda_frames={}, declaration_ancestry={:?}",
            row.owner_binary,id.original_name(),row.owner_span,parent.original_name(),place.lambdas.len(),id.lexical_owners));
    }
    // The binary identity is retained from the owned javac row. No local
    // ordinal/canonical name is synthesized from a source or Rust leaf name.
    Ok(id.clone())
}

fn join_anonymous_field(
    parsed: &crate::parser::ParsedProgram,
    row: &OwnedDeclaredFieldConstant,
    environment: &VerifiedOriginalEnvironment,
) -> Result<VerifiedSourceFieldConstant, String> {
    if row.owner_kind != "CLASS" || row.source_kind != "EXPLICIT_FIELD"
        || !row.owner_canonical.is_empty()
    {
        return Err("unsupported anonymous constant field declaration".into());
    }
    let syntax = &parsed.original_syntax;
    let byte = |offset| utf16_to_original_utf8(&syntax.unit, offset);
    let mut observations = environment.anonymous_classes.iter().filter(|observation| {
        observation.source == row.source && observation.binary_owner == row.owner_binary
            && byte(observation.body_start_utf16) == Some(row.owner_span.start())
            && byte(observation.body_end_utf16) == Some(row.owner_span.end())
    });
    let observation = observations.next().ok_or("anonymous constant owner has no original observation")?;
    if observations.next().is_some() {
        return Err("anonymous constant owner observation is ambiguous".into());
    }
    let mut result = None;
    let mut duplicate = false;
    visit_anonymous_fields(&parsed.program, |_, owner, field| {
        let Some(owner) = owner else { return; };
        if byte(observation.new_start_utf16) != Some(owner.construction_start)
            || byte(observation.new_end_utf16) != Some(owner.construction_end)
            || row.owner_span.start() != owner.body_start || row.owner_span.end() != owner.body_end
            || !syntax.anonymous_classes().contains(owner)
            || syntax.declaration_at(field.span) != field.original_type_use.as_ref()
        {
            return;
        }
        let Some(declaration) = anonymous_field_declaration(owner, field) else { return; };
        if row.field_span.start() <= declaration.start && declaration.end <= row.field_span.end()
            && field_selection::logical_name(declaration.original_name()) == row.java_name
        {
            duplicate |= result.is_some();
            result = Some(VerifiedSourceFieldConstant::from_row(
                row, SourceConstantOwner::Anonymous(owner.clone()), declaration.clone(), field,
            ));
        }
    });
    if duplicate {
        return Err("anonymous constant field declaration is ambiguous".into());
    }
    let result = result.ok_or("anonymous constant field has no exact original declaration")?;
    if result.original.initializer.is_some() != row.initializer_span.is_some()
        || row.initializer_span.is_some_and(|span| {
            span.start() < result.declaration.start || span.end() > result.declaration.end
        })
    {
        return Err("anonymous constant original initializer topology/span mismatch".into());
    }
    Ok(result)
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
                if parsed.diagnostics.has_errors() || !exact_program_image(&parsed.program,&snapshot.program) {
                    return Err("source constants require exact unchanged raw programs".into());
                }
                let originals = raw_fields(&parsed.program);
                let mut anonymous_count = 0;
                visit_anonymous_fields(&parsed.program, |_, _, _| anonymous_count += 1);
                let mut fields = Vec::new();
                let mut declarations = Vec::new();
                for row in epoch.rows.iter().filter(|row| row.source == snapshot.path) {
                    if row.nesting == "ANONYMOUS" {
                        let field = join_anonymous_field(&parsed, row, environment)?;
                        if declarations.contains(&field.declaration) {
                            return Err("source constant original field join duplicated".into());
                        }
                        declarations.push(field.declaration.clone());
                        fields.push(field);
                        continue;
                    }
                    if !matches!(row.nesting.as_str(), "TOP_LEVEL" | "MEMBER" | "LOCAL")
                        || !matches!(row.source_kind.as_str(), "EXPLICIT_FIELD" | "ENUM_CONSTANT")
                    {
                        return Err(format!(
                            "source constant declaration join requires repair: {} {} {}.{}",
                            row.nesting, row.source_kind, row.owner_binary, row.java_name
                        ));
                    }
                    let owner = if row.nesting == "LOCAL" {
                        local_owner(&parsed,row,&originals)?
                    } else {
                        field_selection::original_owner(&parsed,row.owner_span,&row.owner_binary)?
                            .ok_or("source constant owner has no exact original declaration")?
                    };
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
                        .filter(|(candidate, field, _)| {
                            candidate.original_declaration.as_ref()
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
                    let (original_owner, original, _) = matches[0];
                    let (original_owner,original) = (*original_owner,*original);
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
                    fields.push(VerifiedSourceFieldConstant::from_row(
                        row, SourceConstantOwner::Named(owner), declaration, original,
                    ));
                }
                if fields.len() != originals.len() + anonymous_count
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
