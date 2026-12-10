//! Borrowed declaration metadata for one exact compiler-produced program.
//! The transport snapshot proves freshness; the separate javac product proves
//! ConstantValue. Neither TYPE binding nor an original ID alone grants both.
use super::*;
use super::super::super::source_constants::{anonymous_field_declaration, visit_anonymous_fields};

pub(crate) struct CurrentSourceConstants<'a> {
    rows: Vec<(&'a TypeDecl, &'a FieldDecl, &'a VerifiedSourceFieldConstant)>,
    declarations: usize,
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
        self.declarations
    }
}

pub(super) fn owner_identity(owner:&TypeDecl)->Option<&OriginalDeclarationId>{
    let id=owner.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())
        .or(owner.original_declaration.as_ref())?;
    if owner.original_declaration.as_ref().is_some_and(|direct|direct!=id)
        || !id.matches_type_declaration(owner){return None;}
    Some(id)
}

pub(super) fn same_field_image(left:&FieldDecl,right:&FieldDecl)->bool{
    left==right && match (&left.initializer,&right.initializer) {
        (Some(left),Some(right))=>crate::original_java_authority::exact_expr_image(left,right),
        (None,None)=>true,
        _=>false,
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
    let fields = super::super::super::source_constants::declared_fields(program);
    // Only the actual capture transform can add a second occurrence of an
    // original field. Resolve its recorded appended roots to current pointers;
    // ordinary duplicate IDs, detached clones and generated fields gain none.
    let mut captured:Vec<(&TypeDecl,&FieldDecl)> = Vec::new();
    for derivation in &origin.local_captures {
        let mut roots=program.types.iter().filter(|owner|owner_identity(owner)==Some(&derivation.root));
        let root=roots.next().ok_or("current constant capture root omitted")?;
        if roots.next().is_some(){return Err("current constant capture root duplicated".into());}
        let copied=super::super::super::source_constants::declared_type_fields(root);
        let mut used=vec![false;derivation.fields.len()];
        for (owner,field,_) in copied {
            if field.original_type_use.is_none() && !field.is_enum_constant(){continue;}
            let id=owner_identity(owner).ok_or("captured constant owner lost original identity")?;
            let mut matching=derivation.fields.iter().enumerate().filter(|(_,key)|&key.0==id && key.1==field.span);
            let (index,_)=matching.next().ok_or("captured field lacks its compiler derivation")?;
            if matching.next().is_some() || used[index]
                || captured.iter().any(|(old_owner,old_field)|std::ptr::eq(*old_owner,owner)&&std::ptr::eq(*old_field,field)) {
                return Err("captured constant field derivation duplicated".into());
            }
            used[index]=true;captured.push((owner,field));
        }
        if used.iter().any(|seen|!seen){return Err("captured constant field derivation incomplete".into());}
    }
    let mut originals = vec![0usize; expected.len()];
    let mut seen = vec![false; expected.len()];
    let mut images:Vec<Option<&FieldDecl>>=vec![None;expected.len()];
    let mut rows = Vec::new();
    for (owner, field, _) in fields {
        if let Some(origin) = owner.compiler_anonymous_origin.as_ref()
            && origin.retained_iterator_binder().is_some()
        {
            if !origin.current_type_matches(owner) {
                return Err("retained anonymous constant owner changed after lifting".into());
            }
            let anonymous = origin.original();
            let declaration = anonymous_field_declaration(anonymous, field)
                .ok_or("retained anonymous field lost its exact original declaration")?;
            let mut candidates = expected.iter().enumerate().filter(|(_, row)| {
                row.anonymous_owner() == Some(anonymous) && row.declaration() == declaration
            });
            let (index, row) = candidates.next()
                .ok_or("retained anonymous field has no declaration in its owned constant frames")?;
            if seen[index] || candidates.next().is_some() {
                return Err("retained anonymous constant field declaration is duplicated or ambiguous".into());
            }
            seen[index] = true;
            originals[index] = 1;
            rows.push((owner, field, *row));
            continue;
        }
        let Some(owner_id) = owner_identity(owner) else {
            if field.original_type_use.is_some() || field.is_enum_constant(){
                return Err("current original constant field lacks its owner identity".into());
            }
            continue;
        };
        let mut candidates = expected.iter().enumerate().filter(|(_, row)| {
            row.named_owner() == Some(owner_id)
                && row.declaration().matches_declaration_span(field.span)
                && if row.is_enum_constant() {
                    field.is_enum_constant()
                } else {
                    field.original_type_use.as_ref()
                        .is_some_and(|id| id.declaration() == row.declaration())
                }
        });
        let Some((index, row)) = candidates.next() else {
            if field.original_type_use.is_some() || field.is_enum_constant() {
                return Err("current field has no declaration in its owned constant frames".into());
            }
            continue;
        };
        if candidates.next().is_some(){return Err("current constant field declaration is ambiguous".into());}
        let capture=captured.iter().any(|(copied_owner,copied_field)|
            std::ptr::eq(*copied_owner,owner)&&std::ptr::eq(*copied_field,field));
        if !capture {
            originals[index]+=1;
            if originals[index]!=1{return Err("current constant field declaration duplicated without capture derivation".into());}
        }
        if images[index].is_some_and(|image|!same_field_image(image,field)){
            return Err("captured original field differs from its current lexical field image".into());
        }
        images[index]=Some(field);seen[index]=true;
        rows.push((owner,field,*row));
    }
    // Inline anonymous bodies have actual expressions and fields, but no
    // TypeDecl to publish to the named field API. Keep every occurrence in
    // this same checked census. A duplicate inline copy has no derivation.
    let mut anonymous_status = Ok(());
    visit_anonymous_fields(program, |_, owner, field| {
        if anonymous_status.is_err() { return; }
        anonymous_status = (|| {
            let owner = owner.ok_or("current anonymous constant field lacks its owner identity")?;
            let declaration = anonymous_field_declaration(owner, field)
                .ok_or("current anonymous field lacks its exact original declaration")?;
            let mut candidates = expected.iter().enumerate().filter(|(_, row)| {
                row.anonymous_owner() == Some(owner) && row.declaration() == declaration
            });
            let (index, _) = candidates.next()
                .ok_or("current anonymous field has no declaration in its owned constant frames")?;
            if seen[index] || candidates.next().is_some() {
                return Err("current anonymous constant field declaration is duplicated or ambiguous");
            }
            seen[index] = true;
            originals[index] = 1;
            Ok(())
        })();
    });
    anonymous_status?;
    if seen.iter().any(|seen| !seen) || originals.iter().any(|count|*count!=1) {
        return Err("current constant view omitted an original declaration".into());
    }
    census.validate_unchanged()?;
    Ok(CurrentSourceConstants { rows, declarations:expected.len() })
}

#[cfg(test)]
#[path = "constant_fields_tests.rs"]
mod tests;
