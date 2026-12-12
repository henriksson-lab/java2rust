use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    java_ir::{Member, Modifier, Program, SourceTypeNames, TypeDecl, TypeKind},
    original_java_authority::{OriginalHierarchySelectedOwner, source_declaration_sites},
    original_string_type_binding::PreparedOriginalTypeReplay,
};

pub(crate) const OWNER: &str = "java.util.zip.GZIPOutputStream";
pub(crate) const DEFLATER_OUTPUT: &str = "java.util.zip.DeflaterOutputStream";
pub(crate) const DEFLATER: &str = "java.util.zip.Deflater";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Catalog {
    owners: Vec<SourceTypeNames>,
}

impl Catalog {
    pub(crate) fn extend_from(&mut self, other: Self) {
        for names in other.owners {
            if !self.owners.contains(&names) {
                self.owners.push(names);
            }
        }
    }

    pub(crate) fn contains(&self, owner: &TypeDecl, facts: &FactSet) -> bool {
        backend_current(facts) && owner.source_names.as_ref()
            .is_some_and(|names| self.owners.contains(names))
    }

    pub(crate) fn active(&self, facts: &FactSet) -> bool {
        !self.owners.is_empty() && backend_current(facts)
    }
}

pub(crate) fn backend_current(facts: &FactSet) -> bool {
    [OWNER, DEFLATER_OUTPUT, DEFLATER, "java.util.zip.CRC32", "java.io.FilterOutputStream",
        "java.io.OutputStream", "java.lang.Object"]
        .into_iter().all(|owner| crate::native_print_writer_original_provider::current(owner, facts))
}

pub(crate) fn collect(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    world: &WorldPlan,
) -> Catalog {
    let Some(prepared) = prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
        else { return Catalog::default(); };
    if world.is_jvm() || !backend_current(facts) {
        return Catalog::default();
    }
    let owners = source_declaration_sites(program);
    let bases = owners.iter().filter_map(|site| {
        let owner = site.owner();
        let names = owner.source_names.as_ref()?;
        if owner.kind != TypeKind::Class
            || !owner.type_params.is_empty()
            || owner.members.iter().any(|member| match member {
                Member::Method(method) if !method.modifiers.contains(&Modifier::Static) =>
                    crate::native_output_stream_call::OutputOperation::for_method(method).is_some()
                        || (method.name == "finish" && method.params.is_empty()),
                Member::Field(field) => matches!(field.name.as_str(), "out" | "def"),
                _ => false,
            })
        {
            return None;
        }
        let Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module }) =
            prepared.original_selected_superclass_owner(names, 1 + owner.implements.len())
            else { return None; };
        if canonical != OWNER || binary != OWNER || module != "java.base" {
            return None;
        }
        // This base adapter serves a compiled owner with no stream
        // overrides or linked descendants requiring virtual finish dispatch.
        let has_descendant = owners.iter().any(|site| {
            let child = site.owner();
            child.source_names.as_ref().is_some_and(|child_names| matches!(
                prepared.original_selected_superclass_owner(child_names, 1 + child.implements.len()),
                Some(OriginalHierarchySelectedOwner::Source { canonical, .. }) if canonical == &names.canonical
            ))
        });
        (!has_descendant).then(|| names.clone())
    }).collect();
    Catalog { owners: bases }
}
