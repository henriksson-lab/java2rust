//! Publication only AFTER ordinary named-source construction has completed.
//! No early `this` owner, constructor replay algorithm or default payload birth.
use crate::facts::{FactProvenance, FactSet};
use crate::flattened_state_base::{self as base, FlattenedStateBaseCertificate};
use crate::java_ir::{
    ConstructorInvocationKind, Expr, FieldDecl, JavaType, Member, Modifier, Program, Stmt,
    TypeDecl, TypeKind,
};
use crate::signature::SignaturePlan;
use crate::slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape};
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Debug, PartialEq)]
enum Preparation {
    Primitive,
    NullReference,
    NativeEmptyArrayList,
}

/// Declaring identities and physical cells are deliberately different keys.
#[derive(Clone, Debug, PartialEq)]
struct FieldCell {
    declaring_owner: String,
    field: FieldDecl,
    emitted_name: String,
    declared: RustSlotShape,
    physical: RustSlotShape,
    preparation: Preparation,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CompletedSourcePublicationReceipt {
    construction: FlattenedStateBaseCertificate,
    declarations: Vec<TypeDecl>,
    fields: Vec<FieldCell>,
}

fn authoritative(p: FactProvenance) -> bool {
    p != FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(p)
            >= crate::effective_facts::fact_precedence_key(FactProvenance::BuiltinExternalModel)
}
fn constructor_unreplaced(owner: &str, facts: &FactSet) -> bool {
    let owns = |name: &str| crate::facts::external_type_name_matches(name, owner);
    !facts
        .external_crate_constructor_mapping_facts
        .iter()
        .any(|f| owns(&f.type_name) && authoritative(f.provenance))
        && !facts
            .external_constructor_facts
            .iter()
            .any(|f| owns(&f.type_name) && authoritative(f.provenance))
        && !facts
            .external_constructor_rust_result_facts
            .iter()
            .any(|f| owns(&f.type_name) && authoritative(f.provenance))
        && !facts
            .external_constructor_argument_effect_facts
            .iter()
            .any(|f| owns(&f.type_name) && authoritative(f.provenance))
        && !facts
            .external_crate_type_mapping_facts
            .iter()
            .any(|f| owns(&f.type_name) && authoritative(f.provenance))
}
fn native_array_list_backend(facts: &FactSet) -> bool {
    [
        "ArrayList",
        "java.util.ArrayList",
        "List",
        "java.util.List",
        "AbstractList",
        "java.util.AbstractList",
    ]
    .into_iter()
    .all(|owner| {
        crate::native_operation_backend::default_owner(owner, facts)
            && constructor_unreplaced(owner, facts)
    })
}
fn original_owner(owner: &TypeDecl) -> Option<()> {
    let id = owner.original_declaration.as_ref()?;
    let names = owner.source_names.as_ref()?;
    (id.matches_type_declaration(owner) && names.original_declaration.as_ref() == Some(id))
        .then_some(())
}
fn original_field(owner: &TypeDecl, field: &FieldDecl) -> Option<()> {
    let id = field.original_type_use.as_ref()?.declaration();
    (id.is_direct_field_of(owner.original_declaration.as_ref()?)
        && id.matches_declaration_span(field.span))
    .then_some(())
}
/// A nonanonymous New origin records a site/type, not immutable arguments.
/// Rejoin its exact original field before certifying the noarg initializer.
fn original_field_initializer<'a>(
    types: &'a [TypeDecl],
    owner: &TypeDecl,
    field: &FieldDecl,
) -> Option<&'a Expr> {
    fn visit<'a>(
        types: &'a [TypeDecl],
        id: &crate::original_java_authority::OriginalDeclarationId,
        found: &mut Vec<&'a TypeDecl>,
    ) {
        for ty in types {
            if ty.original_declaration.as_ref() == Some(id) {
                found.push(ty);
            }
            for member in &ty.members {
                if let Member::Type(nested) = member {
                    visit(std::slice::from_ref(nested), id, found);
                }
            }
        }
    }
    let mut owners = Vec::new();
    visit(types, owner.original_declaration.as_ref()?, &mut owners);
    let [original] = owners.as_slice() else {
        return None;
    };
    let id = field.original_type_use.as_ref()?.declaration();
    let mut fields = original.members.iter().filter_map(|member| match member {
        Member::Field(candidate)
            if candidate.span == field.span
                && candidate
                    .original_type_use
                    .as_ref()
                    .map(|use_id| use_id.declaration())
                    == Some(id) =>
        {
            Some(candidate)
        }
        _ => None,
    });
    let field = fields.next()?;
    if fields.next().is_some() {
        return None;
    }
    field.initializer.as_ref()
}

fn array_list_initializer(
    owner: &TypeDecl,
    field: &FieldDecl,
    program: &Program,
    facts: &FactSet,
) -> Option<()> {
    if !native_array_list_backend(facts) {
        return None;
    }
    let Expr::New {
        origin,
        ty: JavaType::Named { name, .. },
        qualifier: None,
        args,
        body: None,
        resolved,
        ..
    } = field.initializer.as_ref()?
    else {
        return None;
    };
    if !args.is_empty() || !matches!(name.as_str(), "ArrayList" | "java.util.ArrayList") {
        return None;
    }
    let span = origin.source_span()?;
    if span.start() < field.span.start() || span.end() > field.span.end() {
        return None;
    }
    let JavaType::Named { name: written, .. } = origin.original_written_type()? else {
        return None;
    };
    if !matches!(written.as_str(), "ArrayList" | "java.util.ArrayList") {
        return None;
    }
    let source = owner.original_declaration.as_ref()?.original_source_arc();
    let original = crate::parser::parse_java_source(&source);
    if original.diagnostics.has_errors() {
        return None;
    }
    let raw = original_field_initializer(&original.program.types, owner, field)?;
    let Expr::New {
        origin: raw_origin,
        ty: raw_type,
        qualifier: None,
        args: raw_args,
        body: None,
        ..
    } = raw
    else {
        return None;
    };
    if !raw_args.is_empty()
        || raw_origin.source_span() != Some(span)
        || origin.original_written_type() != Some(raw_type)
        || raw_origin.original_written_type() != origin.original_written_type()
    {
        return None;
    }
    let symbols = crate::resolve::source_symbols_from_canonical_program(program);
    if symbols.has_source_type(name)
        || symbols.has_source_type("java.util.ArrayList")
        || symbols
            .lexical_source_type_aliases(&owner.name)
            .iter()
            .any(|(raw, _)| raw == "ArrayList")
    {
        return None;
    }
    if written == "ArrayList" {
        // Read import syntax from this exact immutable original unit, never
        // the package/import union of a merged batch. No TYPE is rewritten.
        let imports = &original.program.imports;
        if imports.iter().any(|i| {
            !i.is_static
                && !i.is_wildcard
                && i.path.ends_with(".ArrayList")
                && i.path != "java.util.ArrayList"
        }) || !imports.iter().any(|i| {
            !i.is_static
                && (i.path == "java.util.ArrayList" || i.is_wildcard && i.path == "java.util")
        }) {
            return None;
        }
    }
    if let Some(selected) = resolved {
        if !matches!(
            selected.declaring_type.as_str(),
            "ArrayList" | "java.util.ArrayList"
        ) || !selected.params.is_empty()
            || !selected.arg_coercions.is_empty()
            || !matches!(&selected.constructed_type, JavaType::Named { name, .. } if matches!(name.as_str(),"ArrayList"|"java.util.ArrayList"))
        {
            return None;
        }
        if let Some(invocation) = &selected.invocation {
            if !invocation.structurally_valid()
                || !invocation.declaration.declared_params.is_empty()
                || !matches!(
                    invocation.declaration.java_name.as_str(),
                    "ArrayList" | "<init>"
                )
            {
                return None;
            }
        }
    }
    Some(())
}
fn preparation(
    owner: &TypeDecl,
    field: &FieldDecl,
    slot: &RustSlotShape,
    program: &Program,
    facts: &FactSet,
) -> Option<Preparation> {
    if !slot.native_allocation.is_implemented() {
        return None;
    }
    if field.initializer.is_none() {
        if matches!(field.ty, JavaType::Primitive(_)) {
            return (slot.optional_element_type().is_none()
                && slot.java_ty == field.ty
                && matches!(
                    slot.ownership,
                    OwnershipShape::Owned | OwnershipShape::CopyValue
                ))
            .then_some(Preparation::Primitive);
        }
        return (slot.optional_element_type().is_some() && slot.ownership == OwnershipShape::Owned)
            .then_some(Preparation::NullReference);
    }
    array_list_initializer(owner, field, program, facts)?;
    if slot.ownership != OwnershipShape::Owned
        || !slot.native_allocation.shared()
        || !slot.native_allocation.interior_mutable()
        || slot.view != ViewShape::Native
        || slot.dispatch != DispatchShape::Concrete
        || crate::effective_facts::EffectiveFacts::new(facts)
            .retained_native_collection_kind(&slot.java_ty)
            != Some(crate::stdlib::JavaCollectionKind::List)
    {
        return None;
    }
    Some(Preparation::NativeEmptyArrayList)
}

pub(crate) fn receipt(
    owner: &TypeDecl,
    program: &Program,
    facts: &FactSet,
    signatures: &SignaturePlan,
) -> Option<CompletedSourcePublicationReceipt> {
    if owner.extends.is_none() || owner.modifiers.contains(&Modifier::Abstract) {
        return None;
    }
    let mut result = CompletedSourcePublicationReceipt {
        construction: FlattenedStateBaseCertificate {
            owner: owner.name.clone(),
            ancestors: vec![],
            constructors: vec![],
            inherited_fields: vec![],
        },
        declarations: vec![],
        fields: vec![],
    };
    let inherited = crate::inherited_members::inherited_instance_fields_for_type(owner, program);
    let mut emitted = BTreeSet::new();
    let mut seen = HashSet::new();
    let mut current = owner;
    loop {
        original_owner(current)?;
        if current.kind != TypeKind::Class
            || !current.type_params.is_empty()
            || !current.type_param_bounds.is_empty()
            || !seen.insert(current.name.clone())
            || current.members.iter().any(|m| {
                matches!(
                    m,
                    Member::Unsupported { .. } | Member::InstanceInitializer(_)
                )
            })
            || base::enclosing_kind(&program.types, &current.name)
                .is_some_and(|kind| current.has_enclosing_instance_in(kind))
            || facts.constructor_self_escapes_for(&current.name)
            || facts
                .captures
                .outer_this_type_for_type(&current.name)
                .is_some()
            || !constructor_unreplaced(&current.name, facts)
        {
            return None;
        }
        let declared = base::fields(current);
        if declared.len()
            != current
                .members
                .iter()
                .filter(
                    |m| matches!(m,Member::Field(f) if !f.modifiers.contains(&Modifier::Static)),
                )
                .count()
        {
            return None;
        }
        for field in declared.values() {
            original_field(current, field)?;
            let declared_slot = signatures.field_shape_for_declared_field(current, field)?;
            let (emitted_name, physical) = if current.name == owner.name {
                let name = crate::java_naming::source_instance_field_rust_name(owner, &field.name);
                let physical = signatures.exact_emitted_field_shape(&owner.name, &name)?;
                (name, physical)
            } else {
                let mut rows = inherited
                    .iter()
                    .filter(|f| f.declaring_type() == current.name && f.field().name == field.name);
                let selected = rows.next()?;
                if rows.next().is_some() || selected.field() != *field {
                    return None;
                }
                let name = selected.rust_name().to_string();
                let physical = signatures.exact_emitted_field_shape(&owner.name, &name)?;
                result
                    .construction
                    .inherited_fields
                    .push((current.name.clone(), field.name.clone()));
                (name, physical)
            };
            if !emitted.insert(emitted_name.clone()) {
                return None;
            }
            let kind = preparation(current, field, declared_slot, program, facts)?;
            if kind == Preparation::NativeEmptyArrayList && physical != declared_slot {
                // This slice has no independent birth-destination rewrite
                // witness: child/domain differences cannot be guessed away.
                return None;
            }
            if preparation(current, field, physical, program, facts)? != kind {
                return None;
            }
            result.fields.push(FieldCell {
                declaring_owner: current.name.clone(),
                field: (*field).clone(),
                emitted_name,
                declared: declared_slot.clone(),
                physical: physical.clone(),
                preparation: kind,
            });
        }
        let ctor = base::sole_constructor(current)?;
        if let Some(ctor) = ctor {
            if !ctor.params.is_empty()
                || !ctor.type_params.is_empty()
                || current.name != owner.name && ctor.modifiers.contains(&Modifier::Private)
            {
                return None;
            }
            let statements = &ctor.body.as_ref()?.statements;
            if !statements.is_empty()
                && !(statements.len() == 1
                    && matches!(&statements[0],
                Stmt::ConstructorInvocation { kind: ConstructorInvocationKind::Super, args, .. } if args.is_empty()))
            {
                return None;
            }
        }
        result.declarations.push(current.clone());
        result.construction.constructors.push((
            current.name.clone(),
            ctor.and_then(|c| c.rust_name.clone())
                .unwrap_or_else(|| "new".into()),
        ));
        let Some(parent) = &current.extends else {
            break;
        };
        let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(parent) else {
            return None;
        };
        if !args.is_empty() {
            return None;
        }
        let parent = base::exact_declaration(program, &name)?;
        if !base::selected_super_constructor_matches(
            current,
            parent,
            ctor,
            base::sole_constructor(parent)?,
            program,
        ) {
            return None;
        }
        result.construction.ancestors.push(parent.name.clone());
        current = parent;
    }
    Some(result)
}
impl CompletedSourcePublicationReceipt {
    pub(crate) fn owners(&self) -> impl Iterator<Item = &str> {
        self.declarations.iter().map(|d| d.name.as_str())
    }
    pub(crate) fn current_construction(
        &self,
        owner: &TypeDecl,
        program: &Program,
        facts: &FactSet,
        signatures: &SignaturePlan,
    ) -> Option<FlattenedStateBaseCertificate> {
        if self.declarations.first()? != owner {
            return None;
        }
        // Revalidation uses the same pure producer, including fresh declared
        // and final-child slots; original snapshots cannot waive backend drift.
        let current = receipt(owner, program, facts, signatures)?;
        (current == *self).then(|| self.construction.clone())
    }
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
import java.util.List; import java.util.ArrayList;
abstract class Base { private Object options; int count; }
class Child extends Base {
 private Object options;
 final List<String> tokens = new ArrayList<>();
 Child() {}
 List<String> getTokens(){return tokens;}
 int read(){return count;}
}
class Use { static Object make(){
 Child child=new Child(); List<String> alias=child.getTokens(); alias.add("value");
 if(alias!=child.getTokens()) throw new AssertionError(); return child;
} }
"#;
    fn context(source: &str) -> (&'static Program, &'static FactSet, &'static SignaturePlan) {
        let (p, _, facts, _, signatures, _) =
            crate::lower::publication_test_context(vec![("Probe.java", source)], "Child", "read");
        (p, facts, signatures)
    }
    #[test]
    fn completed_publication_replays_hidden_cells_and_native_empty_list() {
        let (p, facts, signatures) = context(SOURCE);
        let child = base::exact_declaration(p, "Child").unwrap();
        let proof =
            receipt(child, p, facts, signatures).expect("finalized ordinary inherited payload");
        let hidden = proof
            .fields
            .iter()
            .filter(|f| f.field.name == "options")
            .collect::<Vec<_>>();
        assert_eq!(hidden.len(), 2);
        assert_ne!(hidden[0].declaring_owner, hidden[1].declaring_owner);
        assert_ne!(hidden[0].emitted_name, hidden[1].emitted_name);
        assert!(
            proof
                .fields
                .iter()
                .any(|f| f.preparation == Preparation::NativeEmptyArrayList)
        );
        assert!(
            proof
                .current_construction(child, p, facts, signatures)
                .is_some()
        );
        assert!(
            proof
                .current_construction(child, p, facts, &SignaturePlan::default())
                .is_none()
        );
    }
    #[test]
    fn completed_publication_rejects_backend_and_constructor_body_drift() {
        let (p, facts, signatures) = context(SOURCE);
        let child = base::exact_declaration(p, "Child").unwrap();
        let proof = receipt(child, p, facts, signatures).unwrap();
        for provenance in [
            FactProvenance::UserOverride,
            FactProvenance::ExternalLibraryPack,
        ] {
            let mut changed = facts.clone();
            changed.external_crate_constructor_mapping_facts.push(
                crate::facts::ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: "java.util.ArrayList".into(),
                    arg_count: 0,
                    rust_type_name: Some("JavaNativeCollection".into()),
                    rust_name: "new".into(),
                    provenance,
                },
            );
            assert!(
                proof
                    .current_construction(child, p, &changed, signatures)
                    .is_none()
            );
        }
        let mut changed = p.clone();
        let target = changed
            .types
            .iter_mut()
            .find(|t| t.name == "Child")
            .unwrap();
        target
            .members
            .iter_mut()
            .find_map(|m| match m {
                Member::Constructor(c) => Some(c),
                _ => None,
            })
            .unwrap()
            .body
            .as_mut()
            .unwrap()
            .statements
            .push(Stmt::Expr(Expr::This));
        let child = base::exact_declaration(&changed, "Child").unwrap();
        assert!(
            proof
                .current_construction(child, &changed, facts, signatures)
                .is_none()
        );
    }
    #[test]
    fn completed_publication_does_not_admit_arbitrary_initializers_or_early_escape() {
        for source in [
            SOURCE.replace("new ArrayList<>()", "new ArrayList<>(1)"),
            SOURCE.replace(
                "Child() {}",
                "Child() { observe(this); } static void observe(Object value) {}",
            ),
        ] {
            let (p, facts, signatures) = context(&source);
            assert!(
                receipt(
                    base::exact_declaration(p, "Child").unwrap(),
                    p,
                    facts,
                    signatures
                )
                .is_none()
            );
        }
        let (p, facts, signatures) = context(SOURCE);
        let mut changed = p.clone();
        let target = changed
            .types
            .iter_mut()
            .find(|t| t.name == "Child")
            .unwrap();
        target.members.push(Member::Unsupported {
            reason: "escape operation".into(),
            span: target.span,
        });
        assert!(
            receipt(
                base::exact_declaration(&changed, "Child").unwrap(),
                &changed,
                facts,
                signatures
            )
            .is_none()
        );
    }
    #[test]
    fn completed_publication_rejects_stale_final_child_slot_and_forged_noarg_origin() {
        let (p, facts, signatures) = context(SOURCE);
        let child = base::exact_declaration(p, "Child").unwrap();
        let proof = receipt(child, p, facts, signatures).expect("natural retained list demand");
        let tokens = proof
            .fields
            .iter()
            .find(|cell| cell.preparation == Preparation::NativeEmptyArrayList)
            .unwrap();
        let mut plain_slots = signatures.clone();
        let mut plain = tokens.physical.clone();
        plain.native_allocation = Default::default();
        plain_slots.replace_exact_emitted_field_shape_for_test(
            &child.name,
            &tokens.emitted_name,
            plain,
        );
        assert!(
            receipt(child, p, facts, &plain_slots).is_none(),
            "a logical List with a plain payload is not the retained original native birth"
        );
        let inherited = proof
            .fields
            .iter()
            .find(|cell| {
                cell.declaring_owner != child.name && cell.preparation == Preparation::NullReference
            })
            .expect("inherited nullable declaration has separate child physical key");
        let mut changed = signatures.clone();
        let mut physical = inherited.physical.clone();
        physical.java_ty = physical.optional_element_type().unwrap();
        changed.replace_exact_emitted_field_shape_for_test(
            &child.name,
            &inherited.emitted_name,
            physical,
        );
        let declaring = base::exact_declaration(p, &inherited.declaring_owner).unwrap();
        assert_eq!(
            changed.field_shape_for_declared_field(declaring, &inherited.field),
            Some(&inherited.declared)
        );
        assert!(
            proof
                .current_construction(child, p, facts, &changed)
                .is_none()
        );

        for original in [
            SOURCE.replace("new ArrayList<>()", "new ArrayList<>(1)"),
            SOURCE.replace("new ArrayList<>()", "new java.util.ArrayList<>(1)"),
        ] {
            let (p, facts, signatures) = context(&original);
            let mut forged = p.clone();
            let child = forged
                .types
                .iter_mut()
                .find(|ty| ty.name == "Child")
                .unwrap();
            let field = child
                .members
                .iter_mut()
                .find_map(|member| match member {
                    Member::Field(field) if field.name == "tokens" => Some(field),
                    _ => None,
                })
                .unwrap();
            let Some(Expr::New { args, .. }) = field.initializer.as_mut() else {
                panic!("actual original New");
            };
            assert_eq!(args.len(), 1);
            args.clear(); // Preserve original New site/type and every other receipt.
            assert!(
                receipt(
                    base::exact_declaration(&forged, "Child").unwrap(),
                    &forged,
                    facts,
                    signatures
                )
                .is_none(),
                "cleared current args cannot rewrite immutable original capacity constructor"
            );
        }
    }
}
