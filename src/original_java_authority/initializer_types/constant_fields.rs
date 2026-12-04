//! Borrowed declaration metadata for one exact compiler-produced program.
//! The transport snapshot proves freshness; the separate javac product proves
//! ConstantValue. Neither TYPE binding nor an original ID alone grants both.
use super::*;

pub(crate) struct CurrentSourceConstants<'a> {
    rows: Vec<(&'a TypeDecl, &'a FieldDecl, &'a VerifiedSourceFieldConstant)>,
}

impl CurrentSourceConstants<'_> {
    pub(crate) fn field(
        &self,
        owner: &TypeDecl,
        field: &FieldDecl,
    ) -> Result<&SourceConstantValue, String> {
        self.rows
            .iter()
            .find(|(actual_owner, actual_field, _)| {
                std::ptr::eq(*actual_owner, owner) && std::ptr::eq(*actual_field, field)
            })
            .map(|(_, _, row)| row.value())
            .ok_or_else(|| {
                "constant query does not name an original field in this exact current view".into()
            })
    }

    // Original declarations only. Compiler-derived fields remain explicit
    // query frontiers and are never classified from absence in this count.
    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }
}

pub(crate) fn current_source_constants<'a>(
    program: &'a Program,
    census: &'a VerifiedSourceConstantCensus,
) -> Result<CurrentSourceConstants<'a>, String> {
    let pass = begin(program);
    if !pass.valid {
        return Err(
            "constant declaration continuation does not match the exact current program".into(),
        );
    }
    let origin = program
        .initializer_type_context
        .as_ref()
        .ok_or("constant declaration query has no owned current-program continuation")?;
    census.validate_unchanged()?;
    if !census.matches_environment(&origin.universe.environment)
        || census.units().len() != origin.universe.frames.len()
    {
        return Err("constant metadata belongs to a different complete owned universe".into());
    }
    let mut matched_units = Vec::new();
    for frame in &origin.universe.frames {
        let mut matches =
            census.units().iter().enumerate().filter(|(_, unit)| {
                unit.path() == frame.path.as_path() && unit.role() == frame.role
            });
        let (index, _) = matches
            .next()
            .ok_or("constant source/path/role frame missing")?;
        if matches.next().is_some() || matched_units.contains(&index) {
            return Err("constant source/path/role frame duplicate".into());
        }
        matched_units.push(index);
    }
    let expected = origin
        .frames
        .iter()
        .flat_map(|frame| census.units()[matched_units[*frame]].fields().iter())
        .collect::<Vec<_>>();
    let mut fields = Vec::new();
    fn collect<'a>(types: &'a [TypeDecl], fields: &mut Vec<(&'a TypeDecl, &'a FieldDecl)>) {
        for owner in types {
            for member in &owner.members {
                match member {
                    Member::Field(field) => fields.push((owner, field)),
                    Member::Type(child) => collect(std::slice::from_ref(child), fields),
                    _ => {}
                }
            }
        }
    }
    collect(&program.types, &mut fields);
    let mut used = vec![false; expected.len()];
    let mut rows = Vec::new();
    for (owner, field) in fields {
        let Some(owner_id) = owner
            .source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref())
        else {
            continue;
        };
        let mut candidates = expected.iter().enumerate().filter(|(_, row)| {
            row.owner() == owner_id
                && row.declaration().matches_declaration_span(field.span)
                && if row.is_enum_constant() {
                    field.is_enum_constant()
                } else {
                    field
                        .original_type_use
                        .as_ref()
                        .is_some_and(|id| id.declaration() == row.declaration())
                }
        });
        let Some((index, row)) = candidates.next() else {
            // Compiler-derived fields have no original row. A query for one
            // fails explicitly; absence never creates Runtime classification.
            if field.original_type_use.is_some() || field.is_enum_constant() {
                return Err("current field has no declaration in its owned constant frames".into());
            }
            continue;
        };
        if candidates.next().is_some() || used[index] {
            return Err("current constant field declaration is ambiguous or duplicated".into());
        }
        used[index] = true;
        rows.push((owner, field, *row));
    }
    if used.iter().any(|seen| !seen) {
        return Err("current constant view omitted an original declaration".into());
    }
    census.validate_unchanged()?;
    Ok(CurrentSourceConstants { rows })
}

#[cfg(test)]
#[path = "constant_fields_tests.rs"]
mod tests;
