//! Exact raw lexical local-class headers. No runtime/native membership or body authority.
use super::*;
use crate::java_ir::{JavaType, Program, TypeDecl, TypeKind};
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LocalHeader {
    declaration: OriginalDeclarationId,
    parent: OriginalDeclarationId,
    original: TypeDecl,
    selections: Vec<(
        OriginalHierarchyRelation,
        usize,
        OriginalTypeUseId,
        Option<OriginalHierarchySelectedOwner>,
    )>,
}
#[derive(Clone, Copy)]
pub(crate) struct OriginalLocalHierarchyHeader<'a> {
    header: &'a LocalHeader,
}
impl<'a> OriginalLocalHierarchyHeader<'a> {
    pub(crate) fn original(self) -> &'a TypeDecl {
        &self.header.original
    }
    pub(crate) fn parent(self) -> &'a OriginalDeclarationId {
        &self.header.parent
    }
    pub(crate) fn selected_owner(
        self,
        relation: OriginalHierarchyRelation,
        ordinal: usize,
        written: &JavaType,
    ) -> Option<&'a OriginalHierarchySelectedOwner> {
        let mut uses = self
            .header
            .selections
            .iter()
            .filter(|(r, i, _, _)| *r == relation && *i == ordinal);
        let (_, _, origin, selected) = uses.next()?;
        if uses.next().is_some()
            || crate::parser::parse_hierarchy_type(origin.original_slice()) != *written
        {
            return None;
        }
        selected.as_ref()
    }
}
impl PreparedOriginalHierarchyOwners {
    pub(crate) fn local_original_header(
        &self,
        id: &OriginalDeclarationId,
    ) -> Option<OriginalLocalHierarchyHeader<'_>> {
        let mut records = self
            .raw
            .units
            .iter()
            .flat_map(|u| &u.locals)
            .filter(|h| &h.declaration == id);
        let header = records.next()?;
        if records.next().is_some() {
            return None;
        }
        Some(OriginalLocalHierarchyHeader { header })
    }
}
pub(super) fn collect(
    environment: &VerifiedOriginalEnvironment,
    path: &Path,
    index: &OriginalSyntaxIndex,
    program: &Program,
    units: &[(PathBuf, OriginalTypeUnitRole, &crate::parser::ParsedProgram)],
) -> Vec<LocalHeader> {
    lexical_locals(&program.types)
        .into_iter()
        .filter_map(|(ty, parent)| {
            let id = ty.original_declaration.as_ref()?;
            let parent = parent.original_declaration.as_ref()?;
            if ty.kind != TypeKind::Class
                || ty.source_names.is_some()
                || !id.matches_type_declaration(ty)
                || index.named_type_declaration_at(ty.span) != Some(id)
                || id.unit != parent.unit
                || parent.start >= id.start
                || id.end >= parent.end
                || !id.lexical_owners.starts_with(&parent.lexical_owners)
            {
                return None;
            }
            let selections = index
                .hierarchy_uses
                .iter()
                .filter(|u| &u.original.declaration == id)
                .map(|u| {
                    (
                        u.relation,
                        u.ordinal,
                        u.original.clone(),
                        selected_local_parent(environment, path, index, id, u, units),
                    )
                })
                .collect();
            Some(LocalHeader {
                declaration: id.clone(),
                parent: parent.clone(),
                original: ty.clone(),
                selections,
            })
        })
        .collect()
}
fn selected_local_parent(
    environment: &VerifiedOriginalEnvironment,
    path: &Path,
    index: &OriginalSyntaxIndex,
    id: &OriginalDeclarationId,
    use_: &OriginalHierarchyTypeUse,
    units: &[(PathBuf, OriginalTypeUnitRole, &crate::parser::ParsedProgram)],
) -> Option<OriginalHierarchySelectedOwner> {
    let logical_name = crate::java_literal::normalize_unicode_escape_spelling(id.original_name())
        .ok()?
        .source
        .to_string();
    let mut rows = environment.hierarchy_bindings.iter().filter(|b| {
        b.source == path
            && b.relation == use_.relation.spelling()
            && b.ordinal == use_.ordinal
            && utf16_to_original_utf8(&index.unit, b.declaration.0) == Some(id.start)
            && utf16_to_original_utf8(&index.unit, b.declaration.1) == Some(id.end)
            && utf16_to_original_utf8(&index.unit, b.range.0) == Some(use_.original.start)
            && utf16_to_original_utf8(&index.unit, b.range.1) == Some(use_.original.end)
            && b.slice == use_.original.original_slice()
            && !b.declaring_binary.is_empty()
            && (b.declaring_canonical.is_empty() || b.declaring_canonical == logical_name)
    });
    let row = rows.next()?;
    if rows.next().is_some() || row.canonical.is_empty() || row.binary.is_empty() {
        return None;
    }
    if row.origin == "CLASS" {
        return Some(OriginalHierarchySelectedOwner::Class {
            canonical: row.canonical.clone(),
            binary: row.binary.clone(),
            module: row.module.clone(),
        });
    }
    let (target, start, end) = row.target.as_ref()?;
    let mut found = Vec::new();
    fn named<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
        for ty in types {
            out.push(ty);
            for m in &ty.members {
                if let crate::java_ir::Member::Type(child) = m {
                    named(std::slice::from_ref(child), out);
                }
            }
        }
    }
    for (unit_path, _, unit) in units {
        if unit_path.canonicalize().ok().as_ref() != Some(target) {
            continue;
        }
        let source = environment.sources.get(target)?;
        let a = utf16_to_original_utf8(source, *start)?;
        let z = utf16_to_original_utf8(source, *end)?;
        let mut candidates = Vec::new();
        named(&unit.program.types, &mut candidates);
        for ty in candidates {
            if let Some(names) = &ty.source_names {
                if let Some(declaration) = &names.original_declaration {
                    let kind = match ty.kind {
                        TypeKind::Class => "CLASS",
                        TypeKind::Interface => "INTERFACE",
                        TypeKind::Enum => "ENUM",
                        TypeKind::Record => "RECORD",
                    };
                    if names.canonical == row.canonical
                        && names.binary == row.binary
                        && declaration.start == a
                        && declaration.end == z
                        && declaration.unit.as_ref() == source
                        && kind == row.kind
                    {
                        found.push(OriginalHierarchySelectedOwner::Source {
                            canonical: names.canonical.clone(),
                            binary: names.binary.clone(),
                            declaration: declaration.clone(),
                        });
                    }
                }
            }
        }
    }
    if found.len() == 1 { found.pop() } else { None }
}

fn lexical_locals(types: &[TypeDecl]) -> Vec<(&TypeDecl, &TypeDecl)> {
    fn owner<'a>(
        ty: &'a TypeDecl,
        local: Option<&'a TypeDecl>,
        out: &mut Vec<(&'a TypeDecl, &'a TypeDecl)>,
    ) {
        use crate::java_ir::*;
        if let Some(parent) = local {
            out.push((ty, parent));
        }
        for member in &ty.members {
            match member {
                Member::Field(field) => {
                    if let Some(value) = &field.initializer {
                        expr(value, ty, out);
                    }
                }
                Member::Type(child) => owner(child, None, out),
                Member::Method(method) => {
                    if let Some(body) = &method.body {
                        block(body, ty, out);
                    }
                }
                Member::Constructor(ctor) => {
                    if let Some(body) = &ctor.body {
                        block(body, ty, out);
                    }
                }
                Member::InstanceInitializer(init) => block(init.body(), ty, out),
                Member::Unsupported { .. } => {}
            }
        }
        for init in &ty.static_init_blocks {
            block(&init.block, ty, out);
        }
    }
    fn block<'a>(
        body: &'a crate::java_ir::Block,
        place: &'a TypeDecl,
        out: &mut Vec<(&'a TypeDecl, &'a TypeDecl)>,
    ) {
        for value in &body.statements {
            stmt(value, place, out);
        }
    }
    fn stmt<'a>(
        value: &'a crate::java_ir::Stmt,
        place: &'a TypeDecl,
        out: &mut Vec<(&'a TypeDecl, &'a TypeDecl)>,
    ) {
        use crate::java_ir::*;
        match value {
            Stmt::LocalType(ty) => owner(ty, Some(place), out),
            Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => {
                if let Some(value) = initializer {
                    expr(value, place, out);
                }
            }
            Stmt::Assign { target, value } => {
                expr(target, place, out);
                expr(value, place, out);
            }
            Stmt::Expr(value) | Stmt::Throw(value) => expr(value, place, out),
            Stmt::If {
                condition,
                then_block,
                else_block,
            } => {
                expr(condition, place, out);
                block(then_block, place, out);
                if let Some(value) = else_block {
                    block(value, place, out);
                }
            }
            Stmt::While {
                condition, body, ..
            }
            | Stmt::DoWhile {
                condition, body, ..
            } => {
                expr(condition, place, out);
                block(body, place, out);
            }
            Stmt::For {
                init,
                condition,
                update,
                body,
                ..
            } => {
                for value in init {
                    stmt(value, place, out);
                }
                if let Some(value) = condition {
                    expr(value, place, out);
                }
                for value in update {
                    expr(value, place, out);
                }
                block(body, place, out);
            }
            Stmt::EnhancedFor { iterable, body, .. } => {
                expr(iterable, place, out);
                block(body, place, out);
            }
            Stmt::Switch { selector, cases } => {
                expr(selector, place, out);
                for case in cases {
                    for label in &case.labels {
                        if let SwitchLabel::Expr(value) = label {
                            expr(value, place, out);
                        }
                    }
                    for value in &case.statements {
                        stmt(value, place, out);
                    }
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                for value in resources {
                    stmt(value, place, out);
                }
                block(body, place, out);
                for catch in catches {
                    block(&catch.body, place, out);
                }
                if let Some(value) = finally_block {
                    block(value, place, out);
                }
            }
            Stmt::ConstructorInvocation { args, .. } => {
                for value in args {
                    expr(value, place, out);
                }
            }
            Stmt::Block(value) | Stmt::LabeledBlock { body: value, .. } => block(value, place, out),
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
        }
    }
    fn expr<'a>(
        value: &'a crate::java_ir::Expr,
        place: &'a TypeDecl,
        out: &mut Vec<(&'a TypeDecl, &'a TypeDecl)>,
    ) {
        use crate::java_ir::*;
        match value {
            Expr::FieldAccess(value, _, _)
            | Expr::Unary { expr: value, .. }
            | Expr::Cast { expr: value, .. }
            | Expr::InstanceOf { expr: value, .. } => expr(value, place, out),
            Expr::ArrayAccess(a, b)
            | Expr::Binary {
                left: a, right: b, ..
            } => {
                expr(a, place, out);
                expr(b, place, out);
            }
            Expr::ArrayCreation {
                dimensions,
                initializer,
                ..
            } => {
                for value in dimensions {
                    expr(value, place, out);
                }
                if let Some(values) = initializer {
                    for value in values {
                        expr(value, place, out);
                    }
                }
            }
            Expr::ArrayInitializer(values) => {
                for value in values {
                    expr(value, place, out);
                }
            }
            Expr::Ternary {
                condition,
                then_expr,
                else_expr,
                ..
            } => {
                expr(condition, place, out);
                expr(then_expr, place, out);
                expr(else_expr, place, out);
            }
            Expr::Switch { selector, cases } => {
                expr(selector, place, out);
                for case in cases {
                    for label in &case.labels {
                        if let SwitchLabel::Expr(value) = label {
                            expr(value, place, out);
                        }
                    }
                    expr(&case.value, place, out);
                }
            }
            Expr::Call { receiver, args, .. } => {
                if let Some(value) = receiver {
                    expr(value, place, out);
                }
                for value in args {
                    expr(value, place, out);
                }
            }
            Expr::New {
                qualifier, args, ..
            } => {
                if let Some(value) = qualifier {
                    expr(value, place, out);
                }
                for value in args {
                    expr(value, place, out);
                }
            }
            Expr::Lambda { body, .. } => match body {
                LambdaBody::Expr(value) => expr(value, place, out),
                LambdaBody::Block(value) => block(value, place, out),
            },
            Expr::MethodReference { receiver, .. } => {
                if let Some(value) = receiver {
                    expr(value, place, out);
                }
            }
            Expr::Literal(_)
            | Expr::Var(_, _)
            | Expr::This
            | Expr::Super
            | Expr::ClassLiteral(_, _)
            | Expr::Raw(_)
            | Expr::Unsupported { .. } => {}
        }
    }
    let mut result = Vec::new();
    for ty in types {
        owner(ty, None, &mut result);
    }
    result
}

#[cfg(test)]
#[path = "local_hierarchy_tests.rs"]
mod tests;
