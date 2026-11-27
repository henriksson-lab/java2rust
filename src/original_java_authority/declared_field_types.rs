//! Existing declaration TYPE_BIND observations, queried only against exact raw
//! named fields. These logical selections grant no body or allocation authority.
use super::*;
use crate::{
    java_ir::{FieldDecl, Member, TypeDecl},
    parser::ParsedProgram,
};

pub(super) type DeclaredFields = Vec<(FieldDecl, Option<VerifiedDeclaredTypeSelection>)>;
impl VerifiedOriginalEnvironment {
    pub(super) fn declared_field_types_snapshot(
        &self,
        path: &Path,
        parsed: &ParsedProgram,
    ) -> Result<DeclaredFields, String> {
        let source = self
            .sources
            .get(path)
            .ok_or("declared field TYPE unit is not owned")?;
        if !parsed.original_syntax.valid_syntax
            || parsed.diagnostics.has_errors()
            || parsed.original_syntax.unit.as_ref() != source
        {
            return Err("declared field TYPE requires the owned raw syntax unit".into());
        }
        let lookup = SourceTypeObservationIndex::new(
            path,
            &parsed.original_syntax,
            self.type_bindings.iter().filter(|row| row.source == path),
            self.formal_bindings.iter().filter(|row| row.source == path),
        );
        fn visit(
            owner: &TypeDecl,
            lookup: &SourceTypeObservationIndex<'_>,
            out: &mut DeclaredFields,
        ) {
            let owner_id = owner
                .source_names
                .as_ref()
                .and_then(|names| names.original_declaration.as_ref());
            for member in &owner.members {
                match member {
                    Member::Field(field) => {
                        let selected = field
                            .original_type_use
                            .as_ref()
                            .filter(|id| {
                                owner_id
                                    .is_some_and(|owner| id.declaration().is_direct_field_of(owner))
                                    && id.declaration().matches_declaration_span(field.span)
                            })
                            .and_then(|id| lookup.selected_type_use(id, &field.ty));
                        out.push((field.clone(), selected));
                    }
                    Member::Type(child) => visit(child, lookup, out),
                    _ => {}
                }
            }
        }
        let mut fields = Vec::new();
        for owner in &parsed.program.types {
            visit(owner, &lookup, &mut fields);
        }
        Ok(fields)
    }
    pub(crate) fn declared_field_type_selection(
        &self,
        path: &Path,
        original: &FieldDecl,
    ) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        self.with_planning_queries(|queries| queries.declared_field_type(&path, original))
    }
}
