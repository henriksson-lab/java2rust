//! Cached original declaration TYPE facts. These selections grant no body or
//! conversion authority; consumers separately certify current binding/use sites.
use super::*;
use crate::{
    java_ir::{Member, TypeDecl},
    parser::ParsedProgram,
};
#[derive(Clone, Debug)]
pub(super) struct DeclaredCallable {
    pub(super) declaration: OriginalDeclarationId,
    pub(super) parameters: Vec<Option<VerifiedDeclaredTypeSelection>>,
    pub(super) result: Option<VerifiedDeclaredTypeSelection>,
    pub(super) method: bool,
}
pub(super) type DeclaredCallables = Vec<DeclaredCallable>;
pub(super) fn select_method_return<'a>(
    records: impl IntoIterator<Item = &'a DeclaredCallable>,
    declaration: &OriginalDeclarationId,
) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
    let mut matches = records
        .into_iter()
        .filter(|record| &record.declaration == declaration);
    let Some(record) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err("ambiguous original callable across source units".into());
    }
    Ok(record.method.then(|| record.result.clone()).flatten())
}
// TYPE use identities include their own enclosing callable; named declaration
// identities do not. Normalize ONLY this exact, verified self-context axis.
fn return_origin_matches(origin: &OriginalTypeUseId, declaration: &OriginalDeclarationId) -> bool {
    if origin.role != format!("RETURN:{}", declaration.original_name())
        || origin.declaration.enclosing_callable != Some((declaration.start, declaration.end))
    {
        return false;
    }
    let mut identity = origin.declaration.clone();
    identity.enclosing_callable = None;
    &identity == declaration
}
impl VerifiedOriginalEnvironment {
    pub(super) fn declared_callable_types_snapshot(
        &self,
        path: &Path,
        parsed: &ParsedProgram,
    ) -> Result<DeclaredCallables, String> {
        let text = self
            .sources
            .get(path)
            .ok_or("declared callable TYPE source is not owned")?;
        if !parsed.original_syntax.valid_syntax
            || parsed.diagnostics.has_errors()
            || parsed.original_syntax.unit.as_ref() != text
        {
            return Err("declared callable TYPE requires an owned raw parser unit".into());
        }
        let lookup = SourceTypeObservationIndex::new(
            path,
            &parsed.original_syntax,
            self.type_bindings.iter().filter(|row| row.source == path),
            self.formal_bindings.iter().filter(|row| row.source == path),
        );
        fn visit(
            owner: &TypeDecl,
            index: &OriginalSyntaxIndex,
            lookup: &SourceTypeObservationIndex<'_>,
            out: &mut DeclaredCallables,
        ) {
            let owner_id = owner
                .source_names
                .as_ref()
                .and_then(|names| names.original_declaration.as_ref());
            for member in &owner.members {
                match member {
                    Member::Method(method) => {
                        let id = index
                            .named_declaration_at(method.span, "method_declaration")
                            .filter(|id| {
                                owner_id.is_some_and(|owner| id.is_direct_method_of(owner))
                            });
                        if let Some(id) = id {
                            // Return TYPE ambiguity is not first-match authority.
                            let mut returns = index
                                .uses
                                .iter()
                                .filter(|origin| return_origin_matches(origin, id));
                            let result = returns
                                .next()
                                .filter(|_| returns.next().is_none())
                                .and_then(|origin| {
                                    lookup.selected_type_use(origin, &method.return_type)
                                });
                            out.push(DeclaredCallable {
                                declaration: id.clone(),
                                parameters: lookup.selected_formals(method.span, &method.params),
                                result,
                                method: true,
                            });
                        }
                    }
                    Member::Constructor(constructor) => {
                        if let Some(id) = index
                            .named_declaration_at(constructor.span, "constructor_declaration")
                            .filter(|id| {
                                owner_id.is_some_and(|owner| id.is_direct_constructor_of(owner))
                            })
                        {
                            out.push(DeclaredCallable {
                                declaration: id.clone(),
                                parameters: lookup
                                    .selected_formals(constructor.span, &constructor.params),
                                result: None,
                                method: false,
                            });
                        }
                    }
                    Member::Type(child) => visit(child, index, lookup, out),
                    _ => {}
                }
            }
        }
        let mut out = vec![];
        for owner in &parsed.program.types {
            visit(owner, &parsed.original_syntax, &lookup, &mut out);
        }
        Ok(out)
    }
    pub(crate) fn declared_callable_parameter_selection(
        &self,
        path: &Path,
        declaration: &OriginalDeclarationId,
        index: usize,
    ) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        self.with_planning_queries(|q| q.declared_callable_parameter(&path, declaration, index))
    }
    pub(crate) fn declared_method_return_selection(
        &self,
        path: &Path,
        declaration: &OriginalDeclarationId,
    ) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        self.with_planning_queries(|q| q.declared_method_return(&path, declaration))
    }
}
#[cfg(test)]
#[path = "../original_declared_callable_type_tests.rs"]
mod tests;
