//! One immutable constant decision frame per compiler phase. Owned programs
//! use javac declaration values plus exact-current membership; source-only
//! compatibility is an explicit separate mode, never a failed owned lookup.
use crate::{
    java_ir::{FieldDecl, Program, TypeDecl},
    original_java_authority::{CurrentSourceConstants, SourceConstantValue, VerifiedSourceConstantCensus},
    original_string_type_binding::PreparedOriginalTypeReplay,
};

pub(crate) enum FieldConstantSelection<'a> {
    Owned(&'a SourceConstantValue),
    UnownedCompatibility,
}

pub(crate) struct SourceConstantViews<'a> {
    state: Result<Option<Vec<CurrentSourceConstants<'a>>>, String>,
}
impl std::fmt::Debug for SourceConstantViews<'_> {
    fn fmt(&self, formatter:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        match &self.state {
            Ok(None)=>formatter.write_str("SourceConstantViews::UnownedCompatibility"),
            Ok(Some(views))=>formatter.debug_struct("SourceConstantViews::Owned")
                .field("views",&views.len()).field("original_fields",&views.iter().map(|view|view.len()).sum::<usize>()).finish(),
            Err(reason)=>formatter.debug_tuple("SourceConstantViews::Pending").field(reason).finish(),
        }
    }
}

pub(crate) fn census_from_prepared(
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> Result<Option<&VerifiedSourceConstantCensus>, String> {
    match prepared {
        Some(prepared) if prepared.has_owned_source_constant_authority() =>
            prepared.source_constants().map(|value| Some(value.as_ref())),
        _ => Ok(None),
    }
}

impl<'a> SourceConstantViews<'a> {
    pub(crate) fn from_prepared(
        prepared: Option<&'a PreparedOriginalTypeReplay>,
        programs: &[&'a Program],
    ) -> Self {
        match prepared {
            None => Self::from_census(None, programs),
            Some(prepared) if !prepared.has_owned_source_constant_authority() => Self::from_census(None, programs),
            Some(prepared) => match prepared.source_constants() {
                Ok(census) => Self::from_census(Some(census), programs),
                Err(reason) => Self { state: Err(reason) },
            },
        }
    }

    pub(crate) fn from_census(
        census: Option<&'a VerifiedSourceConstantCensus>,
        programs: &[&'a Program],
    ) -> Self {
        let Some(census) = census else { return Self { state: Ok(None) }; };
        let mut seen = Vec::new();
        let mut views = Vec::new();
        for program in programs {
            let pointer = *program as *const Program;
            if seen.contains(&pointer) || **program == Program::default() { continue; }
            seen.push(pointer);
            match crate::original_java_authority::current_source_constants(program, census) {
                Ok(view) => views.push(view),
                Err(reason) => return Self { state: Err(reason) },
            }
        }
        Self { state: Ok(Some(views)) }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        self.state.as_ref().map(|_| ()).map_err(Clone::clone)
    }

    pub(crate) fn field(&self, owner: &TypeDecl, field: &FieldDecl)
        -> Result<FieldConstantSelection<'_>, String>
    {
        let views = self.state.as_ref().map_err(Clone::clone)?;
        let Some(views) = views else { return Ok(FieldConstantSelection::UnownedCompatibility); };
        for view in views {
            if let Ok(value) = view.field(owner, field) {
                return Ok(FieldConstantSelection::Owned(value));
            }
        }
        Err("constant field does not belong to an authenticated current compiler view".into())
    }

    pub(crate) fn java_constant_variable(&self, owner: &TypeDecl, field: &FieldDecl)
        -> Result<bool, String>
    {
        match self.field(owner, field)? {
            FieldConstantSelection::Owned(value) => Ok(matches!(value, SourceConstantValue::Constant(_))),
            FieldConstantSelection::UnownedCompatibility => Ok(
                crate::item_assembly::static_final_field_has_associated_const(owner, field)
            ),
        }
    }
}
